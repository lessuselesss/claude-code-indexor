//! TypeScript and JavaScript parser implementation

use crate::parser::{ParsedFile, FunctionInfo, ClassInfo, ImportInfo, Language, LanguageParser, ParseError, Signature, CallGraph};
use crate::tree_sitter::TreeSitterParser;
use tree_sitter::QueryCursor;

/// TypeScript parser using tree-sitter
pub struct TypeScriptParser;

impl TypeScriptParser {
    /// Create a new TypeScript parser
    pub fn new() -> Result<Self, ParseError> {
        Ok(Self)
    }
}

impl LanguageParser for TypeScriptParser {
    fn parse(&self, content: &str) -> Result<ParsedFile, ParseError> {
        let mut parser = TreeSitterParser::new(Language::TypeScript)?;
        let tree = parser.parse_safe(content)?;
        let queries = parser.queries();

        let mut functions = Vec::new();
        let mut classes = Vec::new();
        let mut imports = Vec::new();
        let mut exports = Vec::new();

        // Extract functions
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&queries.functions, tree.root_node(), content.as_bytes());

        for query_match in matches {
            for capture in query_match.captures {
                let capture_name = &queries.functions.capture_names()[capture.index as usize];
                if capture_name == "function.name" {
                    let name = capture.node.utf8_text(content.as_bytes())
                        .unwrap_or("<invalid>").to_string();
                    let line = capture.node.start_position().row + 1;

                    functions.push(FunctionInfo {
                        name,
                        line_start: line,
                        line_end: capture.node.end_position().row + 1,
                        signature: "function".to_string(), // TODO: Build proper signature
                        doc_comment: None,
                        complexity: 1,
                    });
                }
            }
        }

        // Extract classes
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&queries.classes, tree.root_node(), content.as_bytes());

        for query_match in matches {
            for capture in query_match.captures {
                let capture_name = &queries.classes.capture_names()[capture.index as usize];
                if capture_name == "class.name" {
                    let name = capture.node.utf8_text(content.as_bytes())
                        .unwrap_or("<invalid>").to_string();
                    let line = capture.node.start_position().row + 1;

                    classes.push(ClassInfo {
                        name,
                        line_start: line,
                        line_end: capture.node.end_position().row + 1,
                        methods: Vec::new(),
                        fields: Vec::new(),
                    });
                }
            }
        }

        // Extract imports
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&queries.imports, tree.root_node(), content.as_bytes());

        for query_match in matches {
            for capture in query_match.captures {
                let import_text = capture.node.utf8_text(content.as_bytes())
                    .unwrap_or("<invalid>");

                imports.push(ImportInfo {
                    module: import_text.to_string(),
                    items: Vec::new(),
                    alias: None,
                });
            }
        }

        Ok(ParsedFile {
            path: std::path::PathBuf::new(),
            language: Language::TypeScript,
            functions,
            classes,
            imports,
            exports,
        })
    }

    fn extract_signatures(&self) -> Vec<Signature> {
        Vec::new() // TODO: Implement signature extraction
    }

    fn build_call_graph(&self) -> CallGraph {
        Vec::new() // TODO: Implement call graph building
    }
}

/// JavaScript parser using tree-sitter
pub struct JavaScriptParser;

impl JavaScriptParser {
    /// Create a new JavaScript parser
    pub fn new() -> Result<Self, ParseError> {
        Ok(Self)
    }
}

impl LanguageParser for JavaScriptParser {
    fn parse(&self, content: &str) -> Result<ParsedFile, ParseError> {
        let mut parser = TreeSitterParser::new(Language::JavaScript)?;
        let tree = parser.parse_safe(content)?;
        let queries = parser.queries();

        let mut functions = Vec::new();
        let mut classes = Vec::new();
        let mut imports = Vec::new();
        let mut exports = Vec::new();

        // Extract functions
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&queries.functions, tree.root_node(), content.as_bytes());

        for query_match in matches {
            for capture in query_match.captures {
                let capture_name = &queries.functions.capture_names()[capture.index as usize];
                if capture_name == "function.name" {
                    let name = capture.node.utf8_text(content.as_bytes())
                        .unwrap_or("<invalid>").to_string();
                    let line = capture.node.start_position().row + 1;

                    functions.push(FunctionInfo {
                        name,
                        line_start: line,
                        line_end: capture.node.end_position().row + 1,
                        signature: "function".to_string(), // TODO: Build proper signature
                        doc_comment: None,
                        complexity: 1,
                    });
                }
            }
        }

        // Extract classes
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&queries.classes, tree.root_node(), content.as_bytes());

        for query_match in matches {
            for capture in query_match.captures {
                let capture_name = &queries.classes.capture_names()[capture.index as usize];
                if capture_name == "class.name" {
                    let name = capture.node.utf8_text(content.as_bytes())
                        .unwrap_or("<invalid>").to_string();
                    let line = capture.node.start_position().row + 1;

                    classes.push(ClassInfo {
                        name,
                        line_start: line,
                        line_end: capture.node.end_position().row + 1,
                        methods: Vec::new(),
                        fields: Vec::new(),
                    });
                }
            }
        }

        Ok(ParsedFile {
            path: std::path::PathBuf::new(),
            language: Language::JavaScript,
            functions,
            classes,
            imports,
            exports,
        })
    }

    fn extract_signatures(&self) -> Vec<Signature> {
        Vec::new() // TODO: Implement signature extraction
    }

    fn build_call_graph(&self) -> CallGraph {
        Vec::new() // TODO: Implement call graph building
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_typescript_function_parsing() {
        let typescript_code = r#"
function greet(name: string): string {
    return `Hello, ${name}!`;
}

const add = (a: number, b: number): number => {
    return a + b;
};

class Calculator {
    multiply(x: number, y: number): number {
        return x * y;
    }
}

interface User {
    id: number;
    name: string;
}
"#;

        let parser = TypeScriptParser::new().unwrap();
        let parsed = parser.parse(typescript_code).unwrap();

        assert_eq!(parsed.language, Language::TypeScript);
        // Basic smoke test - should parse without errors
        // Detailed parsing will depend on the tree-sitter query implementation
    }

    #[test]
    fn test_javascript_function_parsing() {
        let javascript_code = r#"
function greet(name) {
    return `Hello, ${name}!`;
}

const add = (a, b) => {
    return a + b;
};

class Calculator {
    multiply(x, y) {
        return x * y;
    }
}

const square = x => x * x;
"#;

        let parser = JavaScriptParser::new().unwrap();
        let parsed = parser.parse(javascript_code).unwrap();

        assert_eq!(parsed.language, Language::JavaScript);
        // Basic smoke test - should parse without errors
    }

    #[test]
    fn test_import_parsing() {
        let typescript_code = r#"
import { useState, useEffect } from 'react';
import * as fs from 'fs';
import path from 'path';

const { readFile } = require('fs');
"#;

        let parser = TypeScriptParser::new().unwrap();
        let parsed = parser.parse(typescript_code).unwrap();

        // Should parse imports (specific extraction depends on query implementation)
        // This is a basic smoke test
        assert_eq!(parsed.language, Language::TypeScript);
    }
}