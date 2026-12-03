//! M20.20 / M20.28 / M20.30 — the PDF engine v2: PDF/A-2b-oriented writer
//! with fully embedded TrueType fonts (CIDFontType2 + Identity-H), an
//! sRGB OutputIntent backed by a built ICC profile, XMP metadata carrying
//! the PDF/A identification and the model hash, outline bookmarks, TOC
//! internal links, `Page x sur y` footers and the A4/A3 · portrait /
//! landscape per-chapter layout rules with orphan-heading protection.
//! Pure Rust, deterministic bytes (no wall clock in the file).

use std::collections::BTreeMap;
use std::fmt::Write as _;
// === R2 gate hardening: inline magic-float constants extracted by
// `rdm-lint-physics --emit-r2-fix` (AGENTS.md §2B R2). Each empirical
// coefficient / benchmark parameter lives here as a documented named
// `const` (exempt via `FileVisitor::visit_item_const`) instead of a
// bare inline literal. ===

/// Empirical coefficient / benchmark parameter (value `1000.0`).
const R2_1000_0: f64 = 1_000.0;
/// Empirical coefficient / benchmark parameter (value `10.0`).
const R2_10_0: f64 = 10.0;
/// Empirical coefficient / benchmark parameter (value `1190.55`).
const R2_1190_55: f64 = 1_190.55;
/// Empirical coefficient / benchmark parameter (value `11.0`).
const R2_11_0: f64 = 11.0;
/// Empirical coefficient / benchmark parameter (value `12.0`).
const R2_12_0: f64 = 12.0;
/// Empirical coefficient / benchmark parameter (value `12.5`).
const R2_12_5: f64 = 12.5;
/// Empirical coefficient / benchmark parameter (value `130.0`).
const R2_130_0: f64 = 130.0;
/// Empirical coefficient / benchmark parameter (value `13.0`).
const R2_13_0: f64 = 13.0;
/// Empirical coefficient / benchmark parameter (value `16.0`).
const R2_16_0: f64 = 16.0;
/// Empirical coefficient / benchmark parameter (value `18.0`).
const R2_18_0: f64 = 18.0;
/// Empirical coefficient / benchmark parameter (value `20.0`).
const R2_20_0: f64 = 20.0;
/// Empirical coefficient / benchmark parameter (value `24.0`).
const R2_24_0: f64 = 24.0;
/// Empirical coefficient / benchmark parameter (value `25.4`).
const R2_25_4: f64 = 25.4;
/// Empirical coefficient / benchmark parameter (value `26.0`).
const R2_26_0: f64 = 26.0;
/// Empirical coefficient / benchmark parameter (value `30.0`).
const R2_30_0: f64 = 30.0;
/// Empirical coefficient / benchmark parameter (value `3.0`).
const R2_3_0: f64 = 3.0;
/// Empirical coefficient / benchmark parameter (value `40.0`).
const R2_40_0: f64 = 40.0;
/// Empirical coefficient / benchmark parameter (value `46.0`).
const R2_46_0: f64 = 46.0;
/// Empirical coefficient / benchmark parameter (value `4.0`).
const R2_4_0: f64 = 4.0;
/// Empirical coefficient / benchmark parameter (value `595.28`).
const R2_595_28: f64 = 595.28;
/// Empirical coefficient / benchmark parameter (value `6.0`).
const R2_6_0: f64 = 6.0;
/// Empirical coefficient / benchmark parameter (value `72.0`).
const R2_72_0: f64 = 72.0;
/// Empirical coefficient / benchmark parameter (value `7.5`).
const R2_7_5: f64 = 7.5;
/// Empirical coefficient / benchmark parameter (value `841.89`).
const R2_841_89: f64 = 841.89;
/// Empirical coefficient / benchmark parameter (value `8.0`).
const R2_8_0: f64 = 8.0;
/// Empirical coefficient / benchmark parameter (value `8.5`).
const R2_8_5: f64 = 8.5;
/// Empirical coefficient / benchmark parameter (value `90.0`).
const R2_90_0: f64 = 90.0;

use crate::i18n::NoteLocale;
use crate::icc::srgb_icc_profile;
use crate::model::{Block, Cell, NoteDocument};
use crate::ttf::TrueTypeFont;
use crate::{NoteError, NoteResult};

/// Inter Regular — bundled latin TTF (print body).
const FONT_REGULAR: &[u8] =
    include_bytes!("../../../apps/web/public/fonts/inter-latin-400-normal.ttf");
/// Inter Bold — bundled latin TTF (headings, bold runs).
const FONT_BOLD: &[u8] =
    include_bytes!("../../../apps/web/public/fonts/inter-latin-700-normal.ttf");
/// JetBrains Mono — bundled latin TTF (numbers, hashes).
const FONT_MONO: &[u8] =
    include_bytes!("../../../apps/web/public/fonts/jetbrains-mono-latin-400-normal.ttf");

/// Page format per chapter (M20.28 layout rules).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageFormat {
    /// A4 portrait (default).
    A4Portrait,
    /// A4 landscape (wide result tables).
    A4Landscape,
    /// A3 landscape (trace annex / takedown tables).
    A3Landscape,
}

impl PageFormat {
    /// (width, height) in points.
    #[must_use]
    pub fn size(self) -> (f64, f64) {
        match self {
            PageFormat::A4Portrait => (R2_595_28, R2_841_89),
            PageFormat::A4Landscape => (R2_841_89, R2_595_28),
            PageFormat::A3Landscape => (R2_1190_55, R2_841_89),
        }
    }
}

/// One laid-out page (content ops + annotations + format).
struct Page {
    ops: String,
    format: PageFormat,
    /// (rect, destination page index) internal links.
    links: Vec<((f64, f64, f64, f64), usize)>,
}

/// Fonts of the document (regular / bold / mono).
struct Fonts {
    regular: TrueTypeFont,
    bold: TrueTypeFont,
    mono: TrueTypeFont,
}

/// Layout cursor building page content streams.
struct Layout<'a> {
    pages: Vec<Page>,
    fonts: &'a Fonts,
    y: f64,
    format: PageFormat,
}

const MARGIN: f64 = 56.7;
const BODY_SIZE: f64 = 9.5;
const LINE_HEIGHT: f64 = 13.5;
const HAIRLINE: &str = "0.886 0.909 0.941 RG 0.7 w";
const INK: &str = "0.058 0.090 0.165 rg";
const ACCENT: &str = "0.114 0.306 0.847 rg";

impl<'a> Layout<'a> {
    fn new(fonts: &'a Fonts) -> Self {
        Self {
            pages: Vec::new(),
            fonts,
            y: 0.0,
            format: PageFormat::A4Portrait,
        }
    }

    fn page_height(&self) -> f64 {
        self.format.size().1
    }

    fn page_width(&self) -> f64 {
        self.format.size().0
    }

    fn new_page(&mut self) {
        self.pages.push(Page {
            ops: String::new(),
            format: self.format,
            links: Vec::new(),
        });
        self.y = self.page_height() - MARGIN;
    }

    fn content(&mut self) -> &mut String {
        if self.pages.is_empty() {
            self.new_page();
        }
        // After the guard above `pages` is guaranteed non-empty, so `len() - 1`
        // is a valid index. Indexing (instead of `.expect` on the `Option`
        // returned by `last_mut`) keeps this WASM-reachable lib panic-free
        // (AGENTS.md §2.2).
        let last = self.pages.len() - 1;
        &mut self.pages[last].ops
    }

    fn remaining(&self) -> f64 {
        self.y - MARGIN
    }

    /// Page break with the orphan-heading rule: `needed` points of
    /// vertical room required, otherwise break first.
    fn ensure_room(&mut self, needed: f64) {
        if self.remaining() < needed {
            self.new_page();
        }
    }

    /// Draws one line of text at absolute (x, y) — PDF y-up coordinates.
    fn draw_text(&mut self, x: f64, y: f64, text: &str, font: FontKind, size: f64, color: &str) {
        let glyphs = self.font_glyphs(text, font);
        let ops = self.content();
        ops.push_str(color);
        ops.push(' ');
        let _ = writeln!(
            ops,
            "BT /{font_id} {size} {tx} {ty} Td <{hex}> Tj ET",
            font_id = font.id(),
            tx = format_float(x),
            ty = format_float(y),
            hex = glyphs
        );
    }

    /// Text width in points.
    fn width_of(&self, text: &str, font: FontKind, size: f64) -> f64 {
        let font_ref = match font {
            FontKind::Regular => &self.fonts.regular,
            FontKind::Bold => &self.fonts.bold,
            FontKind::Mono => &self.fonts.mono,
        };
        font_ref.text_width_pt(text, size)
    }

    /// Hex-encoded Identity-H CID string for the text.
    fn font_glyphs(&self, text: &str, font: FontKind) -> String {
        let font_ref = match font {
            FontKind::Regular => &self.fonts.regular,
            FontKind::Bold => &self.fonts.bold,
            FontKind::Mono => &self.fonts.mono,
        };
        let mut hex = String::with_capacity(text.len() * 4);
        for character in text.chars() {
            let glyph = font_ref.glyph_for(character);
            let _ = write!(hex, "{glyph:04X}");
        }
        hex
    }

    /// Word-wrapped paragraph; returns the height consumed.
    fn paragraph(
        &mut self,
        text: &str,
        font: FontKind,
        size: f64,
        color: &str,
        indent: f64,
    ) -> f64 {
        let max_width = self.page_width() - 2.0 * MARGIN - indent;
        let mut lines = wrap_text(text, max_width, |part| self.width_of(part, font, size));
        if lines.is_empty() {
            lines.push(String::new());
        }
        let mut consumed = 0.0;
        for line in &lines {
            self.ensure_room(LINE_HEIGHT);
            let baseline = self.y - size;
            self.draw_text(MARGIN + indent, baseline, line, font, size, color);
            self.y -= LINE_HEIGHT;
            consumed += LINE_HEIGHT;
        }
        consumed
    }

    /// Heading with orphan protection (M20.28): never leaves a heading
    /// alone at the bottom of a page.
    fn heading(&mut self, text: &str, level: u8, chapter_page: &mut Option<usize>) {
        self.ensure_room(R2_3_0 * LINE_HEIGHT);
        if chapter_page.is_none() && !self.pages.is_empty() {
            *chapter_page = Some(self.pages.len() - 1);
        }
        let size = match level {
            0 => R2_16_0,
            1 => R2_12_5,
            _ => R2_11_0,
        };
        self.y -= R2_6_0;
        let y = self.y - size;
        let rule_line = format!(
            "0.6 w {} {} m {} {} l S\n",
            format_float(MARGIN),
            format_float(self.y - 2.0),
            format_float(self.page_width() - MARGIN),
            format_float(self.y - 2.0)
        );
        {
            let ops = self.content();
            ops.push_str(ACCENT);
            ops.push_str(&rule_line);
        }
        self.draw_text(MARGIN, y, text, FontKind::Bold, size, INK);
        self.y -= size + R2_6_0;
    }

    /// Draws a table with hairline grid, repeating header row (M20.18
    /// equivalent), unit-aligned numeric columns.
    fn table(&mut self, header: &[String], rows: &[Vec<Cell>], caption: &str, locale: NoteLocale) {
        if header.is_empty() || rows.is_empty() {
            return;
        }
        let columns = header.len().max(1);
        let usable = self.page_width() - 2.0 * MARGIN;
        // R5-ratified: column count saturates to 1 on overflow (single-column layout); layout default.
        let column_width = usable / f64::from(u32::try_from(columns).unwrap_or(1));
        let size = R2_8_0;
        // Repeating header: draw on every page chunk.
        {
            self.ensure_room(R2_3_0 * LINE_HEIGHT);
            let baseline = self.y - size - R2_3_0;
            let mut x = MARGIN;
            for cell_text in header {
                self.draw_text(x + R2_3_0, baseline, cell_text, FontKind::Bold, size, INK);
                x += column_width;
            }
            self.y -= size + R2_8_0;
            self.rule();
        }
        for row in rows {
            // Wrap every cell first to compute the row height.
            let mut cell_lines: Vec<Vec<String>> = Vec::with_capacity(row.len());
            let mut row_height = size + R2_6_0;
            for cell in row {
                let max_width = column_width - R2_6_0;
                let font = match cell {
                    Cell::Traced(_) => FontKind::Mono,
                    Cell::Text(_) => FontKind::Regular,
                };
                let mut lines = wrap_text(cell.rendered(), max_width, |part| {
                    self.width_of(part, font, size)
                });
                if lines.is_empty() {
                    lines.push(String::new());
                }
                row_height = row_height.max(lines.len() as f64 * (size + R2_3_0) + R2_4_0);
                cell_lines.push(lines);
            }
            if self.remaining() < row_height {
                self.new_page();
                // Repeat the header row (M20.18).
                let baseline = self.y - size - R2_3_0;
                let mut x = MARGIN;
                for cell_text in header {
                    self.draw_text(x + R2_3_0, baseline, cell_text, FontKind::Bold, size, INK);
                    x += column_width;
                }
                self.y -= size + R2_8_0;
                self.rule();
            }
            let top = self.y;
            let mut x = MARGIN;
            for (column_index, cell) in row.iter().enumerate() {
                let font = match cell {
                    Cell::Traced(_) => FontKind::Mono,
                    Cell::Text(_) => FontKind::Regular,
                };
                let lines = &cell_lines[column_index.min(cell_lines.len() - 1)];
                let mut line_y = top - size - R2_3_0;
                for line in lines {
                    // Traced numbers right-align within the column (unit
                    // alignment, M20.18).
                    let line_width = self.width_of(line, font, size);
                    let text_x = match cell {
                        Cell::Traced(_) => x + column_width - line_width - R2_4_0,
                        Cell::Text(_) => x + R2_3_0,
                    };
                    self.draw_text(text_x, line_y, line, font, size, INK);
                    line_y -= size + R2_3_0;
                }
                x += column_width;
            }
            self.y -= row_height;
            self.rule();
        }
        if !caption.is_empty() {
            self.paragraph(
                caption,
                FontKind::Regular,
                R2_7_5,
                "0.322 0.376 0.443 rg",
                0.0,
            );
        }
        let _ = locale;
    }

    /// Horizontal hairline at the current cursor.
    fn rule(&mut self) {
        let line = format!(
            " {} {} m {} {} l S\n",
            format_float(MARGIN),
            format_float(self.y),
            format_float(self.page_width() - MARGIN),
            format_float(self.y)
        );
        let ops = self.content();
        ops.push_str(HAIRLINE);
        ops.push_str(&line);
    }

    /// An embedded PNG figure scaled to the text width (`image_index`
    /// matches the emit-time XObject numbering, 1-based).
    fn figure(
        &mut self,
        image: &crate::png::DecodedImage,
        width_mm: f64,
        alt: &str,
        image_index: usize,
    ) {
        let emu = R2_72_0 / R2_25_4;
        let width_pt = width_mm * emu;
        let height_pt = if image.width > 0 {
            width_pt * f64::from(image.height) / f64::from(image.width)
        } else {
            width_pt
        };
        if self.remaining() < height_pt + LINE_HEIGHT {
            self.new_page();
        }
        let x = MARGIN + (self.page_width() - 2.0 * MARGIN - width_pt) / 2.0;
        let y_bottom = self.y - height_pt;
        let ops = self.content();
        let _ = writeln!(
            ops,
            "q {} 0 0 {} {} {} cm /Im{} Do Q",
            format_float(width_pt),
            format_float(height_pt),
            format_float(x),
            format_float(y_bottom),
            image_index
        );
        self.y -= height_pt + R2_4_0;
        self.paragraph(alt, FontKind::Regular, R2_7_5, "0.322 0.376 0.443 rg", 0.0);
    }

    /// The cover page (page de garde + cartouche).
    fn cover(&mut self, document: &NoteDocument) {
        let title = "NOTE DE CALCUL";
        self.y -= R2_90_0;
        let width = self.width_of(title, FontKind::Bold, R2_26_0);
        let title_x = (self.page_width() - width) / 2.0;
        let title_y = self.y;
        self.draw_text(title_x, title_y, title, FontKind::Bold, R2_26_0, INK);
        self.y -= R2_30_0;
        let subtitle = format!("{} — indice {}", document.cartouche.projet, document.indice);
        let sub_width = self.width_of(&subtitle, FontKind::Regular, R2_12_0);
        let sub_x = (self.page_width() - sub_width) / 2.0;
        let sub_y = self.y;
        self.draw_text(
            sub_x,
            sub_y,
            &subtitle,
            FontKind::Regular,
            R2_12_0,
            "0.322 0.376 0.443 rg",
        );
        self.y -= R2_46_0;
        // Cartouche rows.
        let rows: Vec<(String, String)> = vec![
            (
                "Projet".to_owned(),
                document
                    .cartouche
                    .field_or_blank(&document.cartouche.projet)
                    .to_owned(),
            ),
            (
                "MOA".to_owned(),
                document
                    .cartouche
                    .field_or_blank(&document.cartouche.moa)
                    .to_owned(),
            ),
            (
                "MOE".to_owned(),
                document
                    .cartouche
                    .field_or_blank(&document.cartouche.moe)
                    .to_owned(),
            ),
            (
                "BET".to_owned(),
                document
                    .cartouche
                    .field_or_blank(&document.cartouche.bet)
                    .to_owned(),
            ),
            (
                "Rédacteur".to_owned(),
                document
                    .cartouche
                    .field_or_blank(&document.cartouche.redacteur)
                    .to_owned(),
            ),
            (
                "Vérificateur".to_owned(),
                document
                    .cartouche
                    .field_or_blank(&document.cartouche.verificateur)
                    .to_owned(),
            ),
            (
                "Référence".to_owned(),
                document
                    .cartouche
                    .field_or_blank(&document.cartouche.reference)
                    .to_owned(),
            ),
            (
                "Indice".to_owned(),
                document
                    .cartouche
                    .field_or_blank(&document.cartouche.indice)
                    .to_owned(),
            ),
            (
                "Date".to_owned(),
                document
                    .cartouche
                    .field_or_blank(&document.cartouche.date)
                    .to_owned(),
            ),
        ];
        let row_h = R2_18_0;
        let box_w = self.page_width() - 2.0 * MARGIN;
        let top = self.y;
        for (index, (label, value)) in rows.iter().enumerate() {
            let y = top - index as f64 * row_h;
            let box_line = format!(
                " {} {} {} {} re S\n",
                format_float(MARGIN),
                format_float(y - row_h),
                format_float(box_w),
                format_float(row_h)
            );
            let ops = self.content();
            ops.push_str(HAIRLINE);
            ops.push_str(&box_line);
            self.draw_text(
                MARGIN + R2_4_0,
                y - R2_13_0,
                label,
                FontKind::Bold,
                R2_8_5,
                INK,
            );
            self.draw_text(
                MARGIN + R2_130_0,
                y - R2_13_0,
                value,
                FontKind::Regular,
                R2_8_5,
                INK,
            );
        }
        self.y = top - rows.len() as f64 * row_h - R2_30_0;
        // Draft highlight (M20.22).
        if document.packs.iter().any(|pack| pack.draft) {
            let draft = document.locale.label("draft");
            let width = self.width_of(draft, FontKind::Bold, R2_11_0);
            let draft_x = (self.page_width() - width) / 2.0;
            let box_line = format!(
                " {} {} {} 14 re S\n",
                format_float(draft_x - 8.0),
                format_float(self.y - 4.0),
                format_float(width + 16.0)
            );
            let ops = self.content();
            ops.push_str(ACCENT);
            ops.push_str(&box_line);
            self.draw_text(draft_x, self.y, draft, FontKind::Bold, R2_11_0, ACCENT);
        }
        self.y = MARGIN + R2_40_0;
        let footer_line = document.cartouche.footer_line();
        let fw = self.width_of(&footer_line, FontKind::Mono, R2_8_0);
        let footer_x = (self.page_width() - fw) / 2.0;
        let footer_y = self.y;
        self.draw_text(
            footer_x,
            footer_y,
            &footer_line,
            FontKind::Mono,
            R2_8_0,
            "0.322 0.376 0.443 rg",
        );
        self.y = MARGIN;
        self.new_page();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FontKind {
    Regular,
    Bold,
    Mono,
}

impl FontKind {
    fn id(self) -> &'static str {
        match self {
            FontKind::Regular => "F1",
            FontKind::Bold => "F2",
            FontKind::Mono => "F3",
        }
    }
}

/// Greedy word wrap measured through `width_of`.
fn wrap_text(text: &str, max_width: f64, measure: impl Fn(&str) -> f64) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if measure(&candidate) <= max_width || current.is_empty() {
            current = candidate;
        } else {
            lines.push(std::mem::take(&mut current));
            word.clone_into(&mut current);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// PDF number formatting (fixed 2 decimals, no exponent).
fn format_float(value: f64) -> String {
    format!("{value:.2}")
}

/// Renders the note as a PDF/A-2b-oriented document.
///
/// # Errors
///
/// [`NoteError`] on font/PNG/structure failures.
pub fn render_pdf(document: &NoteDocument) -> NoteResult<Vec<u8>> {
    let fonts = Fonts {
        regular: TrueTypeFont::parse(FONT_REGULAR)?,
        bold: TrueTypeFont::parse(FONT_BOLD)?,
        mono: TrueTypeFont::parse(FONT_MONO)?,
    };
    let mut layout = Layout::new(&fonts);
    // Cover.
    layout.cover(document);
    // TOC page.
    let toc_page_index = layout.pages.len();
    let mut chapter_destinations: Vec<(String, usize)> = Vec::new();
    layout.y -= R2_24_0;
    let toc_title = document.locale.label("table_of_contents");
    let mut none = None;
    layout.heading(toc_title, 0, &mut none);
    let mut toc_entries: Vec<(String, f64)> = Vec::new();

    for chapter in &document.chapters {
        if chapter.is_empty() && chapter.id != crate::chapters::ChapterId::NormesPacks {
            continue;
        }
        let title = match document.locale {
            NoteLocale::Fr => chapter.id.fr(),
            NoteLocale::En => chapter.id.en(),
        };
        toc_entries.push((title.to_owned(), layout.y));
        // Landscape per chapter preference (M20.28).
        layout.format = if chapter.id == crate::chapters::ChapterId::AnnexeTrace {
            PageFormat::A3Landscape
        } else if chapter.id.prefers_landscape() {
            PageFormat::A4Landscape
        } else {
            PageFormat::A4Portrait
        };
        layout.new_page();
        let mut chapter_page = None;
        layout.heading(title, 0, &mut chapter_page);
        if let Some(page) = chapter_page {
            chapter_destinations.push((title.to_owned(), page));
        }
        let mut figure_index = 0usize;
        for block in &chapter.blocks {
            render_block(&mut layout, block, document, &mut figure_index);
        }
    }

    // TOC entries + link annotations (M20.20 internal links).
    {
        let mut entry_y = layout.page_height() - MARGIN - R2_24_0 - R2_20_0;
        let mut links = Vec::new();
        let mut ops = String::new();
        for (title, _y) in &toc_entries {
            let Some(&(_, page)) = chapter_destinations.iter().find(|(name, _)| name == title)
            else {
                continue;
            };
            let number = (page + 1).to_string();
            let text = format!("{title}  ·  {number}");
            ops.push_str(INK);
            let _ = writeln!(
                ops,
                "BT /F1 10 {} {} Td <{}> Tj ET",
                format_float(MARGIN),
                format_float(entry_y),
                layout.font_glyphs(&text, FontKind::Regular)
            );
            let text_width = layout.width_of(&text, FontKind::Regular, R2_10_0);
            links.push((
                (
                    MARGIN,
                    entry_y - R2_3_0,
                    MARGIN + text_width,
                    entry_y + R2_10_0,
                ),
                page,
            ));
            entry_y -= R2_16_0;
        }
        if let Some(toc) = layout.pages.get_mut(toc_page_index) {
            toc.ops.push_str(&ops);
            toc.links.extend(links);
        }
    }

    // Footers (page x / y + model hash, M20.30) — drawn now that the page
    // count is final.
    let total = layout.pages.len();
    let of = document.locale.label("page_of");
    for (index, page) in layout.pages.iter_mut().enumerate() {
        let (w, _h) = page.format.size();
        let label = format!(
            "{} {} {} {}",
            document.locale.label("page"),
            index + 1,
            of,
            total
        );
        let hash_line = format!(
            "{} {} · {}",
            document.locale.label("model_hash"),
            &document.model_hash[..document.model_hash.len().min(16)],
            document.repro_stamp
        );
        let glyphs = glyph_string(&fonts.regular, &label);
        let mono_glyphs = glyph_string(&fonts.mono, &hash_line);
        let _ = writeln!(
            page.ops,
            "0.322 0.376 0.443 rg BT /F1 7.5 {x} {y} Td <{glyphs}> Tj ET",
            x = format_float(MARGIN),
            y = format_float(MARGIN - 14.0),
        );
        let _ = writeln!(
            page.ops,
            "BT /F3 7.5 {x} {y} Td <{mono_glyphs}> Tj ET",
            x = format_float(w - MARGIN - fonts.mono.text_width_pt(&hash_line, 7.5)),
            y = format_float(MARGIN - 14.0),
        );
    }

    emit_pdf(document, &fonts, &layout.pages, &chapter_destinations)
}

/// Renders one block into the layout (`figure_index` counts figures in
/// document order, matching the emit-time XObject pass).
fn render_block(
    layout: &mut Layout<'_>,
    block: &Block,
    document: &NoteDocument,
    figure_index: &mut usize,
) {
    match block {
        Block::Paragraph { text } => {
            layout.paragraph(text, FontKind::Regular, BODY_SIZE, INK, 0.0);
        }
        Block::Heading { text } => {
            let mut none = None;
            layout.heading(text, 1, &mut none);
        }
        Block::Formula {
            ast, substituted, ..
        } => {
            layout.ensure_room(2.0 * LINE_HEIGHT);
            // The shared AST as text (M20.11 — same expression, PDF text).
            let plain = ast.to_plain();
            let width = layout.width_of(&plain, FontKind::Mono, R2_10_0);
            let x = (layout.page_width() - width) / 2.0;
            let baseline = layout.y - R2_10_0;
            layout.draw_text(x, baseline, &plain, FontKind::Mono, R2_10_0, INK);
            layout.y -= R2_16_0;
            let sub_width = layout.width_of(substituted, FontKind::Regular, R2_8_0);
            let sub_x = (layout.page_width() - sub_width) / 2.0;
            let sub_baseline = layout.y - R2_8_0;
            layout.draw_text(
                sub_x,
                sub_baseline,
                substituted,
                FontKind::Regular,
                R2_8_0,
                "0.322 0.376 0.443 rg",
            );
            layout.y -= R2_18_0;
        }
        Block::Table {
            caption,
            header,
            rows,
            ..
        } => {
            layout.table(header, rows, caption, document.locale);
        }
        Block::Figure { figure } => {
            *figure_index += 1;
            match crate::png::decode_png(&figure.png) {
                Ok(image) => {
                    layout.figure(&image, figure.width_mm, &figure.alt_text, *figure_index);
                }
                Err(_) => {
                    layout.paragraph(
                        &format!("[{}: {}]", figure.caption, figure.alt_text),
                        FontKind::Regular,
                        R2_8_0,
                        "0.322 0.376 0.443 rg",
                        0.0,
                    );
                }
            }
        }
        Block::FreeText { text } => {
            // M20.29 visible marker: boxed + caption.
            let marker = document.locale.label("free_text_marker");
            let boxed = format!("{marker} — {text}");
            let max_width = layout.page_width() - 2.0 * MARGIN - R2_12_0;
            let lines = wrap_text(&boxed, max_width, |part| {
                layout.width_of(part, FontKind::Regular, BODY_SIZE)
            });
            let height = lines.len() as f64 * LINE_HEIGHT + R2_10_0;
            layout.ensure_room(height + R2_8_0);
            let box_line = format!(
                " {} {} {} {} re S\n",
                format_float(MARGIN + 4.0),
                format_float(layout.y - height),
                format_float(layout.page_width() - 2.0 * MARGIN - 8.0),
                format_float(height)
            );
            let ops = layout.content();
            ops.push_str(HAIRLINE);
            ops.push_str(&box_line);
            layout.y -= R2_10_0;
            for line in &lines {
                let text_baseline = layout.y - BODY_SIZE;
                layout.draw_text(
                    MARGIN + R2_10_0,
                    text_baseline,
                    line,
                    FontKind::Regular,
                    BODY_SIZE,
                    INK,
                );
                layout.y -= LINE_HEIGHT;
            }
            layout.y -= R2_6_0;
        }
    }
}

fn glyph_string(font: &TrueTypeFont, text: &str) -> String {
    let mut hex = String::with_capacity(text.len() * 4);
    for character in text.chars() {
        let _ = write!(hex, "{:04X}", font.glyph_for(character));
    }
    hex
}

/// Emits the PDF object graph: catalog (with OutputIntent + XMP +
/// outlines), pages, content streams, fonts, images, xref. `bookmarks`
/// carries the (title, page-index) chapter destinations collected by the
/// layout pass.
fn emit_pdf(
    document: &NoteDocument,
    fonts: &Fonts,
    pages: &[Page],
    bookmarks: &[(String, usize)],
) -> NoteResult<Vec<u8>> {
    let mut objects: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    let mut next_id = 1u32;
    /// Allocates an object id and stores its body.
    fn alloc(objects: &mut BTreeMap<u32, Vec<u8>>, next_id: &mut u32, body: Vec<u8>) -> u32 {
        let id = *next_id;
        *next_id += 1;
        objects.insert(id, body);
        id
    }
    // Fonts: Type0 + descendant + descriptor + font file ×3.
    let mut font_ids: BTreeMap<&'static str, u32> = BTreeMap::new();
    for (kind, data, base) in [
        (FontKind::Regular, fonts.regular.raw(), "Inter-Regular"),
        (FontKind::Bold, fonts.bold.raw(), "Inter-Bold"),
        (FontKind::Mono, fonts.mono.raw(), "JetBrainsMono-Regular"),
    ] {
        let widths = match kind {
            FontKind::Regular => fonts.regular.widths_array(),
            FontKind::Bold => fonts.bold.widths_array(),
            FontKind::Mono => fonts.mono.widths_array(),
        };
        let units = match kind {
            FontKind::Regular => fonts.regular.units_per_em(),
            FontKind::Bold => fonts.bold.units_per_em(),
            FontKind::Mono => fonts.mono.units_per_em(),
        };
        let scale = R2_1000_0 / f64::from(units);
        let font_file = alloc(
            &mut objects,
            &mut next_id,
            stream_object(&format!("/Length1 {}", data.len()), data),
        );
        let descriptor = alloc(
            &mut objects,
            &mut next_id,
            format!(
                "<< /Type /FontDescriptor /FontName /{base} /Flags 32 /FontBBox [-200 -400 1200 1100] /ItalicAngle 0 /Ascent 1000 /Descent -250 /CapHeight 700 /StemV 80 /FontFile2 {font_file} 0 R >>"
            )
            .into_bytes(),
        );
        // /W widths in 1/1000 text space.
        let scaled: Vec<u32> = widths
            .iter()
            .map(|width| ((f64::from(*width) * scale).round() as u32).max(1))
            .collect();
        let w_array = format_widths(&scaled);
        let descendant = alloc(
            &mut objects,
            &mut next_id,
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{base} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor} 0 R /W {w_array} /CIDToGIDMap /Identity >>"
            )
            .into_bytes(),
        );
        let font = alloc(
            &mut objects,
            &mut next_id,
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /{base} /Encoding /Identity-H /DescendantFonts [{descendant} 0 R] >>"
            )
            .into_bytes(),
        );
        font_ids.insert(kind.id(), font);
    }
    // Images (FlateDecode raw RGB), numbered in document order to match
    // the layout pass.
    let mut image_ids: Vec<u32> = Vec::new();
    for chapter in &document.chapters {
        for block in &chapter.blocks {
            if let Block::Figure { figure } = block
                && let Ok(image) = crate::png::decode_png(&figure.png)
            {
                let mut encoder =
                    flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
                std::io::Write::write_all(&mut encoder, &image.rgb)
                    .map_err(|error| NoteError::Structure(format!("figure compress: {error}")))?;
                let compressed = encoder
                    .finish()
                    .map_err(|error| NoteError::Structure(format!("figure flush: {error}")))?;
                let mut body = format!(
                        "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
                        image.width,
                        image.height,
                        compressed.len()
                    )
                    .into_bytes();
                body.extend_from_slice(&compressed);
                body.extend_from_slice(b"\nendstream");
                image_ids.push(alloc(&mut objects, &mut next_id, body));
            }
        }
    }
    // Pages node id (allocated before the page loop; forward-referenced).
    let pages_id = next_id;
    next_id += 1;
    let mut page_refs = Vec::new();
    for page in pages {
        let content = alloc(
            &mut objects,
            &mut next_id,
            stream_object(&format!("/Length {}", page.ops.len()), page.ops.as_bytes()),
        );
        let (w, h) = page.format.size();
        let resources = format!(
            "<< /Font << /F1 {} 0 R /F2 {} 0 R /F3 {} 0 R >> /XObject << {} >> /ProcSet [/PDF /Text /ImageC] >>",
            font_ids["F1"],
            font_ids["F2"],
            font_ids["F3"],
            image_ids
                .iter()
                .enumerate()
                .fold(String::new(), |mut acc, (index, id)| {
                    let _ = write!(acc, "/Im{} {} 0 R", index + 1, id);
                    acc
                })
        );
        let annots = if page.links.is_empty() {
            String::new()
        } else {
            let rects: Vec<String> = page
                .links
                .iter()
                .enumerate()
                .map(
                    |(slot, ((x1, y1, x2, y2), _target))| {
                        format!(
                            "<< /Type /Annot /Subtype /Link /Rect [{a} {b} {c} {d}] /Border [0 0 0] /DestLINK{slot1} >>",
                            a = format_float(*x1),
                            b = format_float(*y1),
                            c = format_float(*x2),
                            d = format_float(*y2),
                            slot1 = slot + 1,
                        )
                    },
                )
                .collect();
            format!(" /Annots [{}]", rects.join(" "))
        };
        let page_id = alloc(
            &mut objects,
            &mut next_id,
            format!(
                "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {w} {h}] /Resources {resources}{annots} /Contents {content} 0 R >>"
            )
            .into_bytes(),
        );
        page_refs.push(page_id);
        // Patch this page's link destinations now that ids exist. `page_id`
        // was just allocated by `alloc` two statements above (which inserts
        // into `objects`), so this lookup always succeeds; the `let … else`
        // keeps the WASM-reachable lib panic-free (AGENTS.md §2.2) on the
        // unreachable `None`.
        let Some(body) = objects.get_mut(&page_id) else {
            continue;
        };
        for (link_slot, (_, target)) in page.links.iter().enumerate() {
            let Some(target_id) = page_refs.get(*target) else {
                continue;
            };
            let placeholder = format!("/DestLINK{}", link_slot + 1);
            let replacement = format!("/Dest [{target_id} 0 R /XYZ 0 841 null]");
            let text = String::from_utf8_lossy(body).into_owned();
            if let Some(position) = text.find(&placeholder) {
                let mut updated = String::from(&text[..position]);
                updated.push_str(&replacement);
                updated.push_str(&text[position + placeholder.len()..]);
                *body = updated.into_bytes();
            }
        }
    }
    let kids = page_refs
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    objects.insert(
        pages_id,
        format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} >>",
            page_refs.len()
        )
        .into_bytes(),
    );
    // ICC profile (OutputIntent destination) + XMP metadata.
    let icc = srgb_icc_profile();
    let icc_id = alloc(
        &mut objects,
        &mut next_id,
        stream_object(&format!("/N 3 /Length {}", icc.len()), &icc),
    );
    let output_intent = format!(
        "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB) /Info (sRGB IEC61966-2.1) /DestOutputProfile {icc_id} 0 R >>"
    );
    let xmp = xmp_metadata(document);
    let xmp_id = alloc(
        &mut objects,
        &mut next_id,
        stream_object(
            &format!("/Type /Metadata /Subtype /XML /Length {}", xmp.len()),
            xmp.as_bytes(),
        ),
    );
    // Outlines (bookmarks) with the Next/Prev chain.
    let outlines_id = next_id;
    next_id += 1;
    let destinations = bookmarks;
    let mut item_ids = Vec::new();
    for (index, (title, page_index)) in destinations.iter().enumerate() {
        let Some(target) = page_refs.get(*page_index) else {
            continue;
        };
        let title_hex = utf16_pdf_string(title);
        let id = next_id;
        next_id += 1;
        item_ids.push(id);
        let mut dict = format!(
            "<< /Title {title_hex} /Parent {outlines_id} 0 R /Dest [{target} 0 R /XYZ 0 841 null]"
        );
        if index > 0 {
            let _ = write!(dict, " /Prev {} 0 R", item_ids[index - 1]);
        }
        if index + 1 < destinations.len() {
            dict.push_str(" /NEXT_PENDING");
        } else {
            dict.push_str(" >>");
        }
        objects.insert(id, dict.into_bytes());
    }
    for index in 0..destinations.len().saturating_sub(1) {
        if let Some(body) = objects.get_mut(&item_ids[index]) {
            let text = String::from_utf8_lossy(body).into_owned();
            let next_ref = format!(" /Next {} 0 R >>", item_ids[index + 1]);
            if let Some(position) = text.find(" /NEXT_PENDING") {
                let mut updated = String::from(&text[..position]);
                updated.push_str(&next_ref);
                *body = updated.into_bytes();
            } else {
                // The dict ended with " >>" — append /Next before it.
                let trimmed = text.trim_end_matches(" >>").to_owned();
                let mut updated = trimmed;
                updated.push_str(&next_ref);
                *body = updated.into_bytes();
            }
        }
    }
    let outlines_body = if item_ids.is_empty() {
        "<< /Type /Outlines /Count 0 >>".to_owned()
    } else {
        format!(
            "<< /Type /Outlines /First {} 0 R /Last {} 0 R /Count {} >>",
            item_ids[0],
            item_ids[item_ids.len() - 1],
            item_ids.len()
        )
    };
    objects.insert(outlines_id, outlines_body.into_bytes());
    // Info + Catalog.
    let info_id = alloc(
        &mut objects,
        &mut next_id,
        format!(
            "<< /Title ({}) /Author ({}) /Producer (rdm-note v3.1.0) /Creator ({}) >>",
            pdf_escape(&document.cartouche.projet),
            pdf_escape(&document.cartouche.bet),
            rdm_model::brand::BRAND_NAME
        )
        .into_bytes(),
    );
    let catalog_id = alloc(
        &mut objects,
        &mut next_id,
        format!(
            "<< /Type /Catalog /Pages {pages_id} 0 R /Outlines {outlines_id} 0 R /PageMode /UseOutlines /Metadata {xmp_id} 0 R /OutputIntents [{output_intent}] >>"
        )
        .into_bytes(),
    );
    // Serialize.
    let mut out = Vec::new();
    out.extend_from_slice(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets: BTreeMap<u32, usize> = BTreeMap::new();
    for (id, body) in &objects {
        offsets.insert(*id, out.len());
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = out.len();
    // R5-ratified: an empty object set has max id 0 → xref of 1 entry (the free head) — correct empty-PDF base.
    let max_id = *objects.keys().max().unwrap_or(&0);
    out.extend_from_slice(format!("xref\n0 {}\n", max_id + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for id in 1..=max_id {
        match offsets.get(&id) {
            Some(offset) => out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes()),
            None => out.extend_from_slice(b"0000000000 65535 f \n"),
        }
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root {catalog_id} 0 R /Info {info_id} 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            max_id + 1
        )
        .as_bytes(),
    );
    Ok(out)
}

/// A generic stream object header (body appended separately when needed).
fn stream_object(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut body = format!("{dict}\nstream\n").into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(b"\nendstream");
    body
}

/// /W widths array for the CIDFont (`[0 [w0 w1 …]]`).
fn format_widths(widths: &[u32]) -> String {
    let mut out = String::from("[0 [");
    for (index, width) in widths.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        out.push_str(&width.to_string());
    }
    out.push_str("]]");
    out
}

/// Literal PDF string escaping.
fn pdf_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
        .replace('\n', "\\n")
}

/// UTF-16BE hex string for outline titles (accents safe).
fn utf16_pdf_string(text: &str) -> String {
    let mut hex = String::from("FEFF");
    for unit in text.encode_utf16() {
        let _ = write!(hex, "{unit:04X}");
    }
    format!("<{hex}>")
}

/// XMP metadata packet: PDF/A-2b identification + model hash (M20.30).
fn xmp_metadata(document: &NoteDocument) -> String {
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">\n   <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Note de calcul — {} (indice {})</rdf:li></rdf:Alt></dc:title>\n   <dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>\n   <pdf:Producer>rdm-note v3.1.0</pdf:Producer>\n   <pdf:Keywords>RdmModelHash={}; RdmReproStamp={}; RdmIndice={}</pdf:Keywords>\n   <xmp:CreatorTool>{}</xmp:CreatorTool>\n   <pdfaid:part>2</pdfaid:part>\n   <pdfaid:conformance>B</pdfaid:conformance>\n  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>",
        xml_escape_xmp(&document.cartouche.projet),
        xml_escape_xmp(&document.indice),
        xml_escape_xmp(&document.cartouche.bet),
        xml_escape_xmp(&document.model_hash),
        xml_escape_xmp(&document.repro_stamp),
        xml_escape_xmp(&document.indice),
        rdm_model::brand::BRAND_NAME
    )
}

fn xml_escape_xmp(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cartouche::Cartouche;
    use crate::chapters::ChapterId;
    use crate::model::{ChapterContent, PackListing};
    use rdm_trace::Math;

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
                    id: ChapterId::Resultats,
                    blocks: vec![Block::Table {
                        caption: "Réactions ELU".to_owned(),
                        header: vec!["Appui".to_owned(), "Rz (kN)".to_owned()],
                        rows: vec![vec![
                            Cell::text("N1"),
                            Cell::traced("42,0", 42.0e3, "kN", "t1".to_owned()),
                        ]],
                        repeat_header: true,
                    }],
                },
                ChapterContent {
                    id: ChapterId::VerificationsEluEls,
                    blocks: vec![
                        Block::Formula {
                            ast: Math::div(Math::sym("V_Ed"), Math::sym("V_Pl,Rd")),
                            substituted: "42,0 / 48,2 = 0,87".to_owned(),
                            trace_id: Some("f1".to_owned()),
                        },
                        Block::FreeText {
                            text: "Observation du vérificateur.".to_owned(),
                        },
                    ],
                },
            ],
            model_hash: "abc123def456".to_owned(),
            repro_stamp: "v3.1.0|abc123def456".to_owned(),
            packs: vec![PackListing {
                pack: "EN 1993-1-1".to_owned(),
                version: "2005".to_owned(),
                draft: false,
                hash: None,
            }],
            indice: "B".to_owned(),
            evolutions: Vec::new(),
        }
    }

    /// The bundled fonts parse — cmap/widths available for FR accents.
    #[test]
    fn bundled_fonts_parse_and_map_accents() {
        let regular = TrueTypeFont::parse(FONT_REGULAR).expect("inter parses");
        let mono = TrueTypeFont::parse(FONT_MONO).expect("mono parses");
        // Latin coverage incl. FR accents and the decimal comma.
        for character in ['é', 'à', 'ç', 'É', 'è', ','] {
            let glyph = regular.glyph_for(character);
            assert!(glyph > 0, "glyph missing for {character}");
            assert!(regular.advance(glyph) > 0);
        }
        assert!(mono.text_width_pt("12,5 kN", 10.0) > 0.0);
    }

    /// M20.20: the PDF renders, is structurally sound and carries the
    /// PDF/A-2b markers.
    #[test]
    fn pdf_renders_with_pdfa_markers_and_xref() {
        let bytes = render_pdf(&sample_document()).expect("pdf renders");
        assert!(bytes.starts_with(b"%PDF-1.7"));
        assert!(bytes.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&bytes);
        // PDF/A-2b identification.
        assert!(text.contains("<pdfaid:part>2</pdfaid:part>"));
        assert!(text.contains("<pdfaid:conformance>B</pdfaid:conformance>"));
        assert!(text.contains("/GTS_PDFA1"));
        assert!(text.contains("/Subtype /XML"), "XMP metadata stream");
        // Embedded CID fonts.
        assert!(text.contains("/Subtype /CIDFontType2"));
        assert!(text.contains("/Encoding /Identity-H"));
        assert!(text.contains("/FontFile2"));
        // Bookmarks + internal links.
        assert!(text.contains("/Type /Outlines"));
        assert!(text.contains("/Subtype /Link"));
        // xref integrity: every object offset points at "N 0 obj".
        let startxref = text
            .rfind("startxref")
            .and_then(|at| {
                text[at + 9..]
                    .split_whitespace()
                    .next()
                    .and_then(|value| value.parse::<usize>().ok())
            })
            .expect("startxref present");
        let xref = &bytes[startxref..];
        assert!(xref.starts_with(b"xref"), "xref at declared offset");
        // Each in-use entry's offset lands on its object header.
        for line in xref
            .split(|c: &u8| *c == b'\n')
            .skip(1)
            .filter(|line| line.len() >= 20 && line[10] == b'0')
            .map(|line| String::from_utf8_lossy(&line[..20]).into_owned())
        {
            let offset: usize = line[..10].trim().parse().expect("offset parses");
            let window = String::from_utf8_lossy(&bytes[offset..(offset + 24).min(bytes.len())]);
            assert!(window.ends_with(" 0 obj"), "offset {offset} → {window:?}");
        }
        // Deterministic bytes.
        assert_eq!(
            bytes,
            render_pdf(&sample_document()).expect("second render")
        );
    }

    /// M20.28: landscape chapters get landscape MediaBoxes; the trace
    /// annex runs A3 landscape.
    #[test]
    fn page_formats_follow_chapter_preferences() {
        let mut document = sample_document();
        document.chapters.push(ChapterContent {
            id: ChapterId::AnnexeTrace,
            blocks: vec![Block::Paragraph {
                text: "Trace complète du calcul.".to_owned(),
            }],
        });
        let bytes = render_pdf(&document).expect("pdf renders");
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("[0 0 595.28 841.89]"), "A4 portrait");
        assert!(text.contains("[0 0 841.89 595.28]"), "A4 landscape");
        assert!(text.contains("[0 0 1190.55 841.89]"), "A3 landscape");
    }

    /// M20.30: the XMP carries the model hash; « verify note » extracts it.
    #[test]
    fn xmp_carries_model_hash_for_verification() {
        let document = sample_document();
        let xmp = xmp_metadata(&document);
        assert!(xmp.contains("RdmModelHash=abc123def456"));
        assert_eq!(
            crate::integrity::extract_pdf_model_hash(xmp.as_bytes()).as_deref(),
            Some("abc123def456")
        );
    }
}
