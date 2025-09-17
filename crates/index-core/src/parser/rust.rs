//! Rust language parser implementation

use std::path::PathBuf;
use tree_sitter::{Node, QueryCursor};
use crate::parser::{
    LanguageParser, ParsedFile, FunctionInfo, ClassInfo, ImportInfo, ExportInfo,
    ExportKind, Language, ParseError, Signature, CallGraph
};
use crate::tree_sitter::TreeSitterParser;

/// Rust language parser using tree-sitter
pub struct RustParser {
    tree_sitter: TreeSitterParser,
}

impl RustParser {
    /// Create a new Rust parser
    pub fn new() -> Result<Self, ParseError> {
        let tree_sitter = TreeSitterParser::new(Language::Rust)?;
        Ok(Self { tree_sitter })
    }

    /// Extract function information from a tree-sitter node
    fn extract_function_info(&self, node: &Node, source: &str) -> Option<FunctionInfo> {
        let name = self.find_child_by_kind(node, "identifier")?;
        let name_text = self.node_text(name, source);

        // Find function signature
        let signature = self.build_function_signature(node, source);

        // Extract doc comment (looking for comment nodes before the function)
        let doc_comment = self.extract_doc_comment(node, source);

        // Calculate complexity (simple heuristic: count nested blocks)
        let complexity = self.calculate_complexity(node);

        Some(FunctionInfo {
            name: name_text,
            line_start: node.start_position().row + 1,
            line_end: node.end_position().row + 1,
            signature,
            doc_comment,
            complexity,
        })
    }

    /// Extract struct/enum information (treated as "classes" for compatibility)
    fn extract_class_info(&self, node: &Node, source: &str) -> Option<ClassInfo> {
        let name_node = self.find_child_by_kind(node, "type_identifier")?;
        let name = self.node_text(name_node, source);

        // For structs, find methods in impl blocks (this is simplified)
        let methods = Vec::new(); // TODO: Find associated impl blocks
        let fields = self.extract_struct_fields(node, source);

        Some(ClassInfo {
            name,
            line_start: node.start_position().row + 1,
            line_end: node.end_position().row + 1,
            methods,
            fields,
        })
    }

    /// Extract import information from use declarations
    fn extract_import_info(&self, node: &Node, source: &str) -> Option<ImportInfo> {
        // Simplified: extract the full use declaration text
        let module = self.node_text(*node, source);

        Some(ImportInfo {
            module,
            items: Vec::new(), // TODO: Parse specific imported items
            alias: None,       // TODO: Parse aliases
        })
    }

    /// Extract export information (public items)
    fn extract_export_info(&self, node: &Node, source: &str) -> Option<ExportInfo> {
        // Look for visibility modifier
        if !self.has_pub_visibility(node) {
            return None;
        }

        let name_node = if let Some(identifier) = self.find_child_by_kind(node, "identifier") {
            identifier
        } else if let Some(type_id) = self.find_child_by_kind(node, "type_identifier") {
            type_id
        } else {
            return None;
        };

        let name = self.node_text(name_node, source);
        let kind = match node.kind() {
            "function_item" => ExportKind::Function,
            "struct_item" | "enum_item" => ExportKind::Class,
            "mod_item" => ExportKind::Module,
            _ => ExportKind::Variable,
        };

        Some(ExportInfo { name, kind })
    }

    /// Helper: Find child node by kind
    fn find_child_by_kind<'a>(&self, node: &Node<'a>, kind: &str) -> Option<Node<'a>> {
        let mut cursor = node.walk();
        cursor.goto_first_child();

        loop {
            if cursor.node().kind() == kind {
                return Some(cursor.node());
            }
            if !cursor.goto_next_sibling() {
                break;
            }
        }
        None
    }

    /// Helper: Get text content of a node
    fn node_text(&self, node: Node, source: &str) -> String {
        source[node.byte_range()].to_string()
    }

    /// Build function signature from function node
    fn build_function_signature(&self, node: &Node, source: &str) -> String {
        // Get the text from start until the opening brace
        let start = node.start_byte();
        let mut end = node.end_byte();

        // Find the opening brace and cut off there
        if let Some(body) = self.find_child_by_kind(node, "block") {
            end = body.start_byte();
        }

        let sig = &source[start..end];
        sig.trim_end_matches('{').trim().to_string()
    }

    /// Extract documentation comment before a node
    fn extract_doc_comment(&self, _node: &Node, _source: &str) -> Option<String> {
        // TODO: Look for comment nodes with /// or /** */ patterns before this node
        None
    }

    /// Calculate cyclomatic complexity (simplified)
    fn calculate_complexity(&self, node: &Node) -> usize {
        let mut complexity = 1; // Base complexity

        // Count control flow keywords
        let mut cursor = node.walk();
        self.walk_and_count_complexity(&mut cursor, &mut complexity);

        complexity
    }

    /// Recursively count complexity-adding constructs
    fn walk_and_count_complexity(&self, cursor: &mut tree_sitter::TreeCursor, complexity: &mut usize) {
        match cursor.node().kind() {
            "if_expression" | "match_expression" | "while_expression" |
            "for_expression" | "loop_expression" => {
                *complexity += 1;
            }
            _ => {}
        }

        if cursor.goto_first_child() {
            loop {
                self.walk_and_count_complexity(cursor, complexity);
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
            cursor.goto_parent();
        }
    }

    /// Extract struct field names
    fn extract_struct_fields(&self, node: &Node, source: &str) -> Vec<String> {
        let mut fields = Vec::new();

        if let Some(field_list) = self.find_child_by_kind(node, "field_declaration_list") {
            let mut cursor = field_list.walk();
            cursor.goto_first_child();

            loop {
                if cursor.node().kind() == "field_declaration" {
                    if let Some(field_name) = self.find_child_by_kind(&cursor.node(), "field_identifier") {
                        fields.push(self.node_text(field_name, source));
                    }
                }
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
        }

        fields
    }

    /// Check if node has pub visibility
    fn has_pub_visibility(&self, node: &Node) -> bool {
        self.find_child_by_kind(node, "visibility_modifier").is_some()
    }
}

impl LanguageParser for RustParser {
    fn parse(&self, content: &str) -> Result<ParsedFile, ParseError> {
        let mut parser = TreeSitterParser::new(Language::Rust)?;
        let tree = parser.parse_safe(content)?;
        let queries = parser.queries();

        let mut functions = Vec::new();
        let mut classes = Vec::new();
        let mut imports = Vec::new();
        let mut exports = Vec::new();

        // Extract functions (only public ones for exports, all for functions)
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&queries.functions, tree.root_node(), content.as_bytes());

        for query_match in matches {
            for capture in query_match.captures {
                if capture.index == 3 { // @function.definition (the whole function_item)
                    if let Some(func_info) = self.extract_function_info(&capture.node, content) {
                        functions.push(func_info);
                    }
                }
            }
        }

        // Extract structs/enums (as classes)
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&queries.classes, tree.root_node(), content.as_bytes());

        for query_match in matches {
            for capture in query_match.captures {
                // Check if this is the struct_item node (should be the last capture)
                if capture.node.kind() == "struct_item" {
                    if let Some(class_info) = self.extract_class_info(&capture.node, content) {
                        classes.push(class_info);
                    }
                }
            }
        }

        // Extract imports
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&queries.imports, tree.root_node(), content.as_bytes());

        for query_match in matches {
            for capture in query_match.captures {
                if let Some(import_info) = self.extract_import_info(&capture.node, content) {
                    imports.push(import_info);
                }
            }
        }

        // Extract exports
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&queries.exports, tree.root_node(), content.as_bytes());

        for query_match in matches {
            for capture in query_match.captures {
                // Check if this is a function_item node
                if capture.node.kind() == "function_item" {
                    if let Some(export_info) = self.extract_export_info(&capture.node, content) {
                        exports.push(export_info);
                    }
                }
            }
        }

        Ok(ParsedFile {
            path: PathBuf::from("unknown.rs"), // Will be set by caller
            language: Language::Rust,
            functions,
            classes,
            imports,
            exports,
        })
    }

    fn extract_signatures(&self) -> Vec<Signature> {
        // TODO: Extract function signatures from last parsed content
        Vec::new()
    }

    fn build_call_graph(&self) -> CallGraph {
        // TODO: Build call graph by analyzing function calls
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rust_parser_creation() {
        let parser = RustParser::new();
        assert!(parser.is_ok());
    }

    #[test]
    fn test_parse_simple_function() {
        let parser = RustParser::new().unwrap();
        let code = r#"
            /// Adds two numbers together
            pub fn add(a: i32, b: i32) -> i32 {
                a + b
            }
        "#;

        let result = parser.parse(code).unwrap();
        assert_eq!(result.functions.len(), 1);
        assert_eq!(result.functions[0].name, "add");
        assert!(result.functions[0].signature.contains("pub fn add"));
        assert_eq!(result.exports.len(), 1);
        assert_eq!(result.exports[0].name, "add");
    }

    #[test]
    fn test_parse_struct() {
        let parser = RustParser::new().unwrap();
        let code = r#"
            pub struct Point {
                x: f64,
                y: f64,
            }
        "#;

        let result = parser.parse(code).unwrap();
        assert_eq!(result.classes.len(), 1);
        assert_eq!(result.classes[0].name, "Point");
        assert_eq!(result.classes[0].fields.len(), 2);
        assert!(result.classes[0].fields.contains(&"x".to_string()));
        assert!(result.classes[0].fields.contains(&"y".to_string()));
    }

    #[test]
    fn test_parse_imports() {
        let parser = RustParser::new().unwrap();
        let code = r#"
            use std::collections::HashMap;
            use serde::{Serialize, Deserialize};
        "#;

        let result = parser.parse(code).unwrap();
        assert_eq!(result.imports.len(), 2);
    }

    #[test]
    fn test_complexity_calculation() {
        let parser = RustParser::new().unwrap();
        let code = r#"
            fn complex_function(x: i32) -> i32 {
                if x > 0 {
                    for i in 0..x {
                        if i % 2 == 0 {
                            return i;
                        }
                    }
                }
                0
            }
        "#;

        let result = parser.parse(code).unwrap();
        assert_eq!(result.functions.len(), 1);
        // Should have complexity > 1 due to if and for statements
        assert!(result.functions[0].complexity > 1);
    }

    #[test]
    fn test_parse_our_own_code() {
        let parser = RustParser::new().unwrap();

        // Test parsing this very file!
        let code = include_str!("rust.rs");
        let result = parser.parse(code).unwrap();

        // We should find several functions and structs
        assert!(result.functions.len() > 5, "Expected several functions, found {}", result.functions.len());
        assert!(result.classes.len() >= 1, "Expected at least RustParser struct, found {}", result.classes.len());

        // Check we found the RustParser struct
        assert!(result.classes.iter().any(|c| c.name == "RustParser"));

        // Check we found the new function
        assert!(result.functions.iter().any(|f| f.name == "new"));

        println!("Successfully parsed {} functions and {} structs from our own code!",
                 result.functions.len(), result.classes.len());
    }
}