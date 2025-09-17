//! CLAUDE.md file parser
//!
//! Parses CLAUDE.md configuration files to extract project-specific
//! instructions and configuration for Claude AI.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ParseError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("Invalid format: {0}")]
    InvalidFormat(String),
    #[error("Missing required section: {0}")]
    MissingSection(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaudeConfig {
    /// Project overview and context
    pub project_overview: Option<ProjectOverview>,
    /// Technology stack preferences
    pub tech_stack: Option<TechStack>,
    /// Development workflow rules
    pub workflows: Option<Workflows>,
    /// Communication standards
    pub communication: Option<Communication>,
    /// Custom instructions as raw text
    pub raw_instructions: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectOverview {
    pub about: Option<String>,
    pub structure_pattern: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TechStack {
    pub backend_languages: Vec<String>,
    pub scripting: Option<String>,
    pub web_framework: Option<String>,
    pub infrastructure: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflows {
    pub feature_implementation: Vec<String>,
    pub debugging_process: Vec<String>,
    pub lifecycle_commands: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Communication {
    pub response_format: Vec<String>,
    pub code_output_format: Vec<String>,
    pub error_handling: Vec<String>,
}

pub struct ClaudeConfigParser {
    section_regex: Regex,
    #[allow(dead_code)]
    code_block_regex: Regex,
}

impl ClaudeConfigParser {
    pub fn new() -> Self {
        Self {
            section_regex: Regex::new(r"^##\s+(.+)$").unwrap(),
            code_block_regex: Regex::new(r"```(?:\w+)?\n(.*?)\n```").unwrap(),
        }
    }

    pub fn parse_file(&self, file_path: &str) -> Result<ClaudeConfig, ParseError> {
        let content = std::fs::read_to_string(file_path)?;
        self.parse_content(&content)
    }

    pub fn parse_content(&self, content: &str) -> Result<ClaudeConfig, ParseError> {
        let sections = self.extract_sections(content);
        
        Ok(ClaudeConfig {
            project_overview: self.parse_project_overview(&sections),
            tech_stack: self.parse_tech_stack(&sections),
            workflows: self.parse_workflows(&sections),
            communication: self.parse_communication(&sections),
            raw_instructions: content.to_string(),
        })
    }

    fn extract_sections(&self, content: &str) -> HashMap<String, String> {
        let mut sections = HashMap::new();
        let mut current_section = String::new();
        let mut current_content = String::new();

        for line in content.lines() {
            if let Some(captures) = self.section_regex.captures(line) {
                if !current_section.is_empty() {
                    sections.insert(current_section.clone(), current_content.trim().to_string());
                }
                current_section = captures[1].to_string();
                current_content.clear();
            } else if !current_section.is_empty() {
                current_content.push_str(line);
                current_content.push('\n');
            }
        }

        if !current_section.is_empty() {
            sections.insert(current_section, current_content.trim().to_string());
        }

        sections
    }

    fn parse_project_overview(&self, sections: &HashMap<String, String>) -> Option<ProjectOverview> {
        let about = sections.get("About").map(|s| s.clone());
        let structure_pattern = sections.get("Project Structure Pattern")
            .or_else(|| sections.get("Project Structure"))
            .map(|s| s.clone());

        if about.is_some() || structure_pattern.is_some() {
            Some(ProjectOverview {
                about,
                structure_pattern,
            })
        } else {
            None
        }
    }

    fn parse_tech_stack(&self, sections: &HashMap<String, String>) -> Option<TechStack> {
        sections.get("Technology Stack").map(|content| {
            TechStack {
                backend_languages: self.extract_list_items(content, "Backend Languages"),
                scripting: self.extract_single_item(content, "Scripting"),
                web_framework: self.extract_single_item(content, "Web Framework"),
                infrastructure: self.extract_list_items(content, "Infrastructure"),
            }
        })
    }

    fn parse_workflows(&self, _sections: &HashMap<String, String>) -> Option<Workflows> {
        // Placeholder implementation
        None
    }

    fn parse_communication(&self, _sections: &HashMap<String, String>) -> Option<Communication> {
        // Placeholder implementation
        None
    }

    fn extract_list_items(&self, _content: &str, _prefix: &str) -> Vec<String> {
        // Simple implementation - could be enhanced
        Vec::new()
    }

    fn extract_single_item(&self, _content: &str, _prefix: &str) -> Option<String> {
        // Simple implementation - could be enhanced
        None
    }
}

impl Default for ClaudeConfigParser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parser_creation() {
        let parser = ClaudeConfigParser::new();
        assert!(parser.section_regex.is_match("## Test Section"));
    }

    #[test]
    fn test_parse_empty_content() {
        let parser = ClaudeConfigParser::new();
        let result = parser.parse_content("");
        assert!(result.is_ok());
        let config = result.unwrap();
        assert_eq!(config.raw_instructions, "");
    }

    #[test]
    fn test_extract_sections() {
        let parser = ClaudeConfigParser::new();
        let content = "## Section 1\nContent 1\n## Section 2\nContent 2";
        let sections = parser.extract_sections(content);
        assert_eq!(sections.len(), 2);
        assert!(sections.contains_key("Section 1"));
        assert!(sections.contains_key("Section 2"));
    }
}