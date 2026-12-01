//! M20.17–M20.19 — the DOCX engine v2: real Word styles, a TOC field
//! (refreshed on open), numbered headings, native tables with repeating
//! header rows and non-splitting rows, unit-aligned numeric columns, OMML
//! equations from the shared AST, embedded PNG figures with alt text, and
//! a `page x/y` + model-hash footer. The package also carries the model
//! fingerprint in `docProps/custom.xml` for the « verify note » tool
//! (M20.30). Output is deterministic (zero timestamps, STORE zip).

use rdm_trace::Math;
use std::fmt::Write as _;

use crate::NoteResult;
use crate::i18n::NoteLocale;
use crate::model::{Block, Cell, NoteDocument};
use crate::zip::ZipWriter;

/// Renders the note document as a `.docx` package (OOXML, store zip).
///
/// # Errors
///
/// [`crate::NoteError::Structure`] on package limits.
pub fn render_docx(document: &NoteDocument) -> NoteResult<Vec<u8>> {
    let mut images: Vec<&crate::model::Figure> = Vec::new();
    for chapter in &document.chapters {
        for block in &chapter.blocks {
            if let Block::Figure { figure } = block {
                images.push(figure);
            }
        }
    }

    let mut zip = ZipWriter::new();
    zip.add(
        "[Content_Types].xml",
        content_types_xml(images.len()).as_bytes(),
    )?;
    zip.add("_rels/.rels", ROOT_RELS.as_bytes())?;
    zip.add("docProps/core.xml", core_xml(document).as_bytes())?;
    zip.add("docProps/custom.xml", custom_xml(document).as_bytes())?;
    zip.add("word/styles.xml", styles_xml().as_bytes())?;
    zip.add("word/numbering.xml", numbering_xml().as_bytes())?;
    zip.add("word/settings.xml", SETTINGS_XML.as_bytes())?;
    zip.add("word/footer1.xml", footer_xml(document).as_bytes())?;
    zip.add(
        "word/document.xml",
        document_xml(document, images.len()).as_bytes(),
    )?;
    let mut rels = String::from(XML_DECL);
    rels.push_str(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    rels.push_str("<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>");
    rels.push_str("<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>");
    rels.push_str("<Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings\" Target=\"settings.xml\"/>");
    rels.push_str("<Relationship Id=\"rId4\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer1.xml\"/>");
    for index in 0..images.len() {
        let _ = write!(
            rels,
            "<Relationship Id=\"rImg{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image{}.png\"/>",
            index + 1,
            index + 1
        );
    }
    rels.push_str("</Relationships>");
    zip.add("word/_rels/document.xml.rels", rels.as_bytes())?;
    for (index, figure) in images.iter().enumerate() {
        zip.add(&format!("word/media/image{}.png", index + 1), &figure.png)?;
    }
    zip.finish()
}

const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";

/// XML-escapes text for the OOXML parts.
fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `<w:t>` run text.
fn run_text(text: &str, bold: bool, italic: bool, font: Option<&str>) -> String {
    let mut props = String::new();
    if bold || italic || font.is_some() {
        props.push_str("<w:rPr>");
        if let Some(font) = font {
            let _ = write!(
                props,
                "<w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:cs=\"{font}\"/>"
            );
        }
        if italic {
            props.push_str("<w:i/>");
        }
        if bold {
            props.push_str("<w:b/>");
        }
        props.push_str("</w:rPr>");
    }
    format!(
        "<w:r>{props}<w:t xml:space=\"preserve\">{}</w:t></w:r>",
        esc(text)
    )
}

/// Content types: document + styles + numbering + settings + footer +
/// core/custom props + png media.
fn content_types_xml(image_count: usize) -> String {
    let mut xml = String::from(XML_DECL);
    xml.push_str("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">");
    xml.push_str("<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>");
    xml.push_str("<Default Extension=\"xml\" ContentType=\"application/xml\"/>");
    if image_count > 0 {
        xml.push_str("<Default Extension=\"png\" ContentType=\"image/png\"/>");
    }
    xml.push_str("<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>");
    xml.push_str("<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>");
    xml.push_str("<Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>");
    xml.push_str("<Override PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/>");
    xml.push_str("<Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>");
    xml.push_str("<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>");
    xml.push_str("<Override PartName=\"/docProps/custom.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.custom-props+xml\"/>");
    xml.push_str("</Types>");
    xml
}

const ROOT_RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/><Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/custom.xml\"/></Relationships>";

/// Core metadata (ISO date; the title carries the note reference).
fn core_xml(document: &NoteDocument) -> String {
    let title = format!(
        "Note de calcul — {} (indice {})",
        document.cartouche.projet, document.indice
    );
    format!(
        "{XML_DECL}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><cp:lastModifiedBy>{}</cp:lastModifiedBy><dcterms:created xsi:type=\"dcterms:W3CDTF\">{}T00:00:00Z</dcterms:created><dcterms:modified xsi:type=\"dcterms:W3CDTF\">{}T00:00:00Z</dcterms:modified></cp:coreProperties>",
        esc(&title),
        esc(&document.cartouche.bet),
        esc(&document.cartouche.redacteur),
        esc(&document.cartouche.date),
        esc(&document.cartouche.date)
    )
}

/// M20.30 — the model hash / ReproStamp / indice ride the custom
/// properties so « verify note » can match a note ↔ project.
fn custom_xml(document: &NoteDocument) -> String {
    let mut xml = String::from(XML_DECL);
    xml.push_str("<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/custom-document-properties\" xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\">");
    for (name, value) in [
        ("RdmModelHash", document.model_hash.as_str()),
        ("RdmReproStamp", document.repro_stamp.as_str()),
        ("RdmIndice", document.indice.as_str()),
        ("RdmReference", document.cartouche.reference.as_str()),
    ] {
        let _ = write!(
            xml,
            "<property name=\"{name}\" fmtid=\"{{D5CDD505-2E9C-101B-9397-08002B2FD9B7}}\" pid=\"2\"><vt:lpwstr>{}</vt:lpwstr></property>",
            esc(value)
        );
    }
    xml.push_str("</Properties>");
    xml
}

/// `updateFields` refreshes the TOC at open (Word + LibreOffice).
const SETTINGS_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:updateFields w:val=\"true\"/><w:defaultTabStop w:val=\"708\"/></w:settings>";

/// Real styles: docDefaults + Title / Heading1–3 (outline levels) /
/// Caption / TOC1–2 / Header / Footer / Normal. Heading1 is numbered by
/// the numbering part.
fn styles_xml() -> String {
    let mut xml = String::from(XML_DECL);
    xml.push_str(
        "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
    );
    xml.push_str("<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Inter\" w:hAnsi=\"Inter\" w:cs=\"Inter\"/><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"264\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>");
    xml.push_str("<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"120\"/></w:pPr></w:style>");
    xml.push_str("<w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:before=\"240\" w:after=\"240\"/><w:jc w:val=\"center\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"40\"/></w:rPr></w:style>");
    for (level, style_id, name, size) in [
        (0u8, "Heading1", "heading 1", 28u32),
        (1, "Heading2", "heading 2", 24),
        (2, "Heading3", "heading 3", 22),
    ] {
        let _ = write!(
            xml,
            "<w:style w:type=\"paragraph\" w:styleId=\"{style_id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:pPr><w:keepNext/><w:keepLines/><w:outlineLvl w:val=\"{level}\"/><w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"1\"/></w:numPr><w:spacing w:before=\"240\" w:after=\"120\"/></w:pPr><w:rPr><w:b/><w:color w:val=\"0F172A\"/><w:sz w:val=\"{size}\"/></w:rPr></w:style>"
        );
    }
    xml.push_str("<w:style w:type=\"paragraph\" w:styleId=\"Caption\"><w:name w:val=\"caption\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:before=\"60\" w:after=\"160\"/></w:pPr><w:rPr><w:i/><w:sz w:val=\"18\"/><w:color w:val=\"526071\"/></w:rPr></w:style>");
    xml.push_str("<w:style w:type=\"paragraph\" w:styleId=\"TOC1\"><w:name w:val=\"toc 1\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"60\"/></w:pPr></w:style>");
    xml.push_str("<w:style w:type=\"paragraph\" w:styleId=\"TOC2\"><w:name w:val=\"toc 2\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:ind w:left=\"240\"/><w:spacing w:after=\"40\"/></w:pPr></w:style>");
    xml.push_str("<w:style w:type=\"paragraph\" w:styleId=\"Footer\"><w:name w:val=\"footer\"/><w:pPr><w:spacing w:after=\"0\"/></w:pPr><w:rPr><w:sz w:val=\"16\"/><w:color w:val=\"526071\"/></w:rPr></w:style>");
    xml.push_str("<w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name w:val=\"Table Grid\"/><w:tblPr><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\" w:color=\"E2E8F0\"/><w:bottom w:val=\"single\" w:sz=\"4\" w:color=\"E2E8F0\"/><w:start w:val=\"single\" w:sz=\"4\" w:color=\"E2E8F0\"/><w:end w:val=\"single\" w:sz=\"4\" w:color=\"E2E8F0\"/><w:insideH w:val=\"single\" w:sz=\"4\" w:color=\"E2E8F0\"/><w:insideV w:val=\"single\" w:sz=\"4\" w:color=\"E2E8F0\"/></w:tblBorders></w:tblPr></w:style>");
    xml.push_str("</w:styles>");
    xml
}

/// Numbered headings: `1.` / `1.1` / `1.1.1` decimal multilevel.
fn numbering_xml() -> String {
    let mut xml = String::from(XML_DECL);
    xml.push_str("<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"multilevel\"/>");
    for level in 0..3u8 {
        let level_text = match level {
            0 => "%1.".to_owned(),
            1 => "%1.%2".to_owned(),
            _ => "%1.%2.%3".to_owned(),
        };
        let indent = 360 + u32::from(level) * 360;
        let _ = write!(
            xml,
            "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"{level_text}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{indent}\" w:hanging=\"360\"/></w:pPr></w:lvl>"
        );
    }
    xml.push_str(
        "</w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num></w:numbering>",
    );
    xml
}

/// Footer: `Page X sur Y` (or EN) + model hash (M20.30) + cartouche line.
fn footer_xml(document: &NoteDocument) -> String {
    let of = document.locale.label("page_of");
    let page = document.locale.label("page");
    let mut xml = String::from(XML_DECL);
    xml.push_str(
        "<w:ftr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
    );
    xml.push_str("<w:p><w:pPr><w:pStyle w:val=\"Footer\"/><w:jc w:val=\"center\"/></w:pPr>");
    xml.push_str(&run_text(&format!("{page} "), false, false, None));
    xml.push_str("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>");
    xml.push_str(&run_text(&format!(" {of} "), false, false, None));
    xml.push_str("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> NUMPAGES </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>");
    xml.push_str("</w:p><w:p><w:pPr><w:pStyle w:val=\"Footer\"/><w:jc w:val=\"center\"/></w:pPr>");
    xml.push_str(&run_text(
        &format!(
            "{} {} · {} · {}",
            document.locale.label("model_hash"),
            document.model_hash,
            document.cartouche.footer_line(),
            document.repro_stamp
        ),
        false,
        false,
        Some("JetBrains Mono"),
    ));
    xml.push_str("</w:p></w:ftr>");
    xml
}

/// One embedded PNG drawing (print width, alt text in `wp:docPr descr`).
fn figure_xml(figure: &crate::model::Figure, image_index: usize) -> String {
    // PNG dimensions from the IHDR (big-endian width/height at offset 16).
    let (px_w, px_h) = png_dimensions(&figure.png);
    let emu_per_mm = 36_000;
    let cx = (figure.width_mm * f64::from(emu_per_mm)) as u32;
    let cy = if px_w > 0 {
        (f64::from(cx) * f64::from(px_h) / f64::from(px_w)) as u32
    } else {
        cx
    };
    format!(
        "<w:p><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{}\" name=\"Figure{}\" descr=\"{}\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{}\" name=\"Figure{}\" descr=\"{}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rImg{}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>",
        image_index + 1,
        image_index + 1,
        esc(&figure.alt_text),
        image_index + 1,
        image_index + 1,
        esc(&figure.alt_text),
        image_index + 1
    )
}

/// PNG IHDR dimensions (0×0 for a malformed payload — never panics).
fn png_dimensions(png: &[u8]) -> (u32, u32) {
    if png.len() >= 24 && &png[12..16] == b"IHDR" {
        let width = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
        let height = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
        (width, height)
    } else {
        (0, 0)
    }
}

/// One OMML equation paragraph (the shared AST from M20.11).
fn formula_paragraph(ast: &Math, substituted: &str) -> String {
    format!(
        "<w:p><w:pPr><w:pStyle w:val=\"Normal\"/><w:jc w:val=\"center\"/></w:pPr><m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">{}</m:oMathPara></w:p><w:p><w:pPr><w:pStyle w:val=\"Caption\"/><w:jc w:val=\"center\"/></w:pPr>{}</w:p>",
        ast.to_omml(),
        run_text(substituted, false, true, Some("JetBrains Mono"))
    )
}

/// One table with repeating header + non-splitting rows (M20.18).
fn table_xml(caption: &str, header: &[String], rows: &[Vec<Cell>]) -> String {
    let mut xml = String::new();
    if !caption.is_empty() {
        xml.push_str(&run_text(caption, true, false, None));
    }
    xml.push_str("<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"5000\" w:type=\"pct\"/></w:tblPr>");
    // Header row: tblHeader repeats on every page break.
    xml.push_str("<w:tr><w:trPr><w:tblHeader/><w:cantSplit/></w:trPr>");
    for cell in header {
        let _ = write!(
            xml,
            "<w:tc><w:tcPr><w:shd w:val=\"clear\" w:fill=\"F1F5F9\"/></w:tcPr><w:p><w:pPr><w:spacing w:after=\"0\"/></w:pPr>{}</w:p></w:tc>",
            run_text(cell, true, false, None)
        );
    }
    xml.push_str("</w:tr>");
    for row in rows {
        // cantSplit: a row never breaks across pages (M20.18).
        xml.push_str("<w:tr><w:trPr><w:cantSplit/></w:trPr>");
        for cell in row {
            // Traced numeric values right-align (unit alignment, M20.18).
            let justify = match cell {
                Cell::Traced(_) => "<w:jc w:val=\"right\"/>",
                Cell::Text(_) => "",
            };
            let font = match cell {
                Cell::Traced(_) => Some("JetBrains Mono"),
                Cell::Text(_) => None,
            };
            let _ = write!(
                xml,
                "<w:tc><w:p><w:pPr><w:spacing w:after=\"0\"/>{justify}</w:pPr>{}</w:p></w:tc>",
                run_text(cell.rendered(), false, false, font)
            );
        }
        xml.push_str("</w:tr>");
    }
    xml.push_str("</w:tbl>");
    xml
}

/// The full `document.xml`: cover (cartouche), TOC field, numbered
/// chapters with their blocks, footer reference.
fn document_xml(document: &NoteDocument, image_count: usize) -> String {
    let mut body = String::new();
    // Page de garde: title + cartouche table.
    let _ = write!(
        body,
        "<w:p><w:pPr><w:pStyle w:val=\"Title\"/></w:pPr>{}</w:p>",
        run_text("NOTE DE CALCUL", true, false, None)
    );
    let _ = write!(
        body,
        "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr>{}</w:p>",
        run_text(
            &format!("{} — indice {}", document.cartouche.projet, document.indice),
            false,
            true,
            None
        )
    );
    let cartouche_rows: Vec<(&str, &str)> = vec![
        (
            "Projet",
            document
                .cartouche
                .field_or_blank(&document.cartouche.projet),
        ),
        (
            "MOA",
            document.cartouche.field_or_blank(&document.cartouche.moa),
        ),
        (
            "MOE",
            document.cartouche.field_or_blank(&document.cartouche.moe),
        ),
        (
            "BET",
            document.cartouche.field_or_blank(&document.cartouche.bet),
        ),
        (
            "Rédacteur",
            document
                .cartouche
                .field_or_blank(&document.cartouche.redacteur),
        ),
        (
            "Vérificateur",
            document
                .cartouche
                .field_or_blank(&document.cartouche.verificateur),
        ),
        (
            "Référence",
            document
                .cartouche
                .field_or_blank(&document.cartouche.reference),
        ),
        (
            "Indice",
            document
                .cartouche
                .field_or_blank(&document.cartouche.indice),
        ),
        (
            "Date",
            document.cartouche.field_or_blank(&document.cartouche.date),
        ),
    ];
    body.push_str("<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"5000\" w:type=\"pct\"/></w:tblPr>");
    for (label, value) in cartouche_rows {
        let _ = write!(
            body,
            "<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:p><w:pPr><w:spacing w:after=\"0\"/></w:pPr>{}</w:p></w:tc><w:tc><w:p><w:pPr><w:spacing w:after=\"0\"/></w:pPr>{}</w:p></w:tc></w:tr>",
            run_text(label, true, false, None),
            run_text(value, false, false, None)
        );
    }
    body.push_str("</w:tbl>");
    // Draft highlight when a pack is flagged brouillon (M20.22).
    if document.packs.iter().any(|pack| pack.draft) {
        let _ = write!(
            body,
            "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr>{}</w:p>",
            run_text(
                &format!("⚠ {}", document.locale.label("draft")),
                true,
                false,
                None
            )
        );
    }
    body.push_str(&page_break());

    // TOC field (refreshed on open via settings.xml updateFields).
    let toc_title = document.locale.label("table_of_contents");
    let _ = write!(
        body,
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr></w:pPr>{}</w:p>",
        run_text(toc_title, true, false, None)
    );
    body.push_str("<w:p><w:r><w:fldChar w:fldCharType=\"begin\" w:dirty=\"true\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> TOC \\o \"1-1\" \\h \\z \\u </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>(mise à jour à l'ouverture)</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>");
    body.push_str(&page_break());

    // Chapters in print order; the standards chapter is generated from
    // `packs` (M20.22); empty chapters are never printed (M20.12).
    let mut image_counter = 0usize;
    for chapter in &document.chapters {
        if chapter.is_empty() && chapter.id != crate::chapters::ChapterId::NormesPacks {
            continue;
        }
        let title = match document.locale {
            NoteLocale::Fr => chapter.id.fr(),
            NoteLocale::En => chapter.id.en(),
        };
        if chapter.id == crate::chapters::ChapterId::NormesPacks && !document.packs.is_empty() {
            body.push_str(&normes_chapter_xml(document, title));
            continue;
        }
        let _ = write!(
            body,
            "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr>{}</w:p>",
            run_text(title, true, false, None)
        );
        for block in &chapter.blocks {
            body.push_str(&block_xml(block, &mut image_counter));
        }
    }

    // Footer reference + section properties (A4 portrait).
    body.push_str(
        "<w:sectPr><w:footerReference w:type=\"default\" r:id=\"rId4\"/><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:footer=\"567\"/><w:cols w:space=\"708\"/><w:docGrid w:linePitch=\"360\"/></w:sectPr>",
    );
    let images_ns = if image_count > 0 {
        " xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\""
    } else {
        " xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\""
    };
    format!(
        "{XML_DECL}<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"{images_ns}><w:body>{body}</w:body></w:document>"
    )
}

/// The normative standards chapter: pack list with draft highlights (M20.22).
fn normes_chapter_xml(document: &NoteDocument, title: &str) -> String {
    let mut xml = format!(
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr>{}</w:p>",
        run_text(title, true, false, None)
    );
    let draft_label = document.locale.label("draft");
    let rows: Vec<Vec<Cell>> = document
        .packs
        .iter()
        .map(|pack| {
            vec![
                Cell::text(pack.pack.clone()),
                Cell::text(pack.version.clone()),
                if pack.draft {
                    Cell::text(format!("⚠ {draft_label}"))
                } else {
                    Cell::text(if document.locale == NoteLocale::Fr {
                        "Normatif"
                    } else {
                        "Normative"
                    })
                },
            ]
        })
        .collect();
    let header = if document.locale == NoteLocale::Fr {
        vec![
            "Norme".to_owned(),
            "Édition".to_owned(),
            "Statut".to_owned(),
        ]
    } else {
        vec![
            "Standard".to_owned(),
            "Edition".to_owned(),
            "Status".to_owned(),
        ]
    };
    xml.push_str(&table_xml("", &header, &rows));
    xml
}

/// Renders one block to OOXML (`image_counter` numbers figures in
/// document order, matching the media pass).
fn block_xml(block: &Block, image_counter: &mut usize) -> String {
    match block {
        Block::Paragraph { text } => format!(
            "<w:p><w:pPr><w:pStyle w:val=\"Normal\"/></w:pPr>{}</w:p>",
            run_text(text, false, false, None)
        ),
        Block::Heading { text } => format!(
            "<w:p><w:pPr><w:pStyle w:val=\"Heading2\"/></w:pPr>{}</w:p>",
            run_text(text, true, false, None)
        ),
        Block::Formula {
            ast, substituted, ..
        } => formula_paragraph(ast, substituted),
        Block::Table {
            caption,
            header,
            rows,
            ..
        } => {
            let mut xml = table_xml(caption, header, rows);
            let _ = write!(
                xml,
                "<w:p><w:pPr><w:pStyle w:val=\"Caption\"/></w:pPr>{}</w:p>",
                run_text(" ", false, false, None)
            );
            xml
        }
        Block::Figure { figure } => {
            *image_counter += 1;
            figure_xml(figure, *image_counter)
        }
        Block::FreeText { text } => {
            // M20.29: visible « hors traçabilité » marker.
            format!(
                "<w:p><w:pPr><w:pStyle w:val=\"Normal\"/><w:pBdr><w:top w:val=\"dashed\" w:sz=\"4\" w:color=\"94A3B8\"/><w:bottom w:val=\"dashed\" w:sz=\"4\" w:color=\"94A3B8\"/></w:pBdr><w:shd w:val=\"clear\" w:fill=\"F8FAFC\"/></w:pPr>{}</w:p><w:p><w:pPr><w:pStyle w:val=\"Caption\"/></w:pPr>{}</w:p>",
                run_text(text, false, false, None),
                run_text(
                    &format!("— {} —", "Texte libre — hors traçabilité"),
                    false,
                    true,
                    None
                )
            )
        }
    }
}

fn page_break() -> String {
    "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cartouche::Cartouche;
    use crate::chapters::ChapterId;
    use crate::model::{ChapterContent, Figure, PackListing};

    fn sample_document() -> NoteDocument {
        NoteDocument {
            locale: NoteLocale::Fr,
            cartouche: Cartouche {
                projet: "Halle de stockage".to_owned(),
                bet: "BET Structures & Métal".to_owned(),
                redacteur: "L. Martin".to_owned(),
                verificateur: "A. Diallo".to_owned(),
                indice: "B".to_owned(),
                date: "2026-12-01".to_owned(),
                reference: "BET-2026-0142-NA".to_owned(),
                ..Cartouche::default()
            },
            chapters: vec![
                ChapterContent {
                    id: ChapterId::NormesPacks,
                    blocks: Vec::new(),
                },
                ChapterContent {
                    id: ChapterId::VerificationsEluEls,
                    blocks: vec![
                        Block::Heading {
                            text: "Flexion — poutre B2".to_owned(),
                        },
                        Block::Formula {
                            ast: Math::div(
                                Math::mul(Math::sym("W_pl,y"), Math::sym("f_y")),
                                Math::sym("γ_M0"),
                            ),
                            substituted: "486,0e3 · 235,0 / 1,00 = 114,2 kN·m".to_owned(),
                            trace_id: Some("f1".to_owned()),
                        },
                        Block::Table {
                            caption: "Vérifications ELU — barres".to_owned(),
                            header: vec!["Barre".to_owned(), "η".to_owned(), "Verdict".to_owned()],
                            rows: vec![vec![
                                Cell::text("B2"),
                                Cell::traced("0,87", 0.87, "-", "t1".to_owned()),
                                Cell::text("Vérifié"),
                            ]],
                            repeat_header: true,
                        },
                        Block::Figure {
                            figure: Figure {
                                png: minimal_png(),
                                caption: "Déformée ELU".to_owned(),
                                alt_text:
                                    "Courbe de déformée de la poutre B2 sous combinaison ELU 1"
                                        .to_owned(),
                                width_mm: 160.0,
                            },
                        },
                        Block::FreeText {
                            text: "Observation : vérification visuelle des soudures recommandée."
                                .to_owned(),
                        },
                    ],
                },
            ],
            model_hash: "abc123".to_owned(),
            repro_stamp: "v3.1.0|abc123".to_owned(),
            packs: vec![
                PackListing {
                    pack: "EN 1993-1-1".to_owned(),
                    version: "2005".to_owned(),
                    draft: false,
                    hash: None,
                },
                PackListing {
                    pack: "EN 1993-1-8/NA".to_owned(),
                    version: "NA 2014".to_owned(),
                    draft: true,
                    hash: None,
                },
            ],
            indice: "B".to_owned(),
            evolutions: Vec::new(),
        }
    }

    /// A 1×1 white PNG header (IHDR only + IDAT/IEND minimal).
    fn minimal_png() -> Vec<u8> {
        let mut png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&120u32.to_be_bytes());
        png.extend_from_slice(&80u32.to_be_bytes());
        png.extend_from_slice(&[8, 2, 0, 0, 0]);
        png
    }

    /// M20.17/18/19: the package carries every structural requirement.
    #[test]
    fn docx_v2_carries_styles_toc_numbering_tables_omml_figures() {
        let bytes = render_docx(&sample_document()).expect("docx renders");
        assert!(bytes.len() > 100);
        let document = sample_document();
        let doc_xml = document_xml(&document, 1);
        // TOC field present and dirty (refresh on open).
        assert!(doc_xml.contains(" TOC \\o \"1-1\" \\h \\z \\u "));
        assert!(doc_xml.contains("w:dirty=\"true\""));
        // Numbered headings via numbering part.
        assert!(doc_xml.contains("<w:pStyle w:val=\"Heading1\"/>"));
        let numbering = numbering_xml();
        assert!(numbering.contains("<w:lvlText w:val=\"%1.\"/>"));
        assert!(numbering.contains("<w:lvlText w:val=\"%1.%2\"/>"));
        // Real styles.
        let styles = styles_xml();
        assert!(styles.contains("w:styleId=\"Title\""));
        assert!(styles.contains("w:styleId=\"Caption\""));
        assert!(styles.contains("outlineLvl"));
        // Repeating header + cantSplit rows.
        let table = table_xml(
            "Cap",
            &["A".to_owned(), "B".to_owned()],
            &[vec![
                Cell::text("x"),
                Cell::traced("1,0", 1.0, "-", "t".to_owned()),
            ]],
        );
        assert!(table.contains("<w:tblHeader/>"));
        assert!(table.contains("<w:cantSplit/>"));
        assert!(
            table.contains("<w:jc w:val=\"right\"/>"),
            "traced numbers right-align"
        );
        assert!(table.contains("JetBrains Mono"));
        // OMML equation from the shared AST.
        let formula = formula_paragraph(&Math::div(Math::sym("a"), Math::sym("b")), "a / b");
        assert!(formula.contains("<m:oMathPara"));
        assert!(formula.contains("<m:f>"));
        // Figure with alt text.
        let fig = figure_xml(
            &Figure {
                png: minimal_png(),
                caption: "c".to_owned(),
                alt_text: "alt text ici".to_owned(),
                width_mm: 100.0,
            },
            1,
        );
        assert!(fig.contains("descr=\"alt text ici\""));
        assert!(fig.contains("cx=\"3600000\""), "100 mm at 36000 EMU/mm");
        // Footer: page x/y + model hash.
        let footer = footer_xml(&document);
        assert!(footer.contains(" PAGE "));
        assert!(footer.contains(" NUMPAGES "));
        assert!(footer.contains("abc123"));
        // Integrity properties (M20.30).
        let custom = custom_xml(&document);
        assert!(custom.contains("RdmModelHash"));
        assert!(custom.contains("abc123"));
        assert!(custom.contains("RdmReproStamp"));
        // Draft pack highlighted in the normes chapter.
        let normes = normes_chapter_xml(&document, "Normes et référentiel");
        assert!(normes.contains("BROUILLON"));
    }

    /// Empty chapters never print (M20.12).
    #[test]
    fn empty_chapters_are_never_printed() {
        let mut document = sample_document();
        document.chapters.push(ChapterContent {
            id: ChapterId::Assemblages,
            blocks: Vec::new(),
        });
        let xml = document_xml(&document, 1);
        assert!(!xml.contains("Assemblages"));
    }

    /// The zip is parseable and contains the mandatory OOXML parts.
    #[test]
    fn package_contains_all_parts() {
        let bytes = render_docx(&sample_document()).expect("docx renders");
        // Walk central-directory names.
        let mut names = Vec::new();
        let mut position = 0;
        while position + 4 <= bytes.len() {
            if bytes[position..position + 4] == 0x0201_4b50u32.to_le_bytes() {
                let name_len =
                    u16::from_le_bytes([bytes[position + 28], bytes[position + 29]]) as usize;
                let start = position + 46;
                if start + name_len <= bytes.len() {
                    names.push(
                        String::from_utf8_lossy(&bytes[start..start + name_len]).into_owned(),
                    );
                }
                // Advance past this record (fixed 46 + name).
                position = start + name_len;
            } else {
                position += 1;
            }
        }
        for part in [
            "[Content_Types].xml",
            "_rels/.rels",
            "docProps/core.xml",
            "docProps/custom.xml",
            "word/document.xml",
            "word/styles.xml",
            "word/numbering.xml",
            "word/settings.xml",
            "word/footer1.xml",
            "word/_rels/document.xml.rels",
            "word/media/image1.png",
        ] {
            assert!(
                names.contains(&part.to_owned()),
                "missing part {part}: {names:?}"
            );
        }
    }
}
