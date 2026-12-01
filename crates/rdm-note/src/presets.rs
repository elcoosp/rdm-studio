//! M20.21 — the four trade starter presets (charpente, levage, naval,
//! génie civil). Each preset selects and orders the BET chapters so its
//! template project generates a complete, trade-appropriate note.

use crate::chapters::{ChapterId, NoteLayout};
use serde::{Deserialize, Serialize};

/// A trade starter preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradePreset {
    /// Charpente métallique (steel roof structures).
    Charpente,
    /// Levage & manutention (cranes, lifting beams).
    Levage,
    /// Naval & offshore (ship structures).
    Naval,
    /// Génie civil & fondations (footings, retaining).
    GenieCivil,
}

impl TradePreset {
    /// Every starter, in picker order.
    #[must_use]
    pub fn all() -> &'static [TradePreset] {
        [
            TradePreset::Charpente,
            TradePreset::Levage,
            TradePreset::Naval,
            TradePreset::GenieCivil,
        ]
        .as_slice()
    }

    /// French display name.
    #[must_use]
    pub fn fr(self) -> &'static str {
        match self {
            TradePreset::Charpente => "Charpente métallique",
            TradePreset::Levage => "Levage & manutention",
            TradePreset::Naval => "Naval & offshore",
            TradePreset::GenieCivil => "Génie civil & fondations",
        }
    }

    /// English display name.
    #[must_use]
    pub fn en(self) -> &'static str {
        match self {
            TradePreset::Charpente => "Steel structures",
            TradePreset::Levage => "Lifting & material handling",
            TradePreset::Naval => "Marine & offshore",
            TradePreset::GenieCivil => "Civil engineering & foundations",
        }
    }

    /// The chapter layout the trade starts from: every trade reorders
    /// chapters to put its dominant verification content early and keeps
    /// the whole registry complete (a preset never drops a chapter, it
    /// toggles/reorders only).
    #[must_use]
    pub fn layout(self) -> NoteLayout {
        let mut layout = NoteLayout::default_layout();
        match self {
            TradePreset::Charpente => {
                // Charpente: vérifications ELU/ELS right after results,
                // assemblages (boulonnés/soudés) before fondations,
                // annexe trace last.
                layout.move_chapter(ChapterId::VerificationsEluEls, -1);
                layout.move_chapter(ChapterId::Assemblages, 0);
            }
            TradePreset::Levage => {
                // Levage: actions (dynamiques) + modèle before results;
                // fondations rarely used.
                layout.move_chapter(ChapterId::Resultats, -1);
                layout.move_chapter(ChapterId::FondationsDescente, 3);
                layout.set_enabled(ChapterId::FondationsDescente, false);
            }
            TradePreset::Naval => {
                // Naval: shell/dynamics results dominate; assemblages off
                // (welded hull), fondations off.
                layout.move_chapter(ChapterId::Resultats, -2);
                layout.set_enabled(ChapterId::Assemblages, false);
                layout.set_enabled(ChapterId::FondationsDescente, false);
            }
            TradePreset::GenieCivil => {
                // Génie civil: fondations & descente de charges directly
                // after results, assemblages off (béton armé).
                layout.move_chapter(ChapterId::FondationsDescente, -3);
                layout.set_enabled(ChapterId::Assemblages, false);
            }
        }
        layout
    }

    /// The trade-specific page de garde scope sentence (FR).
    #[must_use]
    pub fn scope_fr(self) -> &'static str {
        match self {
            TradePreset::Charpente => {
                "Note de calcul de charpente métallique — vérifications ELU/ELS des barres, assemblages et stabilité au flambement (EN 1993)."
            }
            TradePreset::Levage => {
                "Note de calcul de levage — palans, poutres de roulement et vérification dynamique des mécanismes."
            }
            TradePreset::Naval => {
                "Note de calcul naval — coque, raidisseurs et chargements environnementaux (vagues, vent)."
            }
            TradePreset::GenieCivil => {
                "Note de calcul de génie civil — semelles, descente de charges et capacité portante du sol."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M20.21: each preset generates a complete note layout — the whole
    /// registry is present, only order/toggles differ.
    #[test]
    fn every_preset_covers_the_full_registry() {
        for preset in TradePreset::all() {
            let layout = preset.layout();
            let entries = &layout.chapters;
            assert_eq!(
                entries.len(),
                ChapterId::all().len(),
                "{preset:?} must keep every chapter"
            );
            let mut ids: Vec<ChapterId> = entries.iter().map(|entry| entry.id).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(
                ids.len(),
                ChapterId::all().len(),
                "{preset:?} must not duplicate chapters"
            );
        }
    }

    /// The trade ordering actually differs between presets.
    #[test]
    fn presets_differ_in_order_and_toggles() {
        let charpente = TradePreset::Charpente.layout();
        let naval = TradePreset::Naval.layout();
        assert_ne!(charpente.chapters, naval.chapters);
        assert!(
            charpente
                .enabled_chapters()
                .contains(&ChapterId::Assemblages)
        );
        assert!(!naval.enabled_chapters().contains(&ChapterId::Assemblages));
        let genie = TradePreset::GenieCivil.layout();
        let genie_ids = genie.enabled_chapters();
        assert_eq!(
            genie_ids.first(),
            Some(&ChapterId::GeneralitesHypotheses),
            "page de garde / généralités stays first for every trade"
        );
        assert!(genie_ids.contains(&ChapterId::FondationsDescente));
    }

    /// Presets are serde-stable (persisted per project).
    #[test]
    fn preset_serde_round_trip() {
        let json = serde_json::to_string(&TradePreset::Levage).expect("preset serializes");
        let back: TradePreset = serde_json::from_str(&json).expect("preset deserializes");
        assert_eq!(back, TradePreset::Levage);
    }
}
