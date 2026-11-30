//! Portable desktop core of the Tauri v2 companion (ADR
//! `docs/adr/0004-desktop.md`): the filesystem-adjacent logic every OS
//! shell needs, kept pure and unit-testable so the `#[tauri::command]`
//! layer (M18.10) stays a thin adapter.
//!
//! - [`save`]: crash-safe project persistence — temp file → fsync →
//!   atomic rename → rotating backups (M18.15).
//! - [`settings`]: local settings (thread count, memory cap, language,
//!   national annex, firm branding) persisted next to the app config,
//!   zero network (M18.18; updates default OFF per M18.24).

pub mod save;
pub mod settings;
