use colored::Colorize;
use crate::config::Config;

#[derive(clap::Args)]
pub struct ConfigCommand {
    #[command(subcommand)]
    pub action: ConfigAction,
}

#[derive(clap::Subcommand)]
pub enum ConfigAction {
    /// Show current configuration
    Show,
    /// Set a configuration value
    Set {
        /// Configuration key to set
        key: String,
        /// Configuration value
        value: String,
    },
    /// Reset configuration to defaults
    Reset,
    /// Show configuration file path
    Path,
}

impl ConfigCommand {
    pub async fn execute(self) -> anyhow::Result<()> {
        match &self.action {
            ConfigAction::Show => self.show_config().await,
            ConfigAction::Set { key, value } => self.set_config(key.clone(), value.clone()).await,
            ConfigAction::Reset => self.reset_config().await,
            ConfigAction::Path => self.show_path().await,
        }
    }

    async fn show_config(&self) -> anyhow::Result<()> {
        let config = Config::load()?;

        println!("{}", "📋 Current Configuration".bright_blue().bold());
        println!();
        println!("🎯 {}: {}", "Output File".bright_white(), config.output_file);
        println!("⏱️  {}: {}ms", "Debounce Delay".bright_white(), config.debounce_ms);
        println!("📦 {}: {}", "Max Batch Size".bright_white(), config.max_batch_size);
        println!("🔊 {}: {}", "Verbose".bright_white(), if config.verbose { "enabled".green() } else { "disabled".red() });
        println!("🎨 {}: {}", "Pretty JSON".bright_white(), if config.pretty_json { "enabled".green() } else { "disabled".red() });
        println!("⚠️  {}: {}", "Skip Size Check".bright_white(), if config.skip_size_check { "enabled".green() } else { "disabled".red() });

        println!();
        println!("{}", "📁 Include Extensions".bright_blue());
        for ext in &config.include_extensions {
            println!("   • {}", ext.bright_white());
        }

        println!();
        println!("{}", "🚫 Ignore Paths".bright_blue());
        for path in &config.ignore_paths {
            println!("   • {}", path.bright_white());
        }

        Ok(())
    }

    async fn set_config(&self, key: String, value: String) -> anyhow::Result<()> {
        let mut config = Config::load()?;

        match key.as_str() {
            "output_file" | "output" => {
                config.output_file = value.clone();
                println!("✅ Set {} to: {}", "output_file".bright_white(), value.green());
            }
            "debounce_ms" | "debounce" => {
                let debounce: u64 = value.parse()
                    .map_err(|_| anyhow::anyhow!("Invalid debounce value. Must be a number."))?;
                config.debounce_ms = debounce;
                println!("✅ Set {} to: {}ms", "debounce_ms".bright_white(), debounce.to_string().green());
            }
            "max_batch_size" | "batch_size" => {
                let batch_size: usize = value.parse()
                    .map_err(|_| anyhow::anyhow!("Invalid batch size value. Must be a number."))?;
                config.max_batch_size = batch_size;
                println!("✅ Set {} to: {}", "max_batch_size".bright_white(), batch_size.to_string().green());
            }
            "verbose" => {
                let verbose: bool = value.parse()
                    .map_err(|_| anyhow::anyhow!("Invalid verbose value. Must be true or false."))?;
                config.verbose = verbose;
                println!("✅ Set {} to: {}", "verbose".bright_white(),
                    if verbose { "enabled".green() } else { "disabled".red() });
            }
            "pretty_json" | "pretty" => {
                let pretty: bool = value.parse()
                    .map_err(|_| anyhow::anyhow!("Invalid pretty_json value. Must be true or false."))?;
                config.pretty_json = pretty;
                println!("✅ Set {} to: {}", "pretty_json".bright_white(),
                    if pretty { "enabled".green() } else { "disabled".red() });
            }
            "skip_size_check" => {
                let skip: bool = value.parse()
                    .map_err(|_| anyhow::anyhow!("Invalid skip_size_check value. Must be true or false."))?;
                config.skip_size_check = skip;
                println!("✅ Set {} to: {}", "skip_size_check".bright_white(),
                    if skip { "enabled".green() } else { "disabled".red() });
            }
            _ => {
                return Err(anyhow::anyhow!("Unknown configuration key: {}\n\nAvailable keys:\n  • output_file\n  • debounce_ms\n  • max_batch_size\n  • verbose\n  • pretty_json\n  • skip_size_check", key));
            }
        }

        config.save()?;
        println!("💾 Configuration saved!");

        Ok(())
    }

    async fn reset_config(&self) -> anyhow::Result<()> {
        let config = Config::default();
        config.save()?;

        println!("🔄 {} Configuration reset to defaults", "✅".bright_green());
        println!("📋 Use {} to see current settings", "claude-index config show".bright_blue());

        Ok(())
    }

    async fn show_path(&self) -> anyhow::Result<()> {
        let config_path = Config::config_file_path()?;
        let config_dir = Config::config_dir()?;

        println!("{}", "📁 Configuration Paths".bright_blue().bold());
        println!();
        println!("📄 {}: {}", "Config File".bright_white(), config_path.display().to_string().bright_white());
        println!("📂 {}: {}", "Config Directory".bright_white(), config_dir.display().to_string().bright_white());

        if config_path.exists() {
            println!("✅ Configuration file exists");
        } else {
            println!("⚠️  Configuration file does not exist (will be created on first use)");
        }

        Ok(())
    }
}