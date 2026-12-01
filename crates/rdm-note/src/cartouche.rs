//! M20.13 — the firm cartouche (title block): projet, MOA, MOE, BET,
//! rédacteur, vérificateur, indice, date, référence, logo. Stored in the
//! firm profile (licence settings) and pre-filled into every note.

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

/// The title block printed on the page de garde and repeated (compact) on
/// every sheet footer. Every field is optional: notes render blanks as
/// « — » rather than placeholders.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Cartouche {
    /// Nom du projet.
    #[serde(default)]
    pub projet: String,
    /// Maître d'ouvrage.
    #[serde(default)]
    pub moa: String,
    /// Maître d'œuvre.
    #[serde(default)]
    pub moe: String,
    /// Bureau d'études.
    #[serde(default)]
    pub bet: String,
    /// Rédacteur de la note.
    #[serde(default)]
    pub redacteur: String,
    /// Vérificateur (the visa signer identity, M20.16).
    #[serde(default)]
    pub verificateur: String,
    /// Indice de révision (A, B, C…).
    #[serde(default)]
    pub indice: String,
    /// Date d'édition (ISO 8601, filled at generation).
    #[serde(default)]
    pub date: String,
    /// Référence de la note (`BET-2026-0142-NA`).
    #[serde(default)]
    pub reference: String,
    /// Logo (PNG bytes) — embedded in DOCX / PDF page de garde.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo_png: Option<Vec<u8>>,
    /// Adresse / contact line of the BET.
    #[serde(default)]
    pub adresse: String,
}

impl Cartouche {
    /// Renders a field or the em-dash placeholder for empty values.
    #[must_use]
    pub fn field_or_blank<'a>(&'a self, value: &'a str) -> &'a str {
        if value.trim().is_empty() {
            "—"
        } else {
            value
        }
    }

    /// The reference line of the compact footer
    /// (`BET-2026-0142-NA · indice B · 2026-12-01`).
    #[must_use]
    pub fn footer_line(&self) -> String {
        let mut line = self.field_or_blank(&self.reference).to_owned();
        if !self.indice.trim().is_empty() {
            let _ = write!(line, " · indice {}", self.indice);
        }
        if !self.date.trim().is_empty() {
            let _ = write!(line, " · {}", self.date);
        }
        line
    }

    /// Merges the firm profile defaults under the note-specific overrides:
    /// every non-empty note field wins, empty fields fall back to the
    /// firm profile (M20.13 « pre-filled from licence/firm settings »).
    #[must_use]
    pub fn prefill_from_firm(firm: &Cartouche, note: &Cartouche) -> Cartouche {
        fn pick(firm_value: &str, note_value: &str) -> String {
            if note_value.trim().is_empty() {
                firm_value.to_owned()
            } else {
                note_value.to_owned()
            }
        }
        Cartouche {
            projet: pick(&firm.projet, &note.projet),
            moa: pick(&firm.moa, &note.moa),
            moe: pick(&firm.moe, &note.moe),
            bet: pick(&firm.bet, &note.bet),
            redacteur: pick(&firm.redacteur, &note.redacteur),
            verificateur: pick(&firm.verificateur, &note.verificateur),
            indice: pick(&firm.indice, &note.indice),
            date: pick(&firm.date, &note.date),
            reference: pick(&firm.reference, &note.reference),
            logo_png: note.logo_png.clone().or_else(|| firm.logo_png.clone()),
            adresse: pick(&firm.adresse, &note.adresse),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn firm() -> Cartouche {
        Cartouche {
            bet: "BET Structures & Métal".to_owned(),
            redacteur: "L. Martin".to_owned(),
            verificateur: "A. Diallo".to_owned(),
            reference: "BET-2026-0142-NA".to_owned(),
            adresse: "12 rue de la Charpente, 69007 Lyon".to_owned(),
            ..Cartouche::default()
        }
    }

    /// M20.13: empty note fields are pre-filled from the firm profile;
    /// note-specific overrides win.
    #[test]
    fn prefill_from_firm_profile() {
        let note = Cartouche {
            projet: "Halle de stockage — Retenue".to_owned(),
            indice: "B".to_owned(),
            ..Cartouche::default()
        };
        let merged = Cartouche::prefill_from_firm(&firm(), &note);
        assert_eq!(merged.bet, "BET Structures & Métal");
        assert_eq!(merged.verificateur, "A. Diallo");
        assert_eq!(merged.projet, "Halle de stockage — Retenue");
        assert_eq!(merged.indice, "B");
    }

    /// Blank fields render as « — », never as placeholders.
    #[test]
    fn blanks_render_as_em_dash() {
        let cartouche = Cartouche::default();
        assert_eq!(cartouche.field_or_blank(&cartouche.moa), "—");
        let footer = cartouche.footer_line();
        assert_eq!(footer, "—");
    }

    /// The footer carries reference, indice and date.
    #[test]
    fn footer_line_carries_indices() {
        let mut cartouche = firm();
        cartouche.indice = "B".to_owned();
        cartouche.date = "2026-12-01".to_owned();
        assert_eq!(
            cartouche.footer_line(),
            "BET-2026-0142-NA · indice B · 2026-12-01"
        );
    }
}
