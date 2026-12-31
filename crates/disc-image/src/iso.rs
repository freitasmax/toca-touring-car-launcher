//! The disc's folders and files: ISO 9660, with Joliet's long names when it
//! has them.

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::{Error, Image, Result, SECTOR};

/// More than any CD holds: a broken table must not run on forever.
const MOST_ENTRIES: usize = 200_000;
const DEEPEST: usize = 32;
const LONGEST_FOLDER: u32 = 16 << 20;

const FOLDER: u8 = 0x02;
/// Not a file of its own, but data beside one of the same name.
const ASSOCIATED: u8 = 0x04;
const MORE_FOLLOWS: u8 = 0x80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// From the disc's root, `/` between the names.
    pub path: String,
    pub folder: bool,
    pub size: u64,
    sector: u32,
}

/// A disc and what is on it.
#[derive(Debug)]
pub struct Disc {
    image: Image,
    label: String,
    entries: Vec<Entry>,
}

impl Disc {
    pub fn open(chosen: &Path) -> Result<Disc> {
        let mut image = Image::open(chosen)?;
        let (mut plain, mut joliet) = (None, None);
        for sector in 16..image.sectors().min(16 + 64) {
            let d = image.read(sector, SECTOR)?;
            if d[1..6] != *b"CD001" || d[0] == 255 {
                break;
            }
            match d[0] {
                1 if plain.is_none() => plain = Some(d),
                // The escape sequences of UCS-2, levels 1 to 3.
                2 if matches!(&d[88..91], b"%/@" | b"%/C" | b"%/E") => joliet = Some(d),
                _ => {}
            }
        }
        let first = plain.ok_or(Error::NotADisc)?;
        let label = String::from_utf8_lossy(&first[40..72])
            .trim_end_matches([' ', '\0'])
            .to_owned();
        let wide = joliet.is_some();
        let volume = joliet.unwrap_or(first);
        if u16::from_le_bytes([volume[128], volume[129]]) as usize != SECTOR {
            return Err(Error::Damaged("an odd block size".into()));
        }
        let mut disc = Disc {
            image,
            label,
            entries: Vec::new(),
        };
        let (sector, size) = place(&volume[156..190]);
        disc.walk(sector, size, "", wide, &mut HashSet::new(), 0)?;
        Ok(disc)
    }

    pub fn image(&self) -> &Image {
        &self.image
    }

    /// The volume's name.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Everything on it, a folder before what it holds.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The file at `path`, ignoring case as Windows does.
    pub fn file(&self, path: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| !e.folder && e.path.eq_ignore_ascii_case(path))
    }

    /// Copies a file's bytes to `out` and returns their SHA-256. `out`'s
    /// errors come back as `Io` with an empty path.
    pub fn copy(&mut self, entry: &Entry, out: &mut impl Write) -> Result<[u8; 32]> {
        let mut hash = Sha256::new();
        self.image.read_to(entry.sector, entry.size, |bytes| {
            hash.update(bytes);
            out.write_all(bytes)
                .map_err(|e| Error::Io(Default::default(), e))
        })?;
        Ok(hash.finalize().into())
    }

    fn walk(
        &mut self,
        sector: u32,
        size: u32,
        parent: &str,
        wide: bool,
        seen: &mut HashSet<u32>,
        depth: usize,
    ) -> Result<()> {
        if size > LONGEST_FOLDER || depth > DEEPEST || !seen.insert(sector) {
            return Err(Error::Damaged(format!("the folder \"{parent}\"")));
        }
        let table = self.image.read(sector, size as usize)?;
        let mut names = HashSet::new();
        // Records don't cross sectors; the rest of one is zeros.
        for mut rest in table.chunks(SECTOR) {
            while let Some(&length) = rest.first().filter(|&&l| l != 0) {
                let length = usize::from(length);
                let bad = || Error::Damaged(format!("a record in \"{parent}\""));
                let record = rest
                    .get(..length)
                    .filter(|r| r.len() >= 34)
                    .ok_or_else(bad)?;
                rest = &rest[length..];
                let raw = record
                    .get(33..33 + usize::from(record[32]))
                    .ok_or_else(bad)?;
                let flags = record[25];
                if matches!(raw, [0] | [1]) || flags & ASSOCIATED != 0 {
                    continue;
                }
                let name = name(raw, wide);
                if !safe(&name) || !names.insert(name.to_lowercase()) {
                    return Err(Error::Damaged(format!(
                        "the name \"{name}\" in \"{parent}\""
                    )));
                }
                // Files in several pieces, or interleaved: no CD needs them.
                if flags & MORE_FOLLOWS != 0 || record[26] != 0 || record[27] != 0 {
                    return Err(Error::Damaged(format!("how \"{name}\" is stored")));
                }
                let (sector, size) = place(record);
                let path = if parent.is_empty() {
                    name
                } else {
                    format!("{parent}/{name}")
                };
                let folder = flags & FOLDER != 0;
                let end = u64::from(sector) + u64::from(size).div_ceil(SECTOR as u64);
                if size > 0 && end > u64::from(self.image.sectors()) {
                    return Err(Error::Truncated);
                }
                if self.entries.len() >= MOST_ENTRIES {
                    return Err(Error::Damaged("too many files".into()));
                }
                self.entries.push(Entry {
                    path: path.clone(),
                    folder,
                    size: if folder { 0 } else { u64::from(size) },
                    // An empty file's place means nothing.
                    sector: if size == 0 { 0 } else { sector },
                });
                if folder {
                    self.walk(sector, size, &path, wide, seen, depth + 1)?;
                }
            }
        }
        Ok(())
    }
}

/// Where a record's data lies: its sector (after any extended attributes)
/// and its size.
fn place(record: &[u8]) -> (u32, u32) {
    let word = |at: usize| {
        u32::from_le_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]])
    };
    (word(2).saturating_add(u32::from(record[1])), word(10))
}

fn name(raw: &[u8], wide: bool) -> String {
    let name = if wide {
        let units = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_be_bytes(c));
        char::decode_utf16(units)
            .map(|c| c.unwrap_or('\u{fffd}'))
            .collect()
    } else {
        raw.iter().map(|&b| char::from(b)).collect::<String>()
    };
    // `NAME.EXT;1`, and `NAME.;1` for one without an extension.
    let name = match name.rsplit_once(';') {
        Some((name, version)) if version.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => &name,
    };
    name.strip_suffix('.').unwrap_or(name).to_owned()
}

/// Whether a name can be made on Windows and stays in its folder.
fn safe(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    !name.is_empty()
        && !name.ends_with(['.', ' '])
        && !device
        && !name.contains(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, Style, image, short_image};

    fn open(tag: &str, bytes: &[u8]) -> (Folder, Result<Disc>) {
        let dir = Folder::new(tag);
        let path = dir.write("a.iso", bytes);
        let disc = Disc::open(&path);
        (dir, disc)
    }

    #[test]
    fn long_names_folders_and_bytes_come_out_whole() {
        let big: Vec<u8> = (0..300_000u32).map(|i| ((i * 7) >> 3) as u8).collect();
        let files = [
            ("Setup/Rally.exe", &big[..]),
            ("Setup/Game/Long folder name/Ação.bmp", b"x"),
            ("Setup/empty.txt", b""),
        ];
        for style in [Style::Iso, Style::Mode2] {
            let (_dir, disc) = open("whole", &image(&files, style));
            let mut disc = disc.unwrap();
            assert_eq!(disc.label(), "TEST");
            assert_eq!(disc.entries().iter().filter(|e| e.folder).count(), 3);
            for (path, bytes) in files {
                let entry = disc
                    .file(&path.to_uppercase())
                    .or(disc.file(path))
                    .unwrap()
                    .clone();
                let mut out = Vec::new();
                let hash = disc.copy(&entry, &mut out).unwrap();
                assert_eq!((entry.path.as_str(), &out[..]), (path, bytes));
                assert_eq!(hash, <[u8; 32]>::from(Sha256::digest(bytes)));
            }
        }
    }

    #[test]
    fn a_disc_without_long_names_reads_too() {
        let (_dir, disc) = open(
            "short",
            &short_image(&[("SETUP/RALLY.EXE", b"x"), ("README", b"y")]),
        );
        let paths: Vec<String> = disc
            .unwrap()
            .entries()
            .iter()
            .map(|e| e.path.clone())
            .collect();
        assert_eq!(paths, ["README", "SETUP", "SETUP/RALLY.EXE"]);
    }

    #[test]
    fn names_that_leave_the_folder_are_refused() {
        for bad in ["..", "a:b", "..\\x", "NUL.txt", "com1", "a ", "x?"] {
            let (_dir, disc) = open("names", &image(&[(bad, b"x")], Style::Iso));
            assert!(matches!(disc, Err(Error::Damaged(_))), "{bad}");
        }
        assert!(safe("Console.bmp") && safe("COM") && safe(".hidden"));
    }

    #[test]
    fn the_same_name_twice_is_refused() {
        let (_dir, disc) = open(
            "twice",
            &image(&[("a.txt", b"1"), ("A.TXT", b"2")], Style::Iso),
        );
        assert!(matches!(disc, Err(Error::Damaged(_))));
    }

    #[test]
    fn a_cut_image_says_so() {
        let whole = image(
            &[("a.bin", &[1; 50_000]), ("b.bin", &[2; 50_000])],
            Style::Mode2,
        );
        let (_dir, disc) = open("cut", &whole[..whole.len() - 2352 * 10]);
        assert!(matches!(disc, Err(Error::Truncated)));
    }

    #[test]
    fn broken_tables_end_in_an_error() {
        // Every byte of the tables broken in turn: any answer but a panic or
        // an endless walk.
        let whole = image(&[("d/a.bin", b"1"), ("d/e/b.bin", b"2")], Style::Iso);
        let dir = Folder::new("broken");
        for at in (16 * SECTOR + 128..whole.len()).filter(|a| a % SECTOR < 200) {
            if whole[at] == 0 && at % 5 != 0 {
                continue;
            }
            let mut bytes = whole.clone();
            bytes[at] ^= 0xff;
            let _ = Disc::open(&dir.write("a.iso", &bytes));
        }
    }
}
