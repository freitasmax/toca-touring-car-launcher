//! The data sectors of an image, whatever its layout.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::cue::{self, Media};
use crate::{Error, Result, SECTOR};

/// How a raw sector begins.
pub(crate) const SYNC: [u8; 12] = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];
pub(crate) const RAW: usize = 2352;
/// Raw sectors without the sync and the header.
const RAW_NO_HEADER: usize = 2336;
/// Sectors read at once.
const CHUNK: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// Data alone: an ISO.
    Plain,
    /// Whole sectors: a BIN. Each says its own mode.
    Raw,
    /// Mode 2 without the header.
    NoHeader,
}

impl Layout {
    fn stride(self) -> usize {
        match self {
            Layout::Plain => SECTOR,
            Layout::Raw => RAW,
            Layout::NoHeader => RAW_NO_HEADER,
        }
    }

    /// The data of one stored sector.
    fn data(self, sector: &[u8]) -> Option<&[u8]> {
        // Form 2 holds video or sound, not files of data.
        let form1 = |sub: usize| (sector[sub + 2] & 0x20 == 0).then_some(sub + 8);
        let at = match self {
            Layout::Plain => 0,
            Layout::NoHeader => form1(0)?,
            Layout::Raw if sector[..12] != SYNC => return None,
            Layout::Raw => match sector[15] {
                1 => 16,
                2 => form1(16)?,
                _ => return None,
            },
        };
        sector.get(at..at + SECTOR)
    }
}

/// A CD image open for reading.
#[derive(Debug)]
pub struct Image {
    file: File,
    media: Media,
    layout: Layout,
    sectors: u32,
}

impl Image {
    /// Opens the ISO, BIN or CUE the player chose. The layout is told by
    /// what the file holds, not by its name.
    pub fn open(chosen: &Path) -> Result<Image> {
        let media = cue::resolve(chosen)?;
        let io = |e| Error::Io(media.data.clone(), e);
        let file = File::open(&media.data).map_err(io)?;
        let length = file.metadata().map_err(io)?.len();
        let mut image = Image {
            file,
            media,
            layout: Layout::Plain,
            sectors: 0,
        };
        for layout in [Layout::Plain, Layout::Raw, Layout::NoHeader] {
            image.layout = layout;
            let whole = u32::try_from(length / layout.stride() as u64).unwrap_or(u32::MAX);
            image.sectors = whole.saturating_sub(image.media.start);
            // The volume's first descriptor is at the same place on every disc.
            if image.sectors > 16 && image.read(16, 6).is_ok_and(|d| d[1..] == *b"CD001") {
                return Ok(image);
            }
        }
        Err(Error::NotADisc)
    }

    pub fn media(&self) -> &Media {
        &self.media
    }

    /// The file the data is read from.
    pub fn path(&self) -> &PathBuf {
        &self.media.data
    }

    pub fn sectors(&self) -> u32 {
        self.sectors
    }

    /// `length` bytes from a sector on.
    pub fn read(&mut self, sector: u32, length: usize) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(length.min(1 << 24));
        self.read_to(sector, length as u64, |bytes| {
            out.extend_from_slice(bytes);
            Ok(())
        })?;
        Ok(out)
    }

    /// Hands `length` bytes from a sector on to `take`, a piece at a time.
    pub fn read_to(
        &mut self,
        sector: u32,
        length: u64,
        mut take: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<()> {
        let count = length.div_ceil(SECTOR as u64);
        if u64::from(sector) + count > u64::from(self.sectors) {
            return Err(Error::Truncated);
        }
        let stride = self.layout.stride();
        let first = u64::from(self.media.start) + u64::from(sector);
        let failed = |e| Error::Io(self.media.data.clone(), e);
        (&self.file)
            .seek(SeekFrom::Start(first * stride as u64))
            .map_err(failed)?;
        let mut stored = vec![0; stride * count.min(u64::from(CHUNK)) as usize];
        let (mut left, mut sectors) = (length, count);
        while sectors > 0 {
            let now = sectors.min(u64::from(CHUNK));
            let part = &mut stored[..stride * now as usize];
            (&self.file).read_exact(part).map_err(failed)?;
            for sector in part.chunks_exact(stride) {
                let data = self
                    .layout
                    .data(sector)
                    .ok_or_else(|| Error::Damaged("a sector without data".into()))?;
                let n = left.min(SECTOR as u64);
                take(&data[..n as usize])?;
                left -= n;
            }
            sectors -= now;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, Style, image};

    #[test]
    fn every_layout_gives_the_same_bytes() {
        let dir = Folder::new("layouts");
        let files = [("A.TXT", &b"hello"[..])];
        let plain = dir.write("a.iso", &image(&files, Style::Iso));
        let want = Image::open(&plain).unwrap().read(16, 9000).unwrap();
        for (i, style) in [Style::Mode1, Style::Mode2, Style::NoHeader]
            .into_iter()
            .enumerate()
        {
            let path = dir.write(&format!("{i}.bin"), &image(&files, style));
            let mut img = Image::open(&path).unwrap();
            assert_eq!(img.read(16, 9000).unwrap(), want, "{style:?}");
            assert!(matches!(img.read(img.sectors(), 1), Err(Error::Truncated)));
        }
    }

    #[test]
    fn a_data_track_may_start_later_in_its_file() {
        let dir = Folder::new("later");
        let mut bytes = vec![0; 150 * RAW];
        bytes.extend(image(&[("A.TXT", b"hello")], Style::Mode1));
        dir.write("a.bin", &bytes);
        let cue = dir.write(
            "a.cue",
            b"FILE \"a.bin\" BINARY\nTRACK 01 MODE1/2352\nINDEX 01 00:02:00",
        );
        assert!(Image::open(&cue).is_ok());
    }

    #[test]
    fn other_files_are_no_discs() {
        let dir = Folder::new("others");
        for (name, bytes) in [
            ("e.iso", vec![]),
            ("s.bin", vec![7; 900]),
            ("b.iso", vec![7; 99_999]),
        ] {
            let path = dir.write(name, &bytes);
            assert!(matches!(Image::open(&path), Err(Error::NotADisc)), "{name}");
        }
        assert!(matches!(
            Image::open(Path::new("no such.iso")),
            Err(Error::Io(..))
        ));
    }
}
