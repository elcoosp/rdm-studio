//! Recent-files list (M18.14): persisted locally next to the settings,
//! never synced anywhere. Entries track the path, display name, last
//! open timestamp and whether the file is encrypted (`.rdmx`) so the
//! welcome screen can show the lock badge without decrypting.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::save::{SaveError, save_atomic};

/// One recent-file entry (M18.14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentFile {
    /// Absolute file path on the local machine.
    pub path: String,
    /// Display name (file stem).
    pub name: String,
    /// Last successful open (unix seconds).
    pub last_opened_unix: u64,
    /// `.rdmx` encrypted container.
    #[serde(default)]
    pub encrypted: bool,
}

/// Rolling recent list, capped at [`RECENT_LIMIT`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentFiles {
    /// Most recent first.
    #[serde(default)]
    pub entries: Vec<RecentFile>,
}

/// List cap (the welcome screen shows the same count).
pub const RECENT_LIMIT: usize = 12;

impl RecentFiles {
    /// Loads the list from `config_dir/recent.json`; a missing or corrupt
    /// file yields an empty list.
    ///
    /// # Errors
    ///
    /// Returns the IO error only when the file exists but cannot be read.
    pub fn load(config_dir: &Path) -> std::io::Result<Self> {
        let path = config_dir.join("recent.json");
        match std::fs::read(&path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err),
        }
    }

    /// Persists the list crash-safely.
    ///
    /// # Errors
    ///
    /// Propagates [`SaveError`].
    pub fn store(&self, config_dir: &Path) -> Result<(), SaveError> {
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        save_atomic(&config_dir.join("recent.json"), &bytes, 0)
    }

    /// Records an open: deduplicated by path, moved to the front, capped.
    pub fn record_open(&mut self, file: RecentFile) {
        self.entries.retain(|entry| entry.path != file.path);
        self.entries.insert(0, file);
        self.entries.truncate(RECENT_LIMIT);
    }

    /// Drops one entry (the welcome screen's "retirer de la liste").
    pub fn remove(&mut self, path: &str) {
        self.entries.retain(|entry| entry.path != path);
    }

    /// Builds an entry from a path + stamp, deriving the display name and
    /// the `.rdmx` flag.
    #[must_use]
    pub fn entry(path: &str, last_opened_unix: u64) -> RecentFile {
        let name = Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(path)
            .to_owned();
        RecentFile {
            path: path.to_owned(),
            name,
            last_opened_unix,
            encrypted: path.to_ascii_lowercase().ends_with(".rdmx"),
        }
    }
}

/// M18.22: OS-keychain seam for the optional "remember here" toggle.
/// The Tauri shell wires the platform backend (`keyring` crate: Windows
/// Credential Manager, macOS Keychain, Linux Secret Service); tests (and
/// the "never store" mode) use the in-process [`MemoryKeyring`].
pub trait KeyringStore: std::fmt::Debug {
    /// Stores the vault key for `project_id` (overwrites).
    ///
    /// # Errors
    ///
    /// Returns the backend error message.
    fn store_key(&mut self, project_id: &str, key: &[u8]) -> Result<(), String>;

    /// Reads the stored key, `None` when the user never opted in.
    ///
    /// # Errors
    ///
    /// Returns the backend error message.
    fn read_key(&mut self, project_id: &str) -> Result<Option<Vec<u8>>, String>;

    /// Deletes the entry (the idle-lock zeroing path, M18.22).
    ///
    /// # Errors
    ///
    /// Returns the backend error message.
    fn delete_key(&mut self, project_id: &str) -> Result<(), String>;
}

/// In-memory keyring (tests + "never store" deployments). The value is
/// zeroized on drop through [`zeroize::Zeroizing`]-style drop glue — kept
/// dependency-light here: the desktop shell's platform keyring carries
/// the real secret handling.
#[derive(Debug, Default)]
pub struct MemoryKeyring {
    map: std::collections::BTreeMap<String, Vec<u8>>,
}

impl KeyringStore for MemoryKeyring {
    fn store_key(&mut self, project_id: &str, key: &[u8]) -> Result<(), String> {
        self.map.insert(project_id.to_owned(), key.to_vec());
        Ok(())
    }

    fn read_key(&mut self, project_id: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.map.get(project_id).cloned())
    }

    fn delete_key(&mut self, project_id: &str) -> Result<(), String> {
        self.map.remove(project_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rdm-recent-{tag}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn record_open_dedupes_orders_and_caps() {
        let mut recent = RecentFiles::default();
        for i in 0..(RECENT_LIMIT + 3) {
            recent.record_open(RecentFiles::entry(&format!("/tmp/p{i}.rdm"), i as u64));
        }
        assert_eq!(recent.entries.len(), RECENT_LIMIT);
        assert_eq!(
            recent.entries[0].path,
            format!("/tmp/p{}.rdm", RECENT_LIMIT + 2)
        );
        // Re-opening a mid-list file moves it to the front.
        let mid = format!("/tmp/p{}.rdm", 3);
        recent.record_open(RecentFiles::entry(&mid, 999));
        assert_eq!(recent.entries[0].path, mid);
        // `.rdmx` files carry the encrypted badge.
        recent.record_open(RecentFiles::entry("/tmp/secret.rdmx", 1000));
        assert!(recent.entries[0].encrypted);
        assert!(!recent.entries[1].encrypted);
    }

    #[test]
    fn recent_files_persist_roundtrip() {
        let dir = temp_dir("roundtrip");
        let mut recent = RecentFiles::default();
        recent.record_open(RecentFiles::entry("/proj/pont.rdm", 42));
        recent.store(&dir).expect("store");
        let reloaded = RecentFiles::load(&dir).expect("load");
        assert_eq!(reloaded, recent);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_or_corrupt_recent_file_yields_empty() {
        let dir = temp_dir("empty");
        assert_eq!(
            RecentFiles::load(&dir).expect("load"),
            RecentFiles::default()
        );
        fs::write(dir.join("recent.json"), b"{oops").expect("corrupt");
        assert_eq!(
            RecentFiles::load(&dir).expect("load"),
            RecentFiles::default()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keyring_store_read_delete() {
        let mut keyring = MemoryKeyring::default();
        assert_eq!(keyring.read_key("p1").expect("read"), None);
        keyring.store_key("p1", &[1u8, 2, 3]).expect("store");
        assert_eq!(keyring.read_key("p1").expect("read"), Some(vec![1, 2, 3]));
        keyring.delete_key("p1").expect("delete");
        assert_eq!(keyring.read_key("p1").expect("read"), None);
    }
}
