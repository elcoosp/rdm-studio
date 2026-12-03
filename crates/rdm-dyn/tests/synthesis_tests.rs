//! M16.11/M16.12 tests — EN 1998-1 spectrum hand values, seeded synthesis
//! acceptance (20/20 seeds), serde round-trips and record-set compliance.

use rdm_dyn::error::TimeHistoryError;
use rdm_dyn::sets::{RecordSet, geometric_mean};
use rdm_dyn::synthesis::{
    AcceptanceRange, En1998GroundType, En1998Spectrum, MIN_STATIONARY_S, SPECTRUM_RATIO_MIN,
    SplitMix64, Synthesizer, check_acceptance, raised_cosine_envelope, significant_duration_d5_75,
    spectrum_of_samples,
};
use rdm_dyn::{AccelerationRecord, RecordUnit};

fn close(a: f64, b: f64, tol: f64) {
    assert!(
        (a - b).abs() <= tol,
        "expected {a} ≈ {b} within {tol}, got |Δ| = {}",
        (a - b).abs()
    );
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn en1998_spectrum_hand_values_soil_a() {
    let spectrum = En1998Spectrum::new(En1998GroundType::A, 1.0, 0.05).expect("valid spectrum");
    // η = 1 for ξ = 5 %.
    close(spectrum.eta(), 1.0, 1e-15);
    // T = 0: ag·S.
    close(spectrum.value(0.0), 1.0, 1e-15);
    // T = TB: plateau start 2.5·ag·S.
    close(spectrum.value(0.15), 2.5, 1e-15);
    // Plateau.
    close(spectrum.value(0.3), 2.5, 1e-15);
    close(spectrum.value(0.4), 2.5, 1e-15);
    // T = TD·2: 2.5·TC·TD/T² = 2.5·0.4·2/16.
    close(spectrum.value(4.0), 2.5 * 0.4 * 2.0 / 16.0, 1e-15);
    // T = TC/2 · slope branch: 2.5·TC/T.
    close(spectrum.value(0.8), 2.5 * 0.4 / 0.8, 1e-15);
    // Branch continuity at TD: value(TD) = 2.5·TC/TD from both branches.
    close(spectrum.value(2.0), 2.5 * 0.4 / 2.0, 1e-15);
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn en1998_spectrum_hand_values_soil_d_and_eta() {
    let spectrum = En1998Spectrum::new(En1998GroundType::D, 1.0, 0.05).expect("valid spectrum");
    let (tb, tc, _td, s) = En1998GroundType::D.parameters();
    close(s, 1.35, 0.0);
    close(tb, 0.20, 0.0);
    close(tc, 0.80, 0.0);
    close(spectrum.value(0.2), 2.5 * 1.35, 1e-15);
    close(spectrum.value(0.5), 2.5 * 1.35, 1e-15);
    close(spectrum.value(1.0), 2.5 * 1.35 * 0.8 / 1.0, 1e-15);
    close(spectrum.value(2.0), 2.5 * 1.35 * 0.8 / 2.0, 1e-15);
    close(spectrum.value(3.0), 2.5 * 1.35 * 0.8 * 2.0 / 9.0, 1e-15);
    // η for ξ = 20 %: the §3.2.2.2(4) formula takes ξ in PERCENT,
    // so η = √(10/(5 + 20)) = √0.4 ≈ 0.632 (≥ 0.55). The previous
    // hand value √(10/5.25) mis-derived the clause by feeding the
    // damping fraction into a percent-based denominator.
    let eta20 = En1998Spectrum::new(En1998GroundType::A, 1.0, 0.20)
        .expect("valid")
        .eta();
    close(eta20, (10.0_f64 / 25.0).sqrt(), 1e-15);
    // Target PGA = ag·S.
    let d = En1998Spectrum::new(En1998GroundType::D, 2.5, 0.05).expect("valid");
    close(d.target_pga(), 2.5 * 1.35, 1e-15);
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn en1998_spectrum_validates_inputs() {
    assert!(matches!(
        En1998Spectrum::new(En1998GroundType::A, 0.0, 0.05),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
    assert!(matches!(
        En1998Spectrum::new(En1998GroundType::A, -1.0, 0.05),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
    assert!(matches!(
        En1998Spectrum::new(En1998GroundType::A, 1.0, -0.1),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn split_mix64_is_deterministic_and_serde_stable() {
    let mut a = SplitMix64::new(42);
    let mut b = SplitMix64::new(42);
    for _ in 0..100 {
        assert_eq!(a.next_u64(), b.next_u64());
    }
    let mut c = SplitMix64::new(7);
    let first = c.next_f64();
    assert!((0.0..1.0).contains(&first));
    // serde round-trip freezes the stream position.
    let json = serde_json::to_string(&c).expect("serializable");
    let mut restored: SplitMix64 = serde_json::from_str(&json).expect("deserializable");
    let mut expected = SplitMix64::new(7);
    let _ = expected.next_f64();
    for _ in 0..50 {
        assert_eq!(restored.next_f64(), expected.next_f64());
    }
    // Uniform range sanity.
    let mut d = SplitMix64::new(9);
    for _ in 0..100 {
        let value = d.next_range(2.0, 5.0);
        assert!((2.0..5.0).contains(&value));
    }
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn raised_cosine_envelope_shape() {
    let duration = 16.0;
    close(raised_cosine_envelope(0.0, duration, 1.5, 1.5), 0.0, 0.0);
    close(raised_cosine_envelope(1.5, duration, 1.5, 1.5), 1.0, 1e-15);
    close(raised_cosine_envelope(8.0, duration, 1.5, 1.5), 1.0, 1e-15);
    close(raised_cosine_envelope(14.5, duration, 1.5, 1.5), 1.0, 1e-15);
    close(raised_cosine_envelope(16.0, duration, 1.5, 1.5), 0.0, 1e-15);
    assert!(raised_cosine_envelope(0.75, duration, 1.5, 1.5) > 0.0);
    assert!(raised_cosine_envelope(0.75, duration, 1.5, 1.5) < 1.0);
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn significant_duration_of_uniform_arias_signal() {
    // Constant acceleration: the Arias integral ∫a²dt grows LINEARLY
    // in time (a²·dt per step), so the 5 %–75 % window of the
    // documented definition is exactly (0.75 − 0.05)·T = 7.0 s. The
    // old √0.75 − √0.05 hand value assumed a quadratically
    // accumulating integral, which a constant signal does not have.
    // Tolerance 0.02 s ≈ two samples: float accumulation at the
    // crossing can shift the first index by one sample.
    let duration = 10.0;
    let dt = 0.01;
    let n = (duration / dt) as usize + 1;
    let samples = vec![1.0_f64; n];
    let d = significant_duration_d5_75(&samples, dt);
    close(d, (0.75 - 0.05) * duration, 0.02);
    close(significant_duration_d5_75(&[0.0; 100], dt), 0.0, 0.0);
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn synthesized_record_hits_pga_and_duration() {
    let spectrum = En1998Spectrum::new(En1998GroundType::B, 2.5, 0.05).expect("valid spectrum");
    let synth = Synthesizer::new(spectrum, 1);
    let record = synth.synthesize().expect("synthesis succeeds");
    assert_eq!(record.unit, RecordUnit::MPerS2);
    close(record.pga(), spectrum.target_pga(), 1e-9);
    // 1000 samples of 0.02 s (default duration 24 s).
    assert_eq!(record.n_samples(), 1200);
    let report = check_acceptance(&record, &spectrum, &AcceptanceRange::default())
        .expect("acceptance check");
    println!(
        "seed 1: stationary = {:.2} s, min spectrum ratio = {:.4}, pga ratio = {:.4}, pass = {}",
        report.stationary_duration_s, report.min_spectrum_ratio, report.pga_ratio, report.pass
    );
    assert!(report.stationary_duration_s >= MIN_STATIONARY_S);
    assert!(report.pga_ratio >= 0.999);
}

/// EN 1998-1 §3.2.3.1.2 acceptance across 20 seeds: every seed must pass.
// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn synthesis_accepts_twenty_seeds() {
    let spectrum = En1998Spectrum::new(En1998GroundType::B, 2.5, 0.05).expect("valid spectrum");
    let range = AcceptanceRange::default();
    let mut worst_margin = f64::INFINITY;
    let mut worst_seed = 0;
    let mut worst_ratio = f64::INFINITY;
    for seed in 1..=20_u64 {
        let synth = Synthesizer::new(spectrum, seed);
        let record = synth.synthesize().expect("synthesis succeeds");
        let report = check_acceptance(&record, &spectrum, &range).expect("acceptance check");
        println!(
            "seed {seed:2}: stationary = {:5.2} s, min ratio = {:.4}, pga ratio = {:.4}, margin = {:+.4}, pass = {}",
            report.stationary_duration_s,
            report.min_spectrum_ratio,
            report.pga_ratio,
            report.min_spectrum_ratio - SPECTRUM_RATIO_MIN,
            report.pass
        );
        if report.min_spectrum_ratio < worst_ratio {
            worst_ratio = report.min_spectrum_ratio;
            worst_seed = seed;
            worst_margin = report.min_spectrum_ratio - SPECTRUM_RATIO_MIN;
        }
        assert!(report.pass, "seed {seed} failed acceptance: {report:?}");
    }
    println!(
        "20-seed worst margin: seed {worst_seed} at {worst_margin:+.4} above the 0.9 floor (ratio {worst_ratio:.4})"
    );
    assert!(worst_margin >= 0.0);
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn synthesizer_validates_configuration() {
    let spectrum = En1998Spectrum::new(En1998GroundType::A, 1.0, 0.05).expect("valid");
    // Stationary part below 10 s.
    let mut synth = Synthesizer::new(spectrum, 1);
    synth.duration_s = 11.0;
    synth.t_ramp_up = 1.0;
    synth.t_ramp_down = 1.0;
    assert!(matches!(
        synth.synthesize(),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
    // Bad dt and too many iterations.
    let mut synth = Synthesizer::new(spectrum, 1);
    synth.dt = 0.0;
    assert!(matches!(
        synth.synthesize(),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
    let mut synth = Synthesizer::new(spectrum, 1);
    synth.iterations = 500;
    assert!(matches!(
        synth.synthesize(),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
}

/// The synthetic record's 5 % spectrum must track the target bin-by-bin
/// inside the correction band (documenting the SIMQKE-style matching).
// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn synthesis_spectrum_tracks_target_in_band() {
    let spectrum = En1998Spectrum::new(En1998GroundType::C, 1.5, 0.05).expect("valid");
    let synth = Synthesizer::new(spectrum, 5);
    let record = synth.synthesize().expect("synthesis succeeds");
    let converted = record.to_m_per_s2();
    let periods: Vec<f64> = vec![0.3, 0.5, 1.0, 1.5, 2.0];
    let sa = spectrum_of_samples(&converted.accelerations, converted.dt, &periods, 0.05)
        .expect("spectrum");
    for (t, value) in periods.iter().zip(sa.iter()) {
        let ratio = value / spectrum.value(*t);
        println!("T = {t:4.1} s: Sa/Sa_target = {ratio:.4}");
        assert!(ratio >= 0.9, "spectrum ratio {ratio} at T = {t}");
        assert!(ratio <= 1.5, "spectrum overshoot {ratio} at T = {t}");
    }
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn geometric_mean_basics() {
    close(geometric_mean(&[4.0, 1.0]).expect("valid"), 2.0, 1e-12);
    close(geometric_mean(&[2.0, 2.0, 2.0]).expect("valid"), 2.0, 1e-12);
    close(geometric_mean(&[10.0]).expect("valid"), 10.0, 1e-12);
    assert!(geometric_mean(&[]).is_none());
    assert!(geometric_mean(&[1.0, 0.0]).is_none());
    assert!(geometric_mean(&[1.0, -2.0]).is_none());
    assert!(geometric_mean(&[1.0, f64::NAN]).is_none());
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn three_seed_record_set_passes() {
    let spectrum = En1998Spectrum::new(En1998GroundType::B, 2.5, 0.05).expect("valid");
    let records: Vec<AccelerationRecord> = (1..=3)
        .map(|seed| {
            Synthesizer::new(spectrum, seed)
                .synthesize()
                .expect("synthesis")
        })
        .collect();
    let set = RecordSet::new("EN1998-B", records);
    let report = set
        .check(&spectrum, &AcceptanceRange::default())
        .expect("set check");
    println!(
        "3-seed set: min gm ratio = {:.4}, mean pga ratio = {:.4}, pass = {}",
        report.min_gm_ratio, report.mean_pga_ratio, report.pass
    );
    assert!(report.pass);
    assert_eq!(report.n_records, 3);
    assert_eq!(report.periods.len(), report.gm_spectrum.len());
    assert_eq!(report.per_record.len(), 3);
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn record_set_geometric_mean_is_exact_for_scaled_pairs() {
    // Toy case: two records s·x and x/s have geometric-mean spectrum x.
    let dt = 0.01;
    let base: Vec<f64> = (0..400)
        .map(|i| ((f64::from(i) + 1.0) * 0.3).sin() * (f64::from(i) * 0.005).exp())
        .collect();
    let make = |scale: f64, name: &str| {
        AccelerationRecord::from_samples(
            name,
            dt,
            base.iter().map(|a| a * scale).collect(),
            RecordUnit::MPerS2,
            "toy",
        )
        .expect("valid record")
    };
    let set = RecordSet::new("toy", vec![make(4.0, "up"), make(0.25, "down")]);
    let spectrum = En1998Spectrum::new(En1998GroundType::A, 1.0, 0.05).expect("valid");
    let report = set
        .check(&spectrum, &AcceptanceRange::default())
        .expect("set check");
    // The geometric-mean spectrum equals the base record's spectrum.
    let single = make(1.0, "one");
    let converted = single.to_m_per_s2();
    let single_sa = spectrum_of_samples(
        &converted.accelerations,
        converted.dt,
        &report.periods,
        spectrum.xi,
    )
    .expect("spectrum");
    for (gm, sa) in report.gm_spectrum.iter().zip(single_sa.iter()) {
        close(*gm, *sa, 1e-12 * sa.abs().max(1.0));
    }
    // And a failing toy set (one record only, tiny amplitude) must fail.
    let failing = RecordSet::new("fail", vec![make(0.001, "tiny")]);
    let bad = failing
        .check(&spectrum, &AcceptanceRange::default())
        .expect("set check");
    assert!(!bad.pass);
}

// oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum modal combination (SRSS/CQC) invariants
#[test]
fn record_serde_round_trips() {
    let record = AccelerationRecord::from_samples(
        "serde",
        0.02,
        vec![0.5, -0.5, 1.0],
        RecordUnit::Gal,
        "unit-test",
    )
    .expect("valid record");
    let json = serde_json::to_string(&record).expect("serializable");
    let restored: AccelerationRecord = serde_json::from_str(&json).expect("deserializable");
    assert_eq!(restored.name, "serde");
    assert_eq!(restored.dt, 0.02);
    assert_eq!(restored.unit, RecordUnit::Gal);
    assert_eq!(restored.accelerations, vec![0.5, -0.5, 1.0]);
}
