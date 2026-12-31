//! Bringing an installed game up to this installer's version, without the
//! disc: only what comes with the installer is replaced. The game's own
//! files, the player's things and what isn't the installer's stay.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rea_launcher::{fsx, paths};

use crate::films::CONVERTER;
use crate::install::Failure;
use crate::uninstall::{self, LIST, installed, retry};
use crate::{Payload, SETUP};

/// The new file and the old one, while they change places.
const NEW: &str = "toca-new";
const OLD: &str = "toca-old";

/// Replaces the installer's files in `dir`. All of them or, when one can't
/// be, none. `setup` is this program.
pub fn update(dir: &Path, payload: &Payload, setup: Option<&Path>) -> Result<(), Failure> {
    let mut list = installed(dir).ok_or_else(|| Failure::NotInstalled(dir.to_owned()))?;
    let failed = |path: &Path, e| Failure::Write(path.to_owned(), e);
    let own = setup.map(|s| fs::read(s).map_err(|e| failed(s, e)));
    let own = own.transpose()?;
    let files = payload.iter().map(|&(name, bytes)| (name, bytes));
    let files = files.filter(|(name, _)| *name != CONVERTER);
    let files: Vec<_> = files
        .chain(own.as_deref().map(|bytes| (SETUP, bytes)))
        .collect();

    // Only what differs: this may be the installed copy itself, running.
    let changed: Vec<PathBuf> = files
        .iter()
        .map(|&(name, bytes)| (paths::native(dir, name), bytes))
        .filter(|(to, bytes)| fs::read(to).ok().as_deref() != Some(*bytes))
        .map(|(to, bytes)| prepare(&to, bytes).map(|()| to))
        .collect::<Result<_, _>>()
        .inspect_err(|_| clean(dir, &files, NEW))?;

    // The new names first: an uninstall finds them, whatever happens next.
    for (name, _) in &files {
        let folders = Path::new(name).ancestors().skip(1);
        let folders = folders.filter(|f| !f.as_os_str().is_empty());
        let folders = folders.map(|f| format!("{}/", f.display()).replace('\\', "/"));
        for entry in folders.chain([(*name).to_owned()]) {
            if !list.iter().any(|l| l.eq_ignore_ascii_case(&entry)) {
                list.push(entry);
            }
        }
    }
    let to = dir.join(LIST);
    let result = fsx::write_atomic(&to, uninstall::list(&list)).map_err(|e| failed(&to, e));
    let result = result.and_then(|()| swap(&changed));
    clean(dir, &files, NEW);
    result?;
    clean(dir, &files, OLD);
    Ok(())
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(ending);
    name.into()
}

/// Writes `to`'s next version beside it, and reads it back.
fn prepare(to: &Path, bytes: &[u8]) -> Result<(), Failure> {
    let new = beside(to, NEW);
    let write = || {
        fs::create_dir_all(to.parent().unwrap_or(to))?;
        fs::write(&new, bytes)?;
        fs::read(&new)
    };
    match write() {
        Ok(copy) if copy == bytes => Ok(()),
        Ok(_) => Err(Failure::BadCopy(to.to_owned())),
        Err(e) if e.kind() == io::ErrorKind::StorageFull => Err(Failure::NoSpace {
            needed: 0,
            free: None,
        }),
        Err(e) => Err(Failure::Write(to.to_owned(), e)),
    }
}

/// Puts the new files in place; when one can't be, puts the old ones back.
fn swap(files: &[PathBuf]) -> Result<(), Failure> {
    let mut done: Vec<(&PathBuf, bool)> = Vec::new();
    for to in files {
        let had = to.exists();
        let moved = if had {
            // Windows lets a file in use be read, not replaced.
            retry(|| fs::rename(to, beside(to, OLD)))
        } else {
            Ok(())
        };
        let placed = moved.and_then(|()| {
            done.push((to, had));
            retry(|| fs::rename(beside(to, NEW), to))
        });
        if let Err(e) = placed {
            for (to, had) in done.into_iter().rev() {
                let _ = if had {
                    retry(|| fs::rename(beside(to, OLD), to))
                } else {
                    fsx::remove(to)
                };
            }
            return Err(Failure::Locked(to.clone(), e));
        }
    }
    Ok(())
}

/// Leftovers, this time's or of an update cut short.
fn clean(dir: &Path, files: &[(&str, &[u8])], ending: &str) {
    for (name, _) in files {
        let _ = fsx::remove(&beside(&paths::native(dir, name), ending));
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    use disc_image::testing::Folder;

    use super::*;

    const FILES: &Payload = &[
        ("Jogar.exe", b"new launcher"),
        (CONVERTER, b"not installed"),
        ("game/ddraw.dll", b"new engine"),
        ("licencas/new.txt", b"licence"),
    ];

    /// A game installed before, played since.
    fn game() -> (Folder, PathBuf) {
        let dir = Folder::new("toca atualização");
        for (name, bytes) in [
            ("Jogar.exe", "old launcher"),
            ("TOCASetup.exe", "old setup"),
            ("tocafix.ini", "fps=30"),
            ("mine.txt", "mine"),
        ] {
            dir.write(name, bytes.as_bytes());
        }
        fs::create_dir(dir.0.join("game")).unwrap();
        for (name, bytes) in [("ddraw.dll", "old engine"), ("TOURCARS.CFG", "records")] {
            fs::write(dir.0.join("game").join(name), bytes).unwrap();
        }
        let files = ["game/", "Jogar.exe", "TOCASetup.exe", "game/ddraw.dll"];
        dir.write(LIST, uninstall::list(&files.map(str::to_owned)).as_bytes());
        let elsewhere = Folder::new("toca setup");
        let setup = elsewhere.write("s.exe", b"new setup");
        std::mem::forget(elsewhere);
        (dir, setup)
    }

    fn all(dir: &Path) -> Vec<(String, String)> {
        let mut files = Vec::new();
        for folder in ["", "game", "licencas"] {
            for entry in fs::read_dir(dir.join(folder)).into_iter().flatten() {
                let path = entry.unwrap().path();
                if path.is_file() {
                    let name = path.strip_prefix(dir).unwrap().display().to_string();
                    files.push((name, fs::read_to_string(&path).unwrap()));
                }
            }
        }
        files.sort();
        files
    }

    fn text(dir: &Folder, name: &str) -> String {
        fs::read_to_string(dir.0.join(name)).unwrap()
    }

    #[test]
    fn only_the_installers_files_change() {
        let (dir, setup) = game();
        // From an update that was cut short.
        dir.write("Jogar.exe.toca-old", b"older");
        update(&dir.0, FILES, Some(&setup)).unwrap();
        for (name, now) in [
            ("Jogar.exe", "new launcher"),
            ("TOCASetup.exe", "new setup"),
            ("game/ddraw.dll", "new engine"),
            ("licencas/new.txt", "licence"),
            ("tocafix.ini", "fps=30"),
            ("game/TOURCARS.CFG", "records"),
            ("mine.txt", "mine"),
        ] {
            assert_eq!(text(&dir, name), now, "{name}");
        }
        // Those seven and the list: no leftover, no converter.
        assert_eq!(all(&dir.0).len(), 8, "{:?}", all(&dir.0));
        let list = installed(&dir.0).unwrap();
        for name in ["licencas/", "licencas/new.txt", "game/ddraw.dll"] {
            assert_eq!(list.iter().filter(|l| *l == name).count(), 1, "{name}");
        }
        assert!(!list.iter().any(|l| l == "mine.txt" || l == CONVERTER));

        // Again, from the installed copy: nothing to do.
        let before = all(&dir.0);
        update(&dir.0, FILES, Some(&dir.0.join(SETUP))).unwrap();
        assert_eq!(all(&dir.0), before);
        let _ = fs::remove_dir_all(setup.parent().unwrap());
    }

    #[test]
    fn a_file_in_use_leaves_the_old_version_whole() {
        let (dir, setup) = game();
        let files = |dir: &Folder| {
            let mut files = all(&dir.0);
            files.retain(|(name, _)| name != LIST);
            files
        };
        let before = files(&dir);
        let open = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(dir.0.join("game/ddraw.dll"))
            .unwrap();
        let result = update(&dir.0, FILES, Some(&setup));
        assert!(matches!(&result, Err(Failure::Locked(p, _)) if p.ends_with("ddraw.dll")));
        assert_eq!(files(&dir), before);
        drop(open);
        update(&dir.0, FILES, Some(&setup)).unwrap();
        assert_eq!(text(&dir, "game/ddraw.dll"), "new engine");
        let _ = fs::remove_dir_all(setup.parent().unwrap());
    }

    #[test]
    fn a_folder_that_isnt_the_installers_is_left_alone() {
        let dir = Folder::new("not ours");
        dir.write("Jogar.exe", b"theirs");
        let result = update(&dir.0, FILES, None);
        assert!(matches!(result, Err(Failure::NotInstalled(_))));
        assert_eq!(all(&dir.0).len(), 1);
    }
}
