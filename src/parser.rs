use regex::Regex;
use serde::Deserialize;
use std::sync::LazyLock;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ParseError {
    #[error("Invalid frontmatter: {0}")]
    InvalidFrontmatter(#[from] serde_yaml::Error),

    #[error("Invalid import syntax: {0}")]
    InvalidImportSyntax(String),
}

/// Frontmatter metadata extracted from YAML
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Frontmatter {
    /// Summary used when depth limit is reached
    pub summary: Option<String>,

    /// Title of the document
    pub title: Option<String>,

    /// Other fields are ignored but preserved
    #[serde(flatten)]
    pub extra: std::collections::HashMap<String, serde_yaml::Value>,
}

/// A parsed import directive
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    /// Raw import string as found in source
    pub raw: String,

    /// Path component (before # and |)
    pub path: String,

    /// Optional anchor (section name after #)
    pub anchor: Option<String>,

    /// Import options
    pub options: ImportOptions,
}

/// Options that modify import behavior
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportOptions {
    /// Include the heading line in anchor extraction
    pub inclusive: bool,

    /// Limit output by line count
    pub lines: Option<usize>,

    /// Limit output by word count
    pub words: Option<usize>,

    /// Limit output by character count
    pub chars: Option<usize>,
}

/// Result of parsing a markdown document
#[derive(Debug, Clone)]
pub struct ParsedDocument {
    /// Extracted frontmatter (if any)
    pub frontmatter: Option<Frontmatter>,

    /// Document body without frontmatter
    pub body: String,

    /// All imports found in the body
    pub imports: Vec<Import>,
}

// Regex patterns compiled once
static FRONTMATTER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^---\s*\n([\s\S]*?)\n---\s*\n?").unwrap());

static IMPORT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{([^}]+)\}\}").unwrap());

/// Parse a complete markdown document
pub fn parse_document(content: &str) -> Result<ParsedDocument, ParseError> {
    let (frontmatter, body) = extract_frontmatter(content)?;
    let imports = find_imports(&body);

    Ok(ParsedDocument {
        frontmatter,
        body,
        imports,
    })
}

/// Extract frontmatter and return (frontmatter, body)
fn extract_frontmatter(content: &str) -> Result<(Option<Frontmatter>, String), ParseError> {
    if let Some(caps) = FRONTMATTER_RE.captures(content) {
        let yaml_str = caps.get(1).unwrap().as_str();
        let frontmatter: Frontmatter = serde_yaml::from_str(yaml_str)?;
        let body = content[caps.get(0).unwrap().end()..].to_string();
        Ok((Some(frontmatter), body))
    } else {
        Ok((None, content.to_string()))
    }
}

/// Find all import directives in the body
pub fn find_imports(body: &str) -> Vec<Import> {
    IMPORT_RE
        .captures_iter(body)
        .filter_map(|cap| {
            let raw = cap.get(0).unwrap().as_str().to_string();
            let inner = cap.get(1).unwrap().as_str();
            parse_import_syntax(inner, raw).ok()
        })
        .collect()
}

/// Parse import syntax: path#anchor|options
fn parse_import_syntax(inner: &str, raw: String) -> Result<Import, ParseError> {
    let inner = inner.trim();

    // Split by | to get options
    let (path_anchor, options_str) = match inner.split_once('|') {
        Some((pa, opts)) => (pa, Some(opts)),
        None => (inner, None),
    };

    // Split by # to get anchor
    let (path, anchor) = match path_anchor.split_once('#') {
        Some((p, a)) => (p.to_string(), Some(a.to_string())),
        None => (path_anchor.to_string(), None),
    };

    // Parse options
    let options = parse_options(options_str)?;

    Ok(Import {
        raw,
        path,
        anchor,
        options,
    })
}

/// Parse options string like "lines=50,inclusive"
fn parse_options(options_str: Option<&str>) -> Result<ImportOptions, ParseError> {
    let mut options = ImportOptions::default();

    let Some(opts) = options_str else {
        return Ok(options);
    };

    for opt in opts.split(',') {
        let opt = opt.trim();
        if opt.is_empty() {
            continue;
        }

        if opt == "inclusive" {
            options.inclusive = true;
        } else if let Some((key, value)) = opt.split_once('=') {
            let key = key.trim();
            let value = value.trim();
            match key {
                "lines" => {
                    options.lines = Some(value.parse().map_err(|_| {
                        ParseError::InvalidImportSyntax(format!("invalid lines value: {value}"))
                    })?);
                }
                "words" => {
                    options.words = Some(value.parse().map_err(|_| {
                        ParseError::InvalidImportSyntax(format!("invalid words value: {value}"))
                    })?);
                }
                "chars" => {
                    options.chars = Some(value.parse().map_err(|_| {
                        ParseError::InvalidImportSyntax(format!("invalid chars value: {value}"))
                    })?);
                }
                _ => {
                    // Unknown options are ignored for forward compatibility
                }
            }
        }
    }

    Ok(options)
}

/// Extract just the body from markdown content (stripping frontmatter)
pub fn extract_body(content: &str) -> String {
    if let Some(caps) = FRONTMATTER_RE.captures(content) {
        content[caps.get(0).unwrap().end()..].to_string()
    } else {
        content.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_import() {
        let import = parse_import_syntax("file.md", "{{file.md}}".to_string()).unwrap();
        assert_eq!(import.path, "file.md");
        assert_eq!(import.anchor, None);
    }

    #[test]
    fn test_parse_import_with_anchor() {
        let import =
            parse_import_syntax("file.md#section", "{{file.md#section}}".to_string()).unwrap();
        assert_eq!(import.path, "file.md");
        assert_eq!(import.anchor, Some("section".to_string()));
    }

    #[test]
    fn test_parse_import_with_options() {
        let import = parse_import_syntax(
            "file.md#section|inclusive,lines=50",
            "{{file.md#section|inclusive,lines=50}}".to_string(),
        )
        .unwrap();
        assert_eq!(import.path, "file.md");
        assert_eq!(import.anchor, Some("section".to_string()));
        assert!(import.options.inclusive);
        assert_eq!(import.options.lines, Some(50));
    }

    #[test]
    fn test_extract_frontmatter() {
        let content = "---\nsummary: Test summary\ntitle: Test\n---\n\nBody content";
        let (fm, body) = extract_frontmatter(content).unwrap();
        assert!(fm.is_some());
        let fm = fm.unwrap();
        assert_eq!(fm.summary, Some("Test summary".to_string()));
        // Note: \s* in regex consumes the blank line after frontmatter
        assert!(body.contains("Body content"));
    }

    #[test]
    fn test_find_imports() {
        let body = "Some text {{file.md}} more text {{other.md#section}}";
        let imports = find_imports(body);
        assert_eq!(imports.len(), 2);
        assert_eq!(imports[0].path, "file.md");
        assert_eq!(imports[1].path, "other.md");
    }
}
