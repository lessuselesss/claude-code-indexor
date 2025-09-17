use std::sync::Arc;
use std::time::Duration;
use index_core::watcher::{ProjectWatcher, WatcherConfig, IndexRegenerationHandler};
use index_core::parallel::ParallelProcessor;

#[derive(clap::Args)]
pub struct WatchCommand {
    /// Path to the project directory
    #[arg(short, long, default_value = ".")]
    pub path: std::path::PathBuf,

    /// Output file for the index
    #[arg(short, long, default_value = "PROJECT_INDEX.json")]
    pub output: std::path::PathBuf,

    /// Debounce delay in milliseconds
    #[arg(short, long, default_value = "500")]
    pub debounce: u64,

    /// Show verbose output
    #[arg(short, long)]
    pub verbose: bool,
}

impl WatchCommand {
    pub async fn execute(self) -> anyhow::Result<()> {
        println!("🚀 Starting file watcher for project: {}", self.path.display());
        println!("📄 Index output: {}", self.output.display());
        println!("⏱️  Debounce delay: {}ms", self.debounce);

        // Create processor
        let processor = Arc::new(ParallelProcessor::new());

        // Generate initial index
        println!("\n🔧 Generating initial index...");
        let result = processor.process_project(&self.path)?;
        let json = result.index.to_json()?;
        std::fs::write(&self.output, json)?;

        println!("✅ Initial index generated:");
        println!("   📁 Files: {} discovered, {} parsed",
                 result.metrics.total_files_discovered,
                 result.metrics.total_files_parsed);
        println!("   ⏱️  Time: {:?}", result.metrics.total_time);
        println!("   🚀 Speed: {:.1} files/second", result.metrics.files_per_second);

        // Create watcher configuration
        let config = WatcherConfig {
            debounce_duration: Duration::from_millis(self.debounce),
            recursive: true,
            watch_extensions: vec![
                "rs".to_string(),
                "py".to_string(),
                "js".to_string(),
                "ts".to_string(),
                "tsx".to_string(),
                "jsx".to_string(),
                "go".to_string(),
            ],
            ignore_paths: vec![
                "target".into(),
                "node_modules".into(),
                ".git".into(),
                "__pycache__".into(),
                "dist".into(),
                "build".into(),
                ".next".into(),
                "coverage".into(),
            ],
            max_batch_size: 100,
        };

        // Create event handler
        let handler = Arc::new(IndexRegenerationHandler::new(
            self.path.clone(),
            self.output.clone(),
            processor.clone(),
        ));

        // Create and start watcher
        let mut watcher = ProjectWatcher::new(config, handler, processor)?;
        watcher.watch(&self.path)?;

        println!("\n📡 File watcher active! Press Ctrl+C to stop.");
        println!("🎯 Watching for changes in: {}", self.path.display());

        // Keep the program running
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
}
