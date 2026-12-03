//! Consolidated integration test binary (single-binary compilation fast-path).

#[path = "integration/data_integrity_m23.rs"]
mod data_integrity_m23;
#[path = "integration/differential_m23.rs"]
mod differential_m23;
#[path = "integration/golden.rs"]
mod golden;
#[path = "integration/handle_perf.rs"]
mod handle_perf;
