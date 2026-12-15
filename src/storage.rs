//! Portable storage: config.toml, favorites.json and history.json.
//!
//! Files live next to the executable when that folder is writable (portable use),
//! otherwise in the user's config folder. `CS2B_DATA_DIR` overrides both.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::filters::{Filter, SortState};
use crate::model::Addr;

pub const HISTORY_LIMIT: usize = 200;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub api_key: String,
    pub auto_refresh: bool,
    pub refresh_secs: u64,
    pub watch_secs: u64,
    pub concurrency: usize,
    pub timeout_ms: u64,
    pub desktop_notifications: bool,
    pub filter: Filter,
    pub sort: SortState,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            auto_refresh: true,
            refresh_secs: 30,
            watch_secs: 10,
            concurrency: 200,
            timeout_ms: 1500,
            desktop_notifications: true,
            filter: Filter::default(),
            sort: SortState::default(),
        }
    }
}

impl Config {
    /// Keep user-edited numbers in a sane range.
    pub fn clamped(mut self) -> Self {
        self.refresh_secs = self.refresh_secs.clamp(10, 3600);
        self.watch_secs = self.watch_secs.clamp(5, 600);
        self.concurrency = self.concurrency.clamp(1, 1000);
        self.timeout_ms = self.timeout_ms.clamp(200, 10_000);
        self.api_key = self.api_key.trim().to_owned();
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Favorite {
    pub addr: Addr,
    pub gameport: u16,
    pub name: String,
    pub added_at: DateTime<Utc>,
    #[serde(default)]
    pub notify_on_slot: bool,
    #[serde(default = "one")]
    pub min_free_slots: u8,
}

fn one() -> u8 {
    1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub addr: Addr,
    pub gameport: u16,
    pub name: String,
    pub map: String,
    pub connected_at: DateTime<Utc>,
}

/// Newest first, one entry per address, at most `HISTORY_LIMIT`.
pub fn push_history(history: &mut Vec<HistoryEntry>, entry: HistoryEntry) {
    history.retain(|h| h.addr != entry.addr);
    history.insert(0, entry);
    history.truncate(HISTORY_LIMIT);
}

pub struct Storage {
    dir: PathBuf,
}

impl Storage {
    pub fn locate() -> Self {
        Self { dir: data_dir() }
    }

    #[cfg(test)]
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn load_config(&self) -> Config {
        let path = self.dir.join("config.toml");
        fs::read_to_string(&path)
            .ok()
            .and_then(|s| toml::from_str::<Config>(&s).ok())
            .unwrap_or_default()
            .clamped()
    }

    pub fn save_config(&self, cfg: &Config) -> Result<()> {
        let text = toml::to_string_pretty(cfg)?;
        let header = "# CS2 Browser settings.\n# Note: api_key is stored as plain text.\n\n";
        self.write_atomic("config.toml", format!("{header}{text}").as_bytes())
    }

    pub fn load_favorites(&self) -> Vec<Favorite> {
        self.load_json("favorites.json")
    }

    pub fn save_favorites(&self, favs: &[Favorite]) -> Result<()> {
        self.save_json("favorites.json", &favs)
    }

    pub fn load_history(&self) -> Vec<HistoryEntry> {
        self.load_json("history.json")
    }

    pub fn save_history(&self, history: &[HistoryEntry]) -> Result<()> {
        self.save_json("history.json", &history)
    }

    fn load_json<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        fs::read(self.dir.join(name))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn save_json<T: Serialize>(&self, name: &str, value: &T) -> Result<()> {
        self.write_atomic(name, &serde_json::to_vec_pretty(value)?)
    }

    /// Write to `name.tmp`, then rename over `name`, so a crash never leaves half a file.
    fn write_atomic(&self, name: &str, bytes: &[u8]) -> Result<()> {
        fs::create_dir_all(&self.dir)
            .with_context(|| format!("cannot create {}", self.dir.display()))?;
        let target = self.dir.join(name);
        let tmp = self.dir.join(format!("{name}.tmp"));
        {
            let mut f = fs::File::create(&tmp)
                .with_context(|| format!("cannot write {}", tmp.display()))?;
            f.write_all(bytes)?;
            f.sync_all()?;
        }
        fs::rename(&tmp, &target)
            .with_context(|| format!("cannot replace {}", target.display()))?;
        Ok(())
    }
}

fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CS2B_DATA_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .filter(|d| is_writable(d))
    {
        return dir;
    }
    directories::ProjectDirs::from("", "", "cs2-browser")
        .map(|p| p.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(".cs2-browser-write-test");
    let ok = fs::write(&probe, b"").is_ok();
    let _ = fs::remove_file(&probe);
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cs2b-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn roundtrip() {
        let dir = temp_dir("roundtrip");
        let st = Storage::at(&dir);

        // Missing files give defaults.
        assert_eq!(st.load_config(), Config::default());
        assert!(st.load_favorites().is_empty());

        let cfg = Config {
            api_key: "ABC".into(),
            filter: Filter {
                hide_full: true,
                ..Default::default()
            },
            ..Default::default()
        };
        st.save_config(&cfg).unwrap();
        assert_eq!(st.load_config(), cfg);

        let fav = Favorite {
            addr: "1.2.3.4:27015".parse().unwrap(),
            gameport: 27015,
            name: "srv".into(),
            added_at: Utc::now(),
            notify_on_slot: true,
            min_free_slots: 2,
        };
        st.save_favorites(std::slice::from_ref(&fav)).unwrap();
        assert_eq!(st.load_favorites(), vec![fav]);

        // No temp files left behind.
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_config_falls_back_to_defaults() {
        let dir = temp_dir("broken");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.toml"), "this is = = not toml").unwrap();
        assert_eq!(Storage::at(&dir).load_config(), Config::default());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clamps_values() {
        let cfg = Config {
            refresh_secs: 1,
            concurrency: 0,
            api_key: " k ".into(),
            ..Default::default()
        }
        .clamped();
        assert_eq!(
            (cfg.refresh_secs, cfg.concurrency, cfg.api_key.as_str()),
            (10, 1, "k")
        );
    }

    #[test]
    fn history_dedup_and_limit() {
        let mut h = Vec::new();
        let entry = |port: u16| HistoryEntry {
            addr: format!("1.1.1.1:{port}").parse().unwrap(),
            gameport: port,
            name: String::new(),
            map: String::new(),
            connected_at: Utc::now(),
        };
        for p in 0..250 {
            push_history(&mut h, entry(p));
        }
        assert_eq!(h.len(), HISTORY_LIMIT);
        push_history(&mut h, entry(249));
        assert_eq!(h.len(), HISTORY_LIMIT);
        assert_eq!(h[0].gameport, 249);
        assert_eq!(h.iter().filter(|e| e.gameport == 249).count(), 1);
    }
}
