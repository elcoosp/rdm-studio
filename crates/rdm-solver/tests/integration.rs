//! Consolidated integration test binary (single-binary compilation fast-path).

#[path = "integration/analytical_benchmarks.rs"]
mod analytical_benchmarks;
#[path = "integration/calibrate.rs"]
mod calibrate;
#[path = "integration/error_catalogue_json.rs"]
mod error_catalogue_json;
#[path = "integration/fem2d_benchmarks.rs"]
mod fem2d_benchmarks;
#[path = "integration/fem2d_timing.rs"]
mod fem2d_timing;
#[path = "integration/large_model_native.rs"]
mod large_model_native;
#[path = "integration/memory_budgets.rs"]
mod memory_budgets;
#[path = "integration/physics_invariants.rs"]
mod physics_invariants;
#[path = "integration/progress_cancel.rs"]
mod progress_cancel;
#[path = "integration/rdm6_benchmarks.rs"]
mod rdm6_benchmarks;
#[path = "integration/report_snapshots.rs"]
mod report_snapshots;
#[path = "integration/validation_40.rs"]
mod validation_40;
