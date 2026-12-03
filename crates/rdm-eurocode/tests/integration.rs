//! Consolidated integration test binary (single-binary compilation fast-path).

#[path = "integration/catalog_cad_parity.rs"]
mod catalog_cad_parity;
#[path = "integration/connections_ec3_8.rs"]
mod connections_ec3_8;
#[path = "integration/generated_clause_oracles.rs"]
mod generated_clause_oracles;
#[path = "integration/normative_invariants.rs"]
mod normative_invariants;
#[path = "integration/section_property_invariants.rs"]
mod section_property_invariants;
