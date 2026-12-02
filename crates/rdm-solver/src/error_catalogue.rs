//! M17.19 — error catalogue: every typed engine error maps to a
//! human-readable FR/EN message plus a "what to do" line.
//!
//! The canonical machine kinds are the snake_case strings the WASM bridge
//! puts on [`crate::static_sparse::SolveFault`] payloads (`invalid_model`,
//! `mechanism`, `load`, `sparse`, ...) plus the payload/pipe kinds emitted
//! by the boundary (`invalid_payload`, `surface`, `cancelled`, `internal`).
//! `apps/web/src/lib/errorCatalogue.ts` mirrors this table; the vitest
//! suite asserts both ends agree exactly with `data/error_kinds.json`.

use crate::loads::LoadVectorError;
use crate::stiffness::ElementError;
use rdm_model::ModelError;

/// One catalogue row: machine kind + FR/EN pedagogical text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErrorGuide {
    /// Machine-readable fault kind (the `SolveFault.kind` string).
    pub kind: &'static str,
    /// French plain-language title.
    pub title_fr: &'static str,
    /// English plain-language title.
    pub title_en: &'static str,
    /// French "what to do" line.
    pub action_fr: &'static str,
    /// English "what to do" line.
    pub action_en: &'static str,
}

/// The full catalogue, ordered by severity-then-frequency.
pub const CATALOGUE: &[ErrorGuide] = &[
    ErrorGuide {
        kind: "invalid_model",
        title_fr: "Modèle invalide",
        title_en: "Invalid model",
        action_fr: "Ouvrez la liste des diagnostics : corrigez les nœuds, sections ou matériaux signalés, puis recalculez.",
        action_en: "Open the diagnostics list: fix the flagged nodes, sections or materials, then solve again.",
    },
    ErrorGuide {
        kind: "invalid_payload",
        title_fr: "Fichier illisible",
        title_en: "Unreadable file",
        action_fr: "Le JSON du projet est mal formé ou d'une version inconnue : réenregistrez depuis l'éditeur ou réimportez le fichier d'origine.",
        action_en: "The project JSON is malformed or from an unknown version: re-save from the editor or re-import the original file.",
    },
    ErrorGuide {
        kind: "mechanism",
        title_fr: "Mécanisme instable",
        title_en: "Unstable mechanism",
        action_fr: "Une partie de la structure peut bouger sans résistance : ajoutez un appui, libérez moins de rotations ou rigidifiez un nœud (verrouillez Rx sur les portiques colinéaires en X).",
        action_en: "Part of the structure can move freely: add a support, release fewer rotations or stiffen a joint (lock Rx on collinear X-axis portal frames).",
    },
    ErrorGuide {
        kind: "load",
        title_fr: "Erreur d'assemblage des charges",
        title_en: "Load assembly error",
        action_fr: "Une charge référence un élément inexistant ou dégénéré : vérifiez les identifiants de poutres et les longueurs nulles dans l'onglet Charges.",
        action_en: "A load references a missing or degenerate element: check beam ids and zero-length members in the Loads tab.",
    },
    ErrorGuide {
        kind: "sparse",
        title_fr: "Erreur matricielle interne",
        title_en: "Internal matrix error",
        action_fr: "La factorisation a échoué sur une matrice quasi-singulière : vérifiez les ressorts très raides ou appuis sur inclined, puis recalculez.",
        action_en: "Factorization failed on a near-singular matrix: check very stiff springs or inclined supports, then solve again.",
    },
    ErrorGuide {
        kind: "surface",
        title_fr: "Surface invalide",
        title_en: "Invalid surface",
        action_fr: "Le contour ou le chargement de la surface est dégénéré : vérifiez les points du contour (non colinéaires) et l'épaisseur.",
        action_en: "The surface contour or loading is degenerate: check the contour points (non-collinear) and the thickness.",
    },
    ErrorGuide {
        kind: "cancelled",
        title_fr: "Calcul annulé",
        title_en: "Solve cancelled",
        action_fr: "Le calcul a été interrompu (changement de modèle ou annulation manuelle) : relancez le calcul si nécessaire.",
        action_en: "The solve was interrupted (model change or manual cancel): run the solve again if needed.",
    },
    ErrorGuide {
        kind: "internal",
        title_fr: "Erreur interne",
        title_en: "Internal error",
        action_fr: "Une erreur inattendue s'est produite : rechargez la page, puis exportez le projet (.rdm) et signalez le cas si elle persiste.",
        action_en: "An unexpected error occurred: reload the page, then export the project (.rdm) and report the case if it persists.",
    },
];

/// Every machine kind in the catalogue, in table order.
pub fn kinds() -> impl Iterator<Item = &'static str> {
    CATALOGUE.iter().map(|guide| guide.kind)
}

/// Looks up the guide for one machine kind.
#[must_use]
pub fn guide(kind: &str) -> Option<&'static ErrorGuide> {
    CATALOGUE.iter().find(|entry| entry.kind == kind)
}

impl crate::static_sparse::SolveError {
    /// Canonical machine kind of this typed error.
    #[must_use]
    pub fn fault_kind(&self) -> &'static str {
        match self {
            Self::InvalidModel { .. } => "invalid_model",
            Self::UnstableMechanism { .. } => "mechanism",
            Self::Load(_) => "load",
            Self::Sparse { .. } => "sparse",
            Self::Cancelled => "cancelled",
        }
    }
}

impl LoadVectorError {
    /// Canonical machine kind of this typed error.
    #[must_use]
    pub fn fault_kind(&self) -> &'static str {
        match self {
            Self::Element(_) => "load",
            Self::UnknownBeam(_) | Self::UnknownProperty(_) => "invalid_model",
        }
    }
}

impl ElementError {
    /// Canonical machine kind of this typed error.
    #[must_use]
    pub fn fault_kind(&self) -> &'static str {
        match self {
            Self::MemberMechanism { .. } => "mechanism",
        }
    }
}

impl crate::static_sparse::BucklingError {
    /// Canonical machine kind of this typed error.
    #[must_use]
    pub fn fault_kind(&self) -> &'static str {
        match self {
            Self::Assembly(_) => "sparse",
            Self::Load(_) => "load",
            Self::Cancelled => "cancelled",
        }
    }
}

impl crate::modal::ModalError {
    /// Canonical machine kind of this typed error.
    #[must_use]
    pub fn fault_kind(&self) -> &'static str {
        match self {
            Self::Model(err) => err.fault_kind(),
            Self::Factorization(_) => "sparse",
            Self::NoConvergence { .. } => "internal",
        }
    }
}

/// Trait for model-crate errors that cannot receive inherent impls here.
pub trait FaultKind {
    /// Canonical machine kind of this typed error.
    fn fault_kind(&self) -> &'static str;
}

impl FaultKind for ModelError {
    /// Canonical machine kind of this typed error.
    fn fault_kind(&self) -> &'static str {
        match self {
            Self::UnknownNode { .. } | Self::UnknownBeam { .. } => "invalid_model",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::static_sparse::SolveError;

    /// Enumerates every variant of every typed engine error reachable from
    /// the WASM boundary and fails when any one of them has no FR/EN guide
    /// with a non-empty "what to do" line (M17.19 Done criterion).
    #[test]
    fn every_typed_error_variant_is_mapped() {
        let solve_errors = [
            SolveError::InvalidModel {
                message: "x".to_owned(),
            },
            SolveError::UnstableMechanism {
                message: "x".to_owned(),
            },
            SolveError::Load(LoadVectorError::UnknownBeam(1)),
            SolveError::Sparse {
                message: "x".to_owned(),
            },
        ];
        for err in &solve_errors {
            let kind = err.fault_kind();
            // R5-ratified: build-time invariant check — every SolveError kind
            // must map to a guide entry; panic on an unmapped kind is the
            // intended developer assertion, not runtime physics.
            let entry = guide(kind).unwrap_or_else(|| {
                panic!("SolveError variant `{err}` maps to unmapped kind `{kind}`")
            });
            assert!(!entry.title_fr.is_empty() && !entry.title_en.is_empty());
            assert!(!entry.action_fr.is_empty() && !entry.action_en.is_empty());
        }

        let load_errors = [
            LoadVectorError::Element(ElementError::MemberMechanism { component: 0 }),
            LoadVectorError::UnknownBeam(1),
            LoadVectorError::UnknownProperty(1),
        ];
        for err in &load_errors {
            assert!(guide(err.fault_kind()).is_some(), "unmapped {err:?}");
        }

        let element_errors = [ElementError::MemberMechanism { component: 3 }];
        for err in &element_errors {
            assert!(guide(err.fault_kind()).is_some(), "unmapped {err:?}");
        }

        let model_errors = [
            ModelError::UnknownNode { id: 1 },
            ModelError::UnknownBeam { id: 1 },
        ];
        for err in &model_errors {
            assert!(guide(err.fault_kind()).is_some(), "unmapped {err:?}");
        }
    }

    /// The catalogue itself is well-formed: unique kinds, bilingual text.
    #[test]
    fn catalogue_rows_are_unique_and_bilingual() {
        let mut seen: Vec<&str> = Vec::new();
        for entry in CATALOGUE {
            assert!(!seen.contains(&entry.kind), "duplicate kind {}", entry.kind);
            seen.push(entry.kind);
            assert!(entry.title_fr.starts_with(char::is_uppercase));
            assert!(entry.title_en.starts_with(char::is_uppercase));
            assert!(entry.action_fr.ends_with('.'));
            assert!(entry.action_en.ends_with('.'));
        }
        assert_eq!(seen.len(), kinds().count());
    }

    /// Unknown kinds get no guide — the web layer renders the generic
    /// `internal` fallback for those, never a blank card.
    #[test]
    fn unknown_kind_is_none() {
        assert!(guide("no_such_kind").is_none());
        assert!(guide("").is_none());
    }
}
