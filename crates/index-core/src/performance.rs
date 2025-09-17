//! Performance analysis and optimization tools

use std::time::{Duration, Instant};
use std::collections::HashMap;
use std::sync::Mutex;
use std::path::{Path, PathBuf};
use sha2::{Sha256, Digest};

/// Performance profiler for identifying bottlenecks
pub struct Profiler {
    timings: Mutex<HashMap<String, Vec<Duration>>>,
}

impl Profiler {
    pub fn new() -> Self {
        Self {
            timings: Mutex::new(HashMap::new()),
        }
    }

    /// Start timing a section
    pub fn start(&self, name: &str) -> ProfilerGuard {
        ProfilerGuard {
            profiler: self,
            name: name.to_string(),
            start: Instant::now(),
        }
    }

    /// Record a timing
    fn record(&self, name: String, duration: Duration) {
        let mut timings = self.timings.lock().unwrap();
        timings.entry(name).or_insert_with(Vec::new).push(duration);
    }

    /// Get performance report
    pub fn report(&self) -> String {
        let timings = self.timings.lock().unwrap();
        let mut report = String::new();

        report.push_str("🔍 Performance Profile:\n");

        let mut sections: Vec<_> = timings.iter().collect();
        sections.sort_by_key(|(_, times)| {
            -(times.iter().sum::<Duration>().as_nanos() as i128)
        });

        for (name, times) in sections {
            let total: Duration = times.iter().sum();
            let avg = total / times.len() as u32;
            let count = times.len();

            report.push_str(&format!(
                "  {}: {} calls, total: {:?}, avg: {:?}\n",
                name, count, total, avg
            ));
        }

        report
    }
}

pub struct ProfilerGuard<'a> {
    profiler: &'a Profiler,
    name: String,
    start: Instant,
}

impl<'a> Drop for ProfilerGuard<'a> {
    fn drop(&mut self) {
        let duration = self.start.elapsed();
        self.profiler.record(self.name.clone(), duration);
    }
}

/// Global profiler instance
lazy_static::lazy_static! {
    pub static ref PROFILER: Profiler = Profiler::new();
}

/// Macro for easy profiling
#[macro_export]
macro_rules! profile {
    ($name:expr, $code:block) => {{
        let _guard = crate::performance::PROFILER.start($name);
        $code
    }};
}

/// Fast regex-based parser for simple cases
pub struct FastParser;

impl FastParser {
    /// Quick check if a file might be complex enough to need tree-sitter
    pub fn needs_full_parsing(content: &str) -> bool {
        // Heuristics for when to use full tree-sitter parsing
        let lines = content.lines().count();

        // Always use tree-sitter for larger files
        if lines > 100 {
            return true;
        }

        // Check for complex constructs that need proper parsing
        let has_complex_features = content.contains("impl ") ||
            content.contains("trait ") ||
            content.contains("macro_rules!") ||
            content.contains("match ") ||
            content.contains("if let") ||
            content.contains("while let") ||
            content.contains("for ") ||
            content.contains("async ") ||
            content.contains("unsafe ") ||
            content.contains("#[") ||  // Attributes
            lines > 50;

        has_complex_features
    }

    /// Fast regex-based parsing for simple files
    pub fn parse_simple_rust(content: &str, file_path: &std::path::Path) -> crate::parser::ParsedFile {
        use regex::Regex;
        use crate::parser::{ParsedFile, FunctionInfo, Language};

        lazy_static::lazy_static! {
            // Simplified regex patterns for common cases
            static ref FUNCTION_REGEX: Regex = Regex::new(
                r"(?m)^[ \t]*(?:pub[ \t]+)?fn[ \t]+(\w+)[ \t]*\([^)]*\)(?:[ \t]*->[ \t]*[^{]+)?[ \t]*\{"
            ).unwrap();

            static ref STRUCT_REGEX: Regex = Regex::new(
                r"(?m)^[ \t]*(?:pub[ \t]+)?struct[ \t]+(\w+)"
            ).unwrap();
        }

        let mut functions = Vec::new();
        let mut classes = Vec::new();

        // Extract functions with regex
        for (line_num, line) in content.lines().enumerate() {
            if let Some(captures) = FUNCTION_REGEX.captures(line) {
                if let Some(name) = captures.get(1) {
                    functions.push(FunctionInfo {
                        name: name.as_str().to_string(),
                        line_start: line_num + 1,
                        line_end: line_num + 1, // Approximate
                        signature: line.trim().to_string(),
                        doc_comment: None,
                        complexity: 1, // Default for simple files
                    });
                }
            }
        }

        // Extract structs with regex
        for (line_num, line) in content.lines().enumerate() {
            if let Some(captures) = STRUCT_REGEX.captures(line) {
                if let Some(name) = captures.get(1) {
                    classes.push(crate::parser::ClassInfo {
                        name: name.as_str().to_string(),
                        line_start: line_num + 1,
                        line_end: line_num + 1, // Approximate
                        methods: Vec::new(),
                        fields: Vec::new(),
                    });
                }
            }
        }

        ParsedFile {
            path: file_path.to_path_buf(),
            language: Language::Rust,
            functions,
            classes,
            imports: Vec::new(), // Skip for fast parsing
            exports: Vec::new(), // Skip for fast parsing
        }
    }

    /// Fast regex-based parsing for simple Python files
    pub fn parse_simple_python(content: &str, file_path: &std::path::Path) -> crate::parser::ParsedFile {
        use regex::Regex;
        use crate::parser::{ParsedFile, FunctionInfo, Language};

        lazy_static::lazy_static! {
            static ref FUNCTION_REGEX: Regex = Regex::new(
                r"(?m)^[ \t]*(?:async[ \t]+)?def[ \t]+(\w+)[ \t]*\([^)]*\):"
            ).unwrap();

            static ref CLASS_REGEX: Regex = Regex::new(
                r"(?m)^[ \t]*class[ \t]+(\w+)(?:\([^)]*\))?:"
            ).unwrap();
        }

        let mut functions = Vec::new();
        let mut classes = Vec::new();

        // Extract functions with regex
        for (line_num, line) in content.lines().enumerate() {
            if let Some(captures) = FUNCTION_REGEX.captures(line) {
                if let Some(name) = captures.get(1) {
                    functions.push(FunctionInfo {
                        name: name.as_str().to_string(),
                        line_start: line_num + 1,
                        line_end: line_num + 1, // Approximate
                        signature: line.trim().to_string(),
                        doc_comment: None,
                        complexity: 1, // Default for simple files
                    });
                }
            }
        }

        // Extract classes with regex
        for (line_num, line) in content.lines().enumerate() {
            if let Some(captures) = CLASS_REGEX.captures(line) {
                if let Some(name) = captures.get(1) {
                    classes.push(crate::parser::ClassInfo {
                        name: name.as_str().to_string(),
                        line_start: line_num + 1,
                        line_end: line_num + 1, // Approximate
                        methods: Vec::new(),
                        fields: Vec::new(),
                    });
                }
            }
        }

        ParsedFile {
            path: file_path.to_path_buf(),
            language: Language::Python,
            functions,
            classes,
            imports: Vec::new(), // Skip for fast parsing
            exports: Vec::new(), // Skip for fast parsing
        }
    }

    /// Check if a Python file needs full parsing
    pub fn python_needs_full_parsing(content: &str) -> bool {
        let lines = content.lines().count();

        // Always use tree-sitter for larger files
        if lines > 100 {
            return true;
        }

        // Check for complex constructs that need proper parsing
        let has_complex_features = content.contains("class ") ||
            content.contains("async def") ||
            content.contains("@") ||  // Decorators
            content.contains("with ") ||
            content.contains("try:") ||
            content.contains("except:") ||
            content.contains("finally:") ||
            content.contains("lambda ") ||
            lines > 50;

        has_complex_features
    }
}

/// Parser pool for reusing expensive parsers
pub struct ParserPool {
    rust_parsers: Mutex<Vec<crate::parser::rust::RustParser>>,
}

impl ParserPool {
    pub fn new() -> Self {
        Self {
            rust_parsers: Mutex::new(Vec::new()),
        }
    }

    /// Get a parser from the pool or create a new one
    pub fn get_rust_parser(&self) -> Result<PooledParser, crate::parser::ParseError> {
        let mut parsers = self.rust_parsers.lock().unwrap();

        if let Some(parser) = parsers.pop() {
            Ok(PooledParser {
                parser,
                pool: self,
            })
        } else {
            // Create new parser if pool is empty
            let parser = crate::parser::rust::RustParser::new()?;
            Ok(PooledParser {
                parser,
                pool: self,
            })
        }
    }

    /// Return a parser to the pool
    fn return_parser(&self, parser: crate::parser::rust::RustParser) {
        let mut parsers = self.rust_parsers.lock().unwrap();
        if parsers.len() < 16 { // Limit pool size
            parsers.push(parser);
        }
        // Otherwise just drop it
    }
}

pub struct PooledParser<'a> {
    parser: crate::parser::rust::RustParser,
    pool: &'a ParserPool,
}

impl<'a> std::ops::Deref for PooledParser<'a> {
    type Target = crate::parser::rust::RustParser;

    fn deref(&self) -> &Self::Target {
        &self.parser
    }
}

impl<'a> Drop for PooledParser<'a> {
    fn drop(&mut self) {
        // For now, just let the parser drop naturally
        // TODO: Implement proper parser pooling with Arc/Rc
        // The unsafe approach was causing issues, so we'll optimize this later
    }
}

/// Global parser pool
lazy_static::lazy_static! {
    pub static ref PARSER_POOL: ParserPool = ParserPool::new();
}

/// Cache entry for parsed file results
#[derive(Debug, Clone)]
struct CacheEntry {
    parsed_file: crate::parser::ParsedFile,
    timestamp: std::time::SystemTime,
    content_hash: String,
}

/// Parsing result cache to avoid re-parsing unchanged files
pub struct ParseCache {
    cache: Mutex<HashMap<PathBuf, CacheEntry>>,
    max_entries: usize,
}

impl ParseCache {
    /// Create a new parse cache with a maximum number of entries
    pub fn new(max_entries: usize) -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
            max_entries,
        }
    }

    /// Calculate content hash for a file
    fn calculate_hash(content: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(content.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    /// Try to get a cached result for a file
    pub fn get(&self, path: &Path, content: &str, file_mtime: std::time::SystemTime) -> Option<crate::parser::ParsedFile> {
        let _guard = PROFILER.start("cache_lookup");
        let cache = self.cache.lock().unwrap();

        if let Some(entry) = cache.get(path) {
            let content_hash = Self::calculate_hash(content);

            // Check if the cached entry is still valid
            if entry.content_hash == content_hash && entry.timestamp >= file_mtime {
                return Some(entry.parsed_file.clone());
            }
        }

        None
    }

    /// Store a parsed result in the cache
    pub fn store(&self, path: PathBuf, content: &str, parsed_file: crate::parser::ParsedFile, file_mtime: std::time::SystemTime) {
        let _guard = PROFILER.start("cache_store");
        let mut cache = self.cache.lock().unwrap();

        // Implement LRU-style eviction if cache is full
        if cache.len() >= self.max_entries {
            // Remove oldest entries (simple strategy - could be improved)
            let mut entries: Vec<_> = cache.iter()
                .map(|(path, entry)| (path.clone(), entry.timestamp))
                .collect();
            entries.sort_by_key(|(_, timestamp)| *timestamp);

            // Remove oldest 10% of entries
            let to_remove = (self.max_entries / 10).max(1);
            let paths_to_remove: Vec<_> = entries.iter()
                .take(to_remove)
                .map(|(path, _)| path.clone())
                .collect();

            for path in paths_to_remove {
                cache.remove(&path);
            }
        }

        let entry = CacheEntry {
            parsed_file,
            timestamp: file_mtime,
            content_hash: Self::calculate_hash(content),
        };

        cache.insert(path, entry);
    }

    /// Clear the entire cache
    pub fn clear(&self) {
        let mut cache = self.cache.lock().unwrap();
        cache.clear();
    }

    /// Get cache statistics
    pub fn stats(&self) -> CacheStats {
        let cache = self.cache.lock().unwrap();
        CacheStats {
            total_entries: cache.len(),
            max_entries: self.max_entries,
        }
    }
}

/// Cache statistics
#[derive(Debug)]
pub struct CacheStats {
    pub total_entries: usize,
    pub max_entries: usize,
}

/// Global parse cache instance
lazy_static::lazy_static! {
    pub static ref PARSE_CACHE: ParseCache = ParseCache::new(10000); // Cache up to 10,000 files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::LanguageParser;

    #[test]
    fn test_profiler() {
        let profiler = Profiler::new();

        // Simulate some work
        {
            let _guard = profiler.start("test_section");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        let report = profiler.report();
        assert!(report.contains("test_section"));
        assert!(report.contains("1 calls"));
    }

    #[test]
    fn test_fast_parser_heuristics() {
        let simple_code = r#"
fn main() {
    println!("Hello");
}

fn add(a: i32, b: i32) -> i32 {
    a + b
}
"#;

        let complex_code = r#"
impl MyTrait for MyStruct {
    fn complex_method(&self) -> Result<(), Error> {
        match self.field {
            Some(value) => Ok(()),
            None => Err(Error::new()),
        }
    }
}

#[derive(Debug)]
struct MyStruct {
    field: Option<i32>,
}
"#;

        assert!(!FastParser::needs_full_parsing(simple_code));
        assert!(FastParser::needs_full_parsing(complex_code));
    }

    #[test]
    fn test_fast_parser_extraction() {
        let code = r#"
pub fn public_function() -> i32 {
    42
}

fn private_function(x: i32) -> String {
    format!("{}", x)
}

pub struct MyStruct {
    field: i32,
}
"#;

        let parsed = FastParser::parse_simple_rust(code, std::path::Path::new("test.rs"));

        assert_eq!(parsed.functions.len(), 2);
        assert_eq!(parsed.functions[0].name, "public_function");
        assert_eq!(parsed.functions[1].name, "private_function");

        assert_eq!(parsed.classes.len(), 1);
        assert_eq!(parsed.classes[0].name, "MyStruct");
    }

    #[test]
    fn test_parser_pool() {
        let pool = ParserPool::new();

        // Get a parser
        let parser1 = pool.get_rust_parser().unwrap();
        assert!(parser1.parse("fn main() {}").is_ok());

        // Drop it and get another
        drop(parser1);
        let parser2 = pool.get_rust_parser().unwrap();
        assert!(parser2.parse("fn test() {}").is_ok());
    }
}