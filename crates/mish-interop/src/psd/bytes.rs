// SPDX-License-Identifier: GPL-3.0-only
//! Numbers and pieces of a file that may end anywhere.

/// What is left of some bytes, which are in big-endian order. Every step says if there was
/// enough.
#[derive(Clone, Copy)]
pub(super) struct Bytes<'a>(pub &'a [u8]);

impl<'a> Bytes<'a> {
    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (one, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(one)
    }

    /// As much of `n` bytes as there is.
    pub fn upto(&mut self, n: usize) -> &'a [u8] {
        let (one, rest) = self.0.split_at(n.min(self.0.len()));
        self.0 = rest;
        one
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    pub fn u8(&mut self) -> Option<u8> {
        self.array::<1>().map(|b| b[0])
    }

    pub fn u16(&mut self) -> Option<u16> {
        self.array().map(u16::from_be_bytes)
    }

    pub fn i16(&mut self) -> Option<i16> {
        self.array().map(i16::from_be_bytes)
    }

    pub fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_be_bytes)
    }

    pub fn i32(&mut self) -> Option<i32> {
        self.array().map(i32::from_be_bytes)
    }

    pub fn f64(&mut self) -> Option<f64> {
        self.array().map(f64::from_be_bytes)
    }

    pub fn key(&mut self) -> Option<[u8; 4]> {
        self.array()
    }

    /// A length of 4 bytes, or of 8 in a large document.
    pub fn len(&mut self, wide: bool) -> Option<usize> {
        if wide {
            usize::try_from(u64::from_be_bytes(self.array()?)).ok()
        } else {
            usize::try_from(self.u32()?).ok()
        }
    }

    /// A text after the number of its units of 16 bits.
    pub fn unicode(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        let raw = self.take(n.checked_mul(2)?)?;
        Some(utf16(raw))
    }
}

/// A text of 16 bits a unit, without the zeros at its end.
pub(super) fn utf16(raw: &[u8]) -> String {
    let units = raw
        .chunks_exact(2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]));
    let text: String = char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    text.trim_end_matches('\0').to_owned()
}
