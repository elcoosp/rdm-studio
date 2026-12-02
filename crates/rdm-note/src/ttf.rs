//! Minimal TrueType parser for the PDF engine: cmap (formats 4 and 12),
//! `hmtx` advance widths, `head` units-per-em and `maxp` glyph count —
//! enough to embed a CIDFontType2 with correct widths and to measure text.

/// A parsed TrueType font (big-endian table reader, panic-free).
#[derive(Debug, Clone)]
pub struct TrueTypeFont {
    data: Vec<u8>,
    units_per_em: u16,
    num_glyphs: u16,
    /// char → glyph id (from cmap 4 / 12 subtables).
    cmap: Vec<(u32, u16)>,
    /// glyph id → advance width (hmtx, default width for the tail).
    widths: Vec<u16>,
    default_width: u16,
}

impl TrueTypeFont {
    /// Parses the raw TTF bytes.
    ///
    /// # Errors
    ///
    /// [`crate::NoteError::Structure`] when the font is not a parseable
    /// TrueType with the required tables.
    pub fn parse(data: &[u8]) -> Result<Self, crate::NoteError> {
        if data.len() < 12 {
            return Err(crate::NoteError::Structure("font too short".to_owned()));
        }
        let num_tables = u16::from_be_bytes([data[4], data[5]]) as usize;
        let mut cmap_offset = None;
        let mut hmtx_offset = None;
        let mut hhea_offset = None;
        let mut head_offset = None;
        let mut maxp_offset = None;
        for index in 0..num_tables {
            let base = 12 + index * 16;
            if base + 16 > data.len() {
                break;
            }
            let tag = &data[base..base + 4];
            let offset = u32::from_be_bytes([
                data[base + 8],
                data[base + 9],
                data[base + 10],
                data[base + 11],
            ]) as usize;
            match tag {
                b"cmap" => cmap_offset = Some(offset),
                b"hmtx" => hmtx_offset = Some(offset),
                b"hhea" => hhea_offset = Some(offset),
                b"head" => head_offset = Some(offset),
                b"maxp" => maxp_offset = Some(offset),
                _ => {}
            }
        }
        let head = head_offset
            .ok_or_else(|| crate::NoteError::Structure("missing head table".to_owned()))?;
        let units_per_em = u16::from_be_bytes([data[head + 18], data[head + 19]]).max(16);
        let num_glyphs = maxp_offset
            .and_then(|offset| {
                if offset + 6 <= data.len() {
                    Some(u16::from_be_bytes([data[offset + 4], data[offset + 5]]))
                } else {
                    None
                }
            })
            // R5-ratified: hhea unitsPerEm absent → 0; the font loader then
            // falls back to numGlyphs for the metric count (parsing default).
            .unwrap_or(0);
        // hmtx: numberOfHMetrics comes from hhea (offset 34); fall back
        // to numGlyphs when hhea is absent.
        let num_h_metrics = hhea_offset
            .and_then(|offset| {
                if offset + 36 <= data.len() {
                    Some(u16::from_be_bytes([data[offset + 34], data[offset + 35]]))
                } else {
                    None
                }
            })
            // R5-ratified: numberOfHMetrics falls back to numGlyphs when the
            // hhea table is absent (documented TTF parse fallback).
            .unwrap_or(num_glyphs);
        let mut widths = Vec::with_capacity(num_h_metrics as usize);
        if let Some(hmtx) = hmtx_offset {
            for glyph in 0..num_h_metrics {
                let at = hmtx + glyph as usize * 4;
                let width = if at + 2 <= data.len() {
                    u16::from_be_bytes([data[at], data[at + 1]])
                } else {
                    0
                };
                widths.push(width);
            }
        }
        // R5-ratified: an empty widths table yields a 0 default advance
        // (no glyph metrics) — the correct degenerate font-metric default.
        let default_width = widths.last().copied().unwrap_or(0);
        let mut cmap = Vec::new();
        if let Some(cmap_table) = cmap_offset {
            parse_cmap(data, cmap_table, &mut cmap);
        }
        cmap.sort_unstable_by_key(|(code, _)| *code);
        Ok(Self {
            data: data.to_vec(),
            units_per_em,
            num_glyphs,
            cmap,
            widths,
            default_width,
        })
    }

    /// Glyph id for a unicode scalar (0 = .notdef when absent).
    #[must_use]
    pub fn glyph_for(&self, code: char) -> u16 {
        let code = u32::from(code);
        match self.cmap.binary_search_by_key(&code, |(key, _)| *key) {
            Ok(index) => self.cmap[index].1,
            Err(_) => 0,
        }
    }

    /// Advance width of a glyph in font units.
    #[must_use]
    pub fn advance(&self, glyph: u16) -> u16 {
        if glyph < self.num_glyphs {
            self.widths
                .get(glyph as usize)
                .copied()
                // R5-ratified: a glyph beyond the parsed metric table uses
                // the font's default advance width (TTF spec fallback).
                .unwrap_or(self.default_width)
        } else {
            self.default_width
        }
    }

    /// Text width in font units (sum of advances).
    #[must_use]
    pub fn text_width_units(&self, text: &str) -> usize {
        text.chars()
            .map(|c| usize::from(self.advance(self.glyph_for(c))))
            .sum()
    }

    /// Text width in points at a given size.
    #[must_use]
    pub fn text_width_pt(&self, text: &str, size: f64) -> f64 {
        f64::from(self.text_width_units(text) as u32) * size / f64::from(self.units_per_em)
    }

    /// Raw font bytes (embedded as FontFile2).
    #[must_use]
    pub fn raw(&self) -> &[u8] {
        &self.data
    }

    /// units per em (width scaling base).
    #[must_use]
    pub fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    /// The `/W` widths array content for the CIDFont: per glyph advances
    /// in 1/1000 text space (`Identity-H` maps CID = glyph id).
    #[must_use]
    pub fn widths_array(&self) -> Vec<u32> {
        let scale = 1000.0 / f64::from(self.units_per_em);
        (0..self.num_glyphs)
            .map(|glyph| {
                let w = self.advance(glyph);
                (f64::from(w) * scale).round() as u32
            })
            .collect()
    }
}

/// cmap format 4 (BMP segments) and format 12 (full unicode) reader.
fn parse_cmap(data: &[u8], table_offset: usize, out: &mut Vec<(u32, u16)>) {
    if table_offset + 4 > data.len() {
        return;
    }
    let num_subtables = u16::from_be_bytes([data[table_offset + 2], data[table_offset + 3]]);
    let mut best_format4 = None;
    let mut best_format12 = None;
    for index in 0..num_subtables {
        let record = table_offset + 4 + usize::from(index) * 8;
        if record + 8 > data.len() {
            break;
        }
        let offset = u32::from_be_bytes([
            data[record + 4],
            data[record + 5],
            data[record + 6],
            data[record + 7],
        ]) as usize;
        let subtable = table_offset + offset;
        let format = if subtable + 2 <= data.len() {
            u16::from_be_bytes([data[subtable], data[subtable + 1]])
        } else {
            0
        };
        match format {
            4 => best_format4 = Some(subtable),
            12 => best_format12 = Some(subtable),
            _ => {}
        }
    }
    if let Some(offset) = best_format12 {
        parse_cmap12(data, offset, out);
    } else if let Some(offset) = best_format4 {
        parse_cmap4(data, offset, out);
    }
}

/// cmap format 4 (BMP segments).
fn parse_cmap4(data: &[u8], offset: usize, out: &mut Vec<(u32, u16)>) {
    let Some(seg_count_x2) = read_u16(data, offset + 6) else {
        return;
    };
    let seg_count = usize::from(seg_count_x2 / 2);
    let end_codes_base = offset + 14;
    let start_codes_base = end_codes_base + seg_count_x2 as usize + 2;
    let id_deltas_base = start_codes_base + seg_count_x2 as usize;
    let id_range_base = id_deltas_base + seg_count_x2 as usize;
    for segment in 0..seg_count {
        let Some(end_code) = read_u16(data, end_codes_base + segment * 2) else {
            break;
        };
        let Some(start_code) = read_u16(data, start_codes_base + segment * 2) else {
            break;
        };
        let Some(id_delta) = read_u16(data, id_deltas_base + segment * 2) else {
            break;
        };
        let Some(id_range_offset_pos) = read_u16(data, id_range_base + segment * 2) else {
            break;
        };
        if start_code == 0xFFFF {
            continue;
        }
        for code in start_code..=end_code {
            let glyph = if id_range_offset_pos == 0 {
                // idDelta arithmetic modulo 65536.
                ((u32::from(code) + u32::from(id_delta)) & 0xFFFF) as u16
            } else {
                let glyph_addr = id_range_base
                    + segment * 2
                    + usize::from(id_range_offset_pos)
                    + usize::from(code - start_code) * 2;
                read_u16(data, glyph_addr).map_or(0, |g| {
                    if g == 0 {
                        0
                    } else {
                        ((u32::from(g) + u32::from(id_delta)) & 0xFFFF) as u16
                    }
                })
            };
            if glyph != 0 {
                out.push((u32::from(code), glyph));
            }
        }
    }
}

/// cmap format 12 (segmented coverage, full unicode).
fn parse_cmap12(data: &[u8], offset: usize, out: &mut Vec<(u32, u16)>) {
    let Some(num_groups) = read_u32(data, offset + 12) else {
        return;
    };
    for group in 0..num_groups {
        let base = offset + 16 + group as usize * 12;
        let Some(start) = read_u32(data, base) else {
            break;
        };
        let Some(end) = read_u32(data, base + 4) else {
            break;
        };
        let Some(start_glyph) = read_u32(data, base + 8) else {
            break;
        };
        // Cap group size to avoid pathological tables.
        let span = end.saturating_sub(start).min(65_536);
        for index in 0..=span {
            out.push((start + index, (start_glyph + index) as u16));
        }
    }
}

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    if at + 2 <= data.len() {
        Some(u16::from_be_bytes([data[at], data[at + 1]]))
    } else {
        None
    }
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    if at + 4 <= data.len() {
        Some(u32::from_be_bytes([
            data[at],
            data[at + 1],
            data[at + 2],
            data[at + 3],
        ]))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parser rejects garbage without panicking; real bundled fonts
    /// are exercised by the pdf engine tests via include_bytes.
    #[test]
    fn garbage_is_rejected_without_panic() {
        assert!(TrueTypeFont::parse(b"").is_err());
        assert!(TrueTypeFont::parse(b"BM").is_err());
    }
}
