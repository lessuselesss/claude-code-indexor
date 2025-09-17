//! Benchmarks for performance validation

#[cfg(test)]
mod benchmarks {
    use crate::parallel::ParallelProcessor;
    use tempfile::TempDir;
    use std::fs;
    use std::time::Instant;

    /// Test the target of 1000 files in <750ms
    #[test]
    fn benchmark_1000_files_target() {
        let temp_dir = TempDir::new().unwrap();
        let root = temp_dir.path();

        println!("Creating 1000 test files...");
        let start_creation = Instant::now();

        // Create 1000 small Rust files
        for i in 0..1000 {
            let content = format!(r#"
/// Function {}
pub fn function_{}() -> i32 {{
    {}
}}

pub struct Data{} {{
    pub value: i32,
}}

impl Data{} {{
    pub fn new() -> Self {{
        Self {{ value: {} }}
    }}
}}
"#, i, i, i, i, i, i);

            fs::write(root.join(format!("file_{:04}.rs", i)), content).unwrap();
        }

        let creation_time = start_creation.elapsed();
        println!("Created 1000 files in {:?}", creation_time);

        // Test with maximum optimization
        let processor = ParallelProcessor::new()
            .with_threads(num_cpus::get())  // Use all CPU cores
            .with_chunk_size(50);           // Smaller chunks for better parallelism

        println!("Starting performance test...");
        let start = Instant::now();
        let result = processor.process_project(root).unwrap();
        let duration = start.elapsed();

        println!("\n🎯 1000 FILES BENCHMARK RESULTS:");
        println!("  Total time: {:?}", duration);
        println!("  Files/second: {:.1}", result.metrics.files_per_second);

        result.metrics.print_report();

        // Check if we meet the target
        let target = std::time::Duration::from_millis(750);
        if duration <= target {
            println!("  ✅ TARGET ACHIEVED! ({:?} <= {:?})", duration, target);
        } else {
            let speedup_needed = duration.as_secs_f64() / target.as_secs_f64();
            println!("  ❌ Need {:.1}x speedup ({:?} vs {:?})", speedup_needed, duration, target);
        }

        // Validate correctness
        assert_eq!(result.metrics.total_files_discovered, 1000);
        assert_eq!(result.metrics.total_files_parsed, 1000);
        assert!(result.index.f.len() == 1000);

        // Each file should have functions and structs
        let total_functions: usize = result.index.f.values()
            .filter_map(|v| v.as_array())
            .filter_map(|arr| arr.get(1))
            .filter_map(|v| v.as_array())
            .map(|arr| arr.len())
            .sum();

        println!("  Total functions found: {}", total_functions);
        assert!(total_functions >= 1000); // At least one function per file
    }

    /// Benchmark against smaller targets for incremental validation
    #[test]
    fn benchmark_100_files_target() {
        let temp_dir = TempDir::new().unwrap();
        let root = temp_dir.path();

        // Create 100 files
        for i in 0..100 {
            let content = format!(r#"
pub fn test_{}() -> i32 {{ {} }}
pub struct Test{} {{ pub x: i32 }}
"#, i, i, i);
            fs::write(root.join(format!("test_{}.rs", i)), content).unwrap();
        }

        let processor = ParallelProcessor::new();

        let start = Instant::now();
        let result = processor.process_project(root).unwrap();
        let duration = start.elapsed();

        println!("\n🎯 100 FILES BENCHMARK:");
        println!("  Time: {:?}", duration);
        println!("  Files/second: {:.1}", result.metrics.files_per_second);

        // Target: 100 files should be much faster than 75ms (1000 files target / 10)
        let target = std::time::Duration::from_millis(75);
        if duration <= target {
            println!("  ✅ 100 files target achieved!");
        } else {
            println!("  ⚠️  100 files took {:?} (target: {:?})", duration, target);
        }
    }

    /// Test fast parsing path with truly simple files
    #[test]
    fn benchmark_1000_simple_files() {
        let temp_dir = TempDir::new().unwrap();
        let root = temp_dir.path();

        println!("Creating 1000 simple test files...");
        let start_creation = Instant::now();

        // Create 1000 very simple Rust files that should use fast parsing
        for i in 0..1000 {
            let content = format!(r#"
/// Simple function {}
pub fn simple_function_{}() -> i32 {{
    {}
}}

fn private_function_{}() {{
    println!("Hello {}")
}}
"#, i, i, i, i, i);

            fs::write(root.join(format!("simple_{:04}.rs", i)), content).unwrap();
        }

        let creation_time = start_creation.elapsed();
        println!("Created 1000 simple files in {:?}", creation_time);

        let processor = ParallelProcessor::new()
            .with_threads(num_cpus::get())
            .with_chunk_size(50);

        println!("Starting fast parsing performance test...");
        let start = Instant::now();
        let result = processor.process_project(root).unwrap();
        let duration = start.elapsed();

        println!("\n🚀 1000 SIMPLE FILES BENCHMARK RESULTS:");
        println!("  Total time: {:?}", duration);
        println!("  Files/second: {:.1}", result.metrics.files_per_second);

        result.metrics.print_report();

        // Check if we meet the target with simple files
        let target = std::time::Duration::from_millis(750);
        if duration <= target {
            println!("  ✅ SIMPLE FILES TARGET ACHIEVED! ({:?} <= {:?})", duration, target);
        } else {
            let speedup_needed = duration.as_secs_f64() / target.as_secs_f64();
            println!("  ⚠️  Simple files need {:.1}x speedup ({:?} vs {:?})", speedup_needed, duration, target);
        }

        // Validate correctness
        assert_eq!(result.metrics.total_files_discovered, 1000);
        assert_eq!(result.metrics.total_files_parsed, 1000);
        assert!(result.index.f.len() == 1000);
    }

    /// Test scaling characteristics
    #[test]
    fn benchmark_scaling() {
        let sizes = vec![10, 50, 100, 200, 500];

        println!("\n📊 SCALING BENCHMARK:");
        println!("Files | Time     | Files/sec | Linear?");
        println!("------|----------|-----------|--------");

        let mut baseline_rate = None;

        for size in sizes {
            let temp_dir = TempDir::new().unwrap();
            let root = temp_dir.path();

            // Create files
            for i in 0..size {
                let content = format!("pub fn func_{}() -> i32 {{ {} }}", i, i);
                fs::write(root.join(format!("f_{}.rs", i)), content).unwrap();
            }

            let processor = ParallelProcessor::new();

            let start = Instant::now();
            let result = processor.process_project(root).unwrap();
            let duration = start.elapsed();

            let rate = result.metrics.files_per_second;

            let scaling = if let Some(baseline) = baseline_rate {
                let expected_linear = baseline;
                let actual = rate;
                let ratio = actual / expected_linear;
                format!("{:.2}x", ratio)
            } else {
                baseline_rate = Some(rate);
                "baseline".to_string()
            };

            println!("{:5} | {:8.0?} | {:9.1} | {}",
                     size, duration, rate, scaling);
        }
    }

    /// Test caching performance by running the same project twice
    #[test]
    fn benchmark_caching_performance() {
        let temp_dir = TempDir::new().unwrap();
        let root = temp_dir.path();

        println!("Creating 500 test files for caching test...");

        // Create a mix of simple and complex files
        for i in 0..500 {
            let content = if i % 3 == 0 {
                // Complex files (1/3)
                format!(r#"
/// Complex function {}
pub fn complex_function_{}() -> i32 {{
    {}
}}

pub struct Data{} {{
    pub value: i32,
}}

impl Data{} {{
    pub fn new() -> Self {{
        Self {{ value: {} }}
    }}

    pub fn process(&self) -> i32 {{
        match self.value {{
            0 => 1,
            n => n * 2,
        }}
    }}
}}
"#, i, i, i, i, i, i)
            } else {
                // Simple files (2/3)
                format!(r#"
/// Simple function {}
pub fn simple_function_{}() -> i32 {{
    {}
}}

fn private_helper_{}() -> String {{
    format!("Value: {{}}", {})
}}
"#, i, i, i, i, i)
            };

            fs::write(root.join(format!("cached_{:04}.rs", i)), content).unwrap();
        }

        let processor = ParallelProcessor::new()
            .with_threads(num_cpus::get())
            .with_chunk_size(50);

        // First run - populate cache
        println!("First run (cold cache):");
        let start1 = Instant::now();
        let result1 = processor.process_project(root).unwrap();
        let duration1 = start1.elapsed();

        println!("  Time: {:?}", duration1);
        println!("  Files/second: {:.1}", result1.metrics.files_per_second);

        // Second run - should use cache
        println!("\nSecond run (warm cache):");
        let start2 = Instant::now();
        let result2 = processor.process_project(root).unwrap();
        let duration2 = start2.elapsed();

        println!("  Time: {:?}", duration2);
        println!("  Files/second: {:.1}", result2.metrics.files_per_second);

        // Calculate speedup from caching
        let speedup = duration1.as_secs_f64() / duration2.as_secs_f64();
        println!("\n🚀 CACHING RESULTS:");
        println!("  Cold cache: {:?} ({:.1} files/sec)", duration1, result1.metrics.files_per_second);
        println!("  Warm cache: {:?} ({:.1} files/sec)", duration2, result2.metrics.files_per_second);
        println!("  Cache speedup: {:.1}x faster", speedup);

        result2.metrics.print_report();

        // Validate that results are consistent
        assert_eq!(result1.metrics.total_files_parsed, result2.metrics.total_files_parsed);
        assert_eq!(result1.index.f.len(), result2.index.f.len());

        // Cache should provide at least 2x speedup for repeated parsing
        assert!(speedup >= 2.0, "Cache should provide at least 2x speedup, got {:.1}x", speedup);
    }

    /// Test multi-language support with Python and Rust
    #[test]
    fn benchmark_multi_language() {
        let temp_dir = TempDir::new().unwrap();
        let root = temp_dir.path();

        println!("Creating mixed Rust and Python files...");

        // Create 100 Rust files
        for i in 0..100 {
            let content = format!(r#"
/// Rust function {}
pub fn rust_function_{}() -> i32 {{
    {}
}}

pub struct RustStruct{} {{
    pub value: i32,
}}
"#, i, i, i, i);
            fs::write(root.join(format!("rust_{}.rs", i)), content).unwrap();
        }

        // Create 100 Python files
        for i in 0..100 {
            let content = format!(r#"
def python_function_{}():
    """Python function {}"""
    return {}

class PythonClass{}:
    def __init__(self):
        self.value = {}

    def method(self):
        return self.value
"#, i, i, i, i, i);
            fs::write(root.join(format!("python_{}.py", i)), content).unwrap();
        }

        let processor = ParallelProcessor::new()
            .with_threads(num_cpus::get());

        let start = Instant::now();
        let result = processor.process_project(root).unwrap();
        let duration = start.elapsed();

        println!("\n🌐 MULTI-LANGUAGE BENCHMARK:");
        println!("  Total files: {}", result.metrics.total_files_discovered);
        println!("  Files parsed: {}", result.metrics.total_files_parsed);
        println!("  Time: {:?}", duration);
        println!("  Files/second: {:.1}", result.metrics.files_per_second);

        // Count functions by language
        let rust_functions: usize = result.index.f.iter()
            .filter(|(path, _)| path.ends_with(".rs"))
            .map(|(_, functions)| {
                if let Some(array) = functions.as_array() {
                    if let Some(func_array) = array.get(1).and_then(|v| v.as_array()) {
                        func_array.len()
                    } else { 0 }
                } else { 0 }
            })
            .sum();

        let python_functions: usize = result.index.f.iter()
            .filter(|(path, _)| path.ends_with(".py"))
            .map(|(_, functions)| {
                if let Some(array) = functions.as_array() {
                    if let Some(func_array) = array.get(1).and_then(|v| v.as_array()) {
                        func_array.len()
                    } else { 0 }
                } else { 0 }
            })
            .sum();

        println!("  Rust functions found: {}", rust_functions);
        println!("  Python functions found: {}", python_functions);

        result.metrics.print_report();

        // Validate that we found functions in both languages
        assert_eq!(result.metrics.total_files_discovered, 200);
        assert_eq!(result.metrics.total_files_parsed, 200);
        assert!(rust_functions > 0, "Should find Rust functions");
        assert!(python_functions > 0, "Should find Python functions");
        assert!(result.metrics.files_per_second > 500.0, "Should be reasonably fast");
    }

    /// Test against real-world project structure
    #[test]
    fn benchmark_real_project() {
        // Test against our own codebase
        let root = std::env::current_dir().unwrap();

        let processor = ParallelProcessor::new()
            .with_max_file_size(1024 * 1024); // 1MB max for real files

        println!("\n🔍 REAL PROJECT BENCHMARK (our own codebase):");

        let start = Instant::now();
        let result = processor.process_project(&root).unwrap();
        let duration = start.elapsed();

        println!("  Project: {:?}", root);
        println!("  Files discovered: {}", result.metrics.total_files_discovered);
        println!("  Files parsed: {}", result.metrics.total_files_parsed);
        println!("  Parse errors: {}", result.metrics.total_parse_errors);
        println!("  Total time: {:?}", duration);
        println!("  Files/second: {:.1}", result.metrics.files_per_second);

        result.metrics.print_report();

        // Print some errors if any
        if !result.errors.is_empty() {
            println!("\n⚠️  Parse errors:");
            for (path, error) in result.errors.iter().take(5) {
                println!("    {}: {}", path.display(), error);
            }
            if result.errors.len() > 5 {
                println!("    ... and {} more errors", result.errors.len() - 5);
            }
        }

        // Real projects should still be reasonably fast
        assert!(result.metrics.files_per_second > 10.0, "Real projects should process at least 10 files/second");
    }
}