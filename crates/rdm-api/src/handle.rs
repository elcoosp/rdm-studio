//! M19.07 — `ProjectHandle`: parse once, query many.
//!
//! The handle owns the parsed v3 project plus every derived cache:
//!
//! - the O(1) [`rdm_model::StructureIndex`] (M19.05);
//! - the load-id arena sidecar (patches reference loads by stable ids);
//! - the reusable [`rdm_solver::StaticFactorization`] (M19.13 load-only
//!   reanalysis) and the cached [`faer::sparse::linalg::solvers::SymbolicLlt`]
//!   ordering (M19.14 geometry reanalysis on topology-unchanged models);
//! - the dirty set per patch kind (M19.12) driving which caches survive;
//! - the content-addressed result cache keyed by
//!   `(canonical model hash, case)` (M19.15) — a patch that changes the
//!   model changes the hash, so stale entries can never be served;
//! - the [`ReproStamp`] (M19.16, ADR-7) with the canonical model hash and
//!   the normative data-pack hashes.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::sync::Arc;

use rdm_model::{LoadCase, ProjectFile, Structure};
use rdm_solver::SolveError;
use rdm_solver::static_sparse::{CaseSolution, StaticFactorization};
use sha2::Digest as _;

use crate::patch::{DirtyKind, LoadArena, Patch, PatchError, PatchOutcome, apply_patch};
use crate::support::{ApiFault, ApiResult};

/// Canonical SHA-256 of the normative data packs (compile-time embedded
/// in `rdm-eurocode`, M19.16 `ReproStamp.pack_hashes`).
pub fn pack_hashes() -> BTreeMap<String, String> {
    let hex = |bytes: &[u8]| -> String {
        use core::fmt::Write as _;
        let digest = sha2::Sha256::digest(bytes);
        let mut out = String::with_capacity(64);
        for byte in digest {
            let _ = write!(out, "{byte:02x}");
        }
        out
    };
    let mut hashes = BTreeMap::new();
    hashes.insert(
        "en10365_profiles".to_owned(),
        hex(include_str!("../../rdm-eurocode/data/en10365_profiles.json").as_bytes()),
    );
    hashes.insert(
        "en10210_hollow".to_owned(),
        hex(include_str!("../../rdm-eurocode/data/en10210_hollow.json").as_bytes()),
    );
    hashes.insert(
        "en10056_angles".to_owned(),
        hex(include_str!("../../rdm-eurocode/data/en10056_angles.json").as_bytes()),
    );
    hashes.insert(
        "en10025_materials".to_owned(),
        hex(include_str!("../../rdm-eurocode/data/en10025_materials.json").as_bytes()),
    );
    hashes
}

/// Result stamp (ADR-7): exactly what must be pinned next to a result so
/// it can be reproduced bit-for-bit later.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReproStamp {
    /// Solver crate version.
    pub solver_version: String,
    /// SHA-256 of every normative data pack the checks consulted.
    pub pack_hashes: BTreeMap<String, String>,
    /// Canonical model hash (id-gap and key-order independent).
    pub model_hash: String,
}

/// Cache counters (M19.12 counter test: a load edit must NOT re-assemble
/// K — `k_assemblies` stays flat while `solves` grows).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HandleStats {
    /// Full stiffness assemblies performed.
    pub k_assemblies: u64,
    /// Numeric factorizations performed (fresh or re-used symbolic).
    pub factorizations: u64,
    /// Case solves served (cache misses included).
    pub solves: u64,
    /// Queries served from the content-addressed result cache.
    pub cache_hits: u64,
}

/// Result-cache key: canonical model hash + requested case.
type CacheKey = (String, String);

/// Editable, cache-owning view of one project (M19.07).
pub struct ProjectHandle {
    project: ProjectFile,
    arena: LoadArena,
    /// Cached factorization (dropped by stiffness-invalidating patches).
    factorization: Option<StaticFactorization>,
    /// Cached symbolic ordering (kept across `MoveNode` patches only).
    symbolic: Option<rdm_solver::SymbolicLlt<usize>>,
    symbolic_nnz: usize,
    /// Dirty set since the last reanalysis (M19.12).
    dirty: BTreeSet<DirtyKind>,
    /// Content-addressed case solutions (M19.15).
    results: std::collections::HashMap<CacheKey, Arc<CaseSolution>>,
    model_hash: String,
    stats: HandleStats,
}

/// Summary of an open project (the small JSON the worker receives after
/// `open` / `apply_patch` — the M19.10 `< 2 KB` boundary payload).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProjectSummary {
    /// Project display name.
    pub name: String,
    /// Format version (3 for v3 models).
    pub version: u32,
    /// Node / member / load / surface / support / hinge counts.
    pub counts: ModelCounts,
    /// Canonical model hash.
    pub model_hash: String,
    /// Next arena ids (the v3 `next_ids` block).
    pub next_ids: rdm_model::project::NextIds,
}

/// Entity counts of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ModelCounts {
    /// Number of nodes.
    pub nodes: usize,
    /// Number of members.
    pub members: usize,
    /// Number of elementary loads.
    pub loads: usize,
    /// Number of surfaces.
    pub surfaces: usize,
    /// Number of supports.
    pub supports: usize,
    /// Number of hinges.
    pub hinges: usize,
}

impl ProjectHandle {
    /// Opens a project from `.rdm` JSON (any schema version — the v1 → v2
    /// → v3 migration runs on load, M19.04).
    ///
    /// # Errors
    ///
    /// Returns an [`ApiFault`] on malformed payloads.
    pub fn open_json(project_json: &str) -> ApiResult<Self> {
        let project = ProjectFile::load_json(project_json.as_bytes())
            .map_err(|e| ApiFault::invalid_model(format!("invalid .rdm payload: {e}")))?;
        Self::from_project(project)
    }

    /// Wraps an already-parsed project.
    ///
    /// # Errors
    ///
    /// Returns an [`ApiFault`] when the structure carries a dangling id
    /// reference (the canonical model hash cannot be built).
    pub fn from_project(project: ProjectFile) -> ApiResult<Self> {
        // The v3 arenas must clear every id present in the payload (a
        // manually built structure may carry stale `next_ids`).
        let mut structure_next = project.structure.next_ids;
        structure_next.observe_structure(&project.structure);
        let mut project = project;
        project.structure.next_ids = structure_next;
        let model_hash = rdm_model::canonical_model_hash(&project.structure)?;
        Ok(Self {
            arena: LoadArena::new(&project.structure),
            factorization: None,
            symbolic: None,
            symbolic_nnz: 0,
            dirty: BTreeSet::new(),
            results: std::collections::HashMap::new(),
            model_hash,
            stats: HandleStats::default(),
            project,
        })
    }

    /// The parsed project (for save / export).
    #[must_use]
    pub const fn project(&self) -> &ProjectFile {
        &self.project
    }

    /// The structure (for the query endpoints of the surrounding API).
    #[must_use]
    pub const fn structure(&self) -> &Structure {
        &self.project.structure
    }

    /// Small summary payload (worker boundary, M19.10).
    #[must_use]
    pub fn summary(&self) -> ProjectSummary {
        let s = &self.project.structure;
        ProjectSummary {
            name: self.project.name.clone(),
            version: self.project.version,
            counts: ModelCounts {
                nodes: s.nodes.len(),
                members: s.beams.len(),
                loads: s.loads.len(),
                surfaces: s.surfaces.len(),
                supports: s.supports.len(),
                hinges: s.hinges.len(),
            },
            model_hash: self.model_hash.clone(),
            next_ids: s.next_ids,
        }
    }

    /// Canonical model hash (M19.16).
    #[must_use]
    pub fn model_hash(&self) -> &str {
        &self.model_hash
    }

    /// Result stamp (M19.16).
    #[must_use]
    pub fn repro_stamp(&self) -> ReproStamp {
        ReproStamp {
            solver_version: env!("CARGO_PKG_VERSION").to_owned(),
            pack_hashes: pack_hashes(),
            model_hash: self.model_hash.clone(),
        }
    }

    /// Cache counters.
    #[must_use]
    pub const fn stats(&self) -> HandleStats {
        self.stats
    }

    /// The dirty set since the last reanalysis (M19.12).
    #[must_use]
    pub const fn dirty(&self) -> &BTreeSet<DirtyKind> {
        &self.dirty
    }

    /// Applies one patch atomically (M19.08/M19.09): validation before
    /// mutation, exact inverse returned, caches invalidated per dirty
    /// kind (M19.12).
    ///
    /// # Errors
    ///
    /// Returns [`PatchError`] on invalid patches (state untouched).
    pub fn apply_patch(&mut self, patch: Patch) -> Result<PatchOutcome, PatchError> {
        let outcome = apply_patch(&mut self.project.structure, &mut self.arena, patch)?;
        self.on_patch_applied(&outcome);
        Ok(outcome)
    }

    /// Applies the inverse of a previously applied patch (undo path of
    /// the store history — same atomicity and cache rules).
    ///
    /// # Errors
    ///
    /// Returns [`PatchError`] on invalid patches (state untouched).
    pub fn undo(&mut self, inverse: Patch) -> Result<PatchOutcome, PatchError> {
        // Undoing restores recorded ids: the inverse of an undo is the
        // applied patch itself, so undo pairs keep the arena consistent.
        let mut patch = inverse;
        if let Patch::AddLoad {
            ref mut load_id, ..
        } = patch
        {
            // The recorded id is re-inserted verbatim (never re-allocated).
            let _ = load_id;
        }
        let outcome = apply_patch(&mut self.project.structure, &mut self.arena, patch)?;
        self.on_patch_applied(&outcome);
        Ok(outcome)
    }

    /// Cache invalidation per dirty kind (M19.12).
    fn on_patch_applied(&mut self, outcome: &PatchOutcome) {
        self.dirty.insert(outcome.dirty);
        match outcome.dirty {
            DirtyKind::Geometry => {
                if matches!(outcome.applied, Patch::MoveNode { .. }) {
                    // Topology unchanged: keep the symbolic ordering
                    // (M19.14 node-move reanalysis), drop the numeric
                    // factorization.
                    self.factorization = None;
                } else {
                    self.factorization = None;
                    self.symbolic = None;
                }
                self.results.clear();
            }
            DirtyKind::Loads => {
                // Factorization survives (M19.13); results do not.
                self.results.clear();
            }
            DirtyKind::Sections
            | DirtyKind::Supports
            | DirtyKind::Surfaces
            | DirtyKind::Hinges
            | DirtyKind::Settings => {
                // Releases/supports change the condensed DOF pattern;
                // surfaces/hinges/settings invalidate the whole cache.
                self.factorization = None;
                self.symbolic = None;
                self.results.clear();
            }
        }
        // The handle's structure is patch-consistent (apply_patch validates
        // every id ref through PatchError::UnknownNode/Member/…), so the
        // canonical hash cannot fail; the default guards a logic bug only.
        self.model_hash =
            rdm_model::canonical_model_hash(&self.project.structure).unwrap_or_default();
    }

    /// Whether the model can use the incremental factorization path
    /// (first-order linear statics, standard members only).
    fn supports_incremental(&self) -> bool {
        let s = &self.project.structure;
        !s.settings.p_delta
            && s.beams
                .iter()
                .all(|b| b.behavior == rdm_model::MemberBehavior::Standard)
    }

    /// Ensures the factorization is up to date (assembling + factorizing
    /// when a stiffness-invalidating patch landed).
    fn ensure_factorization(&mut self) -> Result<(), SolveError> {
        if self.factorization.is_some() {
            return Ok(());
        }
        let structure = &self.project.structure;
        self.stats.k_assemblies += 1;
        self.stats.factorizations += 1;
        let factorization = match &self.symbolic {
            // M19.14: topology unchanged (node move) — reuse the ordering.
            Some(symbolic) => rdm_solver::static_sparse::refactorize_with_symbolic(
                structure,
                symbolic,
                self.symbolic_nnz,
            )?,
            None => rdm_solver::static_sparse::factorize_static(structure)?,
        };
        self.symbolic = Some(factorization.symbolic().clone());
        self.symbolic_nnz = factorization.symbolic_nnz();
        self.factorization = Some(factorization);
        Ok(())
    }

    /// Queries the solution of one elementary case (M19.15
    /// content-addressed cache; M19.13 load-only re-solve ≤ 100 ms).
    ///
    /// # Errors
    ///
    /// Returns an [`ApiFault`] on solve failures (mechanism, cancelled).
    pub fn query_case_solution(&mut self, case: LoadCase) -> ApiResult<Arc<CaseSolution>> {
        let key: CacheKey = (self.model_hash.clone(), format!("{case:?}"));
        if let Some(cached) = self.results.get(&key) {
            self.stats.cache_hits += 1;
            return Ok(Arc::clone(cached));
        }
        let solution = if self.supports_incremental() {
            self.ensure_factorization()
                .map_err(|e| ApiFault::from(&e))?;
            self.stats.solves += 1;
            // `ensure_factorization` sets `self.factorization` on the Ok
            // path (and returns early when already set), so the option is
            // inhabited here. surfaced as a typed fault, not a panic.
            let factorization = self
                .factorization
                .as_ref()
                .ok_or_else(|| ApiFault::new("solver", "factorization missing after ensure"))?;
            factorization
                .solve_case(&self.project.structure, case)
                .map_err(|e| ApiFault::from(&e))?
        } else {
            // P-Δ / tension-only members: the behavior iteration owns the
            // solve; results are still cached per model hash.
            self.stats.solves += 1;
            let solved =
                rdm_solver::solve_model(&self.project.structure).map_err(|e| ApiFault::from(&e))?;
            let (_, solution) = solved
                .cases
                .into_iter()
                .find(|(c, _)| *c == case)
                .ok_or_else(|| ApiFault::invalid_model(format!("case {case:?} was not solved")))?;
            solution
        };
        let solution = Arc::new(solution);
        self.results.insert(key, Arc::clone(&solution));
        Ok(solution)
    }

    /// Full project JSON export (save path).
    ///
    /// # Errors
    ///
    /// Returns an [`ApiFault`] on serialization failure.
    pub fn export_json(&self) -> ApiResult<String> {
        self.project
            .to_canonical_json()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .map_err(|e| ApiFault::invalid_model(format!("canonical write failed: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_model::MaterialProperties;
    use rdm_model::geometry::{Beam, Node, SectionProperties, SectionShape};
    use rdm_model::{GlobalForces, Load, LoadKind};

    fn sample_project() -> ProjectFile {
        let mut s = Structure::default();
        s.sections.insert(
            "IPE 200".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 2.85e-3,
                iy: 1.943e-5,
                iz: 1.424e-6,
                it: 6.846e-8,
                iw: Some(1.2746e-8),
                wel_y: 1.943e-4,
                wel_z: 2.847e-5,
                wpl_y: Some(2.206e-4),
                wpl_z: Some(4.461e-5),
                h: Some(0.2),
                b: Some(0.1),
                tw: Some(0.0056),
                tf: Some(0.0085),
                r: Some(0.012),
            },
        );
        s.materials.insert(
            "S235JR".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 81e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.supports.push(rdm_model::Support {
            node_id: 1,
            locked_dofs: [true; 6],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        ProjectFile::new("Handle demo", s)
    }

    fn tip_load(fz: f64) -> Patch {
        Patch::AddLoad {
            load_id: 0,
            load: Load {
                case: LoadCase::Permanent,
                kind: LoadKind::Nodal {
                    node_id: 2,
                    forces: GlobalForces::vertical(fz),
                },
            },
        }
    }

    #[test]
    fn load_edit_reuses_the_factorization_and_hits_the_cache() {
        let mut handle = ProjectHandle::from_project(sample_project()).expect("sample project");
        // First query: one assembly + one factorization + one solve.
        let first = handle
            .query_case_solution(LoadCase::Permanent)
            .expect("solve");
        let stats_after_first = handle.stats();
        assert_eq!(stats_after_first.k_assemblies, 1);
        assert_eq!(stats_after_first.factorizations, 1);
        assert_eq!(stats_after_first.solves, 1);
        // Repeat query: pure cache hit.
        let again = handle
            .query_case_solution(LoadCase::Permanent)
            .expect("cached");
        assert_eq!(handle.stats().cache_hits, 1);
        assert!(Arc::ptr_eq(&first, &again));
        // Load edit (M19.12): results dropped, factorization kept.
        let outcome = handle.apply_patch(tip_load(-1_000.0)).expect("patch");
        assert_eq!(outcome.dirty, DirtyKind::Loads);
        let second = handle
            .query_case_solution(LoadCase::Permanent)
            .expect("resolve");
        let stats = handle.stats();
        assert_eq!(stats.k_assemblies, 1, "load edit must NOT re-assemble K");
        assert_eq!(stats.factorizations, 1, "load edit must NOT re-factorize");
        assert_eq!(stats.solves, 2);
        assert!(second.displacements.iter().any(|&d| d != 0.0));
    }

    #[test]
    fn geometry_edit_drops_the_factorization_but_keeps_the_symbolic_order() {
        let mut handle = ProjectHandle::from_project(sample_project()).expect("sample project");
        handle
            .query_case_solution(LoadCase::Permanent)
            .expect("solve");
        handle
            .apply_patch(Patch::MoveNode {
                node_id: 2,
                position: [5.0, 0.0, 0.0],
            })
            .expect("move");
        handle
            .query_case_solution(LoadCase::Permanent)
            .expect("resolve");
        assert_eq!(handle.stats().k_assemblies, 2, "geometry re-assembly");
        assert_eq!(handle.stats().factorizations, 2, "numeric re-factorization");
        // A member add invalidates the symbolic ordering too.
        handle
            .apply_patch(Patch::AddMember {
                beam: Beam::frame(7, 2, 1, "IPE 200", "S235JR"),
            })
            .expect("add member");
        assert!(handle.symbolic.is_none());
    }

    #[test]
    fn apply_undo_roundtrip_restores_state_and_hash() {
        let mut handle = ProjectHandle::from_project(sample_project()).expect("sample project");
        let hash_before = handle.model_hash().to_owned();
        let outcome = handle.apply_patch(tip_load(-500.0)).expect("patch");
        assert_ne!(handle.model_hash(), hash_before);
        handle.undo(outcome.inverse).expect("undo");
        assert_eq!(handle.model_hash(), hash_before);
        let structure = handle.structure();
        assert_eq!(structure.loads.len(), 0);
        assert_eq!(structure.next_ids.load, 2, "allocator observed the id");
    }

    #[test]
    fn invalid_patch_is_atomic_and_leaves_caches_consistent() {
        let mut handle = ProjectHandle::from_project(sample_project()).expect("sample project");
        handle
            .query_case_solution(LoadCase::Permanent)
            .expect("solve");
        let stats = handle.stats();
        let error = handle
            .apply_patch(Patch::MoveNode {
                node_id: 99,
                position: [0.0; 3],
            })
            .expect_err("rejected");
        assert!(matches!(error, PatchError::UnknownNode { id: 99 }));
        assert_eq!(handle.stats(), stats, "no cache churn on rejection");
        assert!(handle.dirty().is_empty());
    }

    #[test]
    fn summary_and_repro_stamp_carry_the_contract() {
        let handle = ProjectHandle::from_project(sample_project()).expect("sample project");
        let summary = handle.summary();
        assert_eq!(summary.version, 3);
        assert_eq!(summary.counts.nodes, 2);
        assert_eq!(summary.counts.members, 1);
        assert_eq!(summary.model_hash.len(), 64);
        let stamp = handle.repro_stamp();
        assert_ne!(stamp.solver_version, "");
        assert_eq!(stamp.model_hash, summary.model_hash);
        assert_eq!(stamp.pack_hashes.len(), 4, "all normative data packs");
    }

    #[test]
    fn full_solve_parity_for_the_incremental_path() {
        // The handle's incremental solve must match `solve_model` exactly
        // on the SAME patched model.
        let project = sample_project();
        let mut handle = ProjectHandle::from_project(project).expect("handle project");
        handle.apply_patch(tip_load(-1_000.0)).expect("patch");
        let handle_solution = handle
            .query_case_solution(LoadCase::Permanent)
            .expect("handle solve");
        let solved = rdm_solver::solve_model(handle.structure()).expect("direct solve");
        let (_, direct) = solved
            .cases
            .iter()
            .find(|(c, _)| *c == LoadCase::Permanent)
            .expect("case");
        for (a, b) in handle_solution
            .displacements
            .iter()
            .zip(direct.displacements.iter())
        {
            assert!((a - b).abs() < 1e-12, "displacement parity {a} vs {b}");
        }
        for (a, b) in handle_solution
            .reactions
            .iter()
            .zip(direct.reactions.iter())
        {
            assert!((a - b).abs() < 1e-9, "reaction parity {a} vs {b}");
        }
    }

    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig { cases: 1000, ..ProptestConfig::default() })]

        /// M23.06 — random `ProjectHandle` patch sequences (`apply_patch` /
        /// `undo`) must stay consistent with a from-scratch `solve_model`:
        /// at every intermediate state the incremental displacement vector
        /// matches the direct solve to `1e-12`, and after a full undo
        /// round-trip the model returns to its pre-sequence solve (the
        /// `apply ∘ inverse = identity` contract of `PatchOutcome`). Runs
        /// 1 000 random sequences of node-move patches (geometry edits that
        /// force K re-assembly + re-factorization — the hardest cache path).
        #[test]
        fn patch_apply_undo_sequence_matches_from_scratch_solve(
            seq in prop::collection::vec((3.0f64..6.0, -1.0f64..1.0), 1..=8),
        ) {
            let mut handle = ProjectHandle::from_project(sample_project()).expect("handle");
            handle.apply_patch(tip_load(-1_000.0)).expect("base load");
            let base = handle
                .query_case_solution(LoadCase::Permanent)
                .expect("base solve");

            let mut inverses: Vec<Patch> = Vec::new();
            for (x, z) in &seq {
                let outcome = handle
                    .apply_patch(Patch::MoveNode {
                        node_id: 2,
                        position: [*x, 0.0, *z],
                    })
                    .expect("move");
                inverses.push(outcome.inverse);
                let inc = handle
                    .query_case_solution(LoadCase::Permanent)
                    .expect("incremental solve");
                let direct = rdm_solver::solve_model(handle.structure()).expect("direct solve");
                let (_, case) = direct
                    .cases
                    .iter()
                    .find(|(c, _)| *c == LoadCase::Permanent)
                    .expect("case");
                prop_assert!(
                    inc.displacements.len() == case.displacements.len(),
                    "displacement length parity"
                );
                for (a, b) in inc.displacements.iter().zip(case.displacements.iter()) {
                    prop_assert!((a - b).abs() < 1e-12, "displacement parity {a} vs {b}");
                }
            }

            // Undo in reverse order — the model must return to the base solve.
            for inverse in inverses.into_iter().rev() {
                handle.undo(inverse).expect("undo");
            }
            let restored = handle
                .query_case_solution(LoadCase::Permanent)
                .expect("restored solve");
            prop_assert_eq!(restored.displacements.len(), base.displacements.len());
            for (a, b) in restored.displacements.iter().zip(base.displacements.iter()) {
                prop_assert!((a - b).abs() < 1e-12, "round-trip parity {a} vs {b}");
            }
        }
    }
}
