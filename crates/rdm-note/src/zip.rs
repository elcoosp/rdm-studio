//! Minimal STORE-only ZIP writer used by the DOCX engine (an Office Open
//! XML package needs no compression — Word and LibreOffice read stored
//! entries; keeps the crate dependency-free and the writer deterministic).

use crate::{NoteError, NoteResult};

/// CRC-32 (IEEE 802.3) table-free implementation.
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// One entry of the archive.
#[derive(Debug)]
struct Entry {
    name: String,
    size: u32,
    crc: u32,
    offset: u32,
}

/// An in-memory ZIP archive (STORE method, no data descriptor).
#[derive(Debug, Default)]
pub struct ZipWriter {
    entries: Vec<Entry>,
    bytes: Vec<u8>,
}

impl ZipWriter {
    /// Creates an empty archive.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a file (name must not exceed 65 535 bytes, data 4 GiB).
    ///
    /// # Errors
    ///
    /// [`NoteError::Structure`] when the archive exceeds its format limits.
    pub fn add(&mut self, name: &str, data: &[u8]) -> NoteResult<()> {
        if name.len() > 65_535 || self.entries.len() >= 65_535 {
            return Err(NoteError::Structure("zip limit reached".to_owned()));
        }
        let offset = self.bytes.len() as u32;
        let crc = crc32(data);
        // Local file header: signature, version 2.0, flags 0, method 0
        // (store), time/date 0 (deterministic archives).
        let mut header = Vec::with_capacity(30 + name.len());
        header.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        header.extend_from_slice(&20u16.to_le_bytes()); // version needed
        header.extend_from_slice(&0u16.to_le_bytes()); // flags
        header.extend_from_slice(&0u16.to_le_bytes()); // method: store
        header.extend_from_slice(&0u16.to_le_bytes()); // mod time
        header.extend_from_slice(&0u16.to_le_bytes()); // mod date
        header.extend_from_slice(&crc.to_le_bytes());
        header.extend_from_slice(&(data.len() as u32).to_le_bytes()); // compressed
        header.extend_from_slice(&(data.len() as u32).to_le_bytes()); // uncompressed
        header.extend_from_slice(&(name.len() as u16).to_le_bytes());
        header.extend_from_slice(&0u16.to_le_bytes()); // extra len
        header.extend_from_slice(name.as_bytes());
        self.bytes.extend_from_slice(&header);
        self.bytes.extend_from_slice(data);
        self.entries.push(Entry {
            name: name.to_owned(),
            size: data.len() as u32,
            crc,
            offset,
        });
        Ok(())
    }

    /// Finalizes the archive (central directory + EOCD).
    ///
    /// # Errors
    ///
    /// [`NoteError::Structure`] on format limits.
    pub fn finish(self) -> NoteResult<Vec<u8>> {
        if self.entries.len() > 65_535 {
            return Err(NoteError::Structure("too many entries".to_owned()));
        }
        let mut bytes = self.bytes;
        let central_offset = bytes.len() as u32;
        for entry in &self.entries {
            bytes.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            bytes.extend_from_slice(&20u16.to_le_bytes()); // version made by
            bytes.extend_from_slice(&20u16.to_le_bytes()); // version needed
            bytes.extend_from_slice(&0u16.to_le_bytes()); // flags
            bytes.extend_from_slice(&0u16.to_le_bytes()); // method: store
            bytes.extend_from_slice(&0u16.to_le_bytes()); // time
            bytes.extend_from_slice(&0u16.to_le_bytes()); // date
            bytes.extend_from_slice(&entry.crc.to_le_bytes());
            bytes.extend_from_slice(&entry.size.to_le_bytes()); // compressed
            bytes.extend_from_slice(&entry.size.to_le_bytes()); // uncompressed
            bytes.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
            bytes.extend_from_slice(&0u16.to_le_bytes()); // extra
            bytes.extend_from_slice(&0u16.to_le_bytes()); // comment
            bytes.extend_from_slice(&0u16.to_le_bytes()); // disk start
            bytes.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            bytes.extend_from_slice(&0u32.to_le_bytes()); // external attrs
            bytes.extend_from_slice(&entry.offset.to_le_bytes());
            bytes.extend_from_slice(entry.name.as_bytes());
        }
        let central_size = bytes.len() as u32 - central_offset;
        // End of central directory.
        bytes.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes()); // disk
        bytes.extend_from_slice(&0u16.to_le_bytes()); // disk with cd
        bytes.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&central_size.to_le_bytes());
        bytes.extend_from_slice(&central_offset.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes()); // comment len
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Entries round-trip: signatures + EOCD entry counts match.
    #[test]
    fn zip_round_trip_structure() {
        let mut writer = ZipWriter::new();
        writer
            .add("[Content_Types].xml", b"<Types/>")
            .and_then(|()| writer.add("word/document.xml", b"<doc/>"))
            .expect("entries add");
        let bytes = writer.finish().expect("archive finishes");
        let local_count = bytes
            .windows(4)
            .filter(|window| *window == 0x0403_4b50u32.to_le_bytes())
            .count();
        let central_count = bytes
            .windows(4)
            .filter(|window| *window == 0x0201_4b50u32.to_le_bytes())
            .count();
        assert_eq!(local_count, 2);
        assert_eq!(central_count, 2);
    }

    /// CRC-32 known vectors.
    #[test]
    fn crc32_matches_known_vectors() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
