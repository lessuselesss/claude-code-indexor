//! File system watcher for automatic index updates

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use notify::{Watcher, RecursiveMode};
use notify_debouncer_full::{new_debouncer, DebounceEventResult, Debouncer, FileIdMap};
use crate::parallel::ParallelProcessor;
use crate::performance::PROFILER;

/// Configuration for the file watcher
#[derive(Debug, Clone)]
pub struct WatcherConfig {
    /// Debounce delay to avoid processing rapid changes
    pub debounce_duration: Duration,
    /// Whether to watch recursively
    pub recursive: bool,
    /// File extensions to watch
    pub watch_extensions: Vec<String>,
    /// Paths to ignore
    pub ignore_paths: Vec<PathBuf>,
    /// Maximum number of events to batch
    pub max_batch_size: usize,
}

impl Default for WatcherConfig {
    fn default() -> Self {
        Self {
            debounce_duration: Duration::from_millis(500), // 500ms debounce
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
                PathBuf::from("target"),
                PathBuf::from("node_modules"),
                PathBuf::from(".git"),
                PathBuf::from("__pycache__"),
                PathBuf::from("dist"),
                PathBuf::from("build"),
            ],
            max_batch_size: 100,
        }
    }
}

/// Events from the file watcher
#[derive(Debug, Clone)]
pub enum WatchEvent {
    /// File was created
    Created(PathBuf),
    /// File was modified
    Modified(PathBuf),
    /// File was deleted
    Deleted(PathBuf),
    /// File was moved/renamed
    Renamed { from: PathBuf, to: PathBuf },
    /// Batch of events for efficient processing
    Batch(Vec<WatchEvent>),
}

/// Callback trait for handling watch events
pub trait WatchEventHandler: Send + Sync {
    /// Handle a single watch event
    fn handle_event(&self, event: WatchEvent) -> anyhow::Result<()>;

    /// Handle a batch of events (default implementation calls handle_event for each)
    fn handle_batch(&self, events: Vec<WatchEvent>) -> anyhow::Result<()> {
        for event in events {
            self.handle_event(event)?;
        }
        Ok(())
    }
}

/// File system watcher with debouncing and filtering
pub struct ProjectWatcher {
    config: WatcherConfig,
    debouncer: Option<Debouncer<notify::RecommendedWatcher, FileIdMap>>,
    handler: Arc<dyn WatchEventHandler>,
    processor: Arc<ParallelProcessor>,
}

impl ProjectWatcher {
    /// Create a new project watcher
    pub fn new(
        config: WatcherConfig,
        handler: Arc<dyn WatchEventHandler>,
        processor: Arc<ParallelProcessor>,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            config,
            debouncer: None,
            handler,
            processor,
        })
    }

    /// Start watching a directory
    pub fn watch(&mut self, path: impl AsRef<Path>) -> anyhow::Result<()> {
        let _guard = PROFILER.start("watcher_start");
        let path = path.as_ref();

        let handler = self.handler.clone();
        let config = self.config.clone();

        // Create debounced watcher
        let mut debouncer = new_debouncer(
            config.debounce_duration,
            None, // No tick receiver
            move |res: DebounceEventResult| {
                let _guard = PROFILER.start("watcher_event_batch");

                match res {
                    Ok(events) => {
                        let watch_events = Self::convert_events(events, &config);
                        if !watch_events.is_empty() {
                            if let Err(e) = handler.handle_batch(watch_events) {
                                eprintln!("Error handling watch events: {}", e);
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("Watch error: {:?}", e);
                    }
                }
            },
        )?;

        // Start watching
        debouncer.watcher().watch(path, RecursiveMode::Recursive)?;

        self.debouncer = Some(debouncer);
        println!("📡 Started watching {} for changes", path.display());

        Ok(())
    }

    /// Stop watching
    pub fn stop(&mut self) -> anyhow::Result<()> {
        let _guard = PROFILER.start("watcher_stop");

        if let Some(debouncer) = self.debouncer.take() {
            drop(debouncer);
            println!("⏹️  Stopped file watching");
        }

        Ok(())
    }

    /// Check if currently watching
    pub fn is_watching(&self) -> bool {
        self.debouncer.is_some()
    }

    /// Convert notify events to our watch events
    fn convert_events(
        events: Vec<notify_debouncer_full::DebouncedEvent>,
        config: &WatcherConfig,
    ) -> Vec<WatchEvent> {
        let _guard = PROFILER.start("convert_events");

        let mut watch_events = Vec::new();

        for debounced_event in events {
            let event = &debounced_event.event;

            // Process all paths in the event
            for path in &event.paths {
                // Filter by extension
                if !Self::should_watch_file(path, config) {
                    continue;
                }

                let watch_event = match event.kind {
                    notify::EventKind::Create(_) => WatchEvent::Created(path.clone()),
                    notify::EventKind::Modify(_) => WatchEvent::Modified(path.clone()),
                    notify::EventKind::Remove(_) => WatchEvent::Deleted(path.clone()),
                    _ => continue, // Skip other event types
                };

                watch_events.push(watch_event);

                // Limit batch size
                if watch_events.len() >= config.max_batch_size {
                    break;
                }
            }

            if watch_events.len() >= config.max_batch_size {
                break;
            }
        }

        watch_events
    }

    /// Check if we should watch this file
    fn should_watch_file(path: &Path, config: &WatcherConfig) -> bool {
        // Check ignore paths
        for ignore_path in &config.ignore_paths {
            if path.ancestors().any(|ancestor| ancestor.ends_with(ignore_path)) {
                return false;
            }
        }

        // Check extensions
        if let Some(extension) = path.extension() {
            if let Some(ext_str) = extension.to_str() {
                return config.watch_extensions.contains(&ext_str.to_string());
            }
        }

        false
    }
}

/// Default event handler that regenerates the index
pub struct IndexRegenerationHandler {
    project_root: PathBuf,
    output_path: PathBuf,
    processor: Arc<ParallelProcessor>,
    pending_changes: Arc<Mutex<Vec<PathBuf>>>,
}

impl IndexRegenerationHandler {
    /// Create a new index regeneration handler
    pub fn new(
        project_root: PathBuf,
        output_path: PathBuf,
        processor: Arc<ParallelProcessor>,
    ) -> Self {
        Self {
            project_root,
            output_path,
            processor,
            pending_changes: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Get pending changes
    pub fn get_pending_changes(&self) -> Vec<PathBuf> {
        let mut pending = self.pending_changes.lock().unwrap();
        let changes = pending.clone();
        pending.clear();
        changes
    }

    /// Regenerate the index
    fn regenerate_index(&self) -> anyhow::Result<()> {
        let _guard = PROFILER.start("regenerate_index");

        println!("🔄 Regenerating project index...");

        // Process the project
        let result = self.processor.process_project(&self.project_root)?;

        // Save to file
        let json = result.index.to_json()?;
        std::fs::write(&self.output_path, json)?;

        println!("✅ Index regenerated ({} files processed in {:?})",
                 result.metrics.total_files_parsed,
                 result.metrics.total_time);

        Ok(())
    }
}

impl WatchEventHandler for IndexRegenerationHandler {
    fn handle_event(&self, event: WatchEvent) -> anyhow::Result<()> {
        let _guard = PROFILER.start("handle_watch_event");

        match event {
            WatchEvent::Created(path) | WatchEvent::Modified(path) => {
                {
                    let mut pending = self.pending_changes.lock().unwrap();
                    pending.push(path.clone());
                }

                println!("📝 File changed: {}", path.display());
                self.regenerate_index()?;
            }
            WatchEvent::Deleted(path) => {
                {
                    let mut pending = self.pending_changes.lock().unwrap();
                    pending.push(path.clone());
                }

                println!("🗑️  File deleted: {}", path.display());
                self.regenerate_index()?;
            }
            WatchEvent::Renamed { from, to } => {
                {
                    let mut pending = self.pending_changes.lock().unwrap();
                    pending.push(from.clone());
                    pending.push(to.clone());
                }

                println!("📋 File renamed: {} -> {}", from.display(), to.display());
                self.regenerate_index()?;
            }
            WatchEvent::Batch(events) => {
                println!("📦 Processing batch of {} changes", events.len());
                self.handle_batch(events)?;
            }
        }

        Ok(())
    }

    fn handle_batch(&self, events: Vec<WatchEvent>) -> anyhow::Result<()> {
        let _guard = PROFILER.start("handle_watch_batch");

        // Collect all paths from the batch
        let mut changed_paths = Vec::new();

        for event in events {
            match event {
                WatchEvent::Created(path) | WatchEvent::Modified(path) | WatchEvent::Deleted(path) => {
                    changed_paths.push(path);
                }
                WatchEvent::Renamed { from, to } => {
                    changed_paths.push(from);
                    changed_paths.push(to);
                }
                WatchEvent::Batch(_) => {
                    // Nested batches - shouldn't happen but handle gracefully
                    continue;
                }
            }
        }

        if !changed_paths.is_empty() {
            {
                let mut pending = self.pending_changes.lock().unwrap();
                pending.extend(changed_paths.iter().cloned());
            }

            println!("📦 Batch of {} file changes detected", changed_paths.len());
            self.regenerate_index()?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    struct TestHandler {
        call_count: Arc<AtomicUsize>,
    }

    impl TestHandler {
        fn new() -> Self {
            Self {
                call_count: Arc::new(AtomicUsize::new(0)),
            }
        }

        fn get_call_count(&self) -> usize {
            self.call_count.load(Ordering::SeqCst)
        }
    }

    impl WatchEventHandler for TestHandler {
        fn handle_event(&self, _event: WatchEvent) -> anyhow::Result<()> {
            self.call_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    #[test]
    fn test_watcher_config_default() {
        let config = WatcherConfig::default();
        assert_eq!(config.debounce_duration, Duration::from_millis(500));
        assert!(config.recursive);
        assert!(config.watch_extensions.contains(&"rs".to_string()));
        assert!(config.ignore_paths.contains(&PathBuf::from("target")));
    }

    #[test]
    fn test_should_watch_file() {
        let config = WatcherConfig::default();

        // Should watch
        assert!(ProjectWatcher::should_watch_file(Path::new("src/main.rs"), &config));
        assert!(ProjectWatcher::should_watch_file(Path::new("test.py"), &config));

        // Should not watch
        assert!(!ProjectWatcher::should_watch_file(Path::new("target/debug/main"), &config));
        assert!(!ProjectWatcher::should_watch_file(Path::new("README.md"), &config));
        assert!(!ProjectWatcher::should_watch_file(Path::new("node_modules/package/file.js"), &config));
    }

    #[test]
    fn test_watcher_creation() {
        let config = WatcherConfig::default();
        let handler = Arc::new(TestHandler::new());
        let processor = Arc::new(ParallelProcessor::new());

        let watcher = ProjectWatcher::new(config, handler, processor);
        assert!(watcher.is_ok());
    }

    #[test]
    fn test_index_regeneration_handler() {
        let temp_dir = TempDir::new().unwrap();
        let project_root = temp_dir.path().to_path_buf();
        let output_path = temp_dir.path().join("PROJECT_INDEX.json");
        let processor = Arc::new(ParallelProcessor::new());

        let handler = IndexRegenerationHandler::new(project_root, output_path.clone(), processor);

        // Create a test file
        std::fs::write(temp_dir.path().join("test.rs"), "fn main() {}").unwrap();

        // Test event handling
        let event = WatchEvent::Created(temp_dir.path().join("test.rs"));
        let result = handler.handle_event(event);

        // Should succeed and create index file
        assert!(result.is_ok());
        assert!(output_path.exists());

        // Check pending changes were recorded
        let pending = handler.get_pending_changes();
        assert!(pending.is_empty()); // Should be cleared after get_pending_changes
    }
}