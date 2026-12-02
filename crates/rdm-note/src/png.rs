//! PNG decoder for figure embedding (M20.19): inflate the IDAT stream and
//! unfilter scanlines into raw 8-bit RGB for the PDF XObject (recompressed
//! with FlateDecode). Supports color types 2 (RGB) and 6 (RGBA) with
//! bit depth 8 — the print exports of the studio (3D views, deformed
//! shapes, zone maps) produce exactly that.

use crate::NoteError;

/// A decoded 8-bit RGB image.
#[derive(Debug, Clone)]
pub struct DecodedImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 3` RGB bytes, row-major, no filter bytes.
    pub rgb: Vec<u8>,
}

/// Decodes a PNG to 8-bit RGB.
///
/// # Errors
///
/// [`crate::NoteError::Structure`] on malformed/unsupported PNGs.
pub fn decode_png(png: &[u8]) -> Result<DecodedImage, NoteError> {
    let signature: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    if png.len() < 8 || png[0..8] != signature {
        return Err(NoteError::Structure("not a PNG".to_owned()));
    }
    let mut cursor = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut color_type = 0u8;
    let mut bit_depth = 0u8;
    let mut idat = Vec::new();
    while cursor + 8 <= png.len() {
        let length = u32::from_be_bytes([
            png[cursor],
            png[cursor + 1],
            png[cursor + 2],
            png[cursor + 3],
        ]) as usize;
        let chunk_type = &png[cursor + 4..cursor + 8];
        let data_start = cursor + 8;
        let data_end = (data_start + length).min(png.len());
        match chunk_type {
            b"IHDR" => {
                if data_end - data_start < 13 {
                    return Err(NoteError::Structure("short IHDR".to_owned()));
                }
                width = u32::from_be_bytes([
                    png[data_start],
                    png[data_start + 1],
                    png[data_start + 2],
                    png[data_start + 3],
                ]);
                height = u32::from_be_bytes([
                    png[data_start + 4],
                    png[data_start + 5],
                    png[data_start + 6],
                    png[data_start + 7],
                ]);
                bit_depth = png[data_start + 8];
                color_type = png[data_start + 9];
            }
            b"IDAT" => idat.extend_from_slice(&png[data_start..data_end]),
            b"IEND" => break,
            _ => {}
        }
        cursor = data_start + length + 4; // skip CRC
    }
    if width == 0 || height == 0 || idat.is_empty() {
        return Err(NoteError::Structure("empty PNG".to_owned()));
    }
    if bit_depth != 8 || (color_type != 2 && color_type != 6) {
        return Err(NoteError::Structure(
            "unsupported PNG (need 8-bit RGB/RGBA)".to_owned(),
        ));
    }
    let channels = match color_type {
        6 => 4usize,
        _ => 3usize,
    };
    let mut inflater = flate2::read::ZlibDecoder::new(idat.as_slice());
    let mut raw =
        // R5-ratified: channel count saturates to 4 (RGBA) on overflow — PNG decode default capacity.
        Vec::with_capacity((width * height * u32::try_from(channels).unwrap_or(4)) as usize);
    std::io::Read::read_to_end(&mut inflater, &mut raw)
        .map_err(|error| NoteError::Structure(format!("PNG inflate: {error}")))?;
    unfilter(width, height, channels, &raw)
}

/// Reverses the five PNG scanline filters into contiguous RGB rows.
fn unfilter(
    width: u32,
    height: u32,
    channels: usize,
    raw: &[u8],
) -> Result<DecodedImage, NoteError> {
    let stride = (width as usize) * channels;
    let bytes_per_line = stride + 1;
    if raw.len() < height as usize * bytes_per_line {
        return Err(NoteError::Structure("truncated PNG scanlines".to_owned()));
    }
    let mut previous = vec![0u8; stride];
    let mut rgb = Vec::with_capacity(height as usize * stride);
    for row in 0..height as usize {
        let filter = raw[row * bytes_per_line];
        let line = &raw[row * bytes_per_line + 1..row * bytes_per_line + 1 + stride];
        let mut current = vec![0u8; stride];
        for column in 0..stride {
            let a = if column >= channels {
                current[column - channels]
            } else {
                0
            };
            let b = previous[column];
            let c = if column >= channels {
                previous[column - channels]
            } else {
                0
            };
            let value = match filter {
                0 => line[column],
                1 => line[column].wrapping_add(a),
                2 => line[column].wrapping_add(b),
                3 => line[column].wrapping_add(u16::midpoint(u16::from(a), u16::from(b)) as u8),
                4 => line[column].wrapping_add(paeth(a, b, c)),
                _ => return Err(NoteError::Structure("bad PNG filter".to_owned())),
            };
            current[column] = value;
        }
        // RGBA → RGB.
        if channels == 4 {
            for pixel in 0..width as usize {
                let at = pixel * 4;
                rgb.extend_from_slice(&current[at..at + 3]);
            }
        } else {
            rgb.extend_from_slice(&current);
        }
        previous = current;
    }
    Ok(DecodedImage { width, height, rgb })
}

/// PNG Paeth predictor.
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let pa = i32::from(b) - i32::from(c);
    let pb = i32::from(a) - i32::from(c);
    let pc = pa + pb;
    let abs_pa = pa.abs();
    let abs_pb = pb.abs();
    let abs_pc = pc.abs();
    if abs_pa <= abs_pb && abs_pa <= abs_pc {
        a
    } else if abs_pb <= abs_pc {
        b
    } else {
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a minimal valid 2×1 RGB PNG with filter 0 rows (zlib
    /// "stored" deflate blocks) and decodes it.
    #[test]
    fn decodes_a_minimal_png() {
        let width = 2u32;
        let height = 1u32;
        // Raw scanline: filter 0 + 6 bytes RGB.
        let scanline = [0u8, 255, 0, 0, 0, 0, 255];
        // zlib stream with a stored deflate block.
        let mut zlib = vec![0x78, 0x01];
        zlib.push(0x01); // final stored block
        zlib.extend_from_slice(&(scanline.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(scanline.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(&scanline);
        let adler = adler32(&scanline);
        zlib.extend_from_slice(&adler.to_be_bytes());

        let mut png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        // IHDR (length 13).
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&width.to_be_bytes());
        png.extend_from_slice(&height.to_be_bytes());
        png.extend_from_slice(&[8, 2, 0, 0, 0]); // depth 8, RGB
        png.extend_from_slice(&0u32.to_be_bytes()); // CRC placeholder
        // IDAT.
        png.extend_from_slice(&(zlib.len() as u32).to_be_bytes());
        png.extend_from_slice(b"IDAT");
        png.extend_from_slice(&zlib);
        png.extend_from_slice(&0u32.to_be_bytes());
        // IEND.
        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(b"IEND");
        png.extend_from_slice(&0u32.to_be_bytes());

        let decoded = decode_png(&png).expect("decodes");
        assert_eq!(decoded.width, 2);
        assert_eq!(decoded.height, 1);
        assert_eq!(decoded.rgb, vec![255, 0, 0, 0, 0, 255]);
    }

    /// Garbage never panics; it errors.
    #[test]
    fn garbage_errors_without_panic() {
        assert!(decode_png(b"").is_err());
        assert!(decode_png(b"JFIF-png-lookalike").is_err());
    }

    fn adler32(data: &[u8]) -> u32 {
        let mut a: u32 = 1;
        let mut b: u32 = 0;
        for &byte in data {
            a = (a + u32::from(byte)) % 65_521;
            b = (b + a) % 65_521;
        }
        (b << 16) | a
    }
}
