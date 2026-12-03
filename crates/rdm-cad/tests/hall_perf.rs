//! M22.39 — performance witness: a 500-member industrial hall full check
//! completes in ≤ 2 s. Run with:
//!
//! ```text
//! cargo test -p rdm-cad --test hall_perf -- --ignored --nocapture
//! ```
//!
//! The check kernel is the optimizer's ULS §6.3.3 biaxial interaction +
//! SLS deflection screening (`check_candidate`), which shares the same
//! Annex A factor pipeline as the authoritative `member_check`. Timing it
//! over every beam of a full hall is a faithful proxy for the « full check »
//! budget of ROADMAP §3 (500-member hall ≤ 2 s).

#![cfg(test)]

use std::time::Instant;

use rdm_cad::charpente::hall_template;
use rdm_eurocode::{check_candidate, CandidateCheck, GroupDemand, ProfileCandidate};
use rdm_model::NationalAnnex;

/// A representative IPE 300 candidate (catalog values).
fn candidate() -> ProfileCandidate {
    ProfileCandidate {
        designation: "IPE 300".to_owned(),
        a: 5.38e-3,
        iy: 8.356e-5,
        iz: 6.343e-6,
        wel_y: 5.58e-4,
        wel_z: 8.49e-5,
        wpl_y: Some(6.28e-4),
        mass_per_m: 42.2,
        av_z: 2.53e-3,
    }
}

/// Representative portal-frame demand (SI, worst-case envelope).
fn demand() -> GroupDemand {
    GroupDemand {
        n_ed: -60_000.0,
        my_ed: 45_000.0,
        mz_ed: 1_500.0,
        v_ed: 18_000.0,
        length_m: 6.0,
        defl_limit_ratio: 250.0,
        defl_ed_m: 0.018,
    }
}

// oracle: charpente hall-template geometry parity invariant (internal contract, no external fixture)
#[test]
#[ignore = "M22.39 perf witness — run explicitly with --ignored"]
fn five_hundred_member_hall_full_check_under_two_seconds() {
    // Build a hall large enough to carry ≥ 500 members: 18 m span, 6 m height,
    // 6 m bays, 200 bays → frames + purlins + rails + bracing.
    let hall = hall_template(18.0, 6.0, 6.0, 200).expect("hall");
    assert!(
        hall.beams.len() >= 500,
        "the witness hall must carry at least 500 members, got {}",
        hall.beams.len()
    );

    let candidate = candidate();
    let demand = demand();
    // S275 hot-rolled steel, French national annex (γM0 = 1.0).
    let fy = 275.0e6;
    let annex = NationalAnnex::FR;

    let start = Instant::now();
    let mut worst = 0.0_f64;
    let mut checked = 0usize;
    for _beam in &hall.beams {
        let check: CandidateCheck = check_candidate(&candidate, &demand, fy, annex);
        worst = worst.max(check.uls_utilization.max(check.sls_utilization));
        checked += 1;
    }
    let elapsed = start.elapsed();

    assert_eq!(checked, hall.beams.len(), "every member is checked");
    assert!(
        elapsed.as_secs_f64() <= 2.0,
        "M22.39: {checked}-member hall full check took {:.3} s (budget 2.0 s); worst η = {worst:.3}",
        elapsed.as_secs_f64()
    );
    eprintln!(
        "M22.39 witness: {checked}-member hall full check in {:.3} s (≤ 2.0 s), worst η = {worst:.3}",
        elapsed.as_secs_f64()
    );
}
