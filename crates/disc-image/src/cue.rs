//! CUE sheets, and the pairing of a CUE with its BIN whichever the player
//! chose.

use std::fs;
use std::path::{Path, PathBuf};

use crate::image::RAW;
use crate::{Error, Result};

/// A CUE sheet is a few lines; anything longer is some other file.
const LONGEST: u64 = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// Its number on the disc.
    pub number: u8,
    /// The file it is in, as the sheet names it.
    pub file: String,
    pub audio: bool,
    /// The bytes one of its sectors takes in the file.
    pub stride: u32,
    /// Whether the file holds the bare sectors (`BINARY`), not a WAV or MP3.
    pub bare: bool,
    /// The sector of its file it starts at (`INDEX 01`).
    pub start: u32,
}

/// The tracks of a sheet, in its order.
pub fn parse(text: &str) -> Result<Vec<Track>> {
    let mut tracks: Vec<Track> = Vec::new();
    let mut file: Option<(String, bool)> = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        match word.to_ascii_uppercase().as_str() {
            "FILE" => {
                // The name in quotes, or up to the last word (the type).
                let name = match rest.strip_prefix('"') {
                    Some(quoted) => quoted.split('"').next(),
                    None => rest.rsplit_once(char::is_whitespace).map(|(name, _)| name),
                };
                let bare = rest.to_ascii_uppercase().ends_with("BINARY");
                file = Some((name.ok_or(Error::BadCue)?.trim().to_owned(), bare));
            }
            "TRACK" => {
                let mut words = rest.split_whitespace();
                let number = words.next().and_then(|n| n.parse().ok());
                let kind = words.next().ok_or(Error::BadCue)?;
                let (file, bare) = file.clone().ok_or(Error::BadCue)?;
                tracks.push(Track {
                    number: number.ok_or(Error::BadCue)?,
                    file,
                    bare,
                    audio: kind.eq_ignore_ascii_case("AUDIO"),
                    // `MODE1/2048` says it; the audio is always whole sectors.
                    stride: match kind.split_once('/') {
                        Some((_, size)) => size.parse().map_err(|_| Error::BadCue)?,
                        None => RAW as u32,
                    },
                    start: 0,
                });
            }
            "INDEX" => {
                let (number, time) = rest.split_once(char::is_whitespace).ok_or(Error::BadCue)?;
                if number.trim().parse() == Ok(1u32) {
                    tracks.last_mut().ok_or(Error::BadCue)?.start =
                        sectors(time.trim()).ok_or(Error::BadCue)?;
                }
            }
            _ => {}
        }
    }
    Ok(tracks)
}

/// `mm:ss:ff`, 75 sectors a second.
fn sectors(time: &str) -> Option<u32> {
    let mut parts = time.split(':').map(|p| p.parse::<u32>().ok());
    let (m, s, f) = (parts.next()??, parts.next()??, parts.next()??);
    (parts.next().is_none() && m < 1000 && s < 60 && f < 75).then_some((m * 60 + s) * 75 + f)
}

/// A music track: bare samples, 44.1 kHz, 16-bit, stereo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audio {
    pub number: u8,
    pub file: PathBuf,
    /// Where it lies in the file, in bytes.
    pub offset: u64,
    pub length: u64,
}

/// What the player's choice comes to: the file with the data, where the data
/// starts in it, and the disc's music (`None`: nothing tells).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Media {
    pub data: PathBuf,
    pub start: u32,
    pub cue: Option<PathBuf>,
    pub audio: Option<Vec<Audio>>,
}

/// Finds the pair of the `chosen` file. A BIN alone is enough to read the
/// data; its CUE tells whether the disc has music tracks beside it.
pub fn resolve(chosen: &Path) -> Result<Media> {
    if has_extension(chosen, "cue") {
        return from_sheet(chosen);
    }
    if has_extension(chosen, "iso") {
        // An ISO holds one data track and nothing else.
        return Ok(Media {
            data: chosen.to_owned(),
            start: 0,
            cue: None,
            audio: None,
        });
    }
    let own = chosen.with_extension("cue");
    let mut sheets = vec![own];
    sheets.extend(beside(chosen, "cue"));
    for sheet in sheets {
        // The one that names this file: another disc's may lie in the folder.
        let names_it = read(&sheet)
            .and_then(|text| parse(&text))
            .is_ok_and(|t| t.iter().any(|t| same_file(&t.file, chosen)));
        if names_it && let Ok(media) = from_sheet(&sheet) {
            return Ok(media);
        }
    }
    Ok(Media {
        data: chosen.to_owned(),
        start: 0,
        cue: None,
        audio: None,
    })
}

fn from_sheet(sheet: &Path) -> Result<Media> {
    let tracks = parse(&read(sheet)?)?;
    let data = tracks.iter().find(|t| !t.audio).ok_or(Error::BadCue)?;
    let files = beside(sheet, "");
    let find = |listed: &str| {
        let mut found = files.iter().find(|p| same_file(listed, p)).cloned();
        if found.is_none() && tracks.iter().all(|t| t.file == data.file) {
            // Both renamed together, the sheet's text left as it was.
            found = Some(sheet.with_extension("bin")).filter(|p| p.is_file());
        }
        found.ok_or_else(|| Error::MissingBin(file_name(listed).to_owned()))
    };
    Ok(Media {
        data: find(&data.file)?,
        start: data.start,
        cue: Some(sheet.to_owned()),
        audio: Some(music(&tracks, find)?),
    })
}

/// Where each music track lies: up to the next one, or its file's end.
fn music(tracks: &[Track], find: impl Fn(&str) -> Result<PathBuf>) -> Result<Vec<Audio>> {
    let mut out = Vec::new();
    // The place of the track at hand in its file. Tracks of one file may
    // have sectors of different sizes.
    let mut at = 0;
    for (i, track) in tracks.iter().enumerate() {
        let before = i.checked_sub(1).map(|p| &tracks[p]);
        at = match before.filter(|p| p.file == track.file) {
            Some(p) => {
                let sectors = track.start.checked_sub(p.start).ok_or(Error::BadCue)?;
                at + u64::from(sectors) * u64::from(p.stride)
            }
            None => u64::from(track.start) * u64::from(track.stride),
        };
        if !track.audio {
            continue;
        }
        if !track.bare {
            return Err(Error::MusicFormat(file_name(&track.file).to_owned()));
        }
        let file = find(&track.file)?;
        let size = fs::metadata(&file)
            .map_err(|e| Error::Io(file.clone(), e))?
            .len();
        let end = match tracks.get(i + 1).filter(|n| n.file == track.file) {
            Some(next) => {
                let sectors = next.start.checked_sub(track.start).ok_or(Error::BadCue)?;
                at + u64::from(sectors) * u64::from(track.stride)
            }
            None => size,
        };
        if end > size || at >= end {
            return Err(Error::Truncated);
        }
        let length = (end - at) / RAW as u64 * RAW as u64;
        out.push(Audio {
            number: track.number,
            file,
            offset: at,
            length,
        });
    }
    Ok(out)
}

/// The files in `path`'s folder with this extension (empty: all), by name.
fn beside(path: &Path, extension: &str) -> Vec<PathBuf> {
    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| (extension.is_empty() || has_extension(p, extension)) && p.is_file())
        .collect();
    files.sort();
    files
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

/// The name alone: some sheets hold the path of the PC that made them.
fn file_name(listed: &str) -> &str {
    listed.rsplit(['\\', '/']).next().unwrap_or(listed)
}

fn same_file(listed: &str, path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().to_lowercase() == file_name(listed).to_lowercase())
}

/// The sheet's text: UTF-8, or else a Windows code page's.
fn read(sheet: &Path) -> Result<String> {
    let io = |e| Error::Io(sheet.to_owned(), e);
    if fs::metadata(sheet).map_err(io)?.len() > LONGEST {
        return Err(Error::BadCue);
    }
    let bytes = fs::read(sheet).map_err(io)?;
    Ok(String::from_utf8(bytes)
        .unwrap_or_else(|e| e.into_bytes().iter().map(|&b| char::from(b)).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    const ONE: &str =
        "FILE \"Game.bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\n    INDEX 01 00:00:00\r\n";

    #[test]
    fn sheets_are_read_as_burners_write_them() {
        let t = parse(
            "\u{feff}REM GENRE Rally\nPERFORMER \"x\"\nfile Game disc.bin binary\n track 01 mode1/2352\n\
             index 00 00:00:00\n index 01 00:02:10\n FILE \"C:\\My discs\\t2.bin\" BINARY\n\
             TRACK 02 AUDIO\n INDEX 00 00:00:00\n INDEX 01 00:02:00\n",
        )
        .unwrap();
        assert_eq!(t.len(), 2);
        assert_eq!(
            (t[0].file.as_str(), t[0].audio, t[0].start),
            ("Game disc.bin", false, 160)
        );
        assert_eq!(
            (t[1].file.as_str(), t[1].audio, t[1].start),
            ("C:\\My discs\\t2.bin", true, 150)
        );
        for bad in [
            "TRACK 01 AUDIO",
            "FILE \"a\" BINARY\nINDEX 01 00:00:00",
            "FILE \"a\" BINARY\nTRACK 01 MODE1/2352\nINDEX 01 00:99:00",
        ] {
            assert!(matches!(parse(bad), Err(Error::BadCue)), "{bad}");
        }
    }

    #[test]
    fn either_file_of_the_pair_finds_the_other() {
        let dir = Folder::new("d'Ação José");
        let (bin, cue) = (
            dir.write("Game.BIN", b"x"),
            dir.write("Game.cue", ONE.as_bytes()),
        );
        for chosen in [&bin, &cue] {
            let m = resolve(chosen).unwrap();
            assert_eq!(
                (m.data, m.cue, m.audio),
                (bin.clone(), Some(cue.clone()), Some(vec![]))
            );
        }
    }

    #[test]
    fn a_pair_is_found_under_other_names() {
        // The sheet has another name; another disc's lies there too.
        let dir = Folder::new("names");
        let bin = dir.write("Game.bin", b"x");
        dir.write("a.cue", ONE.replace("Game", "Other").as_bytes());
        let cue = dir.write("z.cue", ONE.as_bytes());
        assert_eq!(resolve(&bin).unwrap().cue, Some(cue));
        // Both renamed, the sheet still naming the old file.
        let dir = Folder::new("renamed");
        let bin = dir.write("Rally.bin", b"x");
        let cue = dir.write("Rally.cue", ONE.as_bytes());
        assert_eq!(resolve(&cue).unwrap().data, bin);
        // From the BIN that sheet can't be told from another disc's.
        assert_eq!(resolve(&bin).unwrap().cue, None);
    }

    #[test]
    fn a_music_track_chosen_leads_to_the_data_track() {
        let dir = Folder::new("tracks");
        let data = dir.write("t1.bin", b"x");
        let music = dir.write("t2.bin", &[7; 152 * RAW]);
        dir.write(
            "disc.cue",
            b"FILE \"t1.bin\" BINARY\nTRACK 01 MODE1/2352\nINDEX 01 00:00:00\n\
              FILE \"t2.bin\" BINARY\nTRACK 02 AUDIO\nINDEX 01 00:02:00\n",
        );
        let m = resolve(&music).unwrap();
        let audio = Audio {
            number: 2,
            file: music,
            offset: 150 * RAW as u64,
            length: 2 * RAW as u64,
        };
        assert_eq!((m.data, m.audio), (data, Some(vec![audio])));
    }

    #[test]
    fn tracks_in_one_file_end_where_the_next_begins() {
        let dir = Folder::new("one file");
        // Ten data sectors of 2048 bytes, then three and two of music.
        dir.write("d.bin", &vec![0; 10 * 2048 + 5 * RAW]);
        let sheet = "FILE \"d.bin\" BINARY\nTRACK 01 MODE1/2048\nINDEX 01 00:00:00\n\
            TRACK 02 AUDIO\nINDEX 01 00:00:10\nTRACK 03 AUDIO\nINDEX 01 00:00:13\n";
        let cue = dir.write("d.cue", sheet.as_bytes());
        let raw = RAW as u64;
        let places = |cue| {
            let audio = resolve(cue).unwrap().audio.unwrap();
            let place = |a: Audio| (a.number, a.offset, a.length);
            audio.into_iter().map(place).collect::<Vec<_>>()
        };
        assert_eq!(
            places(&cue),
            [(2, 20480, 3 * raw), (3, 20480 + 3 * raw, 2 * raw)]
        );
        // The image was cut short, or the sheet goes backwards.
        for (old, new) in [("00:00:13", "00:09:00"), ("00:00:13", "00:00:02")] {
            let bad = dir.write("bad.cue", sheet.replace(old, new).as_bytes());
            assert!(resolve(&bad).is_err(), "{new}");
        }
        let bad = dir.write("mp3.cue", sheet.replace("BINARY", "MP3").as_bytes());
        assert!(matches!(resolve(&bad), Err(Error::MusicFormat(n)) if n == "d.bin"));
    }

    #[test]
    fn a_missing_file_is_named() {
        let dir = Folder::new("missing");
        let cue = dir.write("a.cue", ONE.as_bytes());
        assert!(matches!(resolve(&cue), Err(Error::MissingBin(n)) if n == "Game.bin"));
        // In a Windows code page.
        let cue = dir.write(
            "b.cue",
            b"FILE \"A\xe7\xe3o.bin\" BINARY\nTRACK 01 MODE1/2352\nINDEX 01 00:00:00",
        );
        assert!(matches!(resolve(&cue), Err(Error::MissingBin(n)) if n == "Ação.bin"));
        let audio = dir.write(
            "c.cue",
            b"FILE \"a.bin\" BINARY\nTRACK 01 AUDIO\nINDEX 01 00:00:00",
        );
        assert!(matches!(resolve(&audio), Err(Error::BadCue)));
    }
}
