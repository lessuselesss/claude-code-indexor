//! Integration tests for real-world project scenarios and watcher functionality

use crate::watcher::{ProjectWatcher, WatcherConfig, WatchEventHandler, WatchEvent};
use crate::parallel::ParallelProcessor;
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}};
use std::time::Duration;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use std::thread;

/// Test handler that tracks events for verification
struct TestEventTracker {
    events: Arc<Mutex<Vec<WatchEvent>>>,
    regeneration_count: Arc<AtomicUsize>,
}

impl TestEventTracker {
    fn new() -> Self {
        Self {
            events: Arc::new(Mutex::new(Vec::new())),
            regeneration_count: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn get_events(&self) -> Vec<WatchEvent> {
        self.events.lock().unwrap().clone()
    }

    fn get_regeneration_count(&self) -> usize {
        self.regeneration_count.load(Ordering::SeqCst)
    }

    fn clear_events(&self) {
        self.events.lock().unwrap().clear();
        self.regeneration_count.store(0, Ordering::SeqCst);
    }
}

impl WatchEventHandler for TestEventTracker {
    fn handle_event(&self, event: WatchEvent) -> anyhow::Result<()> {
        println!("Test handler received event: {:?}", event);
        self.events.lock().unwrap().push(event);
        self.regeneration_count.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// Create a test project with various file types
fn create_test_project(dir: &Path) -> anyhow::Result<()> {
    let src_dir = dir.join("src");
    std::fs::create_dir_all(&src_dir)?;

    // Create Rust files
    std::fs::write(src_dir.join("main.rs"), r#"
fn main() {
    println!("Hello, world!");
}

fn add(a: i32, b: i32) -> i32 {
    a + b
}
"#)?;

    std::fs::write(src_dir.join("lib.rs"), r#"
pub mod utils;

pub fn multiply(a: i32, b: i32) -> i32 {
    a * b
}

pub struct Calculator {
    name: String,
}

impl Calculator {
    pub fn new(name: String) -> Self {
        Self { name }
    }

    pub fn calculate(&self, operation: &str, a: f64, b: f64) -> f64 {
        match operation {
            "add" => a + b,
            "subtract" => a - b,
            "multiply" => a * b,
            "divide" => a / b,
            _ => 0.0,
        }
    }
}
"#)?;

    std::fs::write(src_dir.join("utils.rs"), r#"
use std::collections::HashMap;

pub fn reverse_string(s: &str) -> String {
    s.chars().rev().collect()
}

pub fn count_words(text: &str) -> HashMap<String, usize> {
    let mut word_count = HashMap::new();
    for word in text.split_whitespace() {
        *word_count.entry(word.to_lowercase()).or_insert(0) += 1;
    }
    word_count
}
"#)?;

    // Create Python files
    let python_dir = dir.join("python");
    std::fs::create_dir_all(&python_dir)?;

    std::fs::write(python_dir.join("calculator.py"), r#"
class Calculator:
    def __init__(self, name: str):
        self.name = name

    def add(self, a: float, b: float) -> float:
        return a + b

    def subtract(self, a: float, b: float) -> float:
        return a - b

    def multiply(self, a: float, b: float) -> float:
        return a * b

    def divide(self, a: float, b: float) -> float:
        if b == 0:
            raise ValueError("Cannot divide by zero")
        return a / b

def factorial(n: int) -> int:
    if n <= 1:
        return 1
    return n * factorial(n - 1)
"#)?;

    std::fs::write(python_dir.join("utils.py"), r#"
import re
from typing import List, Dict

def validate_email(email: str) -> bool:
    pattern = r'^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$'
    return re.match(pattern, email) is not None

def process_data(data: List[Dict[str, any]]) -> Dict[str, any]:
    result = {
        'total_items': len(data),
        'processed': [],
        'errors': []
    }

    for item in data:
        try:
            if 'id' in item and 'value' in item:
                result['processed'].append({
                    'id': item['id'],
                    'processed_value': item['value'] * 2
                })
            else:
                result['errors'].append(f"Missing required fields in item: {item}")
        except Exception as e:
            result['errors'].append(f"Error processing item {item}: {e}")

    return result
"#)?;

    // Create TypeScript files (for future testing)
    let ts_dir = dir.join("typescript");
    std::fs::create_dir_all(&ts_dir)?;

    std::fs::write(ts_dir.join("interface.ts"), r#"
interface User {
    id: number;
    name: string;
    email: string;
    created_at: Date;
}

interface ApiResponse<T> {
    data: T;
    status: number;
    message: string;
}

class UserService {
    private users: User[] = [];

    async createUser(userData: Omit<User, 'id' | 'created_at'>): Promise<User> {
        const user: User = {
            id: Date.now(),
            ...userData,
            created_at: new Date()
        };
        this.users.push(user);
        return user;
    }

    async getUser(id: number): Promise<User | null> {
        return this.users.find(user => user.id === id) || null;
    }

    async getAllUsers(): Promise<User[]> {
        return [...this.users];
    }
}
"#)?;

    // Create test directory that should be ignored
    let test_dir = dir.join("target");
    std::fs::create_dir_all(&test_dir)?;
    std::fs::write(test_dir.join("should_be_ignored.rs"), "// This should be ignored")?;

    Ok(())
}

#[tokio::test]
async fn test_real_project_watcher_integration() -> anyhow::Result<()> {
    let temp_dir = TempDir::new()?;
    let project_path = temp_dir.path();

    // Create test project
    create_test_project(project_path)?;

    // Set up watcher
    let config = WatcherConfig {
        debounce_duration: Duration::from_millis(100), // Fast for testing
        recursive: true,
        watch_extensions: vec![
            "rs".to_string(),
            "py".to_string(),
            "ts".to_string(),
        ],
        ignore_paths: vec![
            PathBuf::from("target"),
            PathBuf::from("node_modules"),
            PathBuf::from(".git"),
        ],
        max_batch_size: 50,
    };

    let handler = Arc::new(TestEventTracker::new());
    let processor = Arc::new(ParallelProcessor::new());
    let mut watcher = ProjectWatcher::new(config, handler.clone(), processor.clone())?;

    // Start watching
    watcher.watch(project_path)?;
    thread::sleep(Duration::from_millis(200)); // Let watcher initialize

    println!("🔍 Testing file creation...");

    // Test 1: Create new file
    handler.clear_events();
    let new_file = project_path.join("src").join("new_module.rs");
    std::fs::write(&new_file, r#"
pub fn new_function() -> String {
    "Hello from new module".to_string()
}
"#)?;

    thread::sleep(Duration::from_millis(300)); // Wait for debouncing
    let events = handler.get_events();
    assert!(!events.is_empty(), "Should detect file creation");
    println!("✅ File creation detected: {} events", events.len());

    // Test 2: Modify existing file
    handler.clear_events();
    std::fs::write(project_path.join("src").join("main.rs"), r#"
fn main() {
    println!("Modified hello, world!");
}

fn add(a: i32, b: i32) -> i32 {
    a + b
}

fn subtract(a: i32, b: i32) -> i32 {
    a - b
}
"#)?;

    thread::sleep(Duration::from_millis(300));
    let events = handler.get_events();
    assert!(!events.is_empty(), "Should detect file modification");
    println!("✅ File modification detected: {} events", events.len());

    // Test 3: Delete file
    handler.clear_events();
    std::fs::remove_file(&new_file)?;

    thread::sleep(Duration::from_millis(300));
    let events = handler.get_events();
    assert!(!events.is_empty(), "Should detect file deletion");
    println!("✅ File deletion detected: {} events", events.len());

    // Test 4: Batch operations (rapid changes)
    handler.clear_events();
    for i in 0..5 {
        let batch_file = project_path.join("src").join(format!("batch_{}.rs", i));
        std::fs::write(&batch_file, format!("// Batch file {}", i))?;
    }

    thread::sleep(Duration::from_millis(500)); // Wait for debouncing to batch events
    let regeneration_count = handler.get_regeneration_count();
    println!("✅ Batch operations: {} regenerations (should be batched)", regeneration_count);

    // Test 5: Ignored files should not trigger events
    handler.clear_events();
    let ignored_file = project_path.join("target").join("new_ignored.rs");
    std::fs::write(&ignored_file, "// This should be ignored")?;

    thread::sleep(Duration::from_millis(300));
    let events = handler.get_events();
    assert!(events.is_empty(), "Should ignore files in target directory");
    println!("✅ Ignored files not detected (correct behavior)");

    // Test 6: Wrong extension should not trigger events
    handler.clear_events();
    let wrong_ext_file = project_path.join("src").join("README.md");
    std::fs::write(&wrong_ext_file, "# This should be ignored")?;

    thread::sleep(Duration::from_millis(300));
    let events = handler.get_events();
    assert!(events.is_empty(), "Should ignore files with wrong extension");
    println!("✅ Wrong extensions ignored (correct behavior)");

    // Stop watcher
    watcher.stop()?;
    println!("✅ Watcher stopped successfully");

    Ok(())
}

#[tokio::test]
async fn test_watcher_with_actual_index_generation() -> anyhow::Result<()> {
    let temp_dir = TempDir::new()?;
    let project_path = temp_dir.path();
    let index_path = project_path.join("PROJECT_INDEX.json");

    // Create test project
    create_test_project(project_path)?;

    // Use actual index regeneration handler
    let processor = Arc::new(ParallelProcessor::new());
    let handler = Arc::new(crate::watcher::IndexRegenerationHandler::new(
        project_path.to_path_buf(),
        index_path.clone(),
        processor.clone(),
    ));

    let config = WatcherConfig {
        debounce_duration: Duration::from_millis(200),
        ..Default::default()
    };

    let mut watcher = ProjectWatcher::new(config, handler.clone(), processor.clone())?;

    // Generate initial index
    let result = processor.process_project(project_path)?;
    let json = result.index.to_json()?;
    std::fs::write(&index_path, json)?;

    let initial_content = std::fs::read_to_string(&index_path)?;
    println!("📄 Initial index size: {} bytes", initial_content.len());

    // Start watching
    watcher.watch(project_path)?;
    thread::sleep(Duration::from_millis(100));

    // Modify a file and check index updates
    std::fs::write(project_path.join("src").join("lib.rs"), r#"
pub mod utils;

pub fn multiply(a: i32, b: i32) -> i32 {
    a * b
}

pub fn power(base: i32, exp: u32) -> i32 {
    base.pow(exp)
}

pub struct AdvancedCalculator {
    name: String,
    precision: u8,
}

impl AdvancedCalculator {
    pub fn new(name: String, precision: u8) -> Self {
        Self { name, precision }
    }

    pub fn calculate_advanced(&self, operation: &str, a: f64, b: f64) -> f64 {
        let result = match operation {
            "add" => a + b,
            "subtract" => a - b,
            "multiply" => a * b,
            "divide" => a / b,
            "power" => a.powf(b),
            "log" => a.log(b),
            _ => 0.0,
        };
        // Round to specified precision
        let factor = 10_f64.powi(self.precision as i32);
        (result * factor).round() / factor
    }
}
"#)?;

    thread::sleep(Duration::from_millis(500)); // Wait for regeneration

    // Check that index was updated
    let updated_content = std::fs::read_to_string(&index_path)?;
    assert_ne!(initial_content, updated_content, "Index should be updated after file change");
    assert!(updated_content.contains("AdvancedCalculator"), "Index should contain new struct");
    assert!(updated_content.contains("calculate_advanced"), "Index should contain new method");
    assert!(updated_content.contains("power"), "Index should contain new function");

    println!("✅ Index automatically updated after file change");
    println!("📄 Updated index size: {} bytes", updated_content.len());

    watcher.stop()?;
    Ok(())
}

#[test]
fn test_performance_with_large_project_simulation() -> anyhow::Result<()> {
    let temp_dir = TempDir::new()?;
    let project_path = temp_dir.path();

    // Create a larger project structure
    for i in 0..20 {
        let module_dir = project_path.join("src").join(format!("module_{}", i));
        std::fs::create_dir_all(&module_dir)?;

        for j in 0..10 {
            let file_path = module_dir.join(format!("file_{}.rs", j));
            std::fs::write(&file_path, format!(r#"
pub struct Data{} {{
    id: u64,
    value: String,
}}

impl Data{} {{
    pub fn new(id: u64, value: String) -> Self {{
        Self {{ id, value }}
    }}

    pub fn process(&self) -> String {{
        format!("Processing: {{}} - {{}}", self.id, self.value)
    }}

    pub fn validate(&self) -> bool {{
        !self.value.is_empty() && self.id > 0
    }}
}}

pub fn create_data_{}(id: u64, value: &str) -> Data{} {{
    Data{}::new(id, value.to_string())
}}

pub fn batch_process_{}(items: Vec<Data{}>) -> Vec<String> {{
    items.iter().map(|item| item.process()).collect()
}}
"#, j, j, j, j, j, j, j))?;
        }
    }

    println!("📁 Created large project: 200 files across 20 modules");

    // Test processing performance
    let start_time = std::time::Instant::now();
    let processor = ParallelProcessor::new();
    let result = processor.process_project(project_path)?;
    let processing_time = start_time.elapsed();

    println!("⚡ Performance Results:");
    println!("   📁 Files discovered: {}", result.metrics.total_files_discovered);
    println!("   📄 Files parsed: {}", result.metrics.total_files_parsed);
    println!("   ⏱️  Processing time: {:?}", processing_time);
    println!("   🚀 Files/second: {:.1}", result.metrics.files_per_second);

    // Should handle the load efficiently
    assert!(result.metrics.total_files_parsed >= 200, "Should parse all files");
    assert!(processing_time < Duration::from_secs(10), "Should complete within 10 seconds");

    println!("✅ Large project processing test passed");

    Ok(())
}

#[cfg(test)]
mod legacy_tests {
    use crate::parser::rust::RustParser;
    use crate::parser::LanguageParser;
    use crate::index::ProjectIndex;
    use std::path::PathBuf;

    #[test]
    fn test_complete_rust_file_pipeline() {
        // Sample Rust code with various constructs
        let rust_code = r#"
use std::collections::HashMap;
use serde::{Serialize, Deserialize};

/// A simple point structure
#[derive(Debug, Clone)]
pub struct Point {
    /// X coordinate
    pub x: f64,
    /// Y coordinate
    pub y: f64,
}

impl Point {
    /// Create a new point
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Calculate distance from origin
    pub fn distance_from_origin(&self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

/// Add two numbers
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

/// Complex function with control flow
pub fn complex_logic(numbers: Vec<i32>) -> Option<i32> {
    if numbers.is_empty() {
        return None;
    }

    let mut sum = 0;
    for num in &numbers {
        if *num > 0 {
            sum += num;
        } else {
            continue;
        }
    }

    match sum {
        0 => None,
        s if s > 100 => Some(s / 2),
        s => Some(s),
    }
}

fn private_helper() -> String {
    "helper".to_string()
}
"#;

        // Parse the Rust code
        let parser = RustParser::new().expect("Failed to create Rust parser");
        let mut parsed_file = parser.parse(rust_code).expect("Failed to parse Rust code");
        parsed_file.path = PathBuf::from("src/example.rs");

        // Create project index and add the file
        let mut index = ProjectIndex::new("test_project");
        index.add_file(parsed_file);

        // Set some additional metadata
        index.set_tree(vec![
            ".".to_string(),
            "├── src/".to_string(),
            "│   ├── example.rs".to_string(),
            "│   └── main.rs".to_string(),
            "└── Cargo.toml".to_string(),
        ]);

        // Generate JSON output
        let json = index.to_json().expect("Failed to generate JSON");
        let pretty_json = index.to_json_pretty().expect("Failed to generate pretty JSON");

        // Print for manual inspection
        println!("=== Compact JSON ===");
        println!("{}", json);
        println!("\n=== Pretty JSON ===");
        println!("{}", pretty_json);

        // Verify JSON structure
        assert!(json.contains("\"src/example.rs\""));
        assert!(json.contains("\"r\""));  // Rust language code

        // Verify functions were found
        assert!(json.contains("\"add:"));
        assert!(json.contains("\"complex_logic:"));
        assert!(json.contains("\"new:"));
        assert!(json.contains("\"distance_from_origin:"));

        // May contain private function in functions list (that's OK)
        // but should not be in exports
        // For now, let's allow it since we're extracting all functions

        // Verify struct was found
        assert!(json.contains("\"Point\""));

        // Verify tree structure
        assert!(json.contains("\"tree\":[\".\",\"├── src/\""));

        // Verify stats
        assert!(json.contains("\"fully_parsed\":{\"rust\":1}"));

        // Size check
        println!("Index size: {:.2} KB", index.size_kb());
        assert!(index.is_size_compliant(), "Index should be under 40KB limit");

        // Parse the JSON back to verify it's valid
        let parsed_json: serde_json::Value = serde_json::from_str(&json)
            .expect("Generated JSON should be valid");

        // Verify required fields exist
        assert!(parsed_json["at"].is_string());
        assert!(parsed_json["root"].is_string());
        assert!(parsed_json["f"].is_object());
        assert!(parsed_json["g"].is_array());
        assert!(parsed_json["stats"].is_object());
    }

    #[test]
    fn test_python_format_compatibility() {
        // Test that our JSON matches the exact format expected by Python
        let rust_code = r#"
/// Simple test function
pub fn test_function(param: &str) -> Result<String, std::io::Error> {
    Ok(param.to_string())
}
"#;

        let parser = RustParser::new().unwrap();
        let mut parsed_file = parser.parse(rust_code).unwrap();
        parsed_file.path = PathBuf::from("test.rs");

        let mut index = ProjectIndex::new(".");
        index.add_file(parsed_file);

        let json = index.to_json().unwrap();

        // Verify Python-compatible dense format
        // Should have: "test.rs":["r",["test_function:LINE:SIGNATURE:CALLS:DOC"]]
        assert!(json.contains("\"test.rs\":[\"r\",[\"test_function:"));

        // Verify signature compression (line number might vary)
        assert!(json.contains("test_function:") && json.contains(":pub fn test_function(param:&str)>Result<String,std::io::Error>::"));

        // Verify no extra whitespace in JSON
        assert!(!json.contains("  "));  // No double spaces
        assert!(!json.contains(", "));  // No space after commas
        assert!(!json.contains(": "));  // No space after colons (except in content)
    }

    #[test]
    fn test_complex_class_with_methods() {
        let rust_code = r#"
/// A calculator struct
pub struct Calculator {
    pub value: f64,
}

impl Calculator {
    /// Create new calculator
    pub fn new() -> Self {
        Self { value: 0.0 }
    }

    /// Add a value
    pub fn add(&mut self, x: f64) -> &mut Self {
        self.value += x;
        self
    }

    /// Get current value
    pub fn get_value(&self) -> f64 {
        self.value
    }

    /// Reset to zero
    pub fn reset(&mut self) {
        self.value = 0.0;
    }
}
"#;

        let parser = RustParser::new().unwrap();
        let mut parsed_file = parser.parse(rust_code).unwrap();
        parsed_file.path = PathBuf::from("calc.rs");

        let mut index = ProjectIndex::new(".");
        index.add_file(parsed_file);

        let json = index.to_json().unwrap();
        println!("Calculator JSON: {}", json);

        // Should find the Calculator struct
        assert!(json.contains("\"Calculator\""));

        // Should find all the impl methods
        assert!(json.contains("\"new:"));
        assert!(json.contains("\"add:"));
        assert!(json.contains("\"get_value:"));
        assert!(json.contains("\"reset:"));

        // Verify class structure: "Calculator":["LINE",["method1","method2",...]]
        assert!(json.contains("\"Calculator\":[\""));
    }

    #[test]
    fn test_empty_file_handling() {
        let rust_code = r#"
// Just comments and imports
use std::collections::HashMap;

// Nothing else here
"#;

        let parser = RustParser::new().unwrap();
        let mut parsed_file = parser.parse(rust_code).unwrap();
        parsed_file.path = PathBuf::from("empty.rs");

        let mut index = ProjectIndex::new(".");
        index.add_file(parsed_file);

        let json = index.to_json().unwrap();

        // Should still include the file but with minimal content
        assert!(json.contains("\"empty.rs\""));
        assert!(json.contains("\"r\""));  // Language code

        // Should be in listed_only stats, not fully_parsed
        assert!(json.contains("\"listed_only\":{\"rust\":1}"));
        assert!(json.contains("\"fully_parsed\":{}"));
    }

    #[test]
    fn test_size_limits_and_compression() {
        // Create a large index with many functions to test size handling
        let mut index = ProjectIndex::new("large_project");

        // Add many files to test size limits
        for i in 0..50 {
            let rust_code = format!(r#"
/// Function number {}
pub fn function_{}(param: i32) -> String {{
    format!("Function {{}} called with {{}}", {}, param)
}}

/// Another function {}
pub fn another_function_{}() -> Vec<i32> {{
    vec![{}, {}, {}]
}}
"#, i, i, i, i, i, i, i + 1, i + 2);

            let parser = RustParser::new().unwrap();
            let mut parsed_file = parser.parse(&rust_code).unwrap();
            parsed_file.path = PathBuf::from(format!("src/module_{}.rs", i));

            index.add_file(parsed_file);
        }

        let json = index.to_json().unwrap();
        println!("Large index size: {:.2} KB", index.size_kb());

        // Should still be under size limits
        assert!(index.is_size_compliant(), "Even large index should be under 40KB");

        // Should have many files
        assert!(json.contains("\"total_files\":50"));

        // Should have compressed signatures
        assert!(json.contains("->") == false);  // Arrows should be compressed to >
        assert!(json.contains(", ") == false);  // Spaces should be compressed
    }
}