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
//! - [`commands`]: the engine command layer — one dispatch arm per
//!   `rdm-api` endpoint, progress/cancel streaming, binary output lane
//!   (M18.09–M18.10).
//! - [`capabilities`]: the Tauri permission allowlist auditor (M18.12).
//! - [`recent`]: recent-files list + the OS-keyring seam (M18.14, M18.22).
//! - [`license`]: offline Ed25519 licence verification (M18.30).
//! - [`updates`]: signed offline update-manifest verification (M18.24).
//! - [`crashlog`]: local-only panic hook + sanitized crash diagnostics
//!   written to `<app_data_dir>/crash-logs/` (M18.38, zero egress).

pub mod capabilities;
pub mod commands;
pub mod crashlog;
pub mod license;
pub mod recent;
pub mod save;
pub mod settings;
pub mod updates;
