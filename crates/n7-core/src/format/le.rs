//! LE1 `.pcsav` container: magic, zlib chunks, CRC-32/BZIP2 trailer.
//!
//! ```text
//! magic C1 83 2A 9E | block_size u32
//! total: compressed u32, uncompressed u32
//! per chunk: compressed u32, uncompressed u32   (last chunk has uncompressed < block_size)
//! zlib streams...
//! trailer: crc32_bzip2(everything before) u32 | compression flag (1 = zlib) u32 | uncompressed size u32
//! ```

use std::io::{Read, Write};

use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};

use super::le_data::SaveData;
use crate::Error;

pub const MAGIC: [u8; 4] = [0xC1, 0x83, 0x2A, 0x9E];
pub const BLOCK_SIZE: u32 = 0x40000;

pub fn sniff(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes[..4] == MAGIC
}

const fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000_0000 != 0 {
                (c << 1) ^ 0x04C1_1DB7
            } else {
                c << 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

static CRC_TABLE: [u32; 256] = crc_table();

/// CRC-32/BZIP2 (poly 0x04C11DB7, MSB first, init and xorout 0xFFFFFFFF).
pub fn crc32_bzip2(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = (crc << 8) ^ CRC_TABLE[((crc >> 24) as u8 ^ b) as usize];
    }
    crc ^ 0xFFFF_FFFF
}

/// Decompresses the body. Verifies the checksum.
pub fn unpack(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    if !sniff(bytes) {
        return Err(Error::Format(
            "not a Legendary Edition ME1 save (bad magic)".into(),
        ));
    }
    let rd = |o: usize| -> Result<u32, Error> {
        bytes
            .get(o..o + 4)
            .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
            .ok_or_else(|| Error::Format("truncated save header".into()))
    };
    if bytes.len() < 12 + 16 {
        return Err(Error::Format("file too small".into()));
    }
    let block = rd(4)?;
    let total = rd(12)? as usize;
    let mut o = 16; // magic, block size, total compressed/uncompressed
    let mut headers = Vec::new();
    let mut seen = 0usize;
    loop {
        let c = rd(o)?;
        let u = rd(o + 4)?;
        o += 8;
        headers.push((c as usize, u as usize));
        seen += u as usize;
        if u < block || seen >= total || headers.len() > 4096 {
            break;
        }
    }
    let mut out = Vec::new();
    for (c, u) in headers {
        let chunk = bytes
            .get(o..o + c)
            .ok_or_else(|| Error::Format("truncated chunk".into()))?;
        let mut z = ZlibDecoder::new(chunk);
        let before = out.len();
        z.read_to_end(&mut out)
            .map_err(|e| Error::Format(format!("zlib: {e}")))?;
        if out.len() - before != u {
            return Err(Error::Format("chunk size mismatch".into()));
        }
        o += c;
    }
    let trailer = bytes
        .len()
        .checked_sub(12)
        .ok_or_else(|| Error::Format("no trailer".into()))?;
    if o != trailer {
        return Err(Error::Format(format!(
            "unexpected data before trailer ({} bytes)",
            trailer as i64 - o as i64
        )));
    }
    let stored = rd(trailer)?;
    let calc = crc32_bzip2(&bytes[..trailer]);
    if stored != calc {
        return Err(Error::Checksum { stored, calc });
    }
    if rd(trailer + 8)? as usize != out.len() {
        return Err(Error::Format("trailer size mismatch".into()));
    }
    Ok(out)
}

/// Compresses a body into a complete `.pcsav` file.
pub fn pack(body: &[u8]) -> Vec<u8> {
    let chunks: Vec<&[u8]> = if body.is_empty() {
        vec![body]
    } else {
        body.chunks(BLOCK_SIZE as usize).collect()
    };
    let compressed: Vec<Vec<u8>> = chunks
        .iter()
        .map(|c| {
            let mut z = ZlibEncoder::new(Vec::new(), Compression::new(6));
            z.write_all(c).unwrap();
            z.finish().unwrap()
        })
        .collect();
    let mut out = Vec::with_capacity(body.len() / 2);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&BLOCK_SIZE.to_le_bytes());
    out.extend_from_slice(&(compressed.iter().map(|c| c.len() as u32).sum::<u32>()).to_le_bytes());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    for (c, z) in chunks.iter().zip(&compressed) {
        out.extend_from_slice(&(z.len() as u32).to_le_bytes());
        out.extend_from_slice(&(c.len() as u32).to_le_bytes());
    }
    for z in &compressed {
        out.extend_from_slice(z);
    }
    let crc = crc32_bzip2(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out
}

pub fn read(bytes: &[u8]) -> Result<SaveData, Error> {
    SaveData::read(&unpack(bytes)?)
}

pub fn write(save: &SaveData) -> Vec<u8> {
    pack(&save.write())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_check_value() {
        // Standard check value for CRC-32/BZIP2.
        assert_eq!(crc32_bzip2(b"123456789"), 0xFC89_1918);
    }

    #[test]
    fn pack_unpack() {
        let body: Vec<u8> = (0..(BLOCK_SIZE as usize * 2 + 77))
            .map(|i| (i * 31 % 251) as u8)
            .collect();
        let packed = pack(&body);
        assert_eq!(unpack(&packed).unwrap(), body);
        let mut bad = packed.clone();
        let n = bad.len();
        bad[n - 12] ^= 1;
        assert!(matches!(unpack(&bad), Err(Error::Checksum { .. })));
    }
}
