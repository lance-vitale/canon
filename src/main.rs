use anyhow::{Context, Result};
use std::path::Path;

use canon::cli::{Cli, Command, OutputFormat};
use canon::compiler::{self, CompileConfig};
use canon::output;

fn main() -> Result<()> {
    let cli = Cli::parse_args();

    match cli.command {
        Command::Build {
            input,
            output: output_path,
            depth,
            truncate,
            format,
        } => {
            cmd_build(&input, output_path.as_deref(), depth, truncate, &format)?;
        }
        Command::Context {
            input,
            output: output_path,
            depth,
            truncate,
        } => {
            cmd_context(&input, output_path.as_deref(), depth, truncate)?;
        }
        Command::Validate {
            input,
            check_circular,
        } => {
            cmd_validate(&input, check_circular)?;
        }
        Command::Tree { input, depth } => {
            cmd_tree(&input, depth)?;
        }
    }

    Ok(())
}

fn cmd_build(
    input: &Path,
    output_path: Option<&Path>,
    depth: i32,
    truncate: usize,
    format: &OutputFormat,
) -> Result<()> {
    let mut config = CompileConfig::default()
        .with_depth(depth)
        .with_truncate(truncate);

    let result = compiler::compile(input, &mut config)
        .with_context(|| format!("Failed to compile {}", input.display()))?;

    output::write_output(&result.content, output_path, format)
        .with_context(|| "Failed to write output")?;

    if output_path.is_some() {
        eprintln!(
            "Built {} ({} files included)",
            input.display(),
            result.dependencies.len()
        );
    }

    Ok(())
}

fn cmd_context(input: &Path, output_path: Option<&Path>, depth: i32, truncate: usize) -> Result<()> {
    let mut config = CompileConfig::default()
        .with_depth(depth)
        .with_truncate(truncate);

    let result = compiler::compile(input, &mut config)
        .with_context(|| format!("Failed to compile {}", input.display()))?;

    let formatted = output::format_context(&result.content, input);

    output::write_output(&formatted, output_path, &OutputFormat::Markdown)
        .with_context(|| "Failed to write output")?;

    Ok(())
}

fn cmd_validate(input: &Path, check_circular: bool) -> Result<()> {
    if !check_circular {
        eprintln!("Warning: --check-circular=false is not yet implemented, checking anyway");
    }

    match compiler::validate(input) {
        Ok(deps) => {
            println!("Valid! {} files would be included:", deps.len());
            for dep in &deps {
                println!("  {}", dep.display());
            }
            Ok(())
        }
        Err(e) => {
            eprintln!("Validation failed: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_tree(input: &Path, depth: i32) -> Result<()> {
    let tree = compiler::build_tree(input, depth)
        .with_context(|| format!("Failed to build tree for {}", input.display()))?;

    print!("{}", tree.render());

    Ok(())
}
