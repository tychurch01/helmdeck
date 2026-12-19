//! Local settings file. Holds the game passphrase, so it never leaves this PC.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub game_addr: String,
    pub passphrase: Option<String>,
    pub web_port: u16,
    /// Tokens of paired phones.
    pub tokens: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config { game_addr: "127.0.0.1:2942".into(), passphrase: None, web_port: 7878, tokens: Vec::new() }
    }
}

impl Config {
    pub fn default_path() -> PathBuf {
        dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("helmdeck").join("config.toml")
    }

    pub fn load_or_default(path: &Path) -> Config {
        std::fs::read_to_string(path).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }
}

/// 1-128 printable ASCII characters (spaces allowed).
pub fn valid_passphrase(p: &str) -> bool {
    !p.is_empty() && p.len() <= 128 && p.chars().all(|c| c.is_ascii_graphic() || c == ' ')
}
