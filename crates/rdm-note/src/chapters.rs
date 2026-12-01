//! M20.12 — the French BET chapter registry: the canonical « note de
//! calcul » layout, toggleable and reorderable, with the normative
//! standards chapter first (M20.22), the trace annex (M20.23) and free
//! text blocks excluded from traceability by design (M20.29).
//!
//! Chapters follow the French BET conventions:
//! généralités & hypothèses → normes et packs → matériaux → description
//! de l'ouvrage → actions → combinaisons → modèle de calcul → résultats →
//! vérifications ELU/ELS → assemblages → fondations & descente de charges
//! → conclusions → annexe trace.

use serde::{Deserialize, Serialize};

/// The canonical BET chapters, in their French convention order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChapterId {
    /// Généralités et hypothèses (page de garde + cartouche).
    GeneralitesHypotheses,
    /// Normes et packs en tête, drapeaux brouillon (M20.22).
    NormesPacks,
    /// Matériaux.
    Materiaux,
    /// Description de l'ouvrage.
    DescriptionOuvrage,
    /// Actions (EN 1990/1991 + climat).
    Actions,
    /// Combinaisons et coefficients ψ.
    Combinaisons,
    /// Modèle de calcul.
    ModeleCalcul,
    /// Résultats (déplacements, efforts).
    Resultats,
    /// Vérifications ELU / ELS.
    VerificationsEluEls,
    /// Assemblages (EN 1993-1-8).
    Assemblages,
    /// Fondations et descente de charges.
    FondationsDescente,
    /// Conclusions (tableau des η maximaux, verdicts).
    Conclusions,
    /// Annexe — trace complète (M20.23).
    AnnexeTrace,
}

impl ChapterId {
    /// Every canonical chapter in order.
    #[must_use]
    pub fn all() -> &'static [ChapterId] {
        [
            ChapterId::GeneralitesHypotheses,
            ChapterId::NormesPacks,
            ChapterId::Materiaux,
            ChapterId::DescriptionOuvrage,
            ChapterId::Actions,
            ChapterId::Combinaisons,
            ChapterId::ModeleCalcul,
            ChapterId::Resultats,
            ChapterId::VerificationsEluEls,
            ChapterId::Assemblages,
            ChapterId::FondationsDescente,
            ChapterId::Conclusions,
            ChapterId::AnnexeTrace,
        ]
        .as_slice()
    }

    /// French title (note de calcul convention).
    #[must_use]
    pub fn fr(&self) -> &'static str {
        match self {
            ChapterId::GeneralitesHypotheses => "Généralités et hypothèses",
            ChapterId::NormesPacks => "Normes et référentiel",
            ChapterId::Materiaux => "Matériaux",
            ChapterId::DescriptionOuvrage => "Description de l'ouvrage",
            ChapterId::Actions => "Actions",
            ChapterId::Combinaisons => "Combinaisons d'actions",
            ChapterId::ModeleCalcul => "Modèle de calcul",
            ChapterId::Resultats => "Résultats",
            ChapterId::VerificationsEluEls => "Vérifications ELU / ELS",
            ChapterId::Assemblages => "Assemblages",
            ChapterId::FondationsDescente => "Fondations et descente de charges",
            ChapterId::Conclusions => "Conclusions",
            ChapterId::AnnexeTrace => "Annexe — traçabilité du calcul",
        }
    }

    /// English title (strict mirror for the EN notes).
    #[must_use]
    pub fn en(&self) -> &'static str {
        match self {
            ChapterId::GeneralitesHypotheses => "General and design assumptions",
            ChapterId::NormesPacks => "Standards and reference packs",
            ChapterId::Materiaux => "Materials",
            ChapterId::DescriptionOuvrage => "Description of the works",
            ChapterId::Actions => "Actions",
            ChapterId::Combinaisons => "Load combinations",
            ChapterId::ModeleCalcul => "Analysis model",
            ChapterId::Resultats => "Results",
            ChapterId::VerificationsEluEls => "ULS / SLS verifications",
            ChapterId::Assemblages => "Connections",
            ChapterId::FondationsDescente => "Foundations and load takedown",
            ChapterId::Conclusions => "Conclusions",
            ChapterId::AnnexeTrace => "Annex — calculation traceability",
        }
    }

    /// Whether the chapter normally carries A3 landscape content
    /// (wide result / reaction tables) — M20.28 layout rules.
    #[must_use]
    pub fn prefers_landscape(&self) -> bool {
        matches!(self, ChapterId::Resultats | ChapterId::FondationsDescente)
    }
}

/// One chapter entry of a note layout: toggled on/off and positioned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterLayout {
    /// The chapter.
    pub id: ChapterId,
    /// Printed when true; empty chapters are never printed either way.
    pub enabled: bool,
}

/// The note layout: an ordered list of chapter entries. Reordering via
/// [`NoteLayout::move_chapter`] keeps the registry sane (no duplicates).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NoteLayout {
    /// Ordered entries.
    pub chapters: Vec<ChapterLayout>,
}

impl NoteLayout {
    /// The default French BET layout (every chapter on, canonical order).
    #[must_use]
    pub fn default_layout() -> Self {
        Self {
            chapters: ChapterId::all()
                .iter()
                .map(|id| ChapterLayout {
                    id: *id,
                    enabled: true,
                })
                .collect(),
        }
    }

    /// Toggles a chapter on/off.
    pub fn set_enabled(&mut self, id: ChapterId, enabled: bool) {
        if let Some(entry) = self.chapters.iter_mut().find(|entry| entry.id == id) {
            entry.enabled = enabled;
        }
    }

    /// Moves a chapter by `delta` positions (clamped), returning the new
    /// position — the UI drag/keyboard reorder maps onto this.
    pub fn move_chapter(&mut self, id: ChapterId, delta: isize) -> usize {
        let Some(position) = self.chapters.iter().position(|entry| entry.id == id) else {
            return 0;
        };
        let target = position as isize + delta;
        let target = target.clamp(0, self.chapters.len() as isize - 1) as usize;
        let entry = self.chapters.remove(position);
        self.chapters.insert(target, entry);
        target
    }

    /// The enabled chapters in print order.
    #[must_use]
    pub fn enabled_chapters(&self) -> Vec<ChapterId> {
        self.chapters
            .iter()
            .filter(|entry| entry.enabled)
            .map(|entry| entry.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M20.12: the canonical order matches the French BET convention and
    /// every chapter carries FR + EN titles.
    #[test]
    fn canonical_layout_matches_bet_convention() {
        let layout = NoteLayout::default_layout();
        let ids = layout.enabled_chapters();
        assert_eq!(ids.len(), 13);
        assert_eq!(ids[0], ChapterId::GeneralitesHypotheses);
        assert_eq!(
            ids[1],
            ChapterId::NormesPacks,
            "standards chapter appears first (M20.22)"
        );
        assert_eq!(ids.last(), Some(&ChapterId::AnnexeTrace));
        for id in ids {
            assert_ne!(id.fr(), "");
            assert_ne!(id.en(), "");
        }
    }

    /// M20.12: chapters toggle and reorder; the registry stays duplicate-free.
    #[test]
    fn toggle_and_reorder_keep_registry_sane() {
        let mut layout = NoteLayout::default_layout();
        layout.set_enabled(ChapterId::Assemblages, false);
        assert!(!layout.enabled_chapters().contains(&ChapterId::Assemblages));
        layout.set_enabled(ChapterId::Assemblages, true);
        assert!(layout.enabled_chapters().contains(&ChapterId::Assemblages));

        let position = layout.move_chapter(ChapterId::Conclusions, -1);
        let ids: Vec<ChapterId> = layout.chapters.iter().map(|entry| entry.id).collect();
        assert_eq!(ids[position], ChapterId::Conclusions);
        assert_eq!(ids.len(), 13, "no duplicates or losses");
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 13);
    }

    /// Clamping: moving the first chapter up / last chapter down stays put.
    #[test]
    fn reorder_clamps_at_bounds() {
        let mut layout = NoteLayout::default_layout();
        assert_eq!(layout.move_chapter(ChapterId::GeneralitesHypotheses, -5), 0);
        assert_eq!(layout.move_chapter(ChapterId::AnnexeTrace, 5), 12);
        assert_eq!(layout.chapters[0].id, ChapterId::GeneralitesHypotheses);
    }

    /// Layout round-trips through serde (persisted with the project).
    #[test]
    fn layout_serde_round_trip() {
        let mut layout = NoteLayout::default_layout();
        layout.set_enabled(ChapterId::Materiaux, false);
        layout.move_chapter(ChapterId::Actions, -2);
        let json = serde_json::to_string(&layout).expect("layout serializes");
        let back: NoteLayout = serde_json::from_str(&json).expect("layout deserializes");
        assert_eq!(layout, back);
    }
}
