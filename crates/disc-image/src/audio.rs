//! A music track as a WAV file.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

use sha2::{Digest, Sha256};

use crate::cue::Audio;
use crate::image::RAW;
use crate::{Error, Result};

const HEADER: u64 = 44;

impl Audio {
    /// The size of its WAV file.
    pub fn wav_size(&self) -> u64 {
        HEADER + self.length
    }

    /// Writes the track as a WAV file and returns the file's SHA-256.
    /// `step` hears of each piece's bytes and may stop it. `out`'s errors
    /// come back as `Io` with an empty path.
    pub fn write_wav(
        &self,
        out: &mut impl Write,
        mut step: impl FnMut(u64) -> Result<()>,
    ) -> Result<[u8; 32]> {
        let failed = |e| Error::Io(self.file.clone(), e);
        let mut file = File::open(&self.file).map_err(failed)?;
        file.seek(SeekFrom::Start(self.offset)).map_err(failed)?;
        let mut hash = Sha256::new();
        let mut put = |bytes: &[u8]| {
            hash.update(bytes);
            out.write_all(bytes)
                .map_err(|e| Error::Io(Default::default(), e))
        };
        put(&header(
            u32::try_from(self.length).map_err(|_| Error::BadCue)?,
        ))?;
        let mut buffer = vec![0; 75 * RAW];
        let mut left = self.length;
        while left > 0 {
            let now = left.min(buffer.len() as u64) as usize;
            file.read_exact(&mut buffer[..now]).map_err(failed)?;
            put(&buffer[..now])?;
            left -= now as u64;
            step(now as u64)?;
        }
        Ok(hash.finalize().into())
    }
}

/// 44.1 kHz, 16-bit, stereo: what a CD holds.
fn header(length: u32) -> Vec<u8> {
    let mut h = Vec::with_capacity(HEADER as usize);
    h.extend(b"RIFF");
    h.extend(length.saturating_add(36).to_le_bytes());
    h.extend(b"WAVEfmt ");
    h.extend(16u32.to_le_bytes());
    h.extend(1u16.to_le_bytes());
    h.extend(2u16.to_le_bytes());
    h.extend(44_100u32.to_le_bytes());
    h.extend(176_400u32.to_le_bytes());
    h.extend(4u16.to_le_bytes());
    h.extend(16u16.to_le_bytes());
    h.extend(b"data");
    h.extend(length.to_le_bytes());
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn a_track_becomes_a_wav() {
        let dir = Folder::new("wav");
        let mut bytes = vec![1; RAW];
        bytes.extend(vec![2; 80 * RAW]);
        bytes.extend(vec![3; RAW]);
        let track = Audio {
            number: 2,
            file: dir.write("d.bin", &bytes),
            offset: RAW as u64,
            length: 80 * RAW as u64,
        };
        let (mut out, mut told) = (Vec::new(), 0);
        let hash = track
            .write_wav(&mut out, |n| {
                told += n;
                Ok(())
            })
            .unwrap();
        assert_eq!(out.len() as u64, track.wav_size());
        assert_eq!(told, track.length);
        assert_eq!(hash, <[u8; 32]>::from(Sha256::digest(&out)));
        assert!(out[44..].iter().all(|&b| b == 2));
        assert_eq!(out[4..8], (80 * RAW as u32 + 36).to_le_bytes());
        assert_eq!(out[40..44], (80 * RAW as u32).to_le_bytes());
    }
}
