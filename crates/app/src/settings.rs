use std::path::PathBuf;

use serde::Deserialize;
use serde::Serialize;
use tangibles_chess_config::GameConfig;

/// Persisted app-level settings (last used game configuration, sound,
/// daemon endpoint).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// Last configured game setup.
    pub last_config: GameConfig,
    /// Sound effects enabled.
    pub sound_enabled: bool,
    /// tangible-objects daemon GraphQL endpoint.
    pub daemon_url: String,
    /// Locale override; `None` = negotiate from the environment.
    pub locale: Option<String>,
    /// UCI engine binary for engine opponents (PATH lookup).
    #[serde(default = "default_engine_path")]
    pub engine_path: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            last_config: GameConfig::default(),
            sound_enabled: true,
            daemon_url: "http://127.0.0.1:8080".to_string(),
            locale: None,
            engine_path: default_engine_path(),
        }
    }
}

/// Default engine binary (stockfish on PATH).
fn default_engine_path() -> String {
    "stockfish".to_string()
}

impl AppSettings {
    /// Settings file path below the user config dir.
    fn path() -> PathBuf {
        glib::user_config_dir().join("tangibles-chess").join("settings.toml")
    }

    /// Loads settings; falls back to defaults on any error.
    pub fn load() -> Self {
        smearor_commons_xdg::load_toml(&Self::path())
    }

    /// Persists settings, creating the directory when needed.
    pub fn save(&self) {
        smearor_commons_xdg::save_toml(&Self::path(), self);
    }
}
