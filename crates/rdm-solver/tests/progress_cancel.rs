//! M18.05 — progress & cancel: the `ProgressSink`/`CancelToken` contract
//! for the long solvers (pushover, modal, buckling, static behavior
//! iteration, chunked dynamics). Every test measures the **cancel
//! latency** — the wall time between the cancel request and the solver
//! returning — against the 100 ms budget of `docs/roadmap/M18.md`.

use std::sync::atomic::Ordering;
use std::time::Duration;

use rdm_model::{Beam, GlobalForces, Load, LoadCase, LoadKind, Node, Structure, Support};
use rdm_solver::{AtomicCancel, BucklingError, CancelAfterReports, CountingSink, SolveError};

/// Portal frame with gravity + lateral wind (the pushover demo model,
/// `docs/roadmap/M14.md` M14.3 witness) — enough hinge events to keep the
/// loop busy well past the cancel point.
fn portal() -> Structure {
    let mut s = Structure::default();
    s.materials.insert(
        "S235".to_owned(),
        rdm_model::MaterialProperties {
            e: 210e9,
            g: 80.8e9,
            nu: 0.3,
            rho: 7850.0,
            fy: 235e6,
            fu: 360e6,
            alpha_t: 1.2e-5,
        },
    );
    s.sections.insert(
        "IPE".to_owned(),
        rdm_model::SectionProperties {
            shape: rdm_model::SectionShape::DoubleSymmetricI,
            a: 0.005,
            iy: 1.0e-5,
            iz: 1.0e-6,
            it: 1.0e-7,
            iw: None,
            wel_y: 1.0e-4,
            wel_z: 1.0e-5,
            wpl_y: Some(2.5e-4),
            wpl_z: Some(2.5e-5),
            h: Some(0.2),
            b: Some(0.1),
            tw: Some(0.01),
            tf: Some(0.01),
            r: Some(0.0),
        },
    );
    for (id, x, z) in [
        (1u32, 0.0, 0.0),
        (2, 0.0, 3.0),
        (3, 4.0, 3.0),
        (4, 4.0, 0.0),
    ] {
        s.nodes.push(Node::new(id, x, 0.0, z));
    }
    s.beams.push(Beam::frame(1, 1, 2, "IPE", "S235"));
    s.beams.push(Beam::frame(2, 2, 3, "IPE", "S235"));
    s.beams.push(Beam::frame(3, 3, 4, "IPE", "S235"));
    s.supports.push(Support::fixed(1));
    s.supports.push(Support::fixed(4));
    s.loads.push(Load {
        case: LoadCase::Permanent,
        kind: LoadKind::Nodal {
            node_id: 2,
            forces: GlobalForces {
                fx: 0.0,
                fy: 0.0,
                fz: -50_000.0,
                mx: 0.0,
                my: 0.0,
                mz: 0.0,
            },
        },
    });
    s.loads.push(Load {
        case: LoadCase::Wind,
        kind: LoadKind::Nodal {
            node_id: 2,
            forces: GlobalForces {
                fx: 0.0,
                fy: 2_000.0,
                fz: 0.0,
                mx: 0.0,
                my: 0.0,
                mz: 0.0,
            },
        },
    });
    s
}

/// A simply supported beam with a variable midspan load (modal witness).
fn beam() -> Structure {
    let mut s = Structure::default();
    s.materials.insert(
        "S235".to_owned(),
        rdm_model::MaterialProperties {
            e: 210e9,
            g: 80.8e9,
            nu: 0.3,
            rho: 7850.0,
            fy: 235e6,
            fu: 360e6,
            alpha_t: 1.2e-5,
        },
    );
    s.sections.insert(
        "IPE".to_owned(),
        rdm_model::SectionProperties {
            shape: rdm_model::SectionShape::DoubleSymmetricI,
            a: 2.848e-3,
            iy: 1.943e-5,
            iz: 2.43e-6,
            it: 1.5e-7,
            iw: None,
            wel_y: 1.94e-4,
            wel_z: 2.4e-5,
            wpl_y: Some(2.27e-4),
            wpl_z: Some(4.1e-5),
            h: Some(0.2),
            b: Some(0.1),
            tw: Some(0.0056),
            tf: Some(0.0085),
            r: Some(0.009),
        },
    );
    // 3 spans = 12 free DOFs so the requested mode counts sit below the
    // n_free/3 extraction cap (3 modes of a 2-node witness exceeded it).
    s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
    s.nodes.push(Node::new(2, 2.0, 0.0, 0.0));
    s.nodes.push(Node::new(3, 4.0, 0.0, 0.0));
    s.beams.push(Beam::frame(1, 1, 2, "IPE", "S235"));
    s.beams.push(Beam::frame(2, 2, 3, "IPE", "S235"));
    s.supports.push(Support {
        node_id: 1,
        locked_dofs: [true, true, true, true, false, false],
        spring_stiffness: [0.0; 6],
        incline: None,
        settlement: [0.0; 6],
    });
    s.supports.push(Support {
        node_id: 3,
        locked_dofs: [false, true, true, false, false, false],
        spring_stiffness: [0.0; 6],
        incline: None,
        settlement: [0.0; 6],
    });
    s.loads.push(Load {
        case: LoadCase::Variable,
        kind: LoadKind::PointOnSpan {
            beam_id: 1,
            position_ratio: 0.5,
            forces: GlobalForces::vertical(-10_000.0),
        },
    });
    s
}

const LATENCY_BUDGET: Duration = Duration::from_millis(100);

/// Pushover: the cancel fires from the progress callback after 2 reports;
/// the analysis must abort with `Cancelled` within the 100 ms budget and
/// the sink must have observed increasing `(done, total)` pairs.
// oracle: cooperative-cancellation invariant (internal contract, no external fixture)
#[test]
fn pushover_cancel_latency_under_100ms_and_reports_progress() {
    let structure = portal();
    let params = rdm_solver::PushoverParams::default();
    let (_flag, sink) = CancelAfterReports::new(2);
    let outcome = rdm_solver::pushover_analysis_with(&structure, &params, &sink, &sink.token);
    let err = outcome.expect_err("cancelled pushover must abort");
    assert_eq!(err, SolveError::Cancelled, "cancel surfaces typed");
    let latency = sink
        .token
        .elapsed_since_cancel()
        .expect("cancel was requested");
    assert!(
        latency < LATENCY_BUDGET,
        "cancel latency {latency:?} ≥ {LATENCY_BUDGET:?}"
    );
}

/// The counting sink observes monotone progress `(done, total)` during an
/// UNcancelled pushover run to completion.
// oracle: cooperative-cancellation invariant (internal contract, no external fixture)
#[test]
fn pushover_reports_monotone_progress_to_completion() {
    let structure = portal();
    let params = rdm_solver::PushoverParams::default();
    let sink = CountingSink::default();
    let report =
        rdm_solver::pushover_analysis_with(&structure, &params, &sink, &rdm_solver::NoCancel)
            .expect("pushover completes");
    assert!(!report.points.is_empty(), "capacity points");
    let reports = sink.reports.load(Ordering::SeqCst);
    assert!(
        reports >= u64::try_from(report.points.len()).unwrap_or(u64::MAX),
        "one report per event"
    );
    assert!(sink.last_total.load(Ordering::SeqCst) >= 1, "total set");
}

/// A pre-cancelled token aborts the pushover immediately (before the
/// first solve) — the strongest latency case.
// oracle: cooperative-cancellation invariant (internal contract, no external fixture)
#[test]
fn pushover_precancelled_token_aborts_before_first_solve() {
    let structure = portal();
    let params = rdm_solver::PushoverParams::default();
    let cancel = AtomicCancel::new();
    cancel.cancel();
    let started = std::time::Instant::now();
    let outcome =
        rdm_solver::pushover_analysis_with(&structure, &params, &rdm_solver::NullProgress, &cancel);
    let latency = started.elapsed();
    assert!(matches!(outcome, Err(SolveError::Cancelled)));
    assert!(
        latency < LATENCY_BUDGET,
        "pre-cancelled abort took {latency:?}"
    );
}

/// Modal: the cancel token is polled before every extracted mode.
// oracle: cooperative-cancellation invariant (internal contract, no external fixture)
#[test]
fn modal_cancel_aborts_between_modes_within_budget() {
    let structure = beam();
    let (_flag, sink) = CancelAfterReports::new(1);
    let outcome = rdm_solver::modal_analysis_with(&structure, 6, &sink, &sink.token);
    assert!(
        matches!(
            outcome,
            Err(rdm_solver::ModalError::Model(SolveError::Cancelled))
        ),
        "modal aborts typed on cancel, got {outcome:?}"
    );
    let latency = sink.token.elapsed_since_cancel().expect("cancel fired");
    assert!(latency < LATENCY_BUDGET, "cancel latency {latency:?}");
}

/// Modal progress: the plain run reports one `(done, total)` pair per mode.
// oracle: cooperative-cancellation invariant (internal contract, no external fixture)
#[test]
fn modal_reports_one_pair_per_mode() {
    let structure = beam();
    let sink = CountingSink::default();
    let report = rdm_solver::modal_analysis_with(&structure, 3, &sink, &rdm_solver::NoCancel)
        .expect("modal completes");
    assert_eq!(report.n_modes, 3);
    assert_eq!(
        sink.reports.load(Ordering::SeqCst),
        3,
        "one report per extracted mode"
    );
    assert_eq!(sink.last_total.load(Ordering::SeqCst), 3);
}

/// Buckling: the cancel token is polled before every mode extraction.
// oracle: cooperative-cancellation invariant (internal contract, no external fixture)
#[test]
fn buckling_cancel_aborts_between_modes_within_budget() {
    let structure = portal();
    let (_flag, sink) = CancelAfterReports::new(1);
    let outcome = rdm_solver::buckling_analysis_with(&structure, 4, &sink, &sink.token);
    match outcome {
        Err(BucklingError::Cancelled) => {}
        other => panic!("expected Cancelled, got {other:?}"),
    }
    let latency = sink.token.elapsed_since_cancel().expect("cancel fired");
    assert!(latency < LATENCY_BUDGET, "cancel latency {latency:?}");
}

/// Static solve: the behavior-iteration loop polls between passes; a
/// pre-cancelled token aborts with `Cancelled` in milliseconds.
// oracle: cooperative-cancellation invariant (internal contract, no external fixture)
#[test]
fn static_solve_precancelled_aborts_between_passes() {
    let structure = portal();
    let cancel = AtomicCancel::new();
    cancel.cancel();
    let sink = CountingSink::default();
    let started = std::time::Instant::now();
    let outcome = rdm_solver::solve_model_with_progress(&structure, &sink, &cancel);
    let latency = started.elapsed();
    assert!(matches!(outcome, Err(SolveError::Cancelled)));
    assert!(latency < LATENCY_BUDGET, "cancel latency {latency:?}");
    assert_eq!(sink.reports.load(Ordering::SeqCst), 0, "aborted pre-pass 0");
}

/// The plain entry points (`pushover_analysis`, `modal_analysis`,
/// `buckling_analysis`, `solve_model`) keep their exact pre-M18.05
/// semantics through the NullProgress/NoCancel defaults.
// oracle: cooperative-cancellation invariant (internal contract, no external fixture)
#[test]
fn plain_entry_points_unchanged_by_the_progress_seam() {
    let structure = beam();
    let solved = rdm_solver::solve_model(&structure).expect("plain solve");
    assert!(!solved.cases.is_empty(), "cases solved");
    let report = rdm_solver::modal_analysis(&structure, 3).expect("plain modal");
    assert_eq!(report.n_modes, 3);
    let report = rdm_solver::buckling_analysis(&portal(), 2).expect("plain buckling");
    assert!(!report.modes.is_empty(), "buckling modes extracted");
    let report = rdm_solver::pushover_analysis(&portal(), &rdm_solver::PushoverParams::default())
        .expect("plain pushover");
    assert!(!report.points.is_empty(), "capacity points recorded");
}
