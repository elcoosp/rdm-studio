//! BET-grade Note de calcul engine (M20) — the French engineering-office
//! document pipeline: chapter registry (M20.12), firm cartouche (M20.13),
//! revision indices with frozen model hashes (M20.14) and the automatic
//! « tableau des évolutions » (M20.15), the local Ed25519 checker visa
//! (M20.16), trade starter presets (M20.21), strict FR/EN localisation
//! with the decimal comma (M20.26), the G9 traceability audit (M20.09),
//! and the two output engines: DOCX v2 (M20.17–M20.19) and PDF/A-2b v2
//! (M20.20 + M20.28), both embedding the model hash / ReproStamp
//! integrity trail (M20.30).
//!
//! The crate is pure: it consumes [`rdm_trace::Graph`] fragments plus its
//! own serde DTOs (filled by `rdm-api` from the engine reports) and never
//! touches the solver, so every gate runs natively and deterministically.

// M22-audit R1: panic-hygiene carve-out — `unwrap`/`expect`/`panic` are denied
// in this crate's lib code; the test module may still use them.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use thiserror::Error;

pub mod cartouche;
pub mod chapters;
pub mod charpente_report;
pub mod docx;
pub mod fabrication;
pub mod g9;
pub mod i18n;
pub mod icc;
pub mod integrity;
pub mod model;
pub mod note;
pub mod pdf;
pub mod png;
pub mod presets;
pub mod revisions;
pub mod ttf;
pub mod visa;
pub mod zip;

/// Errors raised by the note pipeline.
#[derive(Debug, Error)]
pub enum NoteError {
    /// A chapter / block / trace reference is invalid.
    #[error("invalid note reference: {0}")]
    InvalidReference(String),
    /// The Ed25519 visa does not match the note content (« visa invalide »).
    #[error("visa invalide")]
    InvalidVisa,
    /// A serialization / deserialization failure.
    #[error("serialization failure: {0}")]
    Serialization(String),
    /// A structural error of the PDF / DOCX writers.
    #[error("document structure error: {0}")]
    Structure(String),
}

/// Convenience alias for the note pipeline.
pub type NoteResult<T> = Result<T, NoteError>;
