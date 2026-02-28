//! Canon - A markdown composition system with recursive imports
//!
//! Canon allows you to compose markdown documents using a simple import syntax:
//! `{{path/to/file.md}}`. Imports are resolved relative to the importing file
//! and can include anchors, options, and folder patterns.
//!
//! # Example
//!
//! ```markdown
//! # My Document
//!
//! {{introduction.md}}
//!
//! ## API Reference
//!
//! {{api/}}
//!
//! ## Code Example
//!
//! {{examples/basic.rs}}
//! ```
//!
//! # Import Syntax
//!
//! - `{{file.md}}` - Import file body (no frontmatter)
//! - `{{folder/}}` - Import folder/_index.md
//! - `{{folder/*}}` - Import all files in folder (sorted)
//! - `{{folder/**}}` - Recursive import
//! - `{{file.md#section}}` - Anchor extraction
//! - `{{file.md#section|inclusive}}` - Include heading
//! - `{{#anchor}}` - Self-reference
//! - `{{code.ts}}` - Auto code fence
//! - `{{file.md|lines=50}}` - Limit by lines

pub mod cli;
pub mod compiler;
pub mod output;
pub mod parser;
pub mod resolver;

// Re-export commonly used types
pub use cli::{Cli, Command, OutputFormat};
pub use compiler::{compile, build_tree, validate, CompileConfig, CompiledDocument, ImportTree};
pub use parser::{parse_document, Frontmatter, Import, ImportOptions, ParsedDocument};
pub use resolver::{resolve_import, extract_anchor, ResolvedTarget};

use anyhow::Result;
use std::path::Path;

/// Build a markdown file by expanding all imports
///
/// # Arguments
///
/// * `input` - Path to the input markdown file
/// * `max_depth` - Maximum recursion depth (-1 for unlimited)
///
/// # Returns
///
/// The fully expanded markdown content
pub fn build(input: &Path, max_depth: i32) -> Result<String> {
    let mut config = CompileConfig::default().with_depth(max_depth);
    let result = compile(input, &mut config)?;
    Ok(result.content)
}

/// Validate a markdown file's imports without building
///
/// # Arguments
///
/// * `input` - Path to the input markdown file
///
/// # Returns
///
/// A list of all files that would be imported
pub fn validate_file(input: &Path) -> Result<Vec<std::path::PathBuf>> {
    let deps = validate(input)?;
    Ok(deps)
}

/// Build an import tree for visualization
///
/// # Arguments
///
/// * `input` - Path to the input markdown file
/// * `max_depth` - Maximum depth to traverse
///
/// # Returns
///
/// A tree structure representing the import hierarchy
pub fn tree(input: &Path, max_depth: i32) -> Result<ImportTree> {
    let tree = build_tree(input, max_depth)?;
    Ok(tree)
}
