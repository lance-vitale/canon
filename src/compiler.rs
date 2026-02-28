use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::parser::{self, Import, ImportOptions, ParsedDocument};
use crate::resolver::{self, ResolvedTarget};

#[derive(Error, Debug)]
pub enum CompileError {
    #[error("Parse error: {0}")]
    Parse(#[from] parser::ParseError),

    #[error("Resolve error: {0}")]
    Resolve(#[from] resolver::ResolveError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Circular import detected: {0}")]
    CircularImport(String),

    #[error("Max depth exceeded")]
    MaxDepthExceeded,
}

/// Configuration for the compiler
#[derive(Debug, Clone)]
pub struct CompileConfig {
    /// Maximum recursion depth (-1 for unlimited)
    pub max_depth: i32,

    /// Characters to show at depth limit (0 for full content)
    pub truncate_chars: usize,

    /// Currently used for circular import detection
    pub visited: HashSet<PathBuf>,
}

impl Default for CompileConfig {
    fn default() -> Self {
        Self {
            max_depth: -1,
            truncate_chars: 100,
            visited: HashSet::new(),
        }
    }
}

impl CompileConfig {
    pub fn with_depth(mut self, depth: i32) -> Self {
        self.max_depth = depth;
        self
    }

    pub fn with_truncate(mut self, chars: usize) -> Self {
        self.truncate_chars = chars;
        self
    }
}

/// Result of compiling a document
#[derive(Debug, Clone)]
pub struct CompiledDocument {
    /// The fully expanded content
    pub content: String,

    /// Files that were imported
    pub dependencies: Vec<PathBuf>,
}

/// Compile a markdown file by expanding all imports
pub fn compile(path: &Path, config: &mut CompileConfig) -> Result<CompiledDocument, CompileError> {
    compile_at_depth(path, config, 0)
}

fn compile_at_depth(
    path: &Path,
    config: &mut CompileConfig,
    current_depth: i32,
) -> Result<CompiledDocument, CompileError> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());

    // Check for circular imports
    if config.visited.contains(&canonical) {
        return Err(CompileError::CircularImport(
            canonical.display().to_string(),
        ));
    }
    config.visited.insert(canonical.clone());

    let content = fs::read_to_string(path)?;
    let parsed = parser::parse_document(&content)?;

    let mut dependencies = vec![canonical.clone()];

    // Check depth limit
    let at_depth_limit = config.max_depth >= 0 && current_depth >= config.max_depth;

    // Process the body, expanding imports
    let expanded = expand_imports(
        &parsed.body,
        &parsed,
        path,
        config,
        current_depth,
        at_depth_limit,
        &mut dependencies,
    )?;

    // Remove from visited after processing (allows same file in different branches)
    config.visited.remove(&canonical);

    Ok(CompiledDocument {
        content: expanded,
        dependencies,
    })
}

fn expand_imports(
    body: &str,
    _parsed: &ParsedDocument,
    from_file: &Path,
    config: &mut CompileConfig,
    current_depth: i32,
    at_depth_limit: bool,
    dependencies: &mut Vec<PathBuf>,
) -> Result<String, CompileError> {
    let imports = parser::find_imports(body);

    if imports.is_empty() {
        return Ok(body.to_string());
    }

    let mut result = body.to_string();

    for import in imports {
        let replacement = process_import(
            &import,
            from_file,
            config,
            current_depth,
            at_depth_limit,
            dependencies,
        )?;

        result = result.replace(&import.raw, &replacement);
    }

    Ok(result)
}

fn process_import(
    import: &Import,
    from_file: &Path,
    config: &mut CompileConfig,
    current_depth: i32,
    at_depth_limit: bool,
    dependencies: &mut Vec<PathBuf>,
) -> Result<String, CompileError> {
    let resolved = resolver::resolve_import(import, from_file)?;

    match resolved {
        ResolvedTarget::File(path) => process_file_import(
            &path,
            import,
            config,
            current_depth,
            at_depth_limit,
            dependencies,
        ),
        ResolvedTarget::Multiple(paths) => {
            let mut parts = Vec::new();
            for path in paths {
                let content = process_file_import(
                    &path,
                    import,
                    config,
                    current_depth,
                    at_depth_limit,
                    dependencies,
                )?;
                parts.push(content);
            }
            Ok(parts.join("\n\n"))
        }
        ResolvedTarget::SelfAnchor(anchor) => {
            // Self-reference: extract from current file
            let content = fs::read_to_string(from_file)?;
            let body = parser::extract_body(&content);
            if let Some(extracted) = resolver::extract_anchor(&body, &anchor, import.options.inclusive) {
                Ok(apply_limits(&extracted, &import.options))
            } else {
                Err(CompileError::Resolve(resolver::ResolveError::AnchorNotFound(anchor)))
            }
        }
    }
}

fn process_file_import(
    path: &Path,
    import: &Import,
    config: &mut CompileConfig,
    current_depth: i32,
    at_depth_limit: bool,
    dependencies: &mut Vec<PathBuf>,
) -> Result<String, CompileError> {
    dependencies.push(path.to_path_buf());

    let content = fs::read_to_string(path)?;
    let is_markdown = path.extension().map(|e| e == "md").unwrap_or(false);

    if !is_markdown {
        // Non-markdown: wrap in code fence
        let lang = resolver::detect_language(path);
        let limited = apply_limits(&content, &import.options);
        return Ok(format!("```{lang}\n{limited}\n```"));
    }

    // Parse markdown to get frontmatter and body
    let parsed = parser::parse_document(&content)?;

    // At depth limit, use summary if available, otherwise truncate content
    if at_depth_limit {
        // Check for explicit summary override
        if let Some(ref fm) = parsed.frontmatter {
            if let Some(ref summary) = fm.summary {
                return Ok(format!("*{}*", summary));
            }
        }
        // Default: truncate actual content
        if config.truncate_chars > 0 {
            let preview = truncate_chars(&parsed.body, config.truncate_chars);
            let trimmed = preview.trim();
            if trimmed.len() < parsed.body.trim().len() {
                return Ok(format!("{}...", trimmed));
            }
            return Ok(trimmed.to_string());
        }
        // truncate_chars == 0 means show full content
        return Ok(apply_limits(&parsed.body, &import.options));
    }

    // Extract anchor if specified
    let body = if let Some(ref anchor) = import.anchor {
        resolver::extract_anchor(&parsed.body, anchor, import.options.inclusive)
            .ok_or_else(|| CompileError::Resolve(resolver::ResolveError::AnchorNotFound(anchor.clone())))?
    } else {
        parsed.body.clone()
    };

    // Recursively expand imports in the body
    let expanded = compile_at_depth(path, config, current_depth + 1)?;

    // Apply limits
    let limited = if import.anchor.is_some() {
        // For anchor extractions, apply limits to the extracted content
        apply_limits(&body, &import.options)
    } else {
        // For full file imports, apply limits to expanded content
        apply_limits(&expanded.content, &import.options)
    };

    Ok(limited)
}

/// Truncate content to a maximum number of characters
fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect()
    }
}

/// Apply line/word/char limits to content
fn apply_limits(content: &str, options: &ImportOptions) -> String {
    let mut result = content.to_string();

    if let Some(lines) = options.lines {
        result = result
            .lines()
            .take(lines)
            .collect::<Vec<_>>()
            .join("\n");
    }

    if let Some(words) = options.words {
        let word_vec: Vec<&str> = result.split_whitespace().take(words).collect();
        result = word_vec.join(" ");
    }

    if let Some(chars) = options.chars {
        result = result.chars().take(chars).collect();
    }

    result
}

/// Validate imports without compiling
pub fn validate(path: &Path) -> Result<Vec<PathBuf>, CompileError> {
    validate_recursive(path, &mut HashSet::new())
}

fn validate_recursive(
    path: &Path,
    visited: &mut HashSet<PathBuf>,
) -> Result<Vec<PathBuf>, CompileError> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());

    if visited.contains(&canonical) {
        return Err(CompileError::CircularImport(
            canonical.display().to_string(),
        ));
    }
    visited.insert(canonical.clone());

    let content = fs::read_to_string(path)?;
    let parsed = parser::parse_document(&content)?;

    let mut all_deps = vec![canonical.clone()];

    for import in &parsed.imports {
        let resolved = resolver::resolve_import(import, path)?;
        match resolved {
            ResolvedTarget::File(p) => {
                if p.extension().map(|e| e == "md").unwrap_or(false) {
                    let deps = validate_recursive(&p, visited)?;
                    all_deps.extend(deps);
                } else {
                    all_deps.push(p);
                }
            }
            ResolvedTarget::Multiple(paths) => {
                for p in paths {
                    if p.extension().map(|e| e == "md").unwrap_or(false) {
                        let deps = validate_recursive(&p, visited)?;
                        all_deps.extend(deps);
                    } else {
                        all_deps.push(p);
                    }
                }
            }
            ResolvedTarget::SelfAnchor(_) => {
                // Self-references are always valid if the file exists
            }
        }
    }

    visited.remove(&canonical);
    Ok(all_deps)
}

/// Build an import tree for visualization
pub fn build_tree(path: &Path, max_depth: i32) -> Result<ImportTree, CompileError> {
    build_tree_recursive(path, &mut HashSet::new(), 0, max_depth)
}

#[derive(Debug, Clone)]
pub struct ImportTree {
    pub path: PathBuf,
    pub summary: Option<String>,
    pub children: Vec<ImportTree>,
}

fn build_tree_recursive(
    path: &Path,
    visited: &mut HashSet<PathBuf>,
    depth: i32,
    max_depth: i32,
) -> Result<ImportTree, CompileError> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());

    if visited.contains(&canonical) {
        return Ok(ImportTree {
            path: canonical,
            summary: Some("[circular]".to_string()),
            children: vec![],
        });
    }

    if max_depth >= 0 && depth >= max_depth {
        return Ok(ImportTree {
            path: canonical,
            summary: Some("[depth limit]".to_string()),
            children: vec![],
        });
    }

    visited.insert(canonical.clone());

    let content = fs::read_to_string(path)?;
    let parsed = parser::parse_document(&content)?;

    // Use truncated body content for tree preview (first 50 chars)
    let preview = truncate_chars(parsed.body.trim(), 50);
    let summary = if preview.len() < parsed.body.trim().len() {
        Some(format!("{}...", preview.trim()))
    } else if !preview.is_empty() {
        Some(preview.trim().to_string())
    } else {
        None
    };

    let mut children = Vec::new();

    for import in &parsed.imports {
        if let Ok(resolved) = resolver::resolve_import(import, path) {
            match resolved {
                ResolvedTarget::File(p) => {
                    if p.extension().map(|e| e == "md").unwrap_or(false) {
                        if let Ok(child) = build_tree_recursive(&p, visited, depth + 1, max_depth) {
                            children.push(child);
                        }
                    } else {
                        children.push(ImportTree {
                            path: p,
                            summary: None,
                            children: vec![],
                        });
                    }
                }
                ResolvedTarget::Multiple(paths) => {
                    for p in paths {
                        if p.extension().map(|e| e == "md").unwrap_or(false) {
                            if let Ok(child) = build_tree_recursive(&p, visited, depth + 1, max_depth)
                            {
                                children.push(child);
                            }
                        } else {
                            children.push(ImportTree {
                                path: p,
                                summary: None,
                                children: vec![],
                            });
                        }
                    }
                }
                ResolvedTarget::SelfAnchor(anchor) => {
                    children.push(ImportTree {
                        path: canonical.clone(),
                        summary: Some(format!("[self: #{}]", anchor)),
                        children: vec![],
                    });
                }
            }
        }
    }

    visited.remove(&canonical);

    Ok(ImportTree {
        path: canonical,
        summary,
        children,
    })
}

impl ImportTree {
    /// Render the tree as a string
    pub fn render(&self) -> String {
        self.render_with_prefix("", true)
    }

    fn render_with_prefix(&self, prefix: &str, is_last: bool) -> String {
        let mut output = String::new();

        let connector = if prefix.is_empty() {
            ""
        } else if is_last {
            "└── "
        } else {
            "├── "
        };

        let name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.path.display().to_string());

        let summary_str = self
            .summary
            .as_ref()
            .map(|s| format!(" ({})", s))
            .unwrap_or_default();

        output.push_str(&format!("{prefix}{connector}{name}{summary_str}\n"));

        let child_prefix = if prefix.is_empty() {
            "".to_string()
        } else if is_last {
            format!("{prefix}    ")
        } else {
            format!("{prefix}│   ")
        };

        for (i, child) in self.children.iter().enumerate() {
            let is_last_child = i == self.children.len() - 1;
            output.push_str(&child.render_with_prefix(&child_prefix, is_last_child));
        }

        output
    }
}
