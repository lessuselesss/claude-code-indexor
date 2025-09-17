use std::path::PathBuf;
use colored::Colorize;
use index_core::incremental::{MetadataPersistence, IncrementalProcessor};
use index_core::index::ProjectIndex;

#[derive(clap::Args)]
pub struct StatusCommand {
    /// Path to the project directory
    #[arg(short, long, default_value = ".")]
    pub path: PathBuf,

    /// Path to the index file
    #[arg(short, long, default_value = "PROJECT_INDEX.json")]
    pub index: PathBuf,

    /// Show detailed file-by-file status
    #[arg(short, long)]
    pub detailed: bool,
}

impl StatusCommand {
    pub async fn execute(self) -> anyhow::Result<()> {
        println!("{}", "📊 Project Index Status".bright_blue().bold());
        println!();

        // Check if index file exists
        let index_exists = self.index.exists();
        let metadata_path = MetadataPersistence::default_path(&self.path);
        let metadata_exists = metadata_path.exists();

        // Basic status
        println!("📁 {}: {}", "Project Path".bright_white(), self.path.display().to_string().bright_white());
        println!("📄 {}: {}", "Index File".bright_white(), self.index.display().to_string().bright_white());
        println!("💾 {}: {}", "Metadata File".bright_white(), metadata_path.display().to_string().bright_white());
        println!();

        // File existence status
        println!("📋 {}", "File Status".bright_blue());
        println!("   📄 Index: {}", if index_exists { "✅ exists".green() } else { "❌ missing".red() });
        println!("   💾 Metadata: {}", if metadata_exists { "✅ exists".green() } else { "❌ missing".red() });
        println!();

        if !index_exists && !metadata_exists {
            println!("🆕 {}", "No index found. Run 'claude-index build' to create one.".yellow());
            return Ok(());
        }

        // Load and analyze index
        if index_exists {
            let json_content = std::fs::read_to_string(&self.index)?;
            let index = ProjectIndex::from_json(&json_content)?;

            println!("📊 {}", "Index Statistics".bright_blue());
            println!("   📅 Created: {}", index.at.bright_white());
            println!("   📁 Total files: {}", index.stats.total_files.to_string().bright_white());
            println!("   📦 Size: {:.1} KB", index.size_kb().to_string().bright_white());

            // Size status
            let size_kb = index.size_kb();
            let size_status = if size_kb > 40.0 {
                "❌ exceeds 40KB limit".red()
            } else if size_kb > 35.0 {
                "⚠️ approaching 35KB target".yellow()
            } else {
                "✅ within limits".green()
            };
            println!("   ⚖️  Size status: {}", size_status);

            println!();

            // Language breakdown
            if !index.stats.fully_parsed.is_empty() {
                println!("🗣️  {}", "Language Breakdown".bright_blue());
                for (lang, count) in &index.stats.fully_parsed {
                    println!("   {}: {} files", lang, count.to_string().bright_white());
                }
                println!();
            }
        }

        // Check for changes
        if metadata_exists {
            let processor = IncrementalProcessor::new();
            let stored_metadata = MetadataPersistence::load(&metadata_path)?;

            println!("🔍 {}", "Change Detection".bright_blue());

            let changeset = processor.detect_changes(&self.path, &stored_metadata)?;

            if changeset.is_empty() {
                println!("   ✅ {}", "No changes detected - index is up to date".green());
            } else {
                println!("   📊 Changes detected:");
                if !changeset.new_files.is_empty() {
                    println!("      🆕 New files: {}", changeset.new_files.len().to_string().yellow());
                }
                if !changeset.modified_files.is_empty() {
                    println!("      📝 Modified files: {}", changeset.modified_files.len().to_string().yellow());
                }
                if !changeset.deleted_files.is_empty() {
                    println!("      🗑️ Deleted files: {}", changeset.deleted_files.len().to_string().red());
                }

                println!();
                println!("💡 {}", "Run 'claude-index build' to update the index".bright_blue());

                // Show detailed changes if requested
                if self.detailed {
                    println!();
                    println!("📋 {}", "Detailed Changes".bright_blue());

                    if !changeset.new_files.is_empty() {
                        println!("   🆕 {}:", "New files".green());
                        for file in &changeset.new_files {
                            println!("      + {}", file.display().to_string().green());
                        }
                    }

                    if !changeset.modified_files.is_empty() {
                        println!("   📝 {}:", "Modified files".yellow());
                        for file in &changeset.modified_files {
                            println!("      ~ {}", file.display().to_string().yellow());
                        }
                    }

                    if !changeset.deleted_files.is_empty() {
                        println!("   🗑️ {}:", "Deleted files".red());
                        for file in &changeset.deleted_files {
                            println!("      - {}", file.display().to_string().red());
                        }
                    }
                }
            }

            println!();
            println!("💾 Metadata entries: {}", stored_metadata.len().to_string().bright_white());
        }

        // Recommendations
        println!("💡 {}", "Recommendations".bright_blue());

        if !index_exists {
            println!("   📄 Create index: {}", "claude-index build".bright_green());
        } else if metadata_exists {
            let processor = IncrementalProcessor::new();
            let stored_metadata = MetadataPersistence::load(&metadata_path)?;
            let changeset = processor.detect_changes(&self.path, &stored_metadata)?;

            if !changeset.is_empty() {
                println!("   🔄 Update index: {}", "claude-index build".bright_green());
            }
        }

        println!("   👀 Watch for changes: {}", "claude-index watch".bright_green());
        println!("   ⚙️  Configure settings: {}", "claude-index config show".bright_green());

        Ok(())
    }
}