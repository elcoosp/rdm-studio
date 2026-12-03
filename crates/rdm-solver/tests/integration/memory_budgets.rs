//! M17.14 — memory budgets: every §3 witness model must stay under a
//! measured 1.2 GB peak. The probe binary is spawned per scenario in a
//! fresh process (its counting allocator tracks the live-heap peak and the
//! Linux `VmHWM` RSS is printed for cross-checking).

use std::process::Command;

/// 1.2 GB — the ROADMAP §3 peak that "fails" the budget.
const LIMIT_MIB: usize = 1_200;

fn probe_peak_mib(scenario: &str) -> usize {
    let exe = env!("CARGO_BIN_EXE_mem_probe");
    let out = Command::new(exe)
        .arg(scenario)
        .output()
        .unwrap_or_else(|e| panic!("mem_probe {scenario} failed to run: {e}"));
    assert!(
        out.status.success(),
        "mem_probe {scenario} exited {:?}: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout
        .lines()
        .find(|l| l.starts_with("SCENARIO "))
        .unwrap_or_else(|| panic!("mem_probe {scenario} printed no SCENARIO line: {stdout}"));
    let peak = line
        .split_whitespace()
        .find_map(|tok| tok.strip_prefix("peak_heap="))
        .map_or_else(
            || panic!("unparsable probe line: {line}"),
            |v| v.trim_end_matches(" MiB"),
        );
    peak.parse::<usize>()
        .unwrap_or_else(|e| panic!("unparsable peak in {line}: {e}"))
}

fn assert_under_budget(scenario: &str) {
    let peak = probe_peak_mib(scenario);
    // The §3 budgets are RELEASE-profile numbers (M17.14/M18.08: the
    // witness runs are `cargo run --release` / `cargo test --release`).
    // In the debug profile faer's scratch estimators inflate far past the
    // real footprint (6 GiB *requested* on a 2-vCPU/4 GiB sandbox without
    // being touched), so a debug run only records the measurement.
    if cfg!(debug_assertions) {
        println!(
            "cargo:scenario={scenario} debug-profile peak={peak} MiB (recorded, not asserted — budgets are release numbers)"
        );
        return;
    }
    assert!(
        peak < LIMIT_MIB,
        "{scenario} peaked at {peak} MiB ≥ the {LIMIT_MIB} MiB budget"
    );
    println!("cargo:scenario={scenario} peak={peak} MiB (< {LIMIT_MIB} MiB)");
}

// oracle: memory-footprint budget invariant (internal contract, no external fixture)
#[test]
fn static_10k_nodes_stays_under_1_2gib() {
    assert_under_budget("static-10k");
}

// oracle: memory-footprint budget invariant (internal contract, no external fixture)
#[test]
fn alpha_cr_stays_under_1_2gib() {
    assert_under_budget("alpha-cr");
}

// oracle: memory-footprint budget invariant (internal contract, no external fixture)
#[test]
fn shell_20k_dof_stays_under_1_2gib() {
    assert_under_budget("shell-20k");
}
