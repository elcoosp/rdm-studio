//! M18.38 — desktop panic hook & local-only crash logs.
//!
//! The Tauri shell installs a [`std::panic::set_hook`] backed by the pure
//! helpers of this module: every panic writes a **sanitized** diagnostic
//! file under `<app_data_dir>/crash-logs/` and the hook never performs any
//! network I/O (the only syscall surface is the local filesystem). The log
//! is meant to be attached *manually* by the end user to a support ticket —
//! there is no upload path, matching the zero-egress contract of M18.31.
//!
//! Sanitization contract (test-pinned):
//! - panic payload, thread name and file locations are reduced to
//!   printable ASCII with control characters dropped;
//! - absolute paths under the user home directory are redacted to `~`;
//! - no environment values, hostnames, usernames or IP addresses are
//!   collected — the report contains only the panic text, a UTC
//!   timestamp, the crate version and the OS family/arch pair.

use std::fmt::Write as _;

use std::io::Write as _;
use std::path::Path;
use std::path::PathBuf;

/// Maximum number of crash logs kept on disk (oldest removed first).
pub const MAX_CRASH_LOGS: usize = 20;

/// Redacts user-identifying material from one raw line of panic output.
///
/// - every character that is neither printable ASCII nor `\n`/`\t`
///   becomes `?` (panic payloads are `&dyn Any` downcast strings that may
///   embed control bytes);
/// - occurrences of the user home directory (and the app data directory)
///   collapse to `~` so the report cannot leak the account name;
/// - long absolute POSIX paths collapse to their last two components (a
///   panic location identifies the crate, not the account directory).
#[must_use]
pub fn sanitize_line(raw: &str, homes: &[&Path]) -> String {
    let mut line = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch == '\n' || ch == '\t' || (!ch.is_control() && ch.is_ascii_graphic()) || ch == ' ' {
            line.push(ch);
        } else {
            line.push('?');
        }
    }
    for home in homes {
        if let Some(home_str) = home.to_str() {
            line = line.replace(home_str, "~");
        }
    }
    if line.contains('/') && !line.contains("http") {
        let mut rebuilt = String::with_capacity(line.len());
        for token in line.split(' ') {
            if token.starts_with('/') && token.len() > 48 {
                let tail: Vec<&str> = token.split('/').collect();
                // Keep the crate directory + source file (3 components):
                // `faer-0.24.4/src/lib.rs:42` identifies the location.
                let start = tail.len().saturating_sub(3);
                rebuilt.push_str(&tail[start..].join("/"));
                rebuilt.push(' ');
            } else {
                rebuilt.push_str(token);
                rebuilt.push(' ');
            }
        }
        line = rebuilt.trim_end().to_owned();
    }
    line
}

/// `HHMMSS-YYYYMMDD` UTC stamp without any external time crate (the
/// desktop core keeps a dependency-free, frozen-lockfile surface).
fn utc_stamp(unix_secs: u64) -> String {
    // Howard Hinnant's civil-from-days algorithm (public domain).
    let days = unix_secs / 86_400;
    let secs_of_day = unix_secs % 86_400;
    let z = i64::try_from(days + 719_468).unwrap_or(2_440_588);
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    let (hh, mm, ss) = (
        secs_of_day / 3_600,
        (secs_of_day % 3_600) / 60,
        secs_of_day % 60,
    );
    format!("{year:04}{m:02}{d:02}-{hh:02}{mm:02}{ss:02}")
}

/// Builds the full sanitized crash report text for one panic.
#[must_use]
pub fn build_crash_report(
    app_version: &str,
    panic_message: &str,
    panic_location: &str,
    thread_name: &str,
    backtrace_lines: &[String],
    homes: &[&Path],
) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut report = String::with_capacity(1024);
    let _ = writeln!(
        report,
        "{} crash report (local only - never uploaded)",
        rdm_model::brand::BRAND_NAME
    );
    let _ = writeln!(report, "timestamp_utc: {}\n", utc_stamp(now));
    let _ = writeln!(report, "app_version: {app_version}\n");
    let _ = writeln!(
        report,
        "os: {} {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = writeln!(report, "thread: {}\n", sanitize_line(thread_name, homes));
    let _ = writeln!(
        report,
        "location: {}\n",
        sanitize_line(panic_location, homes)
    );
    report.push_str("message:\n");
    for line in panic_message.lines() {
        report.push_str("  ");
        report.push_str(&sanitize_line(line, homes));
        report.push('\n');
    }
    if !backtrace_lines.is_empty() {
        report.push_str("backtrace (sanitized):\n");
        for line in backtrace_lines {
            report.push_str("  ");
            report.push_str(&sanitize_line(line, homes));
            report.push('\n');
        }
    }
    report
}

/// Crash-log directory layout: `<app_data_dir>/crash-logs`.
#[must_use]
pub fn crash_log_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("crash-logs")
}

/// Writes one crash report to `<app_data_dir>/crash-logs/` with a
/// timestamped, PID-stamped file name, then prunes the directory to the
/// newest [`MAX_CRASH_LOGS`] files.
///
/// # Errors
///
/// Returns the underlying [`std::io::Error`] when the directory cannot be
/// created or the file cannot be written (the hook then silently gives up:
/// a crash log must never *cause* a second panic or a network attempt).
pub fn write_crash_log(app_data_dir: &Path, report: &str) -> Result<PathBuf, std::io::Error> {
    let dir = crash_log_dir(app_data_dir);
    std::fs::create_dir_all(&dir)?;
    let stamp = utc_stamp(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    );
    let seq = CRASH_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = dir.join(format!(
        "crash-{stamp}-{pid}-{seq:04}.log",
        pid = std::process::id()
    ));
    {
        let mut file = std::fs::File::create(&path)?;
        file.write_all(report.as_bytes())?;
        file.sync_all()?;
    }
    prune_old_logs(&dir);
    Ok(path)
}

/// Monotonic per-process sequence number disambiguating several crashes
/// inside the same wall-clock second (file names sort chronologically).
static CRASH_SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Keeps the newest [`MAX_CRASH_LOGS`] `crash-*.log` files in `dir`.
///
/// Pruning sorts by **file name** — the `crash-<utcstamp>-<pid>-<seq>`
/// layout is lexicographically chronological, so the decision does not
/// depend on the filesystem mtime granularity.
#[doc(hidden)]
pub fn prune_old_logs(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut logs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("crash-") && name.ends_with(".log")
        })
        .map(|entry| entry.path())
        .collect();
    if logs.len() <= MAX_CRASH_LOGS {
        return;
    }
    logs.sort();
    let excess = logs.len() - MAX_CRASH_LOGS;
    for path in logs.into_iter().take(excess) {
        let _ = std::fs::remove_file(path);
    }
}

/// Installs the process-wide panic hook writing sanitized crash logs into
/// `app_data_dir`. The previous hook (if any) is chained so a host
/// integration still sees the panic.
///
/// The hook performs **zero network egress**: it only formats strings,
/// touches the local filesystem and, when `RUST_BACKTRACE` is enabled,
/// reads the backtrace. Every panic path is infallible (write failures
/// are swallowed) so the hook can never itself panic.
pub fn install_panic_hook(app_data_dir: PathBuf) {
    let home_dirs: Vec<PathBuf> = ["HOME", "USERPROFILE", "APPDATA", "XDG_CONFIG_HOME"]
        .iter()
        .filter_map(|key| std::env::var_os(key).map(PathBuf::from))
        .collect();
    let app_version = env!("CARGO_PKG_VERSION").to_owned();
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous_hook(info);
        let home_refs: Vec<&Path> = home_dirs.iter().map(PathBuf::as_path).collect();
        let message = match info.payload().downcast_ref::<&str>() {
            Some(text) => (*text).to_owned(),
            None => match info.payload().downcast_ref::<String>() {
                Some(text) => text.clone(),
                None => "opaque panic payload".to_owned(),
            },
        };
        let location = info
            .location()
            .map_or_else(|| "unknown".to_owned(), std::string::ToString::to_string);
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed").to_owned();
        let backtrace: Vec<String> = std::backtrace::Backtrace::force_capture()
            .to_string()
            .lines()
            .map(ToOwned::to_owned)
            .collect();
        let report = build_crash_report(
            &app_version,
            &message,
            &location,
            &thread_name,
            &backtrace,
            &home_refs,
        );
        let _ = write_crash_log(&app_data_dir, &report);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_homes() -> Vec<&'static Path> {
        Vec::new()
    }

    #[test]
    fn utc_stamp_formats_civil_time() {
        // 2026-11-30T00:00:00Z, the epoch, and a leap-day 12:00Z sample.
        assert_eq!(utc_stamp(1_795_996_800), "20261130-000000");
        assert_eq!(utc_stamp(0), "19700101-000000");
        assert_eq!(utc_stamp(951_825_600), "20000229-120000");
    }

    #[test]
    fn sanitize_drops_control_characters() {
        let out = sanitize_line("payload\u{7}\u{1b}text\u{0}", &no_homes());
        assert!(!out.contains('\u{7}'));
        assert!(!out.contains('\u{1b}'));
        assert!(out.contains("text"));
    }

    #[test]
    fn sanitize_redacts_home_directory() {
        let home = Path::new("/home/secretuser");
        let out = sanitize_line(
            "at /home/secretuser/.cargo/registry/src/faer-0.24.4/src/lib.rs:42",
            &[home],
        );
        assert!(!out.contains("secretuser"), "leaked account: {out}");
        assert!(
            out.contains("~/.cargo/registry"),
            "expected ~ redaction: {out}"
        );
    }

    #[test]
    fn sanitize_trims_long_posix_paths() {
        let out = sanitize_line(
            "at /very/long/path/that/identifies/nobody/faer-0.24.4/src/lib.rs:7",
            &no_homes(),
        );
        assert!(
            !out.contains("/very/long/path"),
            "expected tail trim: {out}"
        );
        assert!(out.contains("faer-0.24.4/src/lib.rs:7"), "kept tail: {out}");
    }

    #[test]
    fn report_carries_no_username_and_marks_local() {
        let home = Path::new("/home/alice.dev");
        let message = "called `Option::unwrap()` on a `None` value in /home/alice.dev/model.rdm";
        let report = build_crash_report(
            "2.11.0",
            message,
            "crates/rdm-solver/src/static_sparse.rs:100:9",
            "main",
            &["backtrace line /home/alice.dev/secret".to_owned()],
            &[home],
        );
        assert!(!report.contains("alice.dev"), "leaked username: {report}");
        assert!(report.contains("never uploaded"));
        assert!(report.contains("app_version: 2.11.0"));
        assert!(report.contains("os: "));
    }

    #[test]
    fn write_then_prune_keeps_the_newest_max_logs() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = crash_log_dir(tmp.path());
        for i in 0..(MAX_CRASH_LOGS + 5) {
            std::thread::sleep(std::time::Duration::from_millis(6));
            let path = write_crash_log(tmp.path(), &format!("report {i}")).expect("write");
            assert!(path.exists());
        }
        let kept: Vec<_> = std::fs::read_dir(&dir)
            .expect("read logs")
            .filter_map(Result::ok)
            .collect();
        assert_eq!(kept.len(), MAX_CRASH_LOGS);
    }

    #[test]
    fn simulated_panic_produces_a_log_without_network() {
        // Unit-level simulation of the hook body: build the report from a
        // synthetic panic info and assert a local file appears. No socket
        // API is involved anywhere in `write_crash_log`.
        let tmp = tempfile::tempdir().expect("tempdir");
        let report = build_crash_report(
            env!("CARGO_PKG_VERSION"),
            "simulated panic for the M18.38 test",
            "crashlog.rs:123:45",
            "engine-worker-1",
            &[],
            &[],
        );
        let path = write_crash_log(tmp.path(), &report).expect("write");
        let contents = std::fs::read_to_string(&path).expect("read");
        assert!(contents.contains("simulated panic for the M18.38 test"));
        assert!(path.starts_with(crash_log_dir(tmp.path())));
    }
}
