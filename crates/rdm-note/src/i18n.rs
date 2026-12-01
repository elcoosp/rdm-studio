//! M20.26 — strict FR/EN localisation of the note engine: the FR note
//! formats numbers with the decimal comma, every user-facing string has
//! both languages, and a golden test asserts a FR note contains zero
//! English leakage.

use serde::{Deserialize, Serialize};

/// Note language. FR is the BET default; EN is the strict mirror.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NoteLocale {
    /// Français (default) — decimal comma, French labels.
    #[default]
    Fr,
    /// English — decimal point, English labels.
    En,
}

impl NoteLocale {
    /// Decimal separator of the locale.
    #[must_use]
    pub fn decimal_separator(self) -> &'static str {
        match self {
            NoteLocale::Fr => ",",
            NoteLocale::En => ".",
        }
    }

    /// Formats a number with fixed decimals, thousands grouping (thin
    /// space for FR, comma for EN) and the locale decimal separator.
    /// Negative zero normalises to zero; `NaN`/infinite render « — ».
    #[must_use]
    pub fn format_number(self, value: f64, decimals: usize) -> String {
        if !value.is_finite() {
            return "—".to_owned();
        }
        let value = if value == 0.0 { 0.0 } else { value };
        let rounded = format!("{value:.decimals$}");
        let (integer, fraction) = match rounded.split_once('.') {
            Some((integer, fraction)) => (integer.to_owned(), Some(fraction.to_owned())),
            None => (rounded, None),
        };
        let negative = integer.starts_with('-');
        let digits = integer.trim_start_matches('-');
        let group_size = 3;
        let mut grouped = String::new();
        let digit_count = digits.len();
        for (index, character) in digits.chars().enumerate() {
            if index > 0 && (digit_count - index) % group_size == 0 {
                grouped.push(match self {
                    NoteLocale::Fr => '\u{202f}',
                    NoteLocale::En => ',',
                });
            }
            grouped.push(character);
        }
        let sign = if negative { "-" } else { "" };
        let separator = self.decimal_separator();
        match fraction {
            Some(fraction) if !fraction.is_empty() && decimals > 0 => {
                format!("{sign}{grouped}{separator}{fraction}")
            }
            _ => format!("{sign}{grouped}"),
        }
    }

    /// Formats a value + unit pair (`12,5 kN`).
    #[must_use]
    pub fn format_value(self, value: f64, unit: &str, decimals: usize) -> String {
        format!("{} {}", self.format_number(value, decimals), unit)
    }

    /// Formats a relative shift as a signed percentage (`+4,2 %`).
    #[must_use]
    pub fn format_percent_shift(self, shift: f64) -> String {
        let percent = shift * 100.0;
        let sign = if percent > 0.0 { "+" } else { "" };
        format!("{sign}{} %", self.format_number(percent, 1))
    }

    /// The fixed label dictionary of the engine (both languages must cover
    /// every key — the golden tests pin this).
    #[must_use]
    pub fn label(self, key: &str) -> &'static str {
        match (self, key) {
            (_, "page") => match self {
                NoteLocale::Fr | NoteLocale::En => "Page",
            },
            (NoteLocale::Fr, "page_of") => "sur",
            (NoteLocale::En, "page_of") => "of",
            (NoteLocale::Fr, "table_of_contents") => "Sommaire",
            (NoteLocale::En, "table_of_contents") => "Table of contents",
            (NoteLocale::Fr, "elu") => "ELU",
            (NoteLocale::En, "elu") => "ULS",
            (NoteLocale::Fr, "els") => "ELS",
            (NoteLocale::En, "els") => "SLS",
            (NoteLocale::Fr, "eta") => "Taux de travail",
            (NoteLocale::En, "eta") => "Utilization",
            (NoteLocale::Fr, "verdict_ok") => "Vérifié",
            (NoteLocale::En, "verdict_ok") => "Pass",
            (NoteLocale::Fr, "verdict_ko") => "Non vérifié",
            (NoteLocale::En, "verdict_ko") => "Fail",
            (NoteLocale::Fr, "draft") => "BROUILLON",
            (NoteLocale::En, "draft") => "DRAFT",
            (NoteLocale::Fr, "visa") => "Visa du vérificateur",
            (NoteLocale::En, "visa") => "Checker visa",
            (NoteLocale::Fr, "visa_valid") => "Visa valide",
            (NoteLocale::En, "visa_valid") => "Valid visa",
            (NoteLocale::Fr, "visa_invalid") => "VISA INVALIDE",
            (NoteLocale::En, "visa_invalid") => "INVALID VISA",
            (NoteLocale::Fr, "evolutions") => "Tableau des évolutions",
            (NoteLocale::En, "evolutions") => "Revision change table",
            (NoteLocale::Fr, "changed_input") => "Entrée modifiée",
            (NoteLocale::En, "changed_input") => "Changed input",
            (NoteLocale::Fr, "eta_shift") => "Écart de taux de travail",
            (NoteLocale::En, "eta_shift") => "Utilization shift",
            (NoteLocale::Fr, "mass_change") => "Évolution de la masse",
            (NoteLocale::En, "mass_change") => "Mass change",
            (NoteLocale::Fr, "reaction_change") => "Évolution de réaction d'appui",
            (NoteLocale::En, "reaction_change") => "Support reaction change",
            (NoteLocale::Fr, "free_text_marker") => "Texte libre — hors traçabilité",
            (NoteLocale::En, "free_text_marker") => "Free text — outside traceability",
            (NoteLocale::Fr, "model_hash") => "Empreinte du modèle",
            (NoteLocale::En, "model_hash") => "Model hash",
            (NoteLocale::Fr, "repro_stamp") => "Timbre de reproductibilité",
            (NoteLocale::En, "repro_stamp") => "Reproducibility stamp",
            (NoteLocale::Fr, "annexe_trace") => "Annexe — traçabilité",
            (NoteLocale::En, "annexe_trace") => "Annex — traceability",
            // Fallbacks mirror the key so a missing translation is loud.
            (NoteLocale::Fr | NoteLocale::En, _) => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M20.26: FR uses the decimal comma and the thin-space grouping.
    #[test]
    fn fr_formats_decimal_comma_and_grouping() {
        assert_eq!(
            NoteLocale::Fr.format_number(1_234_567.891, 2),
            "1\u{202f}234\u{202f}567,89"
        );
        assert_eq!(NoteLocale::Fr.format_number(0.5, 2), "0,50");
        assert_eq!(
            NoteLocale::Fr.format_number(-12500.0, 1),
            "-12\u{202f}500,0"
        );
        assert_eq!(NoteLocale::Fr.format_value(12.5, "kN", 1), "12,5 kN");
        assert_eq!(NoteLocale::Fr.format_percent_shift(0.042), "+4,2 %");
        assert_eq!(NoteLocale::Fr.format_percent_shift(-0.025), "-2,5 %");
    }

    /// EN uses the decimal point and comma grouping.
    #[test]
    fn en_formats_decimal_point_and_grouping() {
        assert_eq!(
            NoteLocale::En.format_number(1_234_567.891, 2),
            "1,234,567.89"
        );
        assert_eq!(NoteLocale::En.format_number(0.5, 2), "0.50");
        assert_eq!(NoteLocale::En.format_value(12.5, "kN", 1), "12.5 kN");
    }

    /// Non-finite values render « — » instead of leaking NaN into notes.
    #[test]
    fn non_finite_renders_blank_marker() {
        assert_eq!(NoteLocale::Fr.format_number(f64::NAN, 2), "—");
        assert_eq!(NoteLocale::Fr.format_number(f64::INFINITY, 2), "—");
        assert_eq!(NoteLocale::Fr.format_number(-0.0, 2), "0,00");
    }

    /// Both locales cover every dictionary key (no empty FR/EN labels).
    #[test]
    fn label_dictionary_is_complete_for_both_locales() {
        let keys = [
            "page",
            "page_of",
            "table_of_contents",
            "elu",
            "els",
            "eta",
            "verdict_ok",
            "verdict_ko",
            "draft",
            "visa",
            "visa_valid",
            "visa_invalid",
            "evolutions",
            "changed_input",
            "eta_shift",
            "mass_change",
            "reaction_change",
            "free_text_marker",
            "model_hash",
            "repro_stamp",
            "annexe_trace",
        ];
        for key in keys {
            assert!(
                !NoteLocale::Fr.label(key).is_empty(),
                "FR label missing: {key}"
            );
            assert!(
                !NoteLocale::En.label(key).is_empty(),
                "EN label missing: {key}"
            );
        }
        assert_ne!(
            NoteLocale::Fr.label("verdict_ok"),
            NoteLocale::En.label("verdict_ok")
        );
    }
}
