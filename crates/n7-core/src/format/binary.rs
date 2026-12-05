//! Little-endian Unreal Engine 3 style binary primitives used by Mass Effect saves.
//!
//! Layout conventions (as documented by Trilogy Save Editor, CeCILL 2.1, by Karlitos):
//! * `bool` is a 32-bit integer (0 or 1).
//! * Arrays and maps are prefixed with a `u32` element count.
//! * `Option<T>` is a `bool` presence flag followed by the value.
//! * Strings are an `i32` length that counts the trailing NUL. A positive length means
//!   8-bit characters, a negative length means UTF-16LE code units.
//! * Small enums are stored as a single `u8`.

use crate::Error;

pub type Result<T> = std::result::Result<T, Error>;

pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> &'a [u8] {
        &self.buf[self.pos..]
    }

    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.pos + n > self.buf.len() {
            return Err(Error::Format(format!(
                "unexpected end of data at offset {} (wanted {} bytes)",
                self.pos, n
            )));
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes(1)?[0])
    }

    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    pub fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    pub fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    pub fn bool(&mut self) -> Result<bool> {
        match self.u32()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(Error::Format(format!(
                "invalid bool {v} at offset {}",
                self.pos - 4
            ))),
        }
    }

    pub fn count(&mut self) -> Result<usize> {
        let n = self.u32()? as usize;
        // Sanity limit: no array in an ME1 save comes close to this.
        if n > 1_000_000 {
            return Err(Error::Format(format!(
                "implausible array length {n} at offset {}",
                self.pos - 4
            )));
        }
        Ok(n)
    }

    pub fn string(&mut self) -> Result<String> {
        let len = self.i32()?;
        if len == 0 {
            return Ok(String::new());
        }
        if len > 0 {
            let raw = self.bytes(len as usize)?;
            let raw = raw.strip_suffix(&[0]).unwrap_or(raw);
            // Latin-1 decode keeps every byte value, so a re-encode is byte-identical.
            Ok(raw.iter().map(|&b| b as char).collect())
        } else {
            let units = (-(len as i64)) as usize;
            let raw = self.bytes(units * 2)?;
            let mut v: Vec<u16> = raw
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            if v.last() == Some(&0) {
                v.pop();
            }
            String::from_utf16(&v).map_err(|e| Error::Format(e.to_string()))
        }
    }

    pub fn vec<T>(&mut self, mut f: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let n = self.count()?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(f(self)?);
        }
        Ok(out)
    }

    pub fn option<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<Option<T>> {
        if self.bool()? {
            Ok(Some(f(self)?))
        } else {
            Ok(None)
        }
    }
}

#[derive(Default)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn f32(&mut self, v: f32) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn bool(&mut self, v: bool) {
        self.u32(v as u32);
    }

    pub fn count(&mut self, n: usize) {
        self.u32(n as u32);
    }

    pub fn string(&mut self, s: &str) {
        if s.is_empty() {
            self.i32(0);
            return;
        }
        if s.chars().all(|c| (c as u32) <= 0xff) {
            self.i32(s.chars().count() as i32 + 1);
            for c in s.chars() {
                self.u8(c as u32 as u8);
            }
            self.u8(0);
        } else {
            let units: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
            self.i32(-(units.len() as i32));
            for u in units {
                self.bytes(&u.to_le_bytes());
            }
        }
    }

    pub fn vec<T>(&mut self, items: &[T], mut f: impl FnMut(&mut Self, &T)) {
        self.count(items.len());
        for it in items {
            f(self, it);
        }
    }

    pub fn option<T>(&mut self, v: &Option<T>, f: impl FnOnce(&mut Self, &T)) {
        match v {
            Some(x) => {
                self.bool(true);
                f(self, x);
            }
            None => self.bool(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_roundtrip() {
        for s in ["", "Shepard", "Zoë", "Шепард", "\u{80}\u{9f}"] {
            let mut w = Writer::new();
            w.string(s);
            let mut r = Reader::new(&w.buf);
            assert_eq!(r.string().unwrap(), s);
            assert!(r.remaining().is_empty());
        }
    }
}
