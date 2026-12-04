//! Pure-Rust engine API of the studio (M18.02, ADR `docs/adr/0004-desktop.md`).
//!
//! Every endpoint that used to live as inline logic in
//! `bindings/rdm-wasm/src/lib.rs` is extracted here, one module per domain
//! (`static_solve`, `modal`, `buckling`, `seismic`, `climate`, `pushover`,
//! `shell`, `dynamics`, `footing`, `export`, `bim`, plus the catalog,
//! normative checks and the stateful session). Both shells — the wasm
//! bridge (`bindings/rdm-wasm`, thin `#[wasm_bindgen]` wrappers) and the
//! Tauri v2 desktop command layer (M18.10) — call the exact same typed
//! functions, so the golden JSON contracts (M18.03 insta snapshots, G11
//! cross-target harness) pin one implementation.
//!
//! Error contract: every endpoint returns [`ApiResult`] — [`ApiFault`]
//! carries the typed [`ApiFaultKind`] (`invalid_model`, `mechanism`,
//! `sparse`, `surface`, ...) and the pedagogical message, byte-for-byte
//! the payload the wasm bridge serialized before the extraction.

// M22-audit R1: panic-hygiene carve-out — `unwrap`/`expect`/`panic` are denied
// in this crate's lib code; the test module may still use them.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod bim;
pub mod buckling;
pub mod catalog;
pub mod charpente;
pub mod checks;
pub mod climate;
pub mod dynamics;
pub mod export;
pub mod footing;
pub mod golden;
pub mod handle;
pub mod modal;
pub mod patch;
pub mod pushover;
pub mod recorder;
pub mod seismic;
pub mod session;
pub mod shell;
pub mod static_solve;
pub mod support;
pub mod tracegraph;

pub use support::{ApiFault, ApiFaultKind, ApiResult, MAX_CAD_BYTES};

use rdm_solver::SolveError;

impl From<&SolveError> for ApiFault {
    fn from(err: &SolveError) -> Self {
        Self {
            kind: ApiFaultKind::from(err.fault_kind()),
            message: err.to_string(),
        }
    }
}

impl From<SolveError> for ApiFault {
    fn from(err: SolveError) -> Self {
        Self::from(&err)
    }
}

impl From<rdm_solver::LoadVectorError> for ApiFault {
    fn from(err: rdm_solver::LoadVectorError) -> Self {
        Self {
            kind: ApiFaultKind::from(err.fault_kind()),
            message: err.to_string(),
        }
    }
}
