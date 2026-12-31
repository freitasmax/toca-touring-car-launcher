//! Taking an installed game away: only what the installer and the game put
//! there. The player's own files stay, and the records, championships and
//! settings unless the player says otherwise.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::thread;
use std::time::Duration;

use rea_launcher::{fsx, paths};

use crate::install::{Failure, GAME};
use crate::window::TITLE;

/// The list of what was installed, in the game's folder.
pub const LIST: &str = "installed.txt";
const FIRST_LINE: &str = "Installed by TOCASetup; uninstalling removes these files.";

/// The engine's settings, in the game's folder.
pub const SETTINGS: &str = "tocafix.ini";
/// The game's records and options; `SETTINGS` says whether the controller
/// is already set up in it, so the two go together.
pub const RECORDS: &str = "TOURCARS.CFG";
/// Written while playing, of no use to the player.
const LOG: &str = "tocafix.log";

/// Where things outside the game's folder are.
#[derive(Debug, Clone)]
pub struct Places {
    /// The system's disk, where a game goes unless the player says otherwise.
    pub disk: PathBuf,
    /// The player's things while no game is installed.
    pub kept: PathBuf,
}

/// Whether the game itself writes a file of this name: its records and
/// options, and the championships (`saves.dat`, `savgam01.svt`, `.svr`).
fn is_saved(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let championship =
        name.starts_with("savgam") && (name.ends_with(".svt") || name.ends_with(".svr"));
    name.eq_ignore_ascii_case(RECORDS) || name == "saves.dat" || championship
}

/// The player's files in `dir`, by name.
fn saved_in(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| is_saved(name))
        .collect()
}

/// The list's text; a folder ends in `/`, for the disc has empty ones.
pub fn list(files: &[String]) -> String {
    format!("{FIRST_LINE}\n{}\n", files.join("\n"))
}

/// The files and folders installed in `dir`; `None` when it isn't the installer's.
pub fn installed(dir: &Path) -> Option<Vec<String>> {
    let text = fs::read_to_string(dir.join(LIST)).ok()?;
    let mut lines = text.lines();
    if lines.next() != Some(FIRST_LINE) {
        return None;
    }
    let files: Vec<String> = lines.map(str::to_owned).collect();
    // Never a way out of the folder.
    let inside = |f: &String| {
        !f.is_empty()
            && Path::new(f)
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
    };
    files.iter().all(inside).then_some(files)
}

/// Puts what an earlier uninstall kept in the new game's folder.
pub fn restore(kept: &Path, dir: &Path) -> io::Result<()> {
    for name in saved_in(kept) {
        fs::copy(kept.join(&name), dir.join(GAME).join(&name))?;
    }
    if kept.join(SETTINGS).is_file() {
        fs::copy(kept.join(SETTINGS), dir.join(SETTINGS))?;
    }
    Ok(())
}

/// Copies the player's things to `kept`, in the place of older ones.
fn rescue(dir: &Path, kept: &Path) -> io::Result<()> {
    let game = dir.join(GAME);
    let saved = saved_in(&game);
    if saved.is_empty() && !saved_in(kept).is_empty() {
        // Never played: the ones kept before are the player's last.
        return Ok(());
    }
    let settings = dir.join(SETTINGS);
    let mut files: Vec<_> = saved.iter().map(|name| game.join(name)).collect();
    files.extend(settings.is_file().then_some(settings));
    if files.is_empty() {
        return Ok(());
    }
    fs::create_dir_all(kept)?;
    for from in &files {
        let bytes = fs::read(from)?;
        let to = kept.join(from.file_name().unwrap_or_default());
        fsx::write_atomic(&to, &bytes)?;
        if fs::read(&to)? != bytes {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    // A championship erased since then doesn't come back.
    for name in saved_in(kept) {
        if !saved.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
            fs::remove_file(kept.join(name))?;
        }
    }
    Ok(())
}

/// Removes the game in `dir`. True when nothing is left; false when files
/// that aren't the installer's stay there.
pub fn remove(dir: &Path, keep: bool, places: &Places) -> Result<bool, Failure> {
    let files = installed(dir).ok_or_else(|| Failure::NotInstalled(dir.to_owned()))?;
    // The player's things first: nothing is gone before they are safe.
    if keep {
        rescue(dir, &places.kept).map_err(|e| Failure::Write(places.kept.clone(), e))?;
    }
    let delete = |path: PathBuf| delete(&path).map_err(|e| Failure::Locked(path, e));
    let mut folders = BTreeSet::new();
    for file in &files {
        let folder = file.ends_with('/');
        if !folder {
            delete(paths::native(dir, file))?;
        }
        folders.extend(
            Path::new(file)
                .ancestors()
                .skip(usize::from(!folder))
                .filter(|f| !f.as_os_str().is_empty())
                .map(Path::to_owned),
        );
    }
    let game = dir.join(GAME);
    for name in saved_in(&game) {
        delete(game.join(name))?;
    }
    for name in [SETTINGS, LOG] {
        delete(dir.join(name))?;
    }
    // The deepest come last in order; one with other files in it stays.
    for folder in folders.iter().rev() {
        let _ = remove_folder(&dir.join(folder));
    }
    if !keep {
        for name in saved_in(&places.kept) {
            delete(places.kept.join(name))?;
        }
        delete(places.kept.join(SETTINGS))?;
        let _ = fs::remove_dir(&places.kept);
    }
    // Last, so that a removal cut short can be done again.
    delete(dir.join(LIST))?;
    // Something of the player's may be in it, or a window open on it.
    let gone = remove_folder(dir);
    let usual = |games| dir == places.disk.join(games).join(TITLE);
    if matches!(gone, Ok(true))
        && ["Jogos", "Games"].into_iter().any(usual)
        && let Some(games) = dir.parent()
    {
        // The installer's own "Jogos" or "Games", once it is empty.
        let _ = fs::remove_dir(games);
    }
    Ok(!matches!(gone, Ok(false)))
}

fn delete(path: &Path) -> io::Result<()> {
    retry(|| match fsx::remove(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    })
}

/// Removes a folder; false when there is something in it.
fn remove_folder(path: &Path) -> io::Result<bool> {
    retry(|| match fs::remove_dir(path) {
        Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => Ok(false),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
        result => result.map(|()| true),
    })
}

/// A program that has just ended, or an antivirus, may hold a file a little
/// longer.
pub(crate) fn retry<T>(mut act: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut tries = 0;
    loop {
        match act() {
            Err(_) if tries < 20 => tries += 1,
            result => return result,
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use disc_image::testing::Folder;

    use super::*;

    fn places(dir: &Folder) -> Places {
        Places {
            disk: dir.0.clone(),
            kept: dir.0.join("Local/TOCA"),
        }
    }

    fn put(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut all: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }

    /// An installed game that was played, and its folder.
    fn played(dir: &Folder) -> PathBuf {
        let game = dir.0.join("Games").join(TITLE);
        let files = ["game/TOURCARS.EXE", "game/DATA/A.BFP", "disc/FE/EMPTY/"];
        for file in files {
            let path = paths::native(&game, file);
            match file.ends_with('/') {
                true => fs::create_dir_all(path).unwrap(),
                false => put(&path, b"game"),
            }
        }
        put(&game.join(LIST), list(&files.map(str::to_owned)).as_bytes());
        for (name, bytes) in [
            ("game/tourcars.cfg", "records"),
            ("game/saves.dat", "index"),
            ("game/savgam01.svt", "season"),
            ("tocafix.ini", "fps=30"),
            ("tocafix.log", "log"),
        ] {
            put(&paths::native(&game, name), bytes.as_bytes());
        }
        game
    }

    #[test]
    fn the_players_things_are_kept_and_come_back() {
        let dir = Folder::new("toca keep");
        let (game, places) = (played(&dir), places(&dir));
        put(&places.kept.join("savgam02.svr"), b"erased since");
        assert!(remove(&game, true, &places).unwrap());
        assert!(!dir.0.join("Games").exists());
        let kept = ["saves.dat", "savgam01.svt", "tocafix.ini", "tourcars.cfg"];
        assert_eq!(files(&places.kept), kept);
        let again = dir.0.join("Again");
        fs::create_dir_all(again.join(GAME)).unwrap();
        restore(&places.kept, &again).unwrap();
        assert_eq!(fs::read(again.join("tocafix.ini")).unwrap(), b"fps=30");
        assert_eq!(files(&again.join(GAME)), [kept[0], kept[1], kept[3]]);
        // Uninstalled without being played, it doesn't replace them.
        fs::remove_dir_all(again.join(GAME)).unwrap();
        put(&again.join("tocafix.ini"), b"new");
        rescue(&again, &places.kept).unwrap();
        assert_eq!(
            fs::read(places.kept.join("tocafix.ini")).unwrap(),
            b"fps=30"
        );
    }

    #[test]
    fn everything_of_the_games_goes_when_asked_and_nothing_else() {
        let dir = Folder::new("toca all");
        let (game, places) = (played(&dir), places(&dir));
        put(&places.kept.join(RECORDS), b"older");
        put(&places.kept.join("mine.txt"), b"mine");
        put(&game.join("game/DATA/photo.jpg"), b"mine");
        assert!(!remove(&game, false, &places).unwrap());
        assert_eq!(files(&game), ["game"]);
        assert_eq!(files(&game.join("game")), ["DATA"]);
        assert_eq!(files(&game.join("game/DATA")), ["photo.jpg"]);
        assert_eq!(files(&places.kept), ["mine.txt"]);
    }

    /// An empty folder of the player's isn't the installer's to remove.
    #[test]
    fn a_folder_the_player_chose_stays() {
        let dir = Folder::new("toca chosen");
        let game = played(&dir);
        let chosen = dir.0.join("Mine").join(TITLE);
        fs::create_dir(dir.0.join("Mine")).unwrap();
        fs::rename(game, &chosen).unwrap();
        assert!(remove(&chosen, false, &places(&dir)).unwrap());
        assert!(dir.0.join("Mine").exists() && !chosen.exists());
    }

    #[test]
    fn a_folder_that_isnt_the_installers_is_left_alone() {
        let dir = Folder::new("toca not ours");
        let (game, places) = (dir.0.join("Game"), places(&dir));
        put(&game.join("a.txt"), b"mine");
        put(&dir.0.join("b.txt"), b"mine");
        for text in [
            None,
            Some("a.txt\n".to_owned()),
            Some(list(&["../b.txt".to_owned()])),
            Some(list(&["C:/b.txt".to_owned()])),
        ] {
            if let Some(text) = text {
                put(&game.join(LIST), text.as_bytes());
            }
            let result = remove(&game, false, &places);
            assert!(matches!(result, Err(Failure::NotInstalled(_))));
        }
        assert!(game.join("a.txt").exists() && dir.0.join("b.txt").exists());
    }
}
