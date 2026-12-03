//! M18.15 DoD — kill-during-save: a real child process is SIGKILLed at a
//! random point inside the save loop; the target project file must be
//! EITHER the previous complete payload OR the next complete payload —
//! never truncated, never a mix, never empty. The temp+fsync+rename
//! protocol makes the crash window invisible by construction; this test
//! proves it against actual process death.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rdm-desktop-kill-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn child_path() -> &'static str {
    env!("CARGO_BIN_EXE_crash-child")
}

/// The target content must always be a complete 8 MiB payload (all 'x').
fn assert_target_intact(target: &Path) {
    let bytes = std::fs::read(target).expect("target readable");
    assert_eq!(
        bytes.len(),
        8 * 1024 * 1024,
        "target length {} — a truncated save was observed!",
        bytes.len()
    );
    assert!(
        bytes.iter().all(|b| *b == b'x'),
        "target contains non-payload bytes — a partial save was observed!"
    );
}

// oracle: atomic-write crash-safety invariant (internal contract, no external fixture)
#[test]
fn kill_during_save_never_corrupts_the_target() {
    let dir = temp_dir("kill");
    let target = dir.join("projet.rdm");
    rdm_desktop_core::save::save_atomic(&target, &vec![b'x'; 8 * 1024 * 1024], 0)
        .expect("seed save");
    let mut child = Command::new(child_path())
        .arg("save-loop-until-killed")
        .arg(&target)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("child spawns");
    // Give the child a few save generations, then SIGKILL at an arbitrary
    // point of the loop (very likely inside a write/sync/rename window).
    std::thread::sleep(Duration::from_millis(350));
    let killed = kill_child(child.id());
    assert!(killed, "child killed");
    let _ = child.wait();
    assert_target_intact(&target);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Several kill rounds at different phases of the loop.
// oracle: atomic-write crash-safety invariant (internal contract, no external fixture)
#[test]
fn repeated_kills_at_random_phases_keep_the_target_complete() {
    let dir = temp_dir("phases");
    let target = dir.join("projet.rdm");
    // Seed one complete payload so even a kill in the FIRST milliseconds
    // of the child (before its first rename) reads a complete file.
    rdm_desktop_core::save::save_atomic(&target, &vec![b'x'; 8 * 1024 * 1024], 0)
        .expect("seed save");
    for delay_ms in [5_u64, 60, 130, 210, 310] {
        let mut child = Command::new(child_path())
            .arg("save-loop-until-killed")
            .arg(&target)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("child spawns");
        std::thread::sleep(Duration::from_millis(delay_ms));
        assert!(kill_child(child.id()), "killed at {delay_ms} ms");
        let _ = child.wait();
        assert_target_intact(&target);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Death BEFORE the rename leaves the previous content byte-identical.
// oracle: atomic-write crash-safety invariant (internal contract, no external fixture)
#[test]
fn death_before_rename_preserves_the_previous_content() {
    let dir = temp_dir("prerename");
    let target = dir.join("projet.rdm");
    rdm_desktop_core::save::save_atomic(&target, b"previous-content", 0).expect("seed save");
    let output = Command::new(child_path())
        .arg("die-before-rename")
        .arg(&target)
        .output()
        .expect("child runs");
    assert_eq!(output.status.code(), Some(9), "child exited pre-rename");
    assert_eq!(
        std::fs::read(&target).expect("read target"),
        b"previous-content",
        "the pre-rename crash window never touches the target"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// POSIX `kill(pid, SIGKILL)` without a libc crate dependency (the
/// symbol is already linked by the Rust std on unix targets).
fn kill_child(pid: u32) -> bool {
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        // SAFETY: sends SIGKILL to the spawned child pid.
        unsafe { kill(i32::try_from(pid).unwrap_or(-1), 9) == 0 }
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}
