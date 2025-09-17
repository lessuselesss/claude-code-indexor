//! Tree-sitter query strings for extracting code elements

// Rust Queries (simplified)
pub const RUST_FUNCTIONS: &str = r#"
(function_item
  name: (identifier) @function.name
  parameters: (parameters) @function.params
  body: (block) @function.body) @function.definition
"#;

pub const RUST_STRUCTS: &str = r#"
(struct_item
  name: (type_identifier) @struct.name) @struct.definition
"#;

pub const RUST_IMPORTS: &str = r#"
(use_declaration) @import
"#;

pub const RUST_EXPORTS: &str = r#"
(function_item
  name: (identifier) @export.name) @export.function
"#;

// Python Queries (simplified)
pub const PYTHON_FUNCTIONS: &str = r#"
(function_definition
  name: (identifier) @function.name) @function.definition
"#;

pub const PYTHON_CLASSES: &str = r#"
(class_definition
  name: (identifier) @class.name) @class.definition
"#;

pub const PYTHON_IMPORTS: &str = r#"
(import_statement) @import
"#;

pub const PYTHON_EXPORTS: &str = r#"
(function_definition
  name: (identifier) @export.function) @export.function_def
"#;

// TypeScript Queries (simplified)
pub const TYPESCRIPT_FUNCTIONS: &str = r#"
(function_declaration
  name: (identifier) @function.name) @function.definition
"#;

pub const TYPESCRIPT_CLASSES: &str = r#"
(class_declaration
  name: (type_identifier) @class.name) @class.definition
"#;

pub const TYPESCRIPT_IMPORTS: &str = r#"
(import_statement) @import
"#;

pub const TYPESCRIPT_EXPORTS: &str = r#"
(export_statement) @export
"#;

// JavaScript Queries (pure JavaScript grammar - simplified)
pub const JAVASCRIPT_FUNCTIONS: &str = r#"
(function_declaration
  name: (identifier) @function.name) @function.definition
"#;

pub const JAVASCRIPT_CLASSES: &str = r#"
(class_declaration
  name: (identifier) @class.name) @class.definition
"#;

pub const JAVASCRIPT_IMPORTS: &str = r#"
(import_statement) @import
"#;

pub const JAVASCRIPT_EXPORTS: &str = r#"
(export_statement) @export
"#;

// Go Queries (simplified)
pub const GO_FUNCTIONS: &str = r#"
(function_declaration
  name: (identifier) @function.name) @function.definition
"#;

pub const GO_STRUCTS: &str = r#"
(type_declaration
  (type_spec
    name: (type_identifier) @struct.name)) @struct.definition
"#;

pub const GO_IMPORTS: &str = r#"
(import_declaration) @import
"#;

pub const GO_EXPORTS: &str = r#"
(function_declaration
  name: (identifier) @export.function) @export.function_declaration
"#;