//! Consolidated integration test binary (single-binary compilation fast-path).

#[path = "integration/composite_sections.rs"]
mod composite_sections;
#[path = "integration/fuzz_cad.rs"]
mod fuzz_cad;
#[path = "integration/hall_perf.rs"]
mod hall_perf;
#[path = "integration/m21_fixtures.rs"]
mod m21_fixtures;
