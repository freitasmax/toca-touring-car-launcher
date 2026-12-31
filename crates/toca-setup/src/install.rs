//! The copy: into a folder of its own beside the target, checked, and only
//! then given the target's name. A copy that fails or is stopped leaves
//! nothing that looks like a game.

use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use rea_launcher_win32::disk::free_space;
use sha2::{Digest as _, Sha256};

use crate::edition::Found;
use crate::films::{self, CONVERTER};
use crate::uninstall::{self, LIST, restore};
use crate::{Payload, SETUP, hex};

/// The game takes these for the CD, its own folder and the CD's music.
pub const DISC: &str = "disc";
pub const GAME: &str = "game";
pub const MUSIC: &str = "music";

/// Only a folder that holds this file is the installer's to remove.
const MARKER: &str = ".toca-setup";

/// Why there is no game installed.
#[derive(Debug)]
pub enum Failure {
    /// The image can't be read.
    Image(disc_image::Error),
    /// A disc, but not this game's.
    NotTheGame,
    /// Another version, by its program's SHA-256.
    UnknownEdition(String),
    /// A known disc whose files aren't what they should be.
    DamagedImage,
    /// The game can't open its files that deep.
    TooLong(PathBuf),
    /// The game is in the target already.
    Installed,
    /// There is no game to uninstall there.
    NotInstalled(PathBuf),
    /// The game is running.
    Running,
    /// Something installed can't be deleted.
    Locked(PathBuf, io::Error),
    /// `free` is known before the copy, not when the disk fills up during it.
    NoSpace {
        needed: u64,
        free: Option<u64>,
    },
    /// The target holds files already.
    TargetInUse(PathBuf),
    /// The target can't be written.
    Write(PathBuf, io::Error),
    /// A file read back from the target differs from the disc's.
    BadCopy(PathBuf),
    Cancelled,
}

impl From<disc_image::Error> for Failure {
    fn from(e: disc_image::Error) -> Failure {
        Failure::Image(e)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Copying,
    Music,
    Checking,
    Films,
}

/// How far a step is, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub step: Step,
    pub done: u64,
    pub total: u64,
}

/// The game opens some files with `OpenFile`, which takes this many characters.
const LONGEST: usize = 127;

/// What goes in the game's folder besides the game.
#[derive(Debug, Clone, Default)]
pub struct Extras {
    pub payload: &'static Payload,
    /// This program, which also uninstalls.
    pub setup: Option<PathBuf>,
    /// Where an earlier uninstall left the player's records and settings.
    pub kept: Option<PathBuf>,
}

/// What the installed game has; without them it still runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Installed {
    pub music: bool,
    pub films: bool,
}

/// Installs the disc's game in `target`, a folder that doesn't exist yet or
/// is empty. `progress` may stop it.
pub fn install(
    found: &mut Found,
    target: &Path,
    extras: &Extras,
    progress: impl FnMut(Progress) -> ControlFlow<()>,
) -> Result<Installed, Failure> {
    let full = std::path::absolute(target).map_err(|e| write_error(target, e))?;
    if let Some(why) = problem(found, &full) {
        return Err(why);
    }
    let target = full.as_path();
    let parent = target.parent().unwrap_or(Path::new("."));
    let made: Vec<&Path> = parent.ancestors().take_while(|p| !p.exists()).collect();
    let result = install_beside(found, target, parent, extras, progress);
    if result.is_err() {
        // Only the folders made here, and only while they are empty.
        for dir in made {
            let _ = fs::remove_dir(dir);
        }
    }
    result
}

/// Why the game can't be installed in `target`, a whole path.
pub fn problem(found: &Found, target: &Path) -> Option<Failure> {
    if uninstall::installed(target).is_some() {
        return Some(Failure::Installed);
    }
    let empty = match fs::read_dir(target) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    };
    if !empty {
        return Some(Failure::TargetInUse(target.to_owned()));
    }
    let longest = found.parts.iter().map(|p| p.path.chars().count()).max();
    let deep = target.join(DISC).to_string_lossy().chars().count() + 1 + longest.unwrap_or(0);
    (deep > LONGEST).then(|| Failure::TooLong(target.to_owned()))
}

fn install_beside(
    found: &mut Found,
    target: &Path,
    parent: &Path,
    extras: &Extras,
    progress: impl FnMut(Progress) -> ControlFlow<()>,
) -> Result<Installed, Failure> {
    make_dir(parent)?;
    let needed = found.room();
    if let Some(free) = free_space(parent).filter(|&free| free < needed) {
        let free = Some(free);
        return Err(Failure::NoSpace { needed, free });
    }
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let work = target.with_file_name(format!("{name}.toca-setup"));
    if work.exists() {
        // An earlier copy that was cut short (the PC turned off).
        if !work.join(MARKER).is_file() {
            return Err(Failure::TargetInUse(work));
        }
        fs::remove_dir_all(&work).map_err(|e| write_error(&work, e))?;
    }
    fs::create_dir(&work).map_err(|e| write_error(&work, e))?;
    let result = fill(found, &work, extras, progress)
        .and_then(|done| put_in_place(&work, target).map(|()| done));
    if result.is_err() {
        let _ = fs::remove_dir_all(&work);
    }
    result
}

fn fill(
    found: &mut Found,
    work: &Path,
    extras: &Extras,
    mut progress: impl FnMut(Progress) -> ControlFlow<()>,
) -> Result<Installed, Failure> {
    let marker = work.join(MARKER);
    File::create_new(&marker).map_err(|e| write_error(&marker, e))?;
    let mut tell = |step, done, total| match progress(Progress { step, done, total }) {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(()) => Err(Failure::Cancelled),
    };
    let total = found.bytes();
    let (mut done, mut digest, mut copied) = (0, Digest::default(), Vec::new());
    tell(Step::Copying, 0, total)?;
    for part in &found.parts {
        let mut places = vec![work.join(DISC).join(&part.path)];
        if part.in_game {
            places.push(work.join(GAME).join(&part.path));
        }
        if part.entry.folder {
            places.iter().try_for_each(|to| make_dir(to))?;
            continue;
        }
        let mut hash = None;
        for to in places {
            // The second copy is read from the image again: a hard link
            // would let the game's changes reach the "CD".
            let copy = write_file(&to, |out| found.disc.copy(&part.entry, out))?;
            hash = Some(copy);
            copied.push((to, part.entry.size, copy));
        }
        digest.add(&part.path, part.entry.size, &hash.unwrap_or_default());
        done += part.entry.size;
        tell(Step::Copying, done, total)?;
    }
    if digest.finish() != found.edition.digest {
        return Err(Failure::DamagedImage);
    }

    for track in found.music() {
        let to = work
            .join(MUSIC)
            .join(format!("track{:02}.wav", track.number));
        let mut stopped = false;
        let hash = write_file(&to, |out| {
            track.write_wav(out, |bytes| {
                done += bytes;
                tell(Step::Music, done, total).map_err(|_| {
                    stopped = true;
                    disc_image::Error::Truncated
                })
            })
        });
        if stopped {
            return Err(Failure::Cancelled);
        }
        copied.push((to, track.wav_size(), hash?));
    }

    let (mut done, total) = (0, copied.iter().map(|(_, size, _)| size).sum());
    tell(Step::Checking, 0, total)?;
    for (file, size, hash) in copied {
        if sha256_file(&file).map_err(|e| write_error(&file, e))? != hash {
            return Err(Failure::BadCopy(file));
        }
        done += size;
        tell(Step::Checking, done, total)?;
    }

    for (name, bytes) in extras.payload.iter().filter(|(name, _)| *name != CONVERTER) {
        let to = work.join(name);
        make_dir(to.parent().unwrap_or(work))?;
        fs::write(&to, bytes).map_err(|e| write_error(&to, e))?;
    }
    let converter = extras.payload.iter().find(|(name, _)| *name == CONVERTER);
    let films = match converter {
        None => false,
        Some((_, converter)) => {
            let list = found.films();
            let total = list.len() as u64;
            films::convert(&mut found.disc, work, converter, &list, |done| {
                match tell(Step::Films, done as u64, total) {
                    Ok(()) => ControlFlow::Continue(()),
                    Err(_) => ControlFlow::Break(()),
                }
            })?
        }
    };
    if let Some(setup) = &extras.setup {
        let to = work.join(SETUP);
        // Not `fs::copy`: it would bring the mark of a downloaded file along.
        let bytes = fs::read(setup).map_err(|e| write_error(setup, e))?;
        fs::write(&to, bytes).map_err(|e| write_error(&to, e))?;
    }
    let mut files = Vec::new();
    list(work, "", &mut files).map_err(|e| write_error(work, e))?;
    // The player's things aren't on the list: they aren't the installer's.
    if let Some(kept) = &extras.kept {
        restore(kept, work).map_err(|e| write_error(kept, e))?;
    }
    let to = work.join(LIST);
    fs::write(&to, uninstall::list(&files)).map_err(|e| write_error(&to, e))?;
    fs::remove_file(&marker).map_err(|e| write_error(&marker, e))?;
    Ok(Installed {
        music: !found.lacks_music(),
        films,
    })
}

/// Every file and folder in `dir`, but for the marker; a folder ends in `/`.
fn list(dir: &Path, prefix: &str, files: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            files.push(format!("{name}/"));
            list(&entry.path(), &format!("{name}/"), files)?;
        } else if name != MARKER {
            files.push(name);
        }
    }
    Ok(())
}

fn write_error(path: &Path, e: io::Error) -> Failure {
    match e.kind() {
        io::ErrorKind::StorageFull => Failure::NoSpace {
            needed: 0,
            free: None,
        },
        _ => Failure::Write(path.to_owned(), e),
    }
}

fn make_dir(dir: &Path) -> Result<(), Failure> {
    fs::create_dir_all(dir).map_err(|e| write_error(dir, e))
}

fn write_file(
    to: &Path,
    fill: impl FnOnce(&mut BufWriter<File>) -> disc_image::Result<[u8; 32]>,
) -> Result<[u8; 32], Failure> {
    let failed = |e| write_error(to, e);
    if let Some(dir) = to.parent() {
        make_dir(dir)?;
    }
    let file = File::create_new(to).map_err(failed)?;
    let mut out = BufWriter::with_capacity(1 << 18, file);
    let hash = fill(&mut out).map_err(|e| match e {
        // An empty path: the writing failed, not the reading.
        disc_image::Error::Io(from, e) if from.as_os_str().is_empty() => failed(e),
        e => Failure::Image(e),
    })?;
    out.flush().map_err(failed)?;
    Ok(hash)
}

fn sha256_file(path: &Path) -> io::Result<[u8; 32]> {
    let (mut file, mut hash) = (File::open(path)?, Sha256::new());
    let mut buffer = vec![0; 1 << 18];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hash.finalize().into()),
            n => hash.update(&buffer[..n]),
        }
    }
}

fn put_in_place(work: &Path, target: &Path) -> Result<(), Failure> {
    if target.exists() {
        // Only an empty folder can be removed so.
        fs::remove_dir(target).map_err(|_| Failure::TargetInUse(target.to_owned()))?;
    }
    let mut tries = 0;
    loop {
        match fs::rename(work, target) {
            Ok(()) => return Ok(()),
            // An antivirus may still hold a fresh file.
            Err(_) if tries < 20 => tries += 1,
            Err(e) => return Err(Failure::Write(target.to_owned(), e)),
        }
        thread::sleep(Duration::from_millis(250));
    }
}

/// One SHA-256 for all the game's files: each one's path in lower case, size
/// and SHA-256, in the order of the paths.
#[derive(Default)]
pub struct Digest(Vec<String>);

impl Digest {
    pub fn add(&mut self, path: &str, size: u64, sha256: &[u8; 32]) {
        let path = path.to_lowercase();
        self.0.push(format!("{path} {size} {}\n", hex(sha256)));
    }

    pub fn finish(mut self) -> String {
        self.0.sort();
        hex(&Sha256::digest(self.0.concat()))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::edition::{Edition, examine_among};
    use crate::uninstall::{RECORDS, SETTINGS};
    use disc_image::testing::{Folder, Style, image};

    pub(crate) const FILES: [(&str, &[u8]); 7] = [
        ("TOURCARS.EXE", b"program"),
        ("MSS32.DLL", b"sound"),
        ("SETUP.EXE", b"installer"),
        ("DATA/CARS.BFP", b"cars"),
        ("FE/IMAGES/", b""),
        ("SPEECH/PC/A.WAV", b"voice"),
        ("DIRECTX/DSETUP.DLL", b"old"),
    ];

    pub(crate) fn editions(digest: Option<&str>) -> &'static [Edition] {
        let mut right = Digest::default();
        for i in [0, 1, 3, 5] {
            let (path, bytes) = FILES[i];
            right.add(path, bytes.len() as u64, &Sha256::digest(bytes).into());
        }
        let text = |s: String| -> &'static str { s.leak() };
        Box::leak(Box::new([Edition {
            about: ("Edição de teste", "Test edition"),
            program: text(hex(&Sha256::digest(b"program"))),
            digest: text(digest.map_or_else(|| right.finish(), str::to_owned)),
            music: 1,
        }]))
    }

    /// The disc as a BIN with one music track of two sectors after the data.
    pub(crate) fn disc(dir: &Folder) -> PathBuf {
        let mut bin = image(&FILES, Style::Mode1);
        let start = bin.len() / 2352;
        bin.extend([9; 2 * 2352]);
        dir.write("t.bin", &bin);
        let cue = format!(
            "FILE \"t.bin\" BINARY\nTRACK 01 MODE1/2352\nINDEX 01 00:00:00\n\
             TRACK 02 AUDIO\nINDEX 01 00:{:02}:{:02}\n",
            start / 75,
            start % 75
        );
        dir.write("t.cue", cue.as_bytes())
    }

    fn go(_: Progress) -> ControlFlow<()> {
        ControlFlow::Continue(())
    }

    #[test]
    fn the_game_its_cd_and_its_music_are_laid_out() {
        let dir = Folder::new("toca install");
        let cue = disc(&dir);
        let mut found = examine_among(&cue, editions(None)).unwrap();
        assert!(!found.lacks_music());
        let target = dir.0.join("São Paulo/TOCA");
        let mut last = None;
        install(&mut found, &target, &Extras::default(), |p| {
            assert!(p.done <= p.total);
            last = Some(p);
            go(p)
        })
        .unwrap();
        let last = last.unwrap();
        assert_eq!((last.step, last.done), (Step::Checking, last.total));
        for (path, there) in [
            ("disc/TOURCARS.EXE", true),
            ("game/TOURCARS.EXE", true),
            ("game/DATA/CARS.BFP", true),
            ("game/FE/IMAGES", true),
            ("disc/SPEECH/PC/A.WAV", true),
            ("game/SPEECH", false),
            ("disc/SETUP.EXE", false),
            ("disc/DIRECTX", false),
            (MARKER, false),
        ] {
            assert_eq!(target.join(path).exists(), there, "{path}");
        }
        let wav = fs::read(target.join("music/track02.wav")).unwrap();
        assert_eq!((wav.len(), &wav[44..46]), (44 + 2 * 2352, &[9, 9][..]));
        assert!(!target.join(films::FILMS).exists());
        // Never over what is there.
        let again = install(&mut found, &target, &Extras::default(), go);
        assert!(matches!(again, Err(Failure::Installed)));
    }

    #[test]
    fn a_copy_that_stops_or_fails_leaves_nothing() {
        let dir = Folder::new("toca stop");
        let cue = disc(&dir);
        let target = dir.0.join("new/TOCA");
        let mut found = examine_among(&cue, editions(None)).unwrap();
        // Everywhere it may be stopped, the music included.
        for stop in 0.. {
            let mut calls = 0;
            let result = install(&mut found, &target, &Extras::default(), |_| {
                calls += 1;
                match calls > stop {
                    true => ControlFlow::Break(()),
                    false => ControlFlow::Continue(()),
                }
            });
            if result.is_ok() {
                assert!(stop > 6, "{stop}");
                break;
            }
            assert!(matches!(result, Err(Failure::Cancelled)), "{result:?}");
            assert!(!dir.0.join("new").exists());
        }
        let mut damaged = examine_among(&cue, editions(Some("other"))).unwrap();
        let result = install(&mut damaged, &dir.0.join("b/TOCA"), &Extras::default(), go);
        assert!(matches!(result, Err(Failure::DamagedImage)));
        assert!(!dir.0.join("b").exists());
    }

    #[test]
    fn an_iso_installs_without_music() {
        let dir = Folder::new("toca iso");
        let iso = dir.write("t.iso", &image(&FILES, Style::Iso));
        let mut found = examine_among(&iso, editions(None)).unwrap();
        assert!(found.lacks_music());
        let target = dir.0.join("TOCA");
        install(&mut found, &target, &Extras::default(), go).unwrap();
        assert!(target.join("game/TOURCARS.EXE").is_file());
        assert!(!target.join(MUSIC).exists());
        let other = dir.write("o.iso", &image(&[("A.TXT", b"a")], Style::Iso));
        let result = examine_among(&other, editions(None));
        assert!(matches!(result, Err(Failure::NotTheGame)));
    }

    #[test]
    fn what_goes_with_the_game_is_put_beside_it() {
        let dir = Folder::new("toca payload");
        let cue = disc(&dir);
        let mut found = examine_among(&cue, editions(None)).unwrap();
        let payload: &'static Payload = &[
            ("Jogar.exe", b"play"),
            ("game/ddraw.dll", b"engine"),
            (CONVERTER, b"x"),
        ];
        let extras = Extras {
            payload,
            setup: Some(dir.write("s.exe", b"setup")),
            kept: Some(dir.0.join("kept")),
        };
        fs::create_dir(dir.0.join("kept")).unwrap();
        for name in [SETTINGS, RECORDS, "other.txt"] {
            dir.write(&format!("kept/{name}"), name.as_bytes());
        }
        let target = dir.0.join("TOCA");
        let done = install(&mut found, &target, &extras, go).unwrap();
        // This disc has no codec: no films, and no trace of the attempt.
        assert_eq!(
            done,
            Installed {
                music: true,
                films: false
            }
        );
        assert_eq!(fs::read(target.join("game/ddraw.dll")).unwrap(), b"engine");
        assert!(target.join("Jogar.exe").is_file());
        assert!(!target.join(CONVERTER).exists() && !target.join("tools").exists());
        assert_eq!(fs::read(target.join(SETUP)).unwrap(), b"setup");
        assert!(target.join(SETTINGS).is_file() && target.join("game").join(RECORDS).is_file());
        assert!(!target.join("game/other.txt").exists());
        let list = uninstall::installed(&target).unwrap();
        for (name, there) in [
            ("game/ddraw.dll", true),
            ("disc/FE/IMAGES/", true),
            (SETUP, true),
            (MARKER, false),
            (SETTINGS, false),
        ] {
            assert_eq!(list.iter().any(|f| f == name), there, "{name}");
        }
        let deep = dir.0.join("x".repeat(120));
        let result = install(&mut found, &deep, &Extras::default(), go);
        assert!(matches!(result, Err(Failure::TooLong(_))));
    }

    #[test]
    fn a_folder_that_is_not_ours_is_left_alone() {
        let dir = Folder::new("toca foreign");
        let cue = disc(&dir);
        let mut found = examine_among(&cue, editions(None)).unwrap();
        fs::create_dir(dir.0.join("TOCA.toca-setup")).unwrap();
        dir.write("TOCA.toca-setup/mine.txt", b"x");
        let result = install(&mut found, &dir.0.join("TOCA"), &Extras::default(), go);
        assert!(matches!(result, Err(Failure::TargetInUse(_))));
        assert!(dir.0.join("TOCA.toca-setup/mine.txt").is_file());
    }
}
