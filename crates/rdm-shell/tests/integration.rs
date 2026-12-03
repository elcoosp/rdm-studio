//! Consolidated integration test binary (single-binary compilation fast-path).

#[path = "integration/diag.rs"]
mod diag;
#[path = "integration/kernel_invariants.rs"]
mod kernel_invariants;
#[path = "integration/mixed_tests.rs"]
mod mixed_tests;
#[path = "integration/patch_locking.rs"]
mod patch_locking;
#[path = "integration/shell_benchmarks.rs"]
mod shell_benchmarks;
#[path = "integration/surface_tests.rs"]
mod surface_tests;
