//! Crash-safe save child process (M18.15 kill test helper): modes driven
//! by argv so the integration test can spawn a real process and SIGKILL
//! it mid-save. Never linked into the desktop shell.

use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_default();
    let target = PathBuf::from(args.next().unwrap_or_default());
    match mode.as_str() {
        // Writes the temp file only and exits WITHOUT renaming — the
        // pre-rename crash window.
        "die-before-rename" => {
            let temp = target.with_file_name(format!(
                ".{}.tmp-{}",
                target.file_name().map_or_else(
                    || "project.rdm".to_owned(),
                    |n| n.to_string_lossy().into_owned()
                ),
                std::process::id()
            ));
            let mut file = std::fs::File::create(&temp).expect("temp");
            file.write_all(b"partial-wri").expect("partial write");
            file.sync_all().expect("sync");
            std::process::exit(9);
        }
        // Saves a growing payload in a loop until killed — the parent
        // SIGKILLs mid-save and then inspects the target.
        "save-loop-until-killed" => {
            let mut generation = 0_u64;
            loop {
                let payload = vec![b'x'; 4 * 1024 * 1024].repeat(2);
                let _ = rdm_desktop_core::save::save_atomic(&target, &payload, 1);
                generation += 1;
                std::fs::write(
                    target.with_file_name("last-generation"),
                    generation.to_string(),
                )
                .expect("generation marker");
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        _ => {
            eprintln!("usage: crash-child <die-before-rename|save-loop-until-killed> <target>");
            std::process::exit(2);
        }
    }
}
