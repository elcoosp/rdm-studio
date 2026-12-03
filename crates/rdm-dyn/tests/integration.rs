//! Consolidated integration test binary (single-binary compilation fast-path).

#[path = "integration/core_tests.rs"]
mod core_tests;
#[path = "integration/modal_tests.rs"]
mod modal_tests;
#[path = "integration/newmark_tests.rs"]
mod newmark_tests;
#[path = "integration/record_tests.rs"]
mod record_tests;
#[path = "integration/synthesis_tests.rs"]
mod synthesis_tests;
