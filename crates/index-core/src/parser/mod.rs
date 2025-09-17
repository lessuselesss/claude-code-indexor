use std::path::PathBuf;

pub mod rust;
pub mod python;
pub mod typescript;

#[derive(Debug, Clone, thiserror::Error)]
pub enum ParseError {
    #[error("Syntax error at line {line}: {message}")]
    SyntaxError { line: usize, message: String },
    #[error("Unsupported language feature: {0}")]
    UnsupportedFeature(String),
    #[error("File too large: {0} bytes")]
    FileTooLarge(usize),
    #[error("Tree-sitter error: {0}")]
    TreeSitterError(String),
}

#[derive(Debug, Clone)]
pub struct ParsedFile {
    pub path: PathBuf,
    pub language: Language,
    pub functions: Vec<FunctionInfo>,
    pub classes: Vec<ClassInfo>,
    pub imports: Vec<ImportInfo>,
    pub exports: Vec<ExportInfo>,
}

#[derive(Debug, Clone)]
pub struct FunctionInfo {
    pub name: String,
    pub line_start: usize,
    pub line_end: usize,
    pub signature: String,
    pub doc_comment: Option<String>,
    pub complexity: usize,
}

#[derive(Debug, Clone)]
pub struct ClassInfo {
    pub name: String,
    pub line_start: usize,
    pub line_end: usize,
    pub methods: Vec<FunctionInfo>,
    pub fields: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ImportInfo {
    pub module: String,
    pub items: Vec<String>,
    pub alias: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ExportInfo {
    pub name: String,
    pub kind: ExportKind,
}

#[derive(Debug, Clone)]
pub enum ExportKind {
    Function,
    Class,
    Variable,
    Module,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Language {
    Rust,
    Python,
    TypeScript,
    JavaScript,
    Go,
    Other(String),
}

pub type Signature = String;
pub type CallGraph = Vec<(String, Vec<String>)>; // Simplified for now

/// Core trait that all language parsers must implement
pub trait LanguageParser: Send + Sync {
    fn parse(&self, content: &str) -> Result<ParsedFile, ParseError>;
    fn extract_signatures(&self) -> Vec<Signature>;
    fn build_call_graph(&self) -> CallGraph;
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_language_parser_trait_exists() {
        // This test should fail initially - we need to implement the LanguageParser trait
        use super::LanguageParser;
        
        // If this compiles, the trait exists
        fn _test_trait_exists<T: LanguageParser>(_parser: T) {}
    }

    #[test]
    fn test_language_parser_has_parse_method() {
        // This test should fail - we need to add a parse method to the trait
        use super::LanguageParser;
        
        fn _test_parse_method_exists<T: LanguageParser>(parser: &T) {
            // This should compile when parse method exists
            let _result = parser.parse("fn main() {}");
        }
    }
}