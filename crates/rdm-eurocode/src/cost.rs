//! M22.32 — opt-in project cost hook.
//!
//! The cost of a steel hall is **not** a normative quantity: it depends on
//! the supplier, the fabricator and the contract. The hook is therefore
//! **off by default** and only active when the user supplies a [`CostPack`]
//! (a per-kg steel price plus per-connection-type unit costs). Zero
//! coefficients are hardcoded: a connection type absent from the pack is a
//! refusal, never a silent zero, and there is no default pack — the engine
//! never produces a cost figure unless the caller passes one in.
//!
//! The pack is *user-supplied* (loaded at runtime from a user file), not
//! embedded: a template lives at `data/cost_pack_template.json` for
//! reference, flagged `draft_mode: true` until a human signs it (ROADMAP §5).

use serde::Serialize;

use crate::Ec3Error;

/// One connection-type unit cost of the user pack.
#[derive(Debug, Clone, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct ConnectionCostEntry {
    /// Connection type key (`end_plate`, `base_plate_pinned`, `gusset`, ...).
    pub connection_type: String,
    /// Unit cost per connection instance (€).
    pub unit_cost_eur: f64,
}

/// User-supplied project cost pack (NOT embedded — loaded at runtime).
///
/// Off unless provided: the engine holds no default instance of this pack.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct CostPack {
    /// Source of the prices (supplier + quotation reference).
    pub source: String,
    /// Reviewer status (draft until a human signs it).
    pub reviewer: String,
    /// Review date.
    pub reviewed_on: String,
    /// Draft mode flag (ROADMAP §5) — results labelled "brouillon".
    pub draft_mode: bool,
    /// Steel supply + fabrication cost per kg (€/kg).
    pub steel_cost_per_kg: f64,
    /// Per-connection-type unit costs (€).
    pub connection_costs: Vec<ConnectionCostEntry>,
}

impl CostPack {
    /// Unit cost for a connection type, or a refusal if the pack does not
    /// carry it (no default — the caller must extend the pack or disable
    /// the hook).
    ///
    /// # Errors
    ///
    /// Returns [`Ec3Error::CheckUnavailable`] when the connection type is
    /// absent from the pack.
    pub fn connection_unit_cost(&self, connection_type: &str) -> Result<f64, Ec3Error> {
        self.connection_costs
            .iter()
            .find(|entry| entry.connection_type == connection_type)
            .map(|entry| entry.unit_cost_eur)
            .ok_or_else(|| {
                Ec3Error::CheckUnavailable(format!(
                    "cost pack has no unit cost for connection type « {connection_type} » — \
                     add it to the pack or disable the cost hook"
                ))
            })
    }
}

/// Cost breakdown — only produced when a pack is supplied.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CostBreakdown {
    /// Steel supply + fabrication cost (€).
    pub steel_cost_eur: f64,
    /// Sum of the per-connection-type unit costs × counts (€).
    pub connection_cost_eur: f64,
    /// `steel + connections` (€).
    pub total_cost_eur: f64,
    /// True while the pack is unsigned (results labelled "brouillon").
    pub draft: bool,
}

/// Computes the project cost from a user pack, a steel mass and a list of
/// `(connection_type, count)`. The hook is off unless a pack is provided;
/// a connection type absent from the pack is refused (no silent zero).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the mass or a unit price is
/// negative, or when a connection type is absent from the pack.
pub fn compute_costs(
    pack: &CostPack,
    mass_kg: f64,
    connection_counts: &[(String, u32)],
) -> Result<CostBreakdown, Ec3Error> {
    if mass_kg < 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "cost hook needs a non-negative steel mass".to_owned(),
        ));
    }
    if pack.steel_cost_per_kg < 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "cost pack steel_cost_per_kg must be non-negative".to_owned(),
        ));
    }
    for entry in &pack.connection_costs {
        if entry.unit_cost_eur < 0.0 {
            return Err(Ec3Error::CheckUnavailable(format!(
                "cost pack has a negative unit cost for connection type « {} »",
                entry.connection_type
            )));
        }
    }
    let steel_cost_eur = mass_kg * pack.steel_cost_per_kg;
    let mut connection_cost_eur = 0.0_f64;
    for (connection_type, count) in connection_counts {
        let unit = pack.connection_unit_cost(connection_type)?;
        connection_cost_eur += unit * f64::from(*count);
    }
    Ok(CostBreakdown {
        steel_cost_eur,
        connection_cost_eur,
        total_cost_eur: steel_cost_eur + connection_cost_eur,
        draft: pack.draft_mode,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack() -> CostPack {
        CostPack {
            source: "Devis AcierPlus réf. 2026-Q4".to_owned(),
            reviewer: "PROVISOIRE — à signer par l'ingénieur".to_owned(),
            reviewed_on: "2026-12-02".to_owned(),
            draft_mode: true,
            steel_cost_per_kg: 2.10,
            connection_costs: vec![
                ConnectionCostEntry {
                    connection_type: "end_plate".to_owned(),
                    unit_cost_eur: 180.0,
                },
                ConnectionCostEntry {
                    connection_type: "base_plate_pinned".to_owned(),
                    unit_cost_eur: 120.0,
                },
                ConnectionCostEntry {
                    connection_type: "gusset".to_owned(),
                    unit_cost_eur: 95.0,
                },
            ],
        }
    }

    #[test]
    fn pack_round_trips_and_carries_provenance() {
        let json = serde_json::to_string(&pack()).expect("serialize");
        let back: CostPack = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.steel_cost_per_kg, 2.10);
        assert_eq!(back.connection_costs.len(), 3);
        assert!(back.draft_mode);
        assert_ne!(back.source, "");
        assert_ne!(back.reviewer, "");
    }

    #[test]
    fn costs_match_the_hand_calculation() {
        // 8 000 kg of steel at 2.10 €/kg = 16 800 €.
        // 12 end-plate joints × 180 € + 8 pinned bases × 120 € + 6 gussets × 95 €
        //   = 2 160 + 960 + 570 = 3 690 €.
        // Total = 20 490 €.
        let breakdown = compute_costs(
            &pack(),
            8_000.0,
            &[
                ("end_plate".to_owned(), 12),
                ("base_plate_pinned".to_owned(), 8),
                ("gusset".to_owned(), 6),
            ],
        )
        .expect("costs");
        assert_abs_diff_eq!(breakdown.steel_cost_eur, 16_800.0, epsilon = 1e-6);
        assert_abs_diff_eq!(breakdown.connection_cost_eur, 3_690.0, epsilon = 1e-6);
        assert_abs_diff_eq!(breakdown.total_cost_eur, 20_490.0, epsilon = 1e-6);
        assert!(breakdown.draft);
    }

    #[test]
    fn missing_connection_type_is_refused_never_silent_zero() {
        let err = compute_costs(&pack(), 1_000.0, &[("unknown_joint".to_owned(), 4)])
            .expect_err("refused");
        assert!(matches!(err, Ec3Error::CheckUnavailable(_)));
        assert!(err.to_string().contains("unknown_joint"));
    }

    #[test]
    fn negative_mass_or_price_is_refused() {
        let err = compute_costs(&pack(), -1.0, &[]).expect_err("refused");
        assert!(matches!(err, Ec3Error::CheckUnavailable(_)));
        let mut bad = pack();
        bad.steel_cost_per_kg = -0.5;
        let err = compute_costs(&bad, 100.0, &[]).expect_err("refused");
        assert!(err.to_string().contains("steel_cost_per_kg"));
    }

    #[test]
    fn empty_connection_list_still_yields_the_steel_cost() {
        let breakdown = compute_costs(&pack(), 5_000.0, &[]).expect("costs");
        assert_abs_diff_eq!(breakdown.steel_cost_eur, 10_500.0, epsilon = 1e-6);
        assert_abs_diff_eq!(breakdown.connection_cost_eur, 0.0, epsilon = 1e-12);
        assert_abs_diff_eq!(breakdown.total_cost_eur, 10_500.0, epsilon = 1e-6);
    }

    #[test]
    fn connection_unit_cost_lookup_is_exact() {
        let p = pack();
        assert_abs_diff_eq!(
            p.connection_unit_cost("end_plate").expect("ok"),
            180.0,
            epsilon = 1e-12
        );
        assert!(p.connection_unit_cost("absent").is_err());
    }

    use approx::assert_abs_diff_eq;
}
