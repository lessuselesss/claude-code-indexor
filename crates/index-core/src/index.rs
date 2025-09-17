//! Project index generation and JSON serialization

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use serde::{Serialize, Deserialize};
use crate::parser::{ParsedFile, FunctionInfo, ClassInfo, Language, ExportKind};

/// Project statistics for the index
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectStats {
    pub total_files: usize,
    pub total_directories: usize,
    pub fully_parsed: HashMap<String, usize>,
    pub listed_only: HashMap<String, usize>,
    pub markdown_files: usize,
}

/// Main project index structure compatible with Python format
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectIndex {
    /// Timestamp when indexed
    pub at: String,
    /// Project root path
    pub root: String,
    /// ASCII directory tree (max 20 lines)
    pub tree: Vec<String>,
    /// Project statistics
    pub stats: ProjectStats,
    /// Files in dense format: path -> [lang_code, functions, classes]
    pub f: HashMap<String, serde_json::Value>,
    /// Call graph edges: [caller, called]
    pub g: Vec<[String; 2]>,
    /// Documentation map: file -> headers
    pub d: HashMap<String, Vec<String>>,
    /// Dependency graph: module -> dependencies
    pub deps: HashMap<String, Vec<String>>,
    /// Directory purposes: dir -> purpose
    pub dir_purposes: HashMap<String, String>,
    /// Staleness timestamp
    pub staleness: i64,
}

impl ProjectIndex {
    /// Create a new project index
    pub fn new(root: impl AsRef<Path>) -> Self {
        let root_path = root.as_ref().to_string_lossy().to_string();
        // Match Python timestamp format (no timezone)
        let timestamp = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S.%f").to_string();
        let staleness = chrono::Utc::now().timestamp();

        Self {
            at: timestamp,
            root: root_path,
            tree: Vec::new(),
            stats: ProjectStats {
                total_files: 0,
                total_directories: 0,
                fully_parsed: HashMap::new(),
                listed_only: HashMap::new(),
                markdown_files: 0,
            },
            f: HashMap::new(),
            g: Vec::new(),
            d: HashMap::new(),
            deps: HashMap::new(),
            dir_purposes: HashMap::new(),
            staleness,
        }
    }

    /// Add a parsed file to the index
    pub fn add_file(&mut self, file: ParsedFile) {
        let path_str = self.normalize_path(&file.path);
        let lang_code = self.language_to_code(&file.language);

        // Convert functions to dense format
        let functions = if file.functions.is_empty() {
            serde_json::Value::Null
        } else {
            let func_strings: Vec<String> = file.functions
                .iter()
                .map(|f| self.function_to_string(f))
                .collect();
            serde_json::Value::Array(func_strings.into_iter().map(serde_json::Value::String).collect())
        };

        // Convert classes to dense format
        let classes = if file.classes.is_empty() {
            serde_json::Value::Null
        } else {
            let mut class_obj = serde_json::Map::new();
            for class in &file.classes {
                let methods: Vec<String> = class.methods
                    .iter()
                    .map(|m| self.function_to_string(m))
                    .collect();

                class_obj.insert(
                    class.name.clone(),
                    serde_json::Value::Array(vec![
                        serde_json::Value::String(class.line_start.to_string()),
                        serde_json::Value::Array(methods.into_iter().map(serde_json::Value::String).collect())
                    ])
                );
            }
            serde_json::Value::Object(class_obj)
        };

        // Create file entry: [lang_code, functions, classes]
        let mut file_entry = vec![
            serde_json::Value::String(lang_code),
        ];

        if !functions.is_null() {
            file_entry.push(functions);
        }
        if !classes.is_null() {
            file_entry.push(classes);
        }

        self.f.insert(path_str, serde_json::Value::Array(file_entry));

        // Update stats
        let lang_name = self.language_to_name(&file.language);
        if !file.functions.is_empty() || !file.classes.is_empty() {
            *self.stats.fully_parsed.entry(lang_name).or_insert(0) += 1;
        } else {
            *self.stats.listed_only.entry(lang_name).or_insert(0) += 1;
        }
        self.stats.total_files += 1;
    }

    /// Generate JSON string with Python-compatible format
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        // Use compact JSON format (no spaces)
        serde_json::to_string(self)
    }

    /// Generate pretty JSON for debugging
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Convert function to dense string format (Python-compatible)
    fn function_to_string(&self, func: &FunctionInfo) -> String {
        // Format: "NAME:LINE:SIGNATURE:CALLS:DOCSTRING"
        // Keep original signature format to match Python implementation
        let signature = &func.signature;
        let calls = ""; // TODO: Extract calls from function body
        let docstring = func.doc_comment
            .as_ref()
            .map(|s| self.truncate_docstring(s))
            .unwrap_or_default();

        format!("{}:{}:{}:{}:{}",
            func.name,
            func.line_start,
            signature,
            calls,
            docstring
        )
    }


    /// Truncate docstring to fit size constraints
    fn truncate_docstring(&self, docstring: &str) -> String {
        const MAX_DOCSTRING_LEN: usize = 80;
        if docstring.len() <= MAX_DOCSTRING_LEN {
            docstring.to_string()
        } else {
            let truncated = &docstring[..MAX_DOCSTRING_LEN.min(docstring.len())];
            if let Some(last_space) = truncated.rfind(' ') {
                format!("{}...", &truncated[..last_space])
            } else {
                format!("{}...", truncated)
            }
        }
    }

    /// Convert language enum to single character code
    fn language_to_code(&self, language: &Language) -> String {
        match language {
            Language::Python => "p".to_string(),
            Language::JavaScript => "j".to_string(),
            Language::TypeScript => "t".to_string(),
            Language::Rust => "r".to_string(),
            Language::Go => "g".to_string(),
            Language::Other(_) => "u".to_string(),
        }
    }

    /// Convert language enum to full name for stats
    fn language_to_name(&self, language: &Language) -> String {
        match language {
            Language::Python => "python".to_string(),
            Language::JavaScript => "javascript".to_string(),
            Language::TypeScript => "typescript".to_string(),
            Language::Rust => "rust".to_string(),
            Language::Go => "go".to_string(),
            Language::Other(name) => name.clone(),
        }
    }

    /// Normalize file path to relative forward-slash format
    fn normalize_path(&self, path: &Path) -> String {
        path.to_string_lossy()
            .replace('\\', "/")  // Windows path separator
            .trim_start_matches("./")  // Remove leading ./
            .to_string()
    }

    /// Set directory tree
    pub fn set_tree(&mut self, tree: Vec<String>) {
        // Limit to 20 lines as per Python implementation
        self.tree = tree.into_iter().take(20).collect();
    }

    /// Add call graph edge
    pub fn add_call_edge(&mut self, caller: String, called: String) {
        self.g.push([caller, called]);
    }

    /// Add documentation mapping
    pub fn add_documentation(&mut self, file: String, headers: Vec<String>) {
        self.d.insert(file, headers);
    }

    /// Estimate JSON size in bytes
    pub fn estimate_size(&self) -> usize {
        self.to_json().map(|s| s.len()).unwrap_or(0)
    }

    /// Check if size is within limits (35KB target, 40KB hard limit)
    pub fn is_size_compliant(&self) -> bool {
        self.estimate_size() <= 40 * 1024  // 40KB hard limit
    }

    /// Get size in KB for reporting
    pub fn size_kb(&self) -> f64 {
        self.estimate_size() as f64 / 1024.0
    }

    /// Remove a file from the index (for incremental updates)
    pub fn remove_file(&mut self, file_path: &Path) {
        let path_str = self.normalize_path(file_path);
        self.f.remove(&path_str);

        // Also remove from other maps if present
        self.d.remove(&path_str);
        self.deps.remove(&path_str);

        // Remove from call graph
        self.g.retain(|edge| edge[0] != path_str && edge[1] != path_str);

        // Update stats (approximate - we don't track per-file stats precisely)
        if self.stats.total_files > 0 {
            self.stats.total_files -= 1;
        }
    }

    /// Create a new empty index (for incremental loading)
    pub fn new_empty() -> Self {
        Self::new(".")
    }

    /// Update the timestamp to current time
    pub fn update_timestamp(&mut self) {
        self.at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S.%f").to_string();
        self.staleness = chrono::Utc::now().timestamp();
    }

    /// Create ProjectIndex from JSON string
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{FunctionInfo, ClassInfo, ImportInfo, ExportInfo, ExportKind};

    #[test]
    fn test_project_index_creation() {
        let index = ProjectIndex::new("test_project");
        assert_eq!(index.root, "test_project");
        assert!(index.f.is_empty());
        assert!(index.g.is_empty());
    }

    #[test]
    fn test_add_simple_file() {
        let mut index = ProjectIndex::new(".");

        let parsed_file = ParsedFile {
            path: PathBuf::from("src/main.rs"),
            language: Language::Rust,
            functions: vec![
                FunctionInfo {
                    name: "main".to_string(),
                    line_start: 1,
                    line_end: 5,
                    signature: "fn main()".to_string(),
                    doc_comment: Some("Main function".to_string()),
                    complexity: 1,
                }
            ],
            classes: vec![],
            imports: vec![],
            exports: vec![],
        };

        index.add_file(parsed_file);

        assert_eq!(index.f.len(), 1);
        assert!(index.f.contains_key("src/main.rs"));
        assert_eq!(index.stats.total_files, 1);
    }

    #[test]
    fn test_function_to_string_format() {
        let index = ProjectIndex::new(".");
        let func = FunctionInfo {
            name: "test_func".to_string(),
            line_start: 42,
            line_end: 50,
            signature: "pub fn test_func(a: i32) -> String".to_string(),
            doc_comment: Some("Test function for demonstration".to_string()),
            complexity: 2,
        };

        let result = index.function_to_string(&func);
        // Now matches Python format with uncompressed signature
        assert_eq!(result, "test_func:42:pub fn test_func(a: i32) -> String::Test function for demonstration");
    }


    #[test]
    fn test_json_serialization() {
        let mut index = ProjectIndex::new("test_project");

        let parsed_file = ParsedFile {
            path: PathBuf::from("test.rs"),
            language: Language::Rust,
            functions: vec![
                FunctionInfo {
                    name: "add".to_string(),
                    line_start: 5,
                    line_end: 7,
                    signature: "fn add(a: i32, b: i32) -> i32".to_string(),
                    doc_comment: None,
                    complexity: 1,
                }
            ],
            classes: vec![],
            imports: vec![],
            exports: vec![],
        };

        index.add_file(parsed_file);

        let json = index.to_json().unwrap();
        println!("Generated JSON: {}", json);

        assert!(json.contains("\"test.rs\""));
        assert!(json.contains("\"r\""));  // Rust language code

        // Debug: print the expected function format (now uncompressed)
        let expected_func = "add:5:fn add(a: i32, b: i32) -> i32::";
        println!("Expected function format: {}", expected_func);

        assert!(json.contains(expected_func));  // Function format
    }

    #[test]
    fn test_size_estimation() {
        let mut index = ProjectIndex::new(".");

        // Add a simple file
        let parsed_file = ParsedFile {
            path: PathBuf::from("small.rs"),
            language: Language::Rust,
            functions: vec![],
            classes: vec![],
            imports: vec![],
            exports: vec![],
        };

        index.add_file(parsed_file);

        let size = index.estimate_size();
        assert!(size > 0);
        assert!(index.is_size_compliant());  // Should be well under 40KB

        println!("Index size: {:.2} KB", index.size_kb());
    }
}