//! Minimal but structurally valid sRGB ICC v2 profile for the PDF/A-2b
//! OutputIntent (M20.20): matrix/TRC profile with a 2.2 gamma curve —
//! built in code, deterministic, ~400 bytes.

/// Builds the sRGB ICC profile bytes (ICC v2, 'mntr'/'RGB '/'XYZ ', D50
/// illuminant, gamma 2.2 TRC curves).
#[must_use]
pub fn srgb_icc_profile() -> Vec<u8> {
    // -- Tag payloads ------------------------------------------------------
    let description = desc_tag(b"sRGB IEC61966-2.1");
    let copyright_text = format!("{} generated sRGB profile", rdm_model::brand::BRAND_NAME);
    let copyright = desc_tag(copyright_text.as_bytes());
    let white_point = xyz_tag(s15(0.964_2), s15(1.0), s15(0.824_9));
    let r_matrix = xyz_tag(s15(0.436_0), s15(0.222_5), s15(0.013_9));
    let g_matrix = xyz_tag(s15(0.385_1), s15(0.716_9), s15(0.097_1));
    let b_matrix = xyz_tag(s15(0.143_1), s15(0.060_6), s15(0.714_1));
    let trc = gamma_tag(2.2);

    // -- Tag table ---------------------------------------------------------
    let tags: Vec<(&str, Vec<u8>)> = vec![
        ("desc", description),
        ("wtpt", white_point),
        ("rXYZ", r_matrix),
        ("gXYZ", g_matrix),
        ("bXYZ", b_matrix),
        ("rTRC", trc.clone()),
        ("gTRC", trc.clone()),
        ("bTRC", trc),
        ("cprt", copyright),
    ];
    let tag_count = tags.len() as u32;
    let mut offset = 128 + 4 + tags.len() * 12;
    let mut tag_table = Vec::new();
    let mut payloads = Vec::new();
    for (signature, payload) in &tags {
        // 4-byte alignment.
        offset = (offset + 3) & !3;
        tag_table.extend_from_slice(signature.as_bytes());
        tag_table.extend_from_slice(&(offset as u32).to_be_bytes());
        tag_table.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        let padding = (4 - payload.len() % 4) % 4;
        let mut padded = payload.clone();
        padded.extend(std::iter::repeat_n(0u8, padding));
        payloads.push((offset as u32, padded));
        offset += payload.len() + padding;
    }
    let total = offset;
    // -- Header (128 bytes) ------------------------------------------------
    let mut header = Vec::with_capacity(128);
    header.extend_from_slice(&(total as u32).to_be_bytes()); // size
    header.extend_from_slice(&0u32.to_be_bytes()); // preferred CMM
    header.extend_from_slice(&0x0210_0000u32.to_be_bytes()); // version 2.1
    header.extend_from_slice(b"mntr"); // device class
    header.extend_from_slice(b"RGB "); // color space
    header.extend_from_slice(b"XYZ "); // PCS
    header.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]); // date
    header.extend_from_slice(b"acsp"); // magic
    header.extend_from_slice(&0u32.to_be_bytes()); // platform
    header.extend_from_slice(&0u32.to_be_bytes()); // flags
    header.extend_from_slice(&0u32.to_be_bytes()); // manufacturer
    header.extend_from_slice(&0u32.to_be_bytes()); // model
    header.extend_from_slice(&[0; 8]); // attributes
    header.extend_from_slice(&0u32.to_be_bytes()); // rendering intent
    header.extend_from_slice(&s15(0.964_2).to_be_bytes()); // illuminant X
    header.extend_from_slice(&s15(1.0).to_be_bytes()); // illuminant Y
    header.extend_from_slice(&s15(0.824_9).to_be_bytes()); // illuminant Z
    header.extend_from_slice(&0u32.to_be_bytes()); // creator
    header.extend_from_slice(&[0; 16]); // profile id
    header.extend_from_slice(&[0; 28]); // reserved
    debug_assert_eq!(header.len(), 128);

    let mut profile = header;
    profile.extend_from_slice(&tag_count.to_be_bytes());
    profile.extend_from_slice(&tag_table);
    for (at, payload) in payloads {
        let cursor = profile.len() as u32;
        if at > cursor {
            profile.extend(std::iter::repeat_n(0u8, (at - cursor) as usize));
        }
        profile.extend_from_slice(&payload);
    }
    // Patch the declared size.
    let size_bytes = (profile.len() as u32).to_be_bytes();
    profile[0..4].copy_from_slice(&size_bytes);
    profile
}

/// s15Fixed16 encoding.
fn s15(value: f64) -> u32 {
    ((value * 65_536.0).round() as i32) as u32
}

/// XYZType tag.
fn xyz_tag(x: u32, y: u32, z: u32) -> Vec<u8> {
    let mut tag = Vec::with_capacity(20);
    tag.extend_from_slice(b"XYZ ");
    tag.extend_from_slice(&0u32.to_be_bytes());
    tag.extend_from_slice(&x.to_be_bytes());
    tag.extend_from_slice(&y.to_be_bytes());
    tag.extend_from_slice(&z.to_be_bytes());
    tag
}

/// curveType tag with one u8.8 gamma entry.
fn gamma_tag(gamma: f64) -> Vec<u8> {
    let mut tag = Vec::with_capacity(12);
    tag.extend_from_slice(b"curv");
    tag.extend_from_slice(&0u32.to_be_bytes());
    tag.extend_from_slice(&1u32.to_be_bytes()); // one entry
    tag.extend_from_slice(&((gamma * 256.0).round() as u16).to_be_bytes());
    tag
}

/// textDescriptionType (`desc`) tag — ICC v2 requires the full
/// ASCII + unicode + scriptcode structure.
fn desc_tag(text: &[u8]) -> Vec<u8> {
    let mut tag = Vec::new();
    tag.extend_from_slice(b"desc");
    tag.extend_from_slice(&0u32.to_be_bytes());
    // ASCII string (count includes the NUL).
    tag.extend_from_slice(&((text.len() + 1) as u32).to_be_bytes());
    tag.extend_from_slice(text);
    tag.push(0);
    // Unicode language code + count (0).
    tag.extend_from_slice(&0u32.to_be_bytes());
    tag.extend_from_slice(&0u32.to_be_bytes());
    // Scriptcode (mac, 0) + count + 67 reserved bytes.
    tag.extend_from_slice(&0u16.to_be_bytes());
    tag.push(0);
    tag.extend(std::iter::repeat_n(0u8, 67));
    tag
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The profile parses as ICC: header magic + size consistency.
    #[test]
    fn profile_is_structurally_sound() {
        let profile = srgb_icc_profile();
        assert!(profile.len() > 128);
        // Magic 'acsp' at offset 36.
        assert_eq!(&profile[36..40], b"acsp".as_slice());
        // Declared size == actual size.
        let declared =
            u32::from_be_bytes([profile[0], profile[1], profile[2], profile[3]]) as usize;
        assert_eq!(
            declared,
            profile.len(),
            "declared {declared} != actual {}",
            profile.len()
        );
        // 9 tags.
        let count = u32::from_be_bytes([profile[128], profile[129], profile[130], profile[131]]);
        assert_eq!(count, 9);
    }

    /// Deterministic output (byte-identical across calls).
    #[test]
    fn profile_is_deterministic() {
        assert_eq!(srgb_icc_profile(), srgb_icc_profile());
    }
}
