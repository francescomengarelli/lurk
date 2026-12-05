use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

// Fields are read by the commands of later tasks.
#[allow(dead_code)]
pub struct Paths {
    pub home: PathBuf,
    pub config: PathBuf,
    pub state: PathBuf,
}

impl Paths {
    pub fn from_home(home: &Path, config: Option<PathBuf>) -> Paths {
        Paths {
            home: home.to_path_buf(),
            config: config.unwrap_or_else(|| home.join(".config/lurk/config.toml")),
            state: home.join(".local/state/lurk"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Window {
    Background,
    Visible,
}

/// What the file says; paths are still spelled the way the person wrote them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Raw {
    window: Window,
    chrome: Option<String>,
    profile: String,
    pace_seconds: u64,
}

impl Default for Raw {
    fn default() -> Self {
        Raw {
            window: Window::Background,
            chrome: None,
            profile: "~/.local/share/lurk/profile".into(),
            pace_seconds: 3,
        }
    }
}

// Fields are read by the commands of later tasks.
#[allow(dead_code)]
#[derive(Debug)]
pub struct Config {
    pub window: Window,
    pub chrome: Option<PathBuf>,
    pub profile: PathBuf,
    pub pace_seconds: u64,
}

/// Expand a leading `~` against `home`.
fn expand(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with('/') => home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(path),
    }
}

/// Read the config; a missing file is the default config.
pub fn load(paths: &Paths) -> Result<Config> {
    let shown = paths.config.display();
    let raw: Raw = match std::fs::read_to_string(&paths.config) {
        Ok(text) => toml::from_str(&text).with_context(|| format!("i couldn't read {shown}"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Raw::default(),
        Err(e) => return Err(e).with_context(|| format!("i couldn't read {shown}")),
    };
    Ok(Config {
        window: raw.window,
        chrome: raw.chrome.map(|c| expand(&c, &paths.home)),
        profile: expand(&raw.profile, &paths.home),
        pace_seconds: raw.pace_seconds,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(toml: Option<&str>) -> (tempfile::TempDir, Paths) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::from_home(tmp.path(), None);
        if let Some(t) = toml {
            std::fs::create_dir_all(paths.config.parent().unwrap()).unwrap();
            std::fs::write(&paths.config, t).unwrap();
        }
        (tmp, paths)
    }

    #[test]
    fn defaults_when_file_missing() {
        let (_t, paths) = setup(None);
        let cfg = load(&paths).unwrap();
        assert_eq!(cfg.window, Window::Background);
        assert_eq!(cfg.chrome, None);
        assert_eq!(cfg.profile, paths.home.join(".local/share/lurk/profile"));
        assert_eq!(cfg.pace_seconds, 3);
        assert_eq!(paths.config, paths.home.join(".config/lurk/config.toml"));
        assert_eq!(paths.state, paths.home.join(".local/state/lurk"));
    }

    #[test]
    fn reads_all_keys() {
        let (_t, paths) = setup(Some(
            "window = \"visible\"\nchrome = \"/x/chrome\"\nprofile = \"~/p\"\npace_seconds = 5\n",
        ));
        let cfg = load(&paths).unwrap();
        assert_eq!(cfg.window, Window::Visible);
        assert_eq!(cfg.chrome, Some(PathBuf::from("/x/chrome")));
        assert_eq!(cfg.profile, paths.home.join("p"));
        assert_eq!(cfg.pace_seconds, 5);
    }

    #[test]
    fn rejects_unknown_key() {
        let (_t, paths) = setup(Some("colour = 1\n"));
        let e = format!("{:#}", load(&paths).unwrap_err());
        assert!(e.contains(&paths.config.display().to_string()), "{e}");
        assert!(e.contains("colour"), "{e}");
    }

    #[test]
    fn rejects_bad_window() {
        let (_t, paths) = setup(Some("window = \"hidden\"\n"));
        let e = format!("{:#}", load(&paths).unwrap_err());
        assert!(e.contains("window"), "{e}");
    }
}
