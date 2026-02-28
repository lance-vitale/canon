use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;
use thiserror::Error;

use crate::cli::OutputFormat;

#[derive(Error, Debug)]
pub enum OutputError {
    #[error("IO error: {0}")]
    Io(#[from] io::Error),

    #[error("Pandoc not found. Install pandoc for {0} output.")]
    PandocNotFound(String),

    #[error("Pandoc error: {0}")]
    PandocError(String),
}

/// Write compiled content to the specified output
pub fn write_output(
    content: &str,
    output_path: Option<&Path>,
    format: &OutputFormat,
) -> Result<(), OutputError> {
    match format {
        OutputFormat::Markdown => write_markdown(content, output_path),
        OutputFormat::Html => convert_with_pandoc(content, output_path, "html"),
        OutputFormat::Pdf => convert_with_pandoc(content, output_path, "pdf"),
        OutputFormat::Docx => convert_with_pandoc(content, output_path, "docx"),
    }
}

/// Write markdown content directly
fn write_markdown(content: &str, output_path: Option<&Path>) -> Result<(), OutputError> {
    match output_path {
        Some(path) => {
            fs::write(path, content)?;
            Ok(())
        }
        None => {
            let stdout = io::stdout();
            let mut handle = stdout.lock();
            handle.write_all(content.as_bytes())?;
            handle.write_all(b"\n")?;
            Ok(())
        }
    }
}

/// Convert markdown using pandoc
fn convert_with_pandoc(
    content: &str,
    output_path: Option<&Path>,
    format: &str,
) -> Result<(), OutputError> {
    // Check if pandoc is available
    if Command::new("pandoc").arg("--version").output().is_err() {
        return Err(OutputError::PandocNotFound(format.to_string()));
    }

    let mut cmd = Command::new("pandoc");
    cmd.arg("-f").arg("markdown").arg("-t").arg(format);

    if let Some(path) = output_path {
        cmd.arg("-o").arg(path);
    }

    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd.spawn()?;

    if let Some(ref mut stdin) = child.stdin {
        stdin.write_all(content.as_bytes())?;
    }

    let output = child.wait_with_output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(OutputError::PandocError(stderr.to_string()));
    }

    // If no output path, write stdout to terminal
    if output_path.is_none() {
        let stdout = io::stdout();
        let mut handle = stdout.lock();
        handle.write_all(&output.stdout)?;
    }

    Ok(())
}

/// Format for context output (optimized for AI consumption)
pub fn format_context(content: &str, source_path: &Path) -> String {
    let mut output = String::new();

    output.push_str(&format!(
        "<!-- Source: {} -->\n\n",
        source_path.display()
    ));
    output.push_str(content);

    output
}
