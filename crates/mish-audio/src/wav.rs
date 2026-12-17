// SPDX-License-Identifier: GPL-3.0-only
//! Writing WAV files (stereo, 16/24-bit PCM or 32-bit float).

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WavFormat {
    Pcm16,
    Pcm24,
    Float32,
}

impl WavFormat {
    fn bytes(self) -> u16 {
        match self {
            WavFormat::Pcm16 => 2,
            WavFormat::Pcm24 => 3,
            WavFormat::Float32 => 4,
        }
    }
}

/// Streams interleaved stereo into a WAV file; sizes are written by [`WavWriter::finish`].
#[derive(Debug)]
pub struct WavWriter {
    out: BufWriter<File>,
    format: WavFormat,
    data: u64,
}

impl WavWriter {
    pub fn create(path: &Path, rate: u32, format: WavFormat) -> io::Result<WavWriter> {
        let mut out = BufWriter::new(File::create(path)?);
        let ch = 2u16;
        let bps = format.bytes();
        let tag: u16 = if format == WavFormat::Float32 { 3 } else { 1 };
        out.write_all(b"RIFF")?;
        out.write_all(&0u32.to_le_bytes())?;
        out.write_all(b"WAVEfmt ")?;
        out.write_all(&16u32.to_le_bytes())?;
        out.write_all(&tag.to_le_bytes())?;
        out.write_all(&ch.to_le_bytes())?;
        out.write_all(&rate.to_le_bytes())?;
        out.write_all(&(rate * u32::from(ch * bps)).to_le_bytes())?;
        out.write_all(&(ch * bps).to_le_bytes())?;
        out.write_all(&(bps * 8).to_le_bytes())?;
        out.write_all(b"data")?;
        out.write_all(&0u32.to_le_bytes())?;
        Ok(WavWriter {
            out,
            format,
            data: 0,
        })
    }

    pub fn write(&mut self, stereo: &[f32]) -> io::Result<()> {
        for s in stereo {
            match self.format {
                WavFormat::Float32 => self.out.write_all(&s.to_le_bytes())?,
                WavFormat::Pcm16 => {
                    let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
                    self.out.write_all(&v.to_le_bytes())?;
                }
                WavFormat::Pcm24 => {
                    let v = (s.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
                    self.out.write_all(&v.to_le_bytes()[..3])?;
                }
            }
        }
        self.data += stereo.len() as u64 * u64::from(self.format.bytes());
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<()> {
        let data = u32::try_from(self.data)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "WAV larger than 4 GB"))?;
        self.out.seek(SeekFrom::Start(4))?;
        self.out.write_all(&(36 + data).to_le_bytes())?;
        self.out.seek(SeekFrom::Start(40))?;
        self.out.write_all(&data.to_le_bytes())?;
        self.out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_and_samples() {
        let dir = std::env::temp_dir().join(format!("mish-wav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.wav");
        let mut w = WavWriter::create(&p, 48_000, WavFormat::Pcm24).unwrap();
        w.write(&[0.5, -1.0, 0.0, 1.0]).unwrap();
        w.finish().unwrap();
        let b = std::fs::read(&p).unwrap();
        assert_eq!(b.len(), 44 + 12);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes([b[4], b[5], b[6], b[7]]), 36 + 12);
        assert_eq!(u16::from_le_bytes([b[34], b[35]]), 24);
        assert_eq!(u32::from_le_bytes([b[40], b[41], b[42], b[43]]), 12);
        // -1.0 is -8 388 607 in 24 bits.
        assert_eq!(&b[47..50], &(-8_388_607i32).to_le_bytes()[..3]);
        std::fs::remove_dir_all(&dir).ok();
    }
}
