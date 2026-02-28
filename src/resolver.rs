use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::parser::Import;

#[derive(Error, Debug)]
pub enum ResolveError {
    #[error("File not found: {0}")]
    FileNotFound(PathBuf),

    #[error("Invalid path: {0}")]
    InvalidPath(String),

    #[error("Anchor not found: {0}")]
    AnchorNotFound(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Glob pattern error: {0}")]
    GlobPattern(#[from] glob::PatternError),

    #[error("Glob error: {0}")]
    Glob(#[from] glob::GlobError),
}

/// Resolved import target
#[derive(Debug, Clone)]
pub enum ResolvedTarget {
    /// Single file import
    File(PathBuf),

    /// Multiple files from glob or folder
    Multiple(Vec<PathBuf>),

    /// Self-reference anchor (same file)
    SelfAnchor(String),
}

/// Resolve an import path relative to the importing file
pub fn resolve_import(import: &Import, from_file: &Path) -> Result<ResolvedTarget, ResolveError> {
    let base_dir = from_file.parent().unwrap_or(Path::new("."));

    // Handle self-reference anchors
    if import.path.is_empty() {
        if let Some(anchor) = &import.anchor {
            return Ok(ResolvedTarget::SelfAnchor(anchor.clone()));
        }
        return Err(ResolveError::InvalidPath(
            "Empty path with no anchor".to_string(),
        ));
    }

    let path = &import.path;

    // Handle folder imports
    if path.ends_with('/') {
        // Folder index: folder/ -> folder/_index.md
        let index_path = base_dir.join(path).join("_index.md");
        if index_path.exists() {
            return Ok(ResolvedTarget::File(index_path));
        }
        return Err(ResolveError::FileNotFound(index_path));
    }

    if path.ends_with("/**") {
        // Recursive glob
        let folder = &path[..path.len() - 3];
        let pattern = base_dir.join(folder).join("**/*.md");
        return resolve_glob(&pattern.to_string_lossy());
    }

    if path.ends_with("/*") {
        // Single-level glob
        let folder = &path[..path.len() - 2];
        let pattern = base_dir.join(folder).join("*.md");
        return resolve_glob(&pattern.to_string_lossy());
    }

    // Regular file import
    let resolved = base_dir.join(path);
    if resolved.exists() {
        Ok(ResolvedTarget::File(resolved))
    } else {
        Err(ResolveError::FileNotFound(resolved))
    }
}

/// Resolve a glob pattern to multiple files
fn resolve_glob(pattern: &str) -> Result<ResolvedTarget, ResolveError> {
    let mut paths: Vec<PathBuf> = glob::glob(pattern)?
        .filter_map(Result::ok)
        .filter(|p| {
            // Exclude _index.md from glob results
            p.file_name()
                .map(|n| n != "_index.md")
                .unwrap_or(true)
        })
        .collect();

    // Sort for deterministic output
    paths.sort();

    Ok(ResolvedTarget::Multiple(paths))
}

/// Extract content for a specific anchor from markdown content
pub fn extract_anchor(content: &str, anchor: &str, inclusive: bool) -> Option<String> {
    let parser = Parser::new(content);
    let mut events: Vec<(Event, std::ops::Range<usize>)> = Vec::new();

    // Collect events with their source positions
    for (event, range) in parser.into_offset_iter() {
        events.push((event, range));
    }

    // Find the target heading
    let target_slug = slugify(anchor);
    let mut heading_start: Option<usize> = None;
    let mut heading_level: Option<HeadingLevel> = None;
    let mut content_start: Option<usize> = None;

    for (i, (event, range)) in events.iter().enumerate() {
        if let Event::Start(Tag::Heading { level, .. }) = event {
            // Collect heading text
            let mut heading_text = String::new();
            for (evt, _) in events.iter().skip(i + 1) {
                match evt {
                    Event::Text(t) | Event::Code(t) => heading_text.push_str(t),
                    Event::End(TagEnd::Heading(_)) => break,
                    _ => {}
                }
            }

            let slug = slugify(&heading_text);
            if slug == target_slug {
                heading_start = Some(range.start);
                heading_level = Some(*level);

                // Find where content starts (after heading end)
                for (evt, r) in events.iter().skip(i + 1) {
                    if matches!(evt, Event::End(TagEnd::Heading(_))) {
                        content_start = Some(r.end);
                        break;
                    }
                }
                break;
            }
        }
    }

    let heading_start = heading_start?;
    let heading_level = heading_level?;
    let content_start = content_start?;

    // Find the end (next heading of same or higher level, or EOF)
    let mut end_pos = content.len();
    let mut found_content_start = false;

    for (event, range) in &events {
        if range.start >= content_start {
            found_content_start = true;
        }
        if found_content_start {
            if let Event::Start(Tag::Heading { level, .. }) = event {
                if *level <= heading_level {
                    end_pos = range.start;
                    break;
                }
            }
        }
    }

    let result = if inclusive {
        content[heading_start..end_pos].trim().to_string()
    } else {
        content[content_start..end_pos].trim().to_string()
    };

    Some(result)
}

/// Convert heading text to URL-friendly slug
fn slugify(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c
            } else if c.is_whitespace() || c == '-' || c == '_' {
                '-'
            } else {
                '\0'
            }
        })
        .filter(|&c| c != '\0')
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Detect language from file extension for code fencing
pub fn detect_language(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rs") => "rust",
        Some("ts") => "typescript",
        Some("tsx") => "tsx",
        Some("js") => "javascript",
        Some("jsx") => "jsx",
        Some("py") => "python",
        Some("rb") => "ruby",
        Some("go") => "go",
        Some("java") => "java",
        Some("c") => "c",
        Some("cpp" | "cc" | "cxx") => "cpp",
        Some("h" | "hpp") => "cpp",
        Some("cs") => "csharp",
        Some("swift") => "swift",
        Some("kt" | "kts") => "kotlin",
        Some("scala") => "scala",
        Some("php") => "php",
        Some("sh" | "bash") => "bash",
        Some("zsh") => "zsh",
        Some("fish") => "fish",
        Some("ps1") => "powershell",
        Some("sql") => "sql",
        Some("json") => "json",
        Some("yaml" | "yml") => "yaml",
        Some("toml") => "toml",
        Some("xml") => "xml",
        Some("html" | "htm") => "html",
        Some("css") => "css",
        Some("scss") => "scss",
        Some("less") => "less",
        Some("graphql" | "gql") => "graphql",
        Some("proto") => "protobuf",
        Some("dockerfile") => "dockerfile",
        Some("tf") => "terraform",
        Some("lua") => "lua",
        Some("vim") => "vim",
        Some("el") => "elisp",
        Some("clj" | "cljs") => "clojure",
        Some("ex" | "exs") => "elixir",
        Some("erl") => "erlang",
        Some("hs") => "haskell",
        Some("ml" | "mli") => "ocaml",
        Some("r") => "r",
        Some("jl") => "julia",
        Some("nim") => "nim",
        Some("zig") => "zig",
        Some("v") => "v",
        Some("d") => "d",
        Some("ada") => "ada",
        Some("f90" | "f95" | "f03") => "fortran",
        Some("cob" | "cbl") => "cobol",
        Some("asm" | "s") => "asm",
        Some("lisp" | "lsp") => "lisp",
        Some("scm") => "scheme",
        Some("rkt") => "racket",
        Some("pl" | "pm") => "perl",
        Some("tcl") => "tcl",
        Some("groovy") => "groovy",
        Some("gradle") => "gradle",
        Some("cmake") => "cmake",
        Some("make" | "mk") => "makefile",
        Some("nix") => "nix",
        Some("dhall") => "dhall",
        Some("ini" | "cfg" | "conf") => "ini",
        Some("diff" | "patch") => "diff",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slugify() {
        assert_eq!(slugify("Hello World"), "hello-world");
        assert_eq!(slugify("API Reference"), "api-reference");
        assert_eq!(slugify("  Multiple   Spaces  "), "multiple-spaces");
        assert_eq!(slugify("kebab-case"), "kebab-case");
    }

    #[test]
    fn test_extract_anchor() {
        let content = r#"# Introduction

Some intro text.

## Getting Started

This is the getting started section.

### Prerequisites

You need these things.

## Installation

Install steps here.
"#;

        let result = extract_anchor(content, "Getting Started", false).unwrap();
        assert!(result.contains("This is the getting started section"));
        assert!(result.contains("Prerequisites"));
        assert!(!result.contains("Install steps"));

        let result = extract_anchor(content, "Getting Started", true).unwrap();
        assert!(result.starts_with("## Getting Started"));
    }

    #[test]
    fn test_detect_language() {
        assert_eq!(detect_language(Path::new("main.rs")), "rust");
        assert_eq!(detect_language(Path::new("app.tsx")), "tsx");
        assert_eq!(detect_language(Path::new("config.yaml")), "yaml");
        assert_eq!(detect_language(Path::new("unknown.xyz")), "");
    }
}
