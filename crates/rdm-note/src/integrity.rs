//! M20.30 — integrity & reproduce: the model hash and ReproStamp ride
//! inside both engines' metadata (DOCX custom properties, PDF XMP), and
//! « verify note » matches a rendered document against a project's
//! canonical fingerprint. An altered project mismatches.

use crate::NoteResult;

/// Extracts the model hash from a DOCX package (docProps/custom.xml
/// `RdmModelHash` property). Works on the raw zip bytes.
#[must_use]
pub fn extract_docx_model_hash(docx_bytes: &[u8]) -> Option<String> {
    extract_zip_entry(docx_bytes, "docProps/custom.xml")
        .and_then(|xml| extract_tag(&xml, "RdmModelHash"))
}

/// Extracts the ReproStamp from a DOCX package.
#[must_use]
pub fn extract_docx_repro_stamp(docx_bytes: &[u8]) -> Option<String> {
    extract_zip_entry(docx_bytes, "docProps/custom.xml")
        .and_then(|xml| extract_tag(&xml, "RdmReproStamp"))
}

/// Extracts the model hash from a PDF (XMP `RdmModelHash=` keyword).
/// A second marker means a fake comment was prepended to spoof the
/// fingerprint — rejected outright (`None`).
#[must_use]
pub fn extract_pdf_model_hash(pdf_bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(pdf_bytes);
    let marker = "RdmModelHash=";
    let first = text.find(marker)?;
    let start = first + marker.len();
    // A duplicate marker anywhere after the first is a spoofing attempt.
    if text[start..].contains(marker) {
        return None;
    }
    let rest = &text[start..];
    // R5-ratified: find returns None when no delimiter remains; the value then spans to end-of-string (math identity).
    let end = rest.find([';', '<', '>', '\n']).unwrap_or(rest.len());
    let value = rest[..end].trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_owned())
    }
}

/// « Verify note »: compares the hash embedded in a rendered note (docx
/// or pdf) against a project's canonical fingerprint. `Ok(true)` = the
/// note matches the project; `Ok(false)` = mismatch (altered project);
/// `Err` = no hash found in the document.
///
/// # Errors
///
/// [`crate::NoteError::InvalidReference`] when the document carries no
/// model hash.
pub fn verify_note(document_bytes: &[u8], project_model_hash: &str) -> NoteResult<bool> {
    let embedded =
        extract_docx_model_hash(document_bytes).or_else(|| extract_pdf_model_hash(document_bytes));
    let Some(embedded) = embedded else {
        return Err(crate::NoteError::InvalidReference(
            "no model hash embedded in the note".to_owned(),
        ));
    };
    Ok(embedded == project_model_hash)
}

/// Reads one file out of the STORE zip (the DOCX engine's own format).
/// Untrusted `name_len` / `extra_len` / `compressed_size` are bounds-checked
/// before any slice (no WASM-reachable panic); a duplicate entry of the
/// requested name (e.g. two `docProps/custom.xml`) is rejected so a fake
/// comment cannot be prepended to spoof verification.
fn extract_zip_entry(zip: &[u8], name: &str) -> Option<String> {
    let mut cursor = 0usize;
    let mut found: Option<String> = None;
    while cursor + 30 <= zip.len() {
        let signature = u32::from_le_bytes([
            zip[cursor],
            zip[cursor + 1],
            zip[cursor + 2],
            zip[cursor + 3],
        ]);
        if signature != 0x0403_4b50 {
            break;
        }
        let name_len = u16::from_le_bytes([zip[cursor + 26], zip[cursor + 27]]) as usize;
        let extra_len = u16::from_le_bytes([zip[cursor + 28], zip[cursor + 29]]) as usize;
        let compressed_size = u32::from_le_bytes([
            zip[cursor + 18],
            zip[cursor + 19],
            zip[cursor + 20],
            zip[cursor + 21],
        ]) as usize;
        let name_end = cursor.checked_add(30)?.checked_add(name_len)?;
        if name_end > zip.len() {
            return None;
        }
        let entry_name = String::from_utf8_lossy(&zip[cursor + 30..name_end]).into_owned();
        let data_start = cursor
            .checked_add(30)?
            .checked_add(name_len)?
            .checked_add(extra_len)?;
        let data_end = data_start.checked_add(compressed_size)?;
        if data_start > data_end || data_end > zip.len() {
            return None;
        }
        if entry_name == name {
            if found.is_some() {
                // Duplicate entry — ambiguous, reject.
                return None;
            }
            found = Some(String::from_utf8_lossy(&zip[data_start..data_end]).into_owned());
        }
        cursor = data_end;
    }
    found
}

/// Reads `<property name="X" ...><vt:lpwstr>VALUE</vt:lpwstr>` values.
fn extract_tag(xml: &str, name: &str) -> Option<String> {
    let property_marker = format!("name=\"{name}\"");
    let property_at = xml.find(&property_marker)?;
    let rest = &xml[property_at..];
    let value_start = rest.find("<vt:lpwstr>")? + "<vt:lpwstr>".len();
    let rest = &rest[value_start..];
    // R5-ratified: find returns None when the closing tag is absent; the value then spans to end-of-string (math identity).
    let value_end = rest.find("</vt:lpwstr>").unwrap_or(rest.len());
    Some(rest[..value_end].trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cartouche::Cartouche;
    use crate::chapters::ChapterId;
    use crate::i18n::NoteLocale;
    use crate::model::{ChapterContent, NoteDocument};

    fn document() -> NoteDocument {
        NoteDocument {
            locale: NoteLocale::Fr,
            cartouche: Cartouche::default(),
            chapters: vec![ChapterContent {
                id: ChapterId::Conclusions,
                blocks: Vec::new(),
            }],
            model_hash: "hash-xyz".to_owned(),
            repro_stamp: "v3.1.0|hash-xyz".to_owned(),
            packs: Vec::new(),
            indice: "A".to_owned(),
            evolutions: Vec::new(),
        }
    }

    /// M20.30: the DOCX package carries the hash and verify matches.
    #[test]
    fn docx_integrity_round_trip() {
        let bytes = crate::docx::render_docx(&document()).expect("docx");
        assert_eq!(extract_docx_model_hash(&bytes).as_deref(), Some("hash-xyz"));
        assert_eq!(
            extract_docx_repro_stamp(&bytes).as_deref(),
            Some("v3.1.0|hash-xyz")
        );
        assert!(verify_note(&bytes, "hash-xyz").expect("verifies"));
        // An altered project mismatches.
        assert!(!verify_note(&bytes, "hash-altered").expect("mismatches"));
    }

    /// M20.30: the PDF XMP carries the hash; verify matches / mismatches.
    #[test]
    fn pdf_integrity_round_trip() {
        let bytes = crate::pdf::render_pdf(&document()).expect("pdf");
        assert_eq!(extract_pdf_model_hash(&bytes).as_deref(), Some("hash-xyz"));
        assert!(verify_note(&bytes, "hash-xyz").expect("verifies"));
        assert!(!verify_note(&bytes, "hash-other").expect("mismatches"));
    }

    /// Documents without an embedded hash error instead of guessing.
    #[test]
    fn unembedded_hash_errors() {
        let err = verify_note(b"plain text no hash", "hash-xyz").expect_err("no hash embedded");
        assert!(err.to_string().contains("no model hash"));
    }
}
