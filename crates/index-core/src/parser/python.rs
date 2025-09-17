//! Python parser implementation using tree-sitter

use crate::parser::{LanguageParser, ParsedFile, FunctionInfo, ClassInfo, ImportInfo, Language, ParseError, Signature, CallGraph};
use crate::tree_sitter::TreeSitterParser;
use tree_sitter::{Query, QueryCursor};

/// Python-specific parser
pub struct PythonParser {
    tree_sitter: TreeSitterParser,
}

impl PythonParser {
    /// Create a new Python parser
    pub fn new() -> Result<Self, ParseError> {
        Ok(Self {
            tree_sitter: TreeSitterParser::new(Language::Python)?,
        })
    }

    /// Parse function definitions from Python code
    fn parse_functions(&self, content: &str, tree: &tree_sitter::Tree) -> Result<Vec<FunctionInfo>, ParseError> {
        let mut functions = Vec::new();

        // Simple query for function definitions
        let query_text = "(function_definition name: (identifier) @name)";
        let query = Query::new(tree_sitter_python::language(), query_text)
            .map_err(|e| ParseError::SyntaxError {
                line: 0,
                message: format!("Invalid Python function query: {}", e)
            })?;

        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&query, tree.root_node(), content.as_bytes());

        for m in matches {
            for capture in m.captures {
                let node = capture.node;
                let start = node.start_position();
                let end = node.end_position();

                if let Ok(name) = node.utf8_text(content.as_bytes()) {
                    // Get the full function node (parent)
                    if let Some(func_node) = node.parent() {
                        let func_text = func_node.utf8_text(content.as_bytes()).unwrap_or("").trim();
                        let signature_end = func_text.find(':').unwrap_or(func_text.len());
                        let signature = func_text[..signature_end].replace('\n', " ");

                        functions.push(FunctionInfo {
                            name: name.to_string(),
                            line_start: start.row + 1,
                            line_end: end.row + 1,
                            signature,
                            doc_comment: None, // TODO: Extract docstrings
                            complexity: 1, // TODO: Calculate complexity
                        });
                    }
                }
            }
        }

        Ok(functions)
    }

    /// Parse class definitions from Python code
    fn parse_classes(&self, content: &str, tree: &tree_sitter::Tree) -> Result<Vec<ClassInfo>, ParseError> {
        let mut classes = Vec::new();

        // Simple query for class definitions
        let query_text = "(class_definition name: (identifier) @name)";
        let query = Query::new(tree_sitter_python::language(), query_text)
            .map_err(|e| ParseError::SyntaxError {
                line: 0,
                message: format!("Invalid Python class query: {}", e)
            })?;

        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&query, tree.root_node(), content.as_bytes());

        for m in matches {
            for capture in m.captures {
                let node = capture.node;
                let start = node.start_position();
                let end = node.end_position();

                if let Ok(name) = node.utf8_text(content.as_bytes()) {
                    classes.push(ClassInfo {
                        name: name.to_string(),
                        line_start: start.row + 1,
                        line_end: end.row + 1,
                        methods: Vec::new(), // TODO: Extract class methods
                        fields: Vec::new(),  // TODO: Extract class fields
                    });
                }
            }
        }

        Ok(classes)
    }

    /// Parse import statements from Python code
    fn parse_imports(&self, content: &str, tree: &tree_sitter::Tree) -> Result<Vec<ImportInfo>, ParseError> {
        let mut imports = Vec::new();

        // Query for import statements
        let query_text = r#"
            (import_statement name: (dotted_name) @module)
            (import_from_statement module_name: (dotted_name) @module)
        "#;

        let query = Query::new(tree_sitter_python::language(), query_text)
            .map_err(|e| ParseError::SyntaxError {
                line: 0,
                message: format!("Invalid Python import query: {}", e)
            })?;

        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&query, tree.root_node(), content.as_bytes());

        for m in matches {
            for capture in m.captures {
                let node = capture.node;

                if let Ok(module) = node.utf8_text(content.as_bytes()) {
                    imports.push(ImportInfo {
                        module: module.to_string(),
                        items: Vec::new(), // TODO: Extract specific imports
                        alias: None,       // TODO: Extract aliases
                    });
                }
            }
        }

        Ok(imports)
    }
}

impl LanguageParser for PythonParser {
    fn parse(&self, _content: &str) -> Result<ParsedFile, ParseError> {
        // TODO: Fix the mutable borrow issue with TreeSitterParser
        // For now, Python parsing is handled by FastParser in parallel.rs
        Err(ParseError::UnsupportedFeature("Python tree-sitter parsing not yet implemented".to_string()))
    }

    fn extract_signatures(&self) -> Vec<Signature> {
        // TODO: Implement signature extraction
        Vec::new()
    }

    fn build_call_graph(&self) -> CallGraph {
        // TODO: Implement call graph building
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // TODO: Fix Python parser API and re-enable these tests
    // Currently using fast parsing for Python files

    #[test]
    #[ignore] // Disabled until we fix the mutable borrow issue
    fn test_python_parser_creation() {
        let parser = PythonParser::new();
        assert!(parser.is_ok());
    }
}