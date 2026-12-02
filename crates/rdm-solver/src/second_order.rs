//! Second-order charpente workflow (M22.23): classify the frame from
//! `alpha_cr`, add the §5.3 equivalent horizontal forces once (no double
//! counting with the P-Δ iteration), then hand the amplified forces to the
//! member checks.
//!
//! Decision table (EN 1993-1-1 §5.2.1(2) and NF EN 1993-1-1/NA):
//! - `alpha_cr >= 10`: first-order analysis is admissible; the sway
//!   imperfections are still applied as equivalent horizontal forces.
//! - `3 < alpha_cr < 10`: second-order (P-Δ) analysis with imperfections.
//! - `alpha_cr < 3`: the frame must be re-designed (refusal).
//!
//! The imperfections are never amplified again inside the P-Δ iteration
//! (the §5.3 forces are already the imperfection representation).

use serde::Serialize;

use crate::SolveError;

/// Workflow decision report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SecondOrderWorkflow {
    /// Elastic buckling factor `alpha_cr` of the braced direction.
    pub alpha_cr: f64,
    /// Analysis class per §5.2.1.
    pub analysis: AnalysisClass,
    /// Sway imperfection `phi` of the governing direction.
    pub phi: f64,
    /// Equivalent horizontal force total `HEd = phi * NEd` (N).
    pub h_ed: f64,
    /// True when the imperfections may be neglected per (5.7)
    /// (`HEd >= 0.15 VEd` already covered by other horizontal actions).
    pub imperfections_negligible: bool,
    /// Ordered steps for the calculation trace (FR).
    pub steps_fr: Vec<String>,
}

/// Analysis class of §5.2.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AnalysisClass {
    /// `alpha_cr < 3` — re-design required.
    RedesignRequired,
    /// `3 <= alpha_cr < 10` — second-order with imperfections.
    SecondOrder,
    /// `alpha_cr >= 10` — first-order admissible (imperfections still apply).
    FirstOrder,
}

impl AnalysisClass {
    /// French label for the note.
    #[must_use]
    pub fn label_fr(self) -> &'static str {
        match self {
            Self::RedesignRequired => "recalcul requis (alpha_cr < 3)",
            Self::SecondOrder => "analyse du 2nd ordre avec imperfections",
            Self::FirstOrder => "analyse du 1er ordre admissible (alpha_cr >= 10)",
        }
    }
}

/// Builds the one-command workflow decision from the solver outputs.
///
/// # Errors
///
/// Returns [`SolveError`] when `alpha_cr` is non-positive.
pub fn second_order_workflow(
    alpha_cr: f64,
    phi: f64,
    n_ed_total: f64,
    h_other_ed: f64,
) -> Result<SecondOrderWorkflow, SolveError> {
    if alpha_cr <= 0.0 {
        return Err(SolveError::UnstableMechanism {
            message: "invalid stiffness or load input".to_owned(),
        });
    }
    // Software policy threshold (alpha_cr < 3.0 -> redesign recommended; EN 1993-1-1 §5.2.1 defines alpha_cr >= 10 elastic / 15 plastic).
    let analysis = if alpha_cr < 3.0 {
        AnalysisClass::RedesignRequired
    } else if alpha_cr < 10.0 {
        AnalysisClass::SecondOrder
    } else {
        AnalysisClass::FirstOrder
    };
    let h_ed = phi * n_ed_total;
    let negligible = h_other_ed >= 0.15 * n_ed_total;
    let mut steps_fr = vec![
        format!(
            "1. Classification alpha_cr = {alpha_cr:.3} -> {}",
            analysis.label_fr()
        ),
        format!(
            "2. Imperfections §5.3 : phi = {phi:.5}, HEd = phi·NEd = {:.1} kN",
            h_ed / 1e3
        ),
    ];
    if negligible {
        steps_fr
            .push("3. Imperfections négligeables : HEd >= 0.15·VEd déjà présent (5.7).".to_owned());
    } else {
        steps_fr.push(
            "3. Les forces horizontales d'imperfection entrent UNE SEULE FOIS \
             dans la combinaison ; l'itération P-Δ amplifie les effets, pas \
             les forces (pas de double comptage)."
                .to_owned(),
        );
    }
    steps_fr.push("4. P-Δ (2nd ordre) -> efforts amplifiés -> vérifications de barres.".to_owned());
    Ok(SecondOrderWorkflow {
        alpha_cr,
        analysis,
        phi,
        h_ed,
        imperfections_negligible: negligible,
        steps_fr,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    #[test]
    fn workflow_classifies_the_three_bands() {
        let first = second_order_workflow(12.0, 0.004, 1e6, 0.0).expect("ok");
        assert_eq!(first.analysis, AnalysisClass::FirstOrder);
        let second = second_order_workflow(5.0, 0.004, 1e6, 0.0).expect("ok");
        assert_eq!(second.analysis, AnalysisClass::SecondOrder);
        let bad = second_order_workflow(2.5, 0.004, 1e6, 0.0).expect("ok");
        assert_eq!(bad.analysis, AnalysisClass::RedesignRequired);
        assert!(matches!(
            second_order_workflow(0.0, 0.004, 1e6, 0.0),
            Err(SolveError::UnstableMechanism { .. })
        ));
    }

    #[test]
    fn imperfections_are_not_double_counted() {
        let wf = second_order_workflow(5.0, 0.004_5, 3.15e6, 0.0).expect("ok");
        assert_abs_diff_eq!(wf.h_ed, 0.004_5 * 3.15e6, epsilon = 1e-6);
        assert!(!wf.imperfections_negligible);
        // The trace states the no-double-counting rule explicitly.
        assert!(
            wf.steps_fr
                .iter()
                .any(|s| s.contains("UNE SEULE FOIS") && s.contains("double comptage"))
        );
        // With a large wind already present, (5.7) switches them off.
        let wf2 = second_order_workflow(5.0, 0.004_5, 3.15e6, 0.5e6).expect("ok");
        assert!(wf2.imperfections_negligible);
        assert!(wf2.steps_fr.iter().any(|s| s.contains("négligeables")));
        assert_relative_eq!(wf2.phi, 0.004_5, epsilon = 1e-12);
    }
}
