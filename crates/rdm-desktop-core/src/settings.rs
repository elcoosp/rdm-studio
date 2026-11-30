//! Local settings store (M18.18): thread count, memory cap, language,
//! default national annex and firm branding — persisted in the
//! app-config directory through the same crash-safe atomic save
//! ([`crate::save::save_atomic`]). **No network**: the store only reads
//! and writes local files, and updates default OFF (M18.24 decision).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::save::{SaveError, save_atomic};

/// Firm branding pre-filled into notes and exports (M18.30: the offline
/// licence carries it; never any network fetch).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmBranding {
    /// Firm display name on the note header.
    #[serde(default)]
    pub name: String,
    /// Address block (multi-line).
    #[serde(default)]
    pub address: String,
    /// Logo file name inside the branding dir (optional).
    #[serde(default)]
    pub logo_file: Option<String>,
}

/// Local desktop settings (M18.18).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesktopSettings {
    /// Native worker threads for the solver (None = all cores).
    #[serde(default)]
    pub thread_count: Option<usize>,
    /// Solver memory cap in MiB (None = the 1.2 GiB §3 default).
    #[serde(default)]
    pub memory_cap_mib: Option<u64>,
    /// UI language (`fr` default, `en` complete — AGENTS §2.4).
    #[serde(default = "default_language")]
    pub language: String,
    /// Default national annex id (`FR` default).
    #[serde(default = "default_national_annex")]
    pub national_annex: String,
    /// Firm branding pre-fill.
    #[serde(default)]
    pub firm_branding: Option<FirmBranding>,
    /// M18.24: updates default **OFF** — the field exists so the policy
    /// dialog can turn it on explicitly; a fresh install never phones
    /// home.
    #[serde(default)]
    pub updates_enabled: bool,
}

fn default_language() -> String {
    "fr".to_owned()
}

fn default_national_annex() -> String {
    "FR".to_owned()
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            thread_count: None,
            memory_cap_mib: None,
            language: default_language(),
            national_annex: default_national_annex(),
            firm_branding: None,
            updates_enabled: false,
        }
    }
}

/// Settings persistence bound to a config directory (the desktop shell
/// passes the OS app-config dir; tests pass a temp dir).
#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    /// `settings.json` inside `config_dir`.
    #[must_use]
    pub fn open(config_dir: &Path) -> Self {
        Self {
            path: config_dir.join("settings.json"),
        }
    }

    /// Loads the settings; a missing file yields the defaults (a fresh
    /// install never fails and never touches the network).
    ///
    /// # Errors
    ///
    /// Returns the IO error when the file exists but cannot be read;
    /// malformed JSON yields [`DesktopSettings::default`] (documented
    /// recovery: the next save rewrites a valid file).
    pub fn load(&self) -> std::io::Result<DesktopSettings> {
        match std::fs::read(&self.path) {
            Ok(bytes) => Ok(serde_json::from_slice::<DesktopSettings>(&bytes).unwrap_or_default()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                Ok(DesktopSettings::default())
            }
            Err(err) => Err(err),
        }
    }

    /// Persists the settings crash-safely (atomic rename, no backups —
    /// the defaults are always reconstructible).
    ///
    /// # Errors
    ///
    /// Propagates [`SaveError`].
    pub fn store(&self, settings: &DesktopSettings) -> Result<(), SaveError> {
        let bytes = serde_json::to_vec_pretty(settings)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        save_atomic(&self.path, &bytes, 0)
    }

    /// The backing file path (diagnostics).
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_config_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rdm-desktop-settings-{tag}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    /// M18.18 DoD: settings persist across store instances.
    #[test]
    fn settings_persist_and_round_trip() {
        let dir = temp_config_dir("roundtrip");
        let store = SettingsStore::open(&dir);
        let settings = DesktopSettings {
            thread_count: Some(4),
            memory_cap_mib: Some(2048),
            language: "en".to_owned(),
            national_annex: "EN".to_owned(),
            firm_branding: Some(FirmBranding {
                name: "BET Structure SA".to_owned(),
                address: "12 rue des Poutres\n69003 Lyon".to_owned(),
                logo_file: None,
            }),
            ..DesktopSettings::default()
        };
        store.store(&settings).expect("store");
        // A NEW store instance (simulating the next launch) reads them.
        let reloaded = SettingsStore::open(&dir).load().expect("load");
        assert_eq!(reloaded, settings);
        let _ = fs::remove_dir_all(&dir);
    }

    /// M18.24 lock-in: a fresh install defaults to updates OFF and fr/FR.
    #[test]
    fn fresh_install_defaults_to_no_updates() {
        let dir = temp_config_dir("defaults");
        let settings = SettingsStore::open(&dir).load().expect("defaults");
        assert!(!settings.updates_enabled, "updates default OFF (M18.24)");
        assert_eq!(settings.language, "fr");
        assert_eq!(settings.national_annex, "FR");
        assert_eq!(settings.thread_count, None);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Corrupted settings recover to the defaults and the next save
    /// rewrites a valid file (no brittle failure on a crashed write).
    #[test]
    fn corrupted_settings_recover_to_defaults() {
        let dir = temp_config_dir("corrupt");
        let store = SettingsStore::open(&dir);
        fs::write(store.path(), b"{ not json").expect("corrupt file");
        let settings = store.load().expect("recovered to defaults");
        assert_eq!(settings, DesktopSettings::default());
        store.store(&settings).expect("rewrite valid");
        assert_eq!(store.load().expect("clean load"), settings);
        let _ = fs::remove_dir_all(&dir);
    }
}
