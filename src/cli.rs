use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "canon")]
#[command(author, version, about = "A markdown composition system with recursive imports")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Build a markdown file by expanding all imports
    Build {
        /// Input file to build
        #[arg(value_name = "FILE")]
        input: PathBuf,

        /// Output file (defaults to stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Maximum import depth (-1 for unlimited)
        #[arg(short = 'L', long, default_value = "-1")]
        depth: i32,

        /// Characters to show at depth limit (0 for full content)
        #[arg(long, default_value = "100")]
        truncate: usize,

        /// Output format
        #[arg(long, value_enum, default_value = "markdown")]
        format: OutputFormat,
    },

    /// Generate context output for AI tools
    Context {
        /// Input file to generate context from
        #[arg(value_name = "FILE")]
        input: PathBuf,

        /// Output file (defaults to stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Maximum import depth
        #[arg(short = 'L', long, default_value = "3")]
        depth: i32,

        /// Characters to show at depth limit (0 for full content)
        #[arg(long, default_value = "100")]
        truncate: usize,
    },

    /// Validate imports without building
    Validate {
        /// Input file to validate
        #[arg(value_name = "FILE")]
        input: PathBuf,

        /// Check for circular imports
        #[arg(long, default_value = "true")]
        check_circular: bool,
    },

    /// Show import tree
    Tree {
        /// Input file to show tree for
        #[arg(value_name = "FILE")]
        input: PathBuf,

        /// Maximum depth to display
        #[arg(short = 'L', long, default_value = "10")]
        depth: i32,
    },
}

#[derive(ValueEnum, Clone, Debug, Default)]
pub enum OutputFormat {
    #[default]
    Markdown,
    Html,
    Pdf,
    Docx,
}

impl Cli {
    pub fn parse_args() -> Self {
        Self::parse()
    }
}
