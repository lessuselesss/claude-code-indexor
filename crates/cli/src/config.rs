use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use anyhow::Result;

/// Configuration for the Claude Index CLI
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Default output file name
    pub output_file: String,

    /// Default debounce delay for file watching (milliseconds)
    pub debounce_ms: u64,

    /// File extensions to include in indexing
    pub include_extensions: Vec<String>,

    /// Paths to ignore during indexing
    pub ignore_paths: Vec<String>,

    /// Maximum batch size for parallel processing
    pub max_batch_size: usize,

    /// Enable verbose output by default
    pub verbose: bool,

    /// Pretty print JSON output by default
    pub pretty_json: bool,

    /// Skip size validation warnings
    pub skip_size_check: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            output_file: "PROJECT_INDEX.json".to_string(),
            debounce_ms: 500,
            include_extensions: vec![
                "rs".to_string(),
                "py".to_string(),
                "js".to_string(),
                "ts".to_string(),
                "tsx".to_string(),
                "jsx".to_string(),
                "go".to_string(),
                "java".to_string(),
                "c".to_string(),
                "cpp".to_string(),
                "h".to_string(),
                "hpp".to_string(),
            ],
            ignore_paths: vec![
                "target".to_string(),
                "node_modules".to_string(),
                ".git".to_string(),
                "__pycache__".to_string(),
                "dist".to_string(),
                "build".to_string(),
                ".next".to_string(),
                "coverage".to_string(),
                ".vscode".to_string(),
                ".idea".to_string(),
                "vendor".to_string(),
            ],
            max_batch_size: 100,
            verbose: false,
            pretty_json: false,
            skip_size_check: false,
        }
    }
}

impl Config {
    /// Load configuration from file, creating default if it doesn't exist
    pub fn load() -> Result<Self> {
        let config_path = Self::config_file_path()?;

        if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)?;
            let config: Config = serde_json::from_str(&content)?;
            Ok(config)
        } else {
            // Create default config and save it
            let config = Config::default();
            config.save()?;
            Ok(config)
        }
    }

    /// Save configuration to file
    pub fn save(&self) -> Result<()> {
        let config_path = Self::config_file_path()?;

        // Ensure config directory exists
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(&config_path, content)?;

        Ok(())
    }

    /// Get the path to the configuration file
    pub fn config_file_path() -> Result<PathBuf> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not determine config directory"))?;

        Ok(config_dir.join("claude-index").join("config.json"))
    }

    /// Get the path to the global config directory
    pub fn config_dir() -> Result<PathBuf> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not determine config directory"))?;

        Ok(config_dir.join("claude-index"))
    }

    /// Check if path should be ignored
    pub fn should_ignore(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy();

        self.ignore_paths.iter().any(|ignore| {
            path_str.contains(ignore) ||
            path.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name == ignore)
                .unwrap_or(false)
        })
    }

    /// Check if file extension should be processed
    pub fn should_process_extension(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| self.include_extensions.contains(&ext.to_lowercase()))
            .unwrap_or(false)
    }

    /// Merge with command-line overrides
    pub fn merge_with_args(&mut self,
                          output: Option<&str>,
                          verbose: bool,
                          pretty: bool,
                          skip_size_check: bool) {
        if let Some(output) = output {
            self.output_file = output.to_string();
        }
        if verbose {
            self.verbose = true;
        }
        if pretty {
            self.pretty_json = true;
        }
        if skip_size_check {
            self.skip_size_check = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.output_file, "PROJECT_INDEX.json");
        assert_eq!(config.debounce_ms, 500);
        assert!(!config.verbose);
        assert!(!config.pretty_json);
    }

    #[test]
    fn test_should_ignore() {
        let config = Config::default();

        assert!(config.should_ignore(Path::new("target/debug/main")));
        assert!(config.should_ignore(Path::new("node_modules/package")));
        assert!(config.should_ignore(Path::new(".git/config")));
        assert!(!config.should_ignore(Path::new("src/main.rs")));
    }

    #[test]
    fn test_should_process_extension() {
        let config = Config::default();

        assert!(config.should_process_extension(Path::new("main.rs")));
        assert!(config.should_process_extension(Path::new("script.py")));
        assert!(config.should_process_extension(Path::new("app.js")));
        assert!(!config.should_process_extension(Path::new("image.png")));
        assert!(!config.should_process_extension(Path::new("README.md")));
    }

    #[test]
    fn test_merge_with_args() {
        let mut config = Config::default();

        config.merge_with_args(
            Some("custom.json"),
            true,
            true,
            true
        );

        assert_eq!(config.output_file, "custom.json");
        assert!(config.verbose);
        assert!(config.pretty_json);
        assert!(config.skip_size_check);
    }
}