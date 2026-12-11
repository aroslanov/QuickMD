use std::io;
use std::path::{Path, PathBuf};

/// Color theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    System,
    Dark,
    Light,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::System
    }
}

impl Theme {
    pub fn as_str(&self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }

    pub fn parse(s: &str) -> Theme {
        match s.trim().to_ascii_lowercase().as_str() {
            "dark" => Theme::Dark,
            "light" => Theme::Light,
            _ => Theme::System,
        }
    }
}

/// Persisted window geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        WindowState {
            x: 100,
            y: 100,
            width: 900,
            height: 700,
            maximized: false,
        }
    }
}

/// Everything QuickMD persists between runs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Config {
    pub window: WindowState,
    pub theme: Theme,
    /// Folder of the last opened file; start point for the Open dialog.
    pub last_folder: String,
    /// Allow remote (http/https) images in documents. Off by default.
    pub allow_remote: bool,
}

/// Resolve `~/.configs/quickmd.ini` (`~` = user home; `USERPROFILE` on Windows).
pub fn config_path() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".configs").join("quickmd.ini")
}

/// Load config from `path`. Returns [`Config::default`] if the file is
/// missing or cannot be parsed.
pub fn load(path: &Path) -> Config {
    let contents = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return Config::default(),
    };
    let mut cfg = Config::default();
    let mut section = String::new();
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && line.len() > 2 {
            section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim();
            match (section.as_str(), key) {
                ("window", "x") => cfg.window.x = value.parse().unwrap_or(cfg.window.x),
                ("window", "y") => cfg.window.y = value.parse().unwrap_or(cfg.window.y),
                ("window", "width") => cfg.window.width = value.parse().unwrap_or(cfg.window.width),
                ("window", "height") => cfg.window.height = value.parse().unwrap_or(cfg.window.height),
                ("window", "maximized") => {
                    cfg.window.maximized = matches!(value, "true" | "1" | "yes")
                }
                ("general", "theme") => cfg.theme = Theme::parse(value),
                ("general", "last_folder") => cfg.last_folder = value.to_string(),
                ("general", "allow_remote") => cfg.allow_remote = matches!(value, "true" | "1" | "yes"),
                _ => {}
            }
        }
    }
    cfg
}

/// Write `cfg` to `path` as INI, creating parent directories as needed.
pub fn save(path: &Path, cfg: &Config) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let contents = format!(
        "[window]\nx = {}\ny = {}\nwidth = {}\nheight = {}\nmaximized = {}\n\n[general]\ntheme = {}\nlast_folder = {}\nallow_remote = {}\n",
        cfg.window.x,
        cfg.window.y,
        cfg.window.width,
        cfg.window.height,
        cfg.window.maximized,
        cfg.theme.as_str(),
        cfg.last_folder,
        cfg.allow_remote
    );
    std::fs::write(path, contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_ini(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn round_trip_preserves_config() {
        let path = temp_ini("quickmd_test_roundtrip.ini");
        let cfg = Config {
            window: WindowState {
                x: 42,
                y: 84,
                width: 1024,
                height: 768,
                maximized: true,
            },
            theme: Theme::Dark,
            last_folder: "C:\\notes\\some folder".to_string(),
            allow_remote: true,
        };
        save(&path, &cfg).expect("save failed");
        let loaded = load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded, cfg);
    }

    #[test]
    fn load_missing_returns_default() {
        let path = temp_ini("quickmd_test_missing.ini");
        let _ = std::fs::remove_file(&path);
        assert_eq!(load(&path), Config::default());
    }

    #[test]
    fn load_corrupt_returns_default() {
        let path = temp_ini("quickmd_test_corrupt.ini");
        std::fs::write(&path, b"not ] valid ini [[[ {{{ \x00\x01").unwrap();
        let loaded = load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded, Config::default());
    }

    #[test]
    fn config_path_points_to_configs_dir() {
        let p = config_path();
        assert_eq!(p.file_name().unwrap(), "quickmd.ini");
        assert_eq!(p.parent().unwrap().file_name().unwrap(), ".configs");
    }
}