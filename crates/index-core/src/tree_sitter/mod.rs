//! Safe tree-sitter wrapper for parsing source code

use std::time::Duration;
use tree_sitter::{Language, Parser, Tree, Query, QueryCursor};
use crate::parser::{ParseError, Language as LangEnum};

pub mod queries;

/// Safe wrapper for tree-sitter parser with timeout protection
pub struct TreeSitterParser {
    parser: Parser,
    language: Language,
    queries: CompiledQueries,
    timeout: Duration,
}

/// Compiled tree-sitter queries for extracting code elements
pub struct CompiledQueries {
    pub functions: Query,
    pub classes: Query,
    pub imports: Query,
    pub exports: Query,
}

impl TreeSitterParser {
    /// Create a new tree-sitter parser for the specified language
    pub fn new(lang: LangEnum) -> Result<Self, ParseError> {
        let mut parser = Parser::new();
        let (language, queries) = match lang {
            LangEnum::Rust => {
                let language = tree_sitter_rust::language();
                parser.set_language(language).map_err(|e| {
                    ParseError::UnsupportedFeature(format!("Failed to set Rust language: {}", e))
                })?;
                let queries = CompiledQueries::for_rust(language)?;
                (language, queries)
            }
            LangEnum::Python => {
                let language = tree_sitter_python::language();
                parser.set_language(language).map_err(|e| {
                    ParseError::UnsupportedFeature(format!("Failed to set Python language: {}", e))
                })?;
                let queries = CompiledQueries::for_python(language)?;
                (language, queries)
            }
            LangEnum::TypeScript => {
                let language = tree_sitter_typescript::language_typescript();
                parser.set_language(language).map_err(|e| {
                    ParseError::UnsupportedFeature(format!("Failed to set TypeScript language: {}", e))
                })?;
                let queries = CompiledQueries::for_typescript(language)?;
                (language, queries)
            }
            LangEnum::JavaScript => {
                let language = tree_sitter_javascript::language();
                parser.set_language(language).map_err(|e| {
                    ParseError::UnsupportedFeature(format!("Failed to set JavaScript language: {}", e))
                })?;
                let queries = CompiledQueries::for_javascript(language)?;
                (language, queries)
            }
            LangEnum::Go => {
                let language = tree_sitter_go::language();
                parser.set_language(language).map_err(|e| {
                    ParseError::UnsupportedFeature(format!("Failed to set Go language: {}", e))
                })?;
                let queries = CompiledQueries::for_go(language)?;
                (language, queries)
            }
            LangEnum::Other(name) => {
                return Err(ParseError::UnsupportedFeature(format!("Unsupported language: {}", name)));
            }
        };

        Ok(Self {
            parser,
            language,
            queries,
            timeout: Duration::from_secs(10), // 10 second timeout
        })
    }

    /// Parse content safely with timeout protection and UTF-8 validation
    pub fn parse_safe(&mut self, content: &str) -> Result<Tree, ParseError> {
        // Validate UTF-8
        if !content.is_valid_utf8() {
            return Err(ParseError::SyntaxError {
                line: 0,
                message: "Content is not valid UTF-8".to_string(),
            });
        }

        // Check file size (limit to 10MB)
        const MAX_FILE_SIZE: usize = 10 * 1024 * 1024;
        if content.len() > MAX_FILE_SIZE {
            return Err(ParseError::FileTooLarge(content.len()));
        }

        // Set timeout
        self.parser.set_timeout_micros(self.timeout.as_micros() as u64);

        // Parse the content
        match self.parser.parse(content, None) {
            Some(tree) => Ok(tree),
            None => Err(ParseError::SyntaxError {
                line: 0,
                message: "Failed to parse content - syntax error or timeout".to_string(),
            })
        }
    }

    /// Get the compiled queries for this parser
    pub fn queries(&self) -> &CompiledQueries {
        &self.queries
    }

    /// Execute a query on the parsed tree
    pub fn execute_query(&self, tree: &Tree, _query: &Query) -> QueryCursor {
        let mut cursor = QueryCursor::new();
        cursor.set_byte_range(0..tree.root_node().end_byte());
        cursor
    }
}

impl CompiledQueries {
    /// Create compiled queries for Rust
    fn for_rust(language: Language) -> Result<Self, ParseError> {
        Ok(Self {
            functions: Query::new(language, queries::RUST_FUNCTIONS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Rust function query: {}", e)))?,
            classes: Query::new(language, queries::RUST_STRUCTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Rust struct query: {}", e)))?,
            imports: Query::new(language, queries::RUST_IMPORTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Rust import query: {}", e)))?,
            exports: Query::new(language, queries::RUST_EXPORTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Rust export query: {}", e)))?,
        })
    }

    /// Create compiled queries for Python
    fn for_python(language: Language) -> Result<Self, ParseError> {
        Ok(Self {
            functions: Query::new(language, queries::PYTHON_FUNCTIONS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Python function query: {}", e)))?,
            classes: Query::new(language, queries::PYTHON_CLASSES)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Python class query: {}", e)))?,
            imports: Query::new(language, queries::PYTHON_IMPORTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Python import query: {}", e)))?,
            exports: Query::new(language, queries::PYTHON_EXPORTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Python export query: {}", e)))?,
        })
    }

    /// Create compiled queries for TypeScript
    fn for_typescript(language: Language) -> Result<Self, ParseError> {
        Ok(Self {
            functions: Query::new(language, queries::TYPESCRIPT_FUNCTIONS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid TypeScript function query: {}", e)))?,
            classes: Query::new(language, queries::TYPESCRIPT_CLASSES)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid TypeScript class query: {}", e)))?,
            imports: Query::new(language, queries::TYPESCRIPT_IMPORTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid TypeScript import query: {}", e)))?,
            exports: Query::new(language, queries::TYPESCRIPT_EXPORTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid TypeScript export query: {}", e)))?,
        })
    }

    /// Create compiled queries for JavaScript
    fn for_javascript(language: Language) -> Result<Self, ParseError> {
        Ok(Self {
            functions: Query::new(language, queries::JAVASCRIPT_FUNCTIONS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid JavaScript function query: {}", e)))?,
            classes: Query::new(language, queries::JAVASCRIPT_CLASSES)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid JavaScript class query: {}", e)))?,
            imports: Query::new(language, queries::JAVASCRIPT_IMPORTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid JavaScript import query: {}", e)))?,
            exports: Query::new(language, queries::JAVASCRIPT_EXPORTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid JavaScript export query: {}", e)))?,
        })
    }

    /// Create compiled queries for Go
    fn for_go(language: Language) -> Result<Self, ParseError> {
        Ok(Self {
            functions: Query::new(language, queries::GO_FUNCTIONS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Go function query: {}", e)))?,
            classes: Query::new(language, queries::GO_STRUCTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Go struct query: {}", e)))?,
            imports: Query::new(language, queries::GO_IMPORTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Go import query: {}", e)))?,
            exports: Query::new(language, queries::GO_EXPORTS)
                .map_err(|e| ParseError::UnsupportedFeature(format!("Invalid Go export query: {}", e)))?,
        })
    }
}

/// Extension trait for checking UTF-8 validity
trait Utf8Ext {
    fn is_valid_utf8(&self) -> bool;
}

impl Utf8Ext for str {
    fn is_valid_utf8(&self) -> bool {
        true // str is always valid UTF-8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parser_creation() {
        let parser = TreeSitterParser::new(LangEnum::Rust);
        assert!(parser.is_ok());
    }

    #[test]
    fn test_parse_simple_rust() {
        let mut parser = TreeSitterParser::new(LangEnum::Rust).unwrap();
        let code = "fn main() { println!(\"Hello, world!\"); }";
        let result = parser.parse_safe(code);
        assert!(result.is_ok());
    }

    #[test]
    fn test_file_too_large() {
        let mut parser = TreeSitterParser::new(LangEnum::Rust).unwrap();
        let large_content = "a".repeat(11 * 1024 * 1024); // 11MB
        let result = parser.parse_safe(&large_content);
        assert!(matches!(result, Err(ParseError::FileTooLarge(_))));
    }
}