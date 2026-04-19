use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// User-editable configuration. Lives next to the executable as
/// `hot-translate.config.json`. Missing file → defaults are written.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Per-mode prompt template. `{text}` is replaced with the clipboard content.
    ///
    /// Keys: "translate", "polite", "grammar".
    pub prompts: HashMap<String, String>,

    /// Milliseconds to wait before synthesizing Ctrl+C — gives the user time to
    /// release the modifier keys they pressed for the hotkey.
    #[serde(default = "default_pre_copy_delay")]
    pub pre_copy_delay_ms: u64,

    /// Milliseconds to wait after Ctrl+C before reading the clipboard.
    #[serde(default = "default_post_copy_delay")]
    pub post_copy_delay_ms: u64,

    /// Milliseconds to wait after writing to the clipboard before pasting.
    #[serde(default = "default_pre_paste_delay")]
    pub pre_paste_delay_ms: u64,
}

fn default_pre_copy_delay() -> u64 {
    150
}
fn default_post_copy_delay() -> u64 {
    120
}
fn default_pre_paste_delay() -> u64 {
    80
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut prompts = HashMap::new();
        prompts.insert("translate".into(), "[VI] {text}".into());
        prompts.insert("polite".into(), "Please, {text}".into());
        prompts.insert("grammar".into(), "{text} (fixed grammar)".into());
        Self {
            prompts,
            pre_copy_delay_ms: default_pre_copy_delay(),
            post_copy_delay_ms: default_post_copy_delay(),
            pre_paste_delay_ms: default_pre_paste_delay(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        // Prefer the executable's directory; fall back to CWD.
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
            .join("hot-translate.config.json")
    }

    /// Load from disk; on missing / unparseable, return defaults and (best-effort)
    /// write the defaults back so the user has a template to edit.
    pub fn load_or_create_default() -> Self {
        let path = Self::config_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Self>(&text) {
                Ok(cfg) => cfg,
                Err(e) => {
                    log::warn!("config parse error ({e}); using defaults (file left untouched)");
                    Self::default()
                }
            },
            Err(_) => {
                let cfg = Self::default();
                if let Ok(pretty) = serde_json::to_string_pretty(&cfg) {
                    if let Err(e) = std::fs::write(&path, pretty) {
                        log::warn!("could not write default config to {}: {e}", path.display());
                    } else {
                        log::info!("wrote default config to {}", path.display());
                    }
                }
                cfg
            }
        }
    }

    /// Returns the template for a given mode key. Falls back to a built-in default
    /// if the key is missing from the config.
    pub fn template_for(&self, mode_key: &str) -> String {
        self.prompts
            .get(mode_key)
            .cloned()
            .unwrap_or_else(|| match mode_key {
                "translate" => "[VI] {text}".into(),
                "polite" => "Please, {text}".into(),
                "grammar" => "{text} (fixed grammar)".into(),
                _ => "{text}".into(),
            })
    }
}
