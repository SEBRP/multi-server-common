//! Shared TOML configuration loading.
//!
//! Every daemon in the multi-server stack follows the same pattern:
//!
//! 1. Determine the config file path via [`resolve_config_path`]
//!    (checks `--config` / `-c` CLI arg, falls back to a default).
//! 2. Load and deserialize the TOML file via [`load_config`].
//!
//! Individual daemons only need to define their own `Config` struct with
//! `#[derive(Deserialize)]` — the boilerplate is handled here.

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

/// Determine the config file path.
///
/// Checks for a `--config <path>` or `-c <path>` CLI argument.
/// Falls back to `default_path` if none is found.
///
/// This is the **only** CLI argument recognised by convention across all
/// daemons — everything else lives in the TOML file.
pub fn resolve_config_path(default_path: &str) -> PathBuf {
    let args: Vec<String> = std::env::args().collect();

    if args.len() <= 1 {
        return PathBuf::from(default_path);
    }

    match args[1].as_str() {
        "--config" | "-c" => {
            if let Some(path) = args.get(2) {
                return PathBuf::from(path);
            }
            eprintln!("Error: --config requires a path argument");
            std::process::exit(1);
        }
        "--help" | "-h" => {
            let bin = args.first().map(|s| s.as_str()).unwrap_or("daemon");
            let bin_name = Path::new(bin)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(bin);
            println!("{bin_name} — multi-server daemon");
            println!();
            println!("Usage: {bin_name} [OPTIONS]");
            println!();
            println!("Options:");
            println!("  -c, --config <PATH>   Config file path [default: {default_path}]");
            println!("  -h, --help            Show this help");
            std::process::exit(0);
        }
        other => {
            eprintln!("Unknown argument: {other}");
            eprintln!("Usage: {} [--config <path>]", args.first().map(|s| s.as_str()).unwrap_or("daemon"));
            std::process::exit(1);
        }
    }
}

/// Shared logging configuration.
///
/// Every daemon uses daily rotated log files (`YYYY/MM/DD.log`) inside a
/// configurable directory.  Embed this as `#[serde(default)] pub logging:
/// LoggingConfig` in your daemon's top-level config struct.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct LoggingConfig {
    /// Directory for daily log files (YYYY/MM/DD.log).
    #[serde(default = "default_log_dir")]
    pub log_dir: String,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            log_dir: default_log_dir(),
        }
    }
}

fn default_log_dir() -> String {
    "logs".to_string()
}

/// Load and deserialize a TOML config file into any `Deserialize` type.
pub fn load_config<T: DeserializeOwned>(path: &Path) -> anyhow::Result<T> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("Failed to read config file {:?}: {e}", path))?;
    let config: T = toml::from_str(&content)
        .map_err(|e| anyhow::anyhow!("Failed to parse config {:?}: {e}", path))?;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Deserialize, PartialEq)]
    struct TestConfig {
        name: String,
        port: u16,
    }

    #[test]
    fn load_valid_toml() {
        let dir = std::env::temp_dir().join("common_config_test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("test.toml");

        std::fs::write(&path, "name = \"test\"\nport = 8080\n").unwrap();
        let cfg: TestConfig = load_config(&path).unwrap();
        assert_eq!(cfg, TestConfig { name: "test".into(), port: 8080 });

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_invalid_toml_returns_error() {
        let dir = std::env::temp_dir().join("common_config_test_bad");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("bad.toml");

        std::fs::write(&path, "{{{{ not valid").unwrap();
        assert!(load_config::<TestConfig>(&path).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_missing_file_returns_error() {
        let path = std::path::Path::new("/tmp/does_not_exist_12345.toml");
        assert!(load_config::<TestConfig>(path).is_err());
    }
}
