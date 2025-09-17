//! Claude Integration Crate
//!
//! This crate provides functionality for integrating with Claude AI,
//! including parsing CLAUDE.md files, generating context, and API integration.

pub mod api;
pub mod context;
pub mod parser;

#[cfg(test)]
mod tests {
    #[test]
    fn test_crate_compiles() {
        // Basic test to ensure crate structure is valid
        assert!(true);
    }

    #[test]
    fn test_parser_module_exists() {
        // This test verifies the parser module can be imported
        let _parser = crate::parser::ClaudeConfigParser::new();
        
        // Just test that we can reference the module
        assert!(true);
    }
}
