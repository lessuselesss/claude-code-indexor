use anyhow::Result;
use clap::{Parser, Subcommand};

mod commands;
mod config;

use commands::{BuildCommand, WatchCommand, ConfigCommand, StatusCommand};

#[derive(Parser)]
#[command(name = "claude-index")]
#[command(about = "A CLI tool for managing Claude project indices")]
#[command(version = env!("CARGO_PKG_VERSION"))]
#[command(long_about = r#"Claude Index CLI - Fast project indexing for code analysis

EXAMPLES:
  claude-index build                    # Build index for current directory
  claude-index build -p /path/to/project # Build index for specific project
  claude-index watch                    # Watch for changes and auto-rebuild
  claude-index status                   # Show current index status
  claude-index config show              # Show configuration
  claude-index config set verbose true  # Enable verbose output
"#)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Build the project index
    Build(BuildCommand),
    /// Watch for changes and rebuild index automatically
    Watch(WatchCommand),
    /// Show project index status and change detection
    Status(StatusCommand),
    /// Manage configuration settings
    Config(ConfigCommand),
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing for better error reporting
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "claude_index_cli=info".into())
        )
        .init();

    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Build(cmd) => cmd.execute().await,
        Commands::Watch(cmd) => cmd.execute().await,
        Commands::Status(cmd) => cmd.execute().await,
        Commands::Config(cmd) => cmd.execute().await,
    };

    if let Err(ref err) = result {
        eprintln!("❌ Error: {}", err);

        // Show chain of errors for better debugging
        let mut source = err.source();
        while let Some(err) = source {
            eprintln!("   Caused by: {}", err);
            source = err.source();
        }

        std::process::exit(1);
    }

    result
}
