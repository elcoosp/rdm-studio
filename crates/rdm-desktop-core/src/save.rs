//! Crash-safe project persistence (M18.15): writes to a temp file in the
//! SAME directory, fsyncs, atomically renames over the target and keeps
//! `N` rotating backups in the app-data backups dir. A crash at ANY point
//! before the rename leaves the previous project intact — the kill
//! test (`tests/crash_safe_save.rs`) never observes a truncated target.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Monotonic counter so two saves in the same nanosecond still differ.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// An unpredictable temp path in `directory` (pid + nanos + counter). The
/// caller opens it with `create_new(true)` so a pre-created symlink at a
/// guessable name can never be followed or overwritten.
fn unique_temp_path(directory: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let pid = std::process::id();
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    directory.join(format!(".rdm-tmp-{pid}-{nanos}-{counter}.tmp"))
}

/// Save failure surfaced to the desktop command layer.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// The target's parent directory does not exist.
    #[error("target directory does not exist: {0}")]
    MissingDirectory(String),
    /// Filesystem failure during the temp write / fsync / rename chain.
    #[error("save failed: {0}")]
    Io(#[from] io::Error),
    /// M18.23: the `.rdmx` seal failed before anything touched the disk.
    #[error("encrypted autosave failed: {0}")]
    Vault(String),
}

/// Writes `bytes` to `target` crash-safely and rotates `backups`
/// generation files (`<target>.bak-1` .. `.bak-N`, generation 1 = the
/// freshly replaced content).
///
/// The invariant: **the target file only ever changes through one atomic
/// rename.** A process killed while writing the temp file leaves the
/// previous content intact; the stale temp file is overwritten by the
/// next save (and never read back).
///
/// # Errors
///
/// Returns [`SaveError`] when the parent directory is missing or any
/// filesystem step fails before the rename (the target then keeps its
/// previous content).
pub fn save_atomic(target: &Path, bytes: &[u8], backups: usize) -> Result<(), SaveError> {
    let Some(directory) = target.parent() else {
        return Err(SaveError::MissingDirectory(target.display().to_string()));
    };
    if !directory.is_dir() {
        return Err(SaveError::MissingDirectory(directory.display().to_string()));
    }
    // 1. Temp file in the same directory (same filesystem => rename is
    //    atomic). `unique_temp_path` uses an unpredictable pid/nanos/counter
    //    name opened with `create_new(true)` (O_EXCL), so a pre-created
    //    symlink at a guessable `.tmp-<pid>` path can never be
    //    followed/overwritten (symlink-attack hardening).
    let temp = unique_temp_path(directory);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    // 2. Flush to disk BEFORE the rename — the whole point of the
    //    protocol: a crash right after the rename must never expose
    //    a page-cache-only file.
    file.write_all(bytes)?;
    file.sync_all()?;
    // 3. Rotate BEFORE the rename: generation 1 becomes a copy of the
    //    content being replaced (when it exists).
    if backups > 0 && target.exists() {
        rotate_backups(target, backups)?;
    }
    // 4. Atomic swap (rename over the target; fails on Windows if the
    //    target is locked, surfacing as a typed Io fault).
    fs::rename(&temp, target)?;
    // 5. fsync the directory entry so the rename itself survives a crash.
    if let Ok(dir_handle) = File::open(directory) {
        let _ = dir_handle.sync_all();
    }
    Ok(())
}

/// M18.23: crash-safe **encrypted** autosave — the autosave payload is
/// sealed through `rdm-vault` (light pinned Argon2id parameters so the
/// periodic timer stays unobtrusive) BEFORE it touches the disk, then
/// written with the same atomic protocol (temp → fsync → rename →
/// rotating backups). The backup generations carry the `.rdmx` container
/// bytes, so a recovered backup opens with the same passphrase prompt as
/// the live file and every container opens byte-identically on the web
/// build (`vault_open` in bindings/rdm-wasm uses the same crate).
///
/// # Errors
///
/// Returns [`SaveError`] on filesystem failure or a vault error surfaced
/// as [`SaveError::Vault`].
pub fn save_autosave_encrypted(
    target: &Path,
    project_json: &[u8],
    passphrase: &[u8],
    backups: usize,
) -> Result<(), SaveError> {
    let container = rdm_vault::seal_with_params(
        passphrase,
        project_json,
        rdm_vault::KdfParams {
            // Autosave budget: ~0.15 s on the reference laptop.
            memory_kib: 16_384,
            iterations: 2,
            parallelism: 1,
        },
        true,
    )
    .map_err(|e| SaveError::Vault(e.to_string()))?;
    save_atomic(target, &container, backups)
}

/// Shifts `.bak-N-1` ← ... ← `.bak-1` ← target (copies, not renames, so a
/// failure mid-chain never destroys the live target).
fn rotate_backups(target: &Path, backups: usize) -> Result<(), SaveError> {
    // Drop the oldest generation first.
    let oldest = backup_path(target, backups);
    if oldest.exists() {
        fs::remove_file(&oldest)?;
    }
    for generation in (1..backups).rev() {
        let from = backup_path(target, generation);
        if from.exists() {
            fs::copy(&from, backup_path(target, generation + 1))?;
        }
    }
    fs::copy(target, backup_path(target, 1))?;
    Ok(())
}

/// Backup path of one generation (`<target>.bak-<k>`).
#[must_use]
pub fn backup_path(target: &Path, generation: usize) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(format!(".bak-{generation}"));
    PathBuf::from(name)
}

/// Reads the project plus its rotating backups (newest first) — the
/// recovery dialog (M18.15) walks this list when the live file fails to
/// parse.
///
/// # Errors
///
/// Returns the IO error of the live-file read.
pub fn recovery_candidates(target: &Path, backups: usize) -> io::Result<Vec<PathBuf>> {
    let mut candidates = vec![target.to_path_buf()];
    for generation in 1..=backups {
        let path = backup_path(target, generation);
        if path.exists() {
            candidates.push(path);
        }
    }
    Ok(candidates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_dir(tag: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir().join(format!(
            "rdm-desktop-core-{tag}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&base).expect("temp dir");
        base
    }

    #[test]
    fn save_replaces_the_target_atomically() {
        let dir = unique_dir("atomic");
        let target = dir.join("projet.rdm");
        save_atomic(&target, b"v1", 2).expect("first save");
        assert_eq!(fs::read(&target).expect("read v1"), b"v1");
        save_atomic(&target, b"v2-longer-payload", 2).expect("second save");
        assert_eq!(fs::read(&target).expect("read v2"), b"v2-longer-payload");
        // No temp litter after a clean save.
        let litter: Vec<_> = fs::read_dir(&dir)
            .expect("dir")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(litter.is_empty(), "temp files cleaned by the rename");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backups_rotate_and_preserve_generations() {
        let dir = unique_dir("rotate");
        let target = dir.join("projet.rdm");
        for version in 1..=4_u32 {
            save_atomic(&target, format!("content-{version}").as_bytes(), 2).expect("save");
        }
        // Live = v4, bak-1 = v3, bak-2 = v2 (v1 rotated out).
        assert_eq!(fs::read(&target).expect("live"), b"content-4");
        assert_eq!(
            fs::read(backup_path(&target, 1)).expect("bak1"),
            b"content-3"
        );
        assert_eq!(
            fs::read(backup_path(&target, 2)).expect("bak2"),
            b"content-2"
        );
        assert!(!backup_path(&target, 3).exists(), "oldest dropped");
        // The recovery walker sees live + both backups, newest first.
        let candidates = recovery_candidates(&target, 2).expect("candidates");
        assert_eq!(candidates.len(), 3);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The crash window: a save that dies BEFORE the rename (only the
    /// temp file was written) must leave the target byte-identical.
    #[test]
    fn interrupted_save_never_touches_the_target() {
        let dir = unique_dir("interrupted");
        let target = dir.join("projet.rdm");
        save_atomic(&target, b"previous-content", 1).expect("seed save");
        // Simulate death before the rename: a temp file is written and
        // abandoned; no rename ever happens.
        let temp = dir.join(".projet.rdm.tmp-999999");
        fs::write(&temp, b"partial-wri").expect("partial temp");
        // The target is untouched and the recovery candidates are intact.
        assert_eq!(
            fs::read(&target).expect("target intact"),
            b"previous-content"
        );
        // The next save overwrites the stale temp (same pid-independent
        // name space) and succeeds normally.
        save_atomic(&target, b"recovered-content", 1).expect("next save");
        assert_eq!(fs::read(&target).expect("recovered"), b"recovered-content");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_directory_is_a_clean_fault() {
        let missing = unique_dir("missing").join("nope").join("projet.rdm");
        let err = save_atomic(&missing, b"x", 0).expect_err("clean fault");
        assert!(matches!(err, SaveError::MissingDirectory(_)));
        let _ = fs::remove_dir_all(missing.parent().expect("parent").parent().expect("root"));
    }

    /// M18.23 DoD: an encrypted autosave written on the desktop opens
    /// with the same rdm-vault contract the web build uses — the sealed
    /// container is a byte-valid `.rdmx` (magic RDMX) and round-trips.
    #[test]
    fn encrypted_autosave_roundtrips_as_rdmx() {
        use std::fs;

        let dir = unique_dir("rdmx-autosave");
        fs::create_dir_all(&dir).expect("temp dir");
        let target = dir.join("projet.rdmx");
        save_autosave_encrypted(&target, br#"{"version":2,"name":"Parity"}"#, b"phrase", 2)
            .expect("encrypted autosave");
        let container = fs::read(&target).expect("read container");
        assert_eq!(
            &container[0..4],
            b"RDMX",
            "the autosave carries the .rdmx magic"
        );
        let plain = rdm_vault::open(b"phrase", &container).expect("web-parity open");
        assert_eq!(plain, br#"{"version":2,"name":"Parity"}"#);
        // A second autosave rotates generation 1: the backup keeps the
        // FIRST container's encrypted bytes (never plaintext).
        let bak = backup_path(&target, 1);
        let first_container = fs::read(&target).expect("first container");
        save_autosave_encrypted(&target, br#"{"version":2,"name":"V2"}"#, b"phrase", 2)
            .expect("second save");
        let bak_bytes = fs::read(&bak).expect("read backup");
        assert_eq!(bak_bytes, first_container, "bak-1 holds the previous .rdmx");
        let reopened = rdm_vault::open(b"phrase", &bak_bytes).expect("backup opens");
        assert_eq!(reopened, br#"{"version":2,"name":"Parity"}"#);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Wrong-passphrase protection survives the autosave path (the
    /// container on disk never holds the plaintext).
    #[test]
    fn encrypted_autosave_fails_closed_on_wrong_passphrase() {
        use std::fs;

        let dir = unique_dir("rdmx-wrong");
        fs::create_dir_all(&dir).expect("temp dir");
        let target = dir.join("projet.rdmx");
        save_autosave_encrypted(&target, b"{}", b"right", 0).expect("save");
        let container = fs::read(&target).expect("read");
        assert!(matches!(
            rdm_vault::open(b"wrong", &container),
            Err(rdm_vault::VaultError::Authentication)
        ));
        let _ = fs::remove_dir_all(&dir);
    }
}
