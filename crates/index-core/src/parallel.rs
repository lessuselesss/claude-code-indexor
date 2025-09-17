//! Parallel file processing engine with rayon

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use rayon::prelude::*;
use walkdir::WalkDir;
use ignore::WalkBuilder;

use crate::parser::{LanguageParser, ParsedFile, Language, ParseError};
use crate::parser::rust::RustParser;
use crate::index::ProjectIndex;
use crate::performance::{FastParser, PROFILER, PARSER_POOL, PARSE_CACHE};

/// Parallel project processor with performance optimizations
pub struct ParallelProcessor {
    /// Number of threads to use (defaults to CPU cores)
    pub thread_count: Option<usize>,
    /// Chunk size for batching files (default: 100)
    pub chunk_size: usize,
    /// Maximum file size to parse (default: 10MB)
    pub max_file_size: usize,
    /// Timeout per file (default: 5 seconds)
    pub file_timeout: Duration,
}

/// Performance metrics for the processing operation
#[derive(Debug, Clone)]
pub struct ProcessingMetrics {
    pub total_files_discovered: usize,
    pub total_files_parsed: usize,
    pub total_files_skipped: usize,
    pub total_parse_errors: usize,
    pub discovery_time: Duration,
    pub parsing_time: Duration,
    pub indexing_time: Duration,
    pub total_time: Duration,
    pub files_per_second: f64,
    pub avg_file_size: usize,
}

/// Result of processing a project
#[derive(Debug)]
pub struct ProcessingResult {
    pub index: ProjectIndex,
    pub metrics: ProcessingMetrics,
    pub errors: Vec<(PathBuf, ParseError)>,
}

impl Default for ParallelProcessor {
    fn default() -> Self {
        Self {
            thread_count: None, // Use default (CPU cores)
            chunk_size: 100,    // Process 100 files per thread batch
            max_file_size: 10 * 1024 * 1024, // 10MB limit
            file_timeout: Duration::from_secs(5),
        }
    }
}

impl ParallelProcessor {
    /// Create a new parallel processor with default settings
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the number of threads to use
    pub fn with_threads(mut self, threads: usize) -> Self {
        self.thread_count = Some(threads);
        self
    }

    /// Set the chunk size for batching
    pub fn with_chunk_size(mut self, size: usize) -> Self {
        self.chunk_size = size;
        self
    }

    /// Set maximum file size to parse
    pub fn with_max_file_size(mut self, size: usize) -> Self {
        self.max_file_size = size;
        self
    }

    /// Process a project directory in parallel
    pub fn process_project<P: AsRef<Path>>(&self, root: P) -> Result<ProcessingResult, std::io::Error> {
        let start_time = Instant::now();
        let root_path = root.as_ref();

        // Configure rayon thread pool if specified
        let _pool = if let Some(threads) = self.thread_count {
            Some(rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?)
        } else {
            None
        };

        // Phase 1: Parallel file discovery
        let discovery_start = Instant::now();
        let files = self.discover_files(root_path)?;
        let discovery_time = discovery_start.elapsed();

        println!("Discovered {} files in {:?}", files.len(), discovery_time);

        // Phase 2: Parallel parsing
        let parsing_start = Instant::now();
        let (parsed_files, errors) = self.parse_files_parallel(&files);
        let parsing_time = parsing_start.elapsed();

        println!("Parsed {} files with {} errors in {:?}",
                 parsed_files.len(), errors.len(), parsing_time);

        // Phase 3: Index generation
        let indexing_start = Instant::now();
        let parsed_files_count = parsed_files.len();
        let index = self.build_index(root_path, parsed_files, &files)?;
        let indexing_time = indexing_start.elapsed();

        let total_time = start_time.elapsed();

        // Calculate metrics
        let metrics = ProcessingMetrics {
            total_files_discovered: files.len(),
            total_files_parsed: parsed_files_count,
            total_files_skipped: files.len() - parsed_files_count - errors.len(),
            total_parse_errors: errors.len(),
            discovery_time,
            parsing_time,
            indexing_time,
            total_time,
            files_per_second: files.len() as f64 / total_time.as_secs_f64(),
            avg_file_size: self.calculate_avg_file_size(&files),
        };

        Ok(ProcessingResult {
            index,
            metrics,
            errors,
        })
    }

    /// Discover files in parallel using ignore and walkdir
    fn discover_files(&self, root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        // Use ignore crate for proper .gitignore handling
        let files: Vec<PathBuf> = WalkBuilder::new(root)
            .hidden(false)  // Include hidden files but respect .gitignore
            .git_ignore(true)
            .git_exclude(true)
            .build()
            .par_bridge()  // Convert to parallel iterator
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let path = entry.path();

                // Only include files (not directories)
                if !path.is_file() {
                    return None;
                }

                // Filter by file extension and size
                if self.should_process_file(path) {
                    Some(path.to_path_buf())
                } else {
                    None
                }
            })
            .collect();

        Ok(files)
    }

    /// Parse files in parallel with optimized batching
    fn parse_files_parallel(&self, files: &[PathBuf]) -> (Vec<ParsedFile>, Vec<(PathBuf, ParseError)>) {
        // Group files by language for better parser reuse
        let mut rust_files = Vec::new();
        let mut python_files = Vec::new();
        let mut other_files = Vec::new();

        for file_path in files {
            match self.detect_language(file_path) {
                Language::Rust => rust_files.push(file_path),
                Language::Python => python_files.push(file_path),
                _ => other_files.push(file_path),
            }
        }

        // Parse in parallel by language groups
        let rust_results: Vec<_> = rust_files
            .par_iter()
            .map(|file_path| self.parse_rust_file(file_path))
            .collect();

        let python_results: Vec<_> = python_files
            .par_iter()
            .map(|file_path| self.parse_python_file(file_path))
            .collect();

        let other_results: Vec<_> = other_files
            .par_iter()
            .map(|file_path| self.parse_other_file(file_path))
            .collect();

        // Combine results
        let mut parsed_files = Vec::new();
        let mut errors = Vec::new();

        for result in rust_results.into_iter()
            .chain(python_results)
            .chain(other_results)
        {
            match result {
                Ok(parsed_file) => parsed_files.push(parsed_file),
                Err((path, error)) => errors.push((path, error)),
            }
        }

        (parsed_files, errors)
    }

    /// Parse a Rust file with caching, optimized fast-path and profiling
    fn parse_rust_file(&self, file_path: &Path) -> Result<ParsedFile, (PathBuf, ParseError)> {
        let _guard = PROFILER.start("parse_rust_file");
        let file_path_buf = file_path.to_path_buf();

        // Get file metadata for cache validation
        let metadata = std::fs::metadata(file_path)
            .map_err(|e| (file_path_buf.clone(), ParseError::SyntaxError {
                line: 0,
                message: format!("Failed to read file metadata: {}", e),
            }))?;

        let file_mtime = metadata.modified()
            .map_err(|e| (file_path_buf.clone(), ParseError::SyntaxError {
                line: 0,
                message: format!("Failed to get file modification time: {}", e),
            }))?;

        // Read file content with size check
        let content = {
            let _read_guard = PROFILER.start("file_read");
            std::fs::read_to_string(file_path)
                .map_err(|e| (file_path_buf.clone(), ParseError::SyntaxError {
                    line: 0,
                    message: format!("Failed to read file: {}", e),
                }))?
        };

        // Check file size
        if content.len() > self.max_file_size {
            return Err((file_path_buf, ParseError::FileTooLarge(content.len())));
        }

        // Try to get cached result first
        if let Some(mut cached_file) = PARSE_CACHE.get(file_path, &content, file_mtime) {
            let _cache_guard = PROFILER.start("cache_hit");
            // Update path in case it changed (shouldn't happen but be safe)
            cached_file.path = file_path.to_path_buf();
            return Ok(cached_file);
        }

        // Cache miss - need to parse the file
        let parsed_file = if !FastParser::needs_full_parsing(&content) {
            let _fast_guard = PROFILER.start("fast_parse");
            FastParser::parse_simple_rust(&content, file_path)
        } else {
            let _complex_guard = PROFILER.start("complex_parse");
            let parser = PARSER_POOL.get_rust_parser()
                .map_err(|e| (file_path_buf.clone(), e))?;

            let mut parsed_file = parser.parse(&content)
                .map_err(|e| (file_path_buf.clone(), e))?;

            // Set the correct path
            parsed_file.path = file_path.to_path_buf();
            parsed_file
        };

        // Store result in cache for future use
        PARSE_CACHE.store(file_path_buf.clone(), &content, parsed_file.clone(), file_mtime);

        Ok(parsed_file)
    }

    /// Parse a Python file with caching, optimized fast-path and profiling
    fn parse_python_file(&self, file_path: &Path) -> Result<ParsedFile, (PathBuf, ParseError)> {
        let _guard = PROFILER.start("parse_python_file");
        let file_path_buf = file_path.to_path_buf();

        // Get file metadata for cache validation
        let metadata = std::fs::metadata(file_path)
            .map_err(|e| (file_path_buf.clone(), ParseError::SyntaxError {
                line: 0,
                message: format!("Failed to read file metadata: {}", e),
            }))?;

        let file_mtime = metadata.modified()
            .map_err(|e| (file_path_buf.clone(), ParseError::SyntaxError {
                line: 0,
                message: format!("Failed to get file modification time: {}", e),
            }))?;

        // Read file content with size check
        let content = {
            let _read_guard = PROFILER.start("file_read");
            std::fs::read_to_string(file_path)
                .map_err(|e| (file_path_buf.clone(), ParseError::SyntaxError {
                    line: 0,
                    message: format!("Failed to read file: {}", e),
                }))?
        };

        // Check file size
        if content.len() > self.max_file_size {
            return Err((file_path_buf, ParseError::FileTooLarge(content.len())));
        }

        // Try to get cached result first
        if let Some(mut cached_file) = PARSE_CACHE.get(file_path, &content, file_mtime) {
            let _cache_guard = PROFILER.start("cache_hit");
            cached_file.path = file_path.to_path_buf();
            return Ok(cached_file);
        }

        // Cache miss - need to parse the file
        // For now, just use fast parsing for all Python files
        let _fast_guard = PROFILER.start("fast_parse_python");
        let parsed_file = crate::performance::FastParser::parse_simple_python(&content, file_path);

        // Store result in cache for future use
        PARSE_CACHE.store(file_path_buf.clone(), &content, parsed_file.clone(), file_mtime);

        Ok(parsed_file)
    }

    /// Parse a non-Rust file (fast path for unsupported languages)
    fn parse_other_file(&self, file_path: &Path) -> Result<ParsedFile, (PathBuf, ParseError)> {
        let language = self.detect_language(file_path);

        // For now, just create empty parsed files for non-Rust languages
        // This is much faster than trying to parse them
        Ok(ParsedFile {
            path: file_path.to_path_buf(),
            language,
            functions: Vec::new(),
            classes: Vec::new(),
            imports: Vec::new(),
            exports: Vec::new(),
        })
    }

    /// Build the final project index
    fn build_index(&self, root: &Path, parsed_files: Vec<ParsedFile>, _all_files: &[PathBuf]) -> Result<ProjectIndex, std::io::Error> {
        let mut index = ProjectIndex::new(root);

        // Add all parsed files
        for parsed_file in parsed_files {
            index.add_file(parsed_file);
        }

        // Generate directory tree (limited to 20 lines)
        let tree = self.generate_tree(root)?;
        index.set_tree(tree);

        // Update total directories count
        index.stats.total_directories = self.count_directories(root)?;

        Ok(index)
    }

    /// Check if a file should be processed based on extension and size
    pub fn should_process_file(&self, path: &Path) -> bool {
        // Check file extension
        let extension = path.extension()
            .and_then(|ext| ext.to_str())
            .map(|s| s.to_lowercase());

        let is_source_file = match extension.as_deref() {
            Some("rs") | Some("py") | Some("js") | Some("ts") | Some("tsx") | Some("jsx") |
            Some("go") | Some("java") | Some("cpp") | Some("c") | Some("h") | Some("hpp") |
            Some("rb") | Some("php") | Some("swift") | Some("kt") | Some("scala") |
            Some("cs") | Some("fs") | Some("hs") | Some("ml") | Some("sh") | Some("bash") |
            Some("zsh") | Some("fish") | Some("ps1") | Some("bat") | Some("cmd") => true,
            _ => false,
        };

        if !is_source_file {
            return false;
        }

        // Check file size (quick check without reading full content)
        if let Ok(metadata) = std::fs::metadata(path) {
            if metadata.len() > self.max_file_size as u64 {
                return false;
            }
        }

        true
    }

    /// Detect programming language from file extension
    fn detect_language(&self, path: &Path) -> Language {
        let extension = path.extension()
            .and_then(|ext| ext.to_str())
            .map(|s| s.to_lowercase());

        match extension.as_deref() {
            Some("rs") => Language::Rust,
            Some("py") => Language::Python,
            Some("js") | Some("jsx") => Language::JavaScript,
            Some("ts") | Some("tsx") => Language::TypeScript,
            Some("go") => Language::Go,
            Some(ext) => Language::Other(ext.to_string()),
            None => Language::Other("unknown".to_string()),
        }
    }

    /// Generate ASCII directory tree
    fn generate_tree(&self, root: &Path) -> Result<Vec<String>, std::io::Error> {
        let mut tree = vec![".".to_string()];

        // Simple tree generation (could be optimized further)
        let mut entries: Vec<_> = WalkDir::new(root)
            .max_depth(3)  // Limit depth for performance
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.path() != root)
            .take(19)  // Limit to 19 entries (+ root = 20 total)
            .collect();

        entries.sort_by(|a, b| a.path().cmp(b.path()));

        for entry in entries {
            let relative_path = entry.path().strip_prefix(root).unwrap();
            let depth = relative_path.components().count();
            let prefix = "|   ".repeat(depth.saturating_sub(1)) + "+-- ";
            let name = relative_path.file_name()
                .unwrap_or_default()
                .to_string_lossy();

            tree.push(format!("{}{}", prefix, name));
        }

        Ok(tree)
    }

    /// Count directories in the project
    fn count_directories(&self, root: &Path) -> Result<usize, std::io::Error> {
        let count = WalkDir::new(root)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir() && e.path() != root)
            .count();

        Ok(count)
    }

    /// Calculate average file size for metrics
    fn calculate_avg_file_size(&self, files: &[PathBuf]) -> usize {
        if files.is_empty() {
            return 0;
        }

        let total_size: u64 = files.par_iter()
            .filter_map(|path| std::fs::metadata(path).ok())
            .map(|metadata| metadata.len())
            .sum();

        (total_size / files.len() as u64) as usize
    }

    /// Process a list of specific files (for incremental updates)
    pub fn process_files(&self, files: &[PathBuf]) -> anyhow::Result<Vec<ParsedFile>> {
        let (parsed_files, errors) = self.parse_files_parallel(files);

        if !errors.is_empty() {
            println!("Warning: {} parse errors occurred", errors.len());
            for (path, error) in &errors {
                eprintln!("Parse error in {}: {}", path.display(), error);
            }
        }

        Ok(parsed_files)
    }
}

impl ProcessingMetrics {
    /// Print performance report with profiling data
    pub fn print_report(&self) {
        println!("Performance Report:");
        println!("  Files discovered: {}", self.total_files_discovered);
        println!("  Files parsed: {}", self.total_files_parsed);
        println!("  Files skipped: {}", self.total_files_skipped);
        println!("  Parse errors: {}", self.total_parse_errors);
        println!("  Average file size: {} bytes", self.avg_file_size);
        println!("Timing:");
        println!("  Discovery: {:?}", self.discovery_time);
        println!("  Parsing: {:?}", self.parsing_time);
        println!("  Indexing: {:?}", self.indexing_time);
        println!("  Total: {:?}", self.total_time);
        println!("  Files/second: {:.1}", self.files_per_second);

        // Performance targets
        let target_1000_files = Duration::from_millis(750);
        let current_1000_files = Duration::from_secs_f64(1000.0 / self.files_per_second);

        println!("Performance Targets:");
        println!("  Target (1000 files): {:?}", target_1000_files);
        println!("  Current (1000 files): {:?}", current_1000_files);

        if current_1000_files <= target_1000_files {
            println!("  Target achieved!");
        } else {
            let speedup_needed = current_1000_files.as_secs_f64() / target_1000_files.as_secs_f64();
            println!("  Need {:.1}x speedup", speedup_needed);
        }

        // Print detailed profiling breakdown
        println!("Detailed Performance Profile:");
        print!("{}", PROFILER.report());

        // Print cache statistics
        let cache_stats = PARSE_CACHE.stats();
        println!("Parse Cache Statistics:");
        println!("  Cached entries: {}/{}", cache_stats.total_entries, cache_stats.max_entries);
        println!("  Cache utilization: {:.1}%",
                 (cache_stats.total_entries as f64 / cache_stats.max_entries as f64) * 100.0);
    }

    /// Check if performance targets are met
    pub fn meets_targets(&self) -> bool {
        // Target: 1000 files in <750ms
        let current_1000_files = Duration::from_secs_f64(1000.0 / self.files_per_second);
        current_1000_files <= Duration::from_millis(750)
    }
}