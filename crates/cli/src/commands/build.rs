use std::path::PathBuf;
use colored::Colorize;
use index_core::incremental::IncrementalProcessor;

#[derive(clap::Args)]
pub struct BuildCommand {
    /// Path to the project directory
    #[arg(short, long, default_value = ".")]
    pub path: PathBuf,

    /// Output file for the index
    #[arg(short, long, default_value = "PROJECT_INDEX.json")]
    pub output: PathBuf,

    /// Force full rebuild instead of incremental
    #[arg(short, long)]
    pub force: bool,

    /// Show verbose output
    #[arg(short, long)]
    pub verbose: bool,

    /// Pretty print the JSON output
    #[arg(long)]
    pub pretty: bool,

    /// Skip size validation warnings
    #[arg(long)]
    pub skip_size_check: bool,
}

impl BuildCommand {
    pub async fn execute(self) -> anyhow::Result<()> {
        if self.verbose {
            println!("🔍 {} for project: {}",
                "Building index".bright_blue().bold(),
                self.path.display().to_string().bright_white());
            println!("📄 Output file: {}", self.output.display().to_string().bright_white());
        }

        let start_time = std::time::Instant::now();

        let (index, metadata) = if self.force {
            if self.verbose {
                println!("🔄 {}", "Performing full rebuild...".yellow());
            }
            let processor = IncrementalProcessor::new();
            processor.rebuild_full(&self.path)?
        } else {
            if self.verbose {
                println!("⚡ {}", "Attempting incremental update...".green());
            }
            let processor = IncrementalProcessor::new();
            processor.update_incremental(&self.path, &self.output)?
        };

        // Generate JSON
        let json = if self.pretty {
            index.to_json_pretty()?
        } else {
            index.to_json()?
        };

        // Size validation
        let size_kb = index.size_kb();
        if !self.skip_size_check {
            if size_kb > 40.0 {
                eprintln!("⚠️  {} Index size ({:.1} KB) exceeds 40KB limit",
                    "WARNING:".yellow().bold(), size_kb);
                eprintln!("   Consider using incremental updates or filtering files");
            } else if size_kb > 35.0 {
                println!("⚠️  {} Index size ({:.1} KB) approaching 35KB target",
                    "INFO:".yellow(), size_kb);
            }
        }

        // Write output
        std::fs::write(&self.output, &json)?;

        let elapsed = start_time.elapsed();

        // Success message
        println!("✅ {} in {:.2}s", "Index built successfully".green().bold(), elapsed.as_secs_f64());
        println!("   📁 Files indexed: {}", index.stats.total_files.to_string().bright_white());
        println!("   📦 Index size: {:.1} KB", size_kb.to_string().bright_white());
        println!("   💾 Metadata entries: {}", metadata.len().to_string().bright_white());

        if self.verbose {
            // Language breakdown
            if !index.stats.fully_parsed.is_empty() {
                println!("\n📊 {} breakdown:", "Language".bright_blue());
                for (lang, count) in &index.stats.fully_parsed {
                    println!("   {}: {} files", lang, count.to_string().bright_white());
                }
            }
        }

        Ok(())
    }
}
