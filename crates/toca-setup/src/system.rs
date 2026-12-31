//! What an installed game leaves in Windows: its line in the list of apps
//! and its shortcuts.

use std::path::{Path, PathBuf};
use std::process::Command;

use rea_launcher::identify::{hex, sha256};
use rea_launcher_win32::process;
use rea_launcher_win32::reg::{Data, Hive, Value, When, delete_tree, write_verified};
use toca_window::lang::Lang;

use crate::install::GAME;
use crate::uninstall::installed;
use crate::window::{System, TITLE};
use crate::{PROGRAM, SETUP, win32};

/// Windows, or for the tests folders and a key of their own.
pub struct Windows {
    pub desktop: Option<PathBuf>,
    pub start_menu: Option<PathBuf>,
    /// Before every key; nothing in real use.
    pub keys: String,
}

impl Windows {
    pub fn new() -> Windows {
        Windows {
            desktop: win32::desktop(),
            start_menu: win32::start_menu(),
            keys: String::new(),
        }
    }

    /// One line per folder: two installs never share it.
    fn app_key(&self, dir: &Path) -> String {
        let folder = dir.to_string_lossy().to_lowercase();
        let id = &hex(&sha256(folder.as_bytes()))[..8];
        format!(
            r"{}Software\Microsoft\Windows\CurrentVersion\Uninstall\{TITLE} {id}",
            self.keys
        )
    }
}

impl Default for Windows {
    fn default() -> Windows {
        Windows::new()
    }
}

/// The shortcuts in `folder` under the game's name.
fn shortcuts(folder: &Path) -> impl Iterator<Item = PathBuf> {
    (1..10).map(move |n| {
        folder.join(match n {
            1 => format!("{TITLE}.lnk"),
            n => format!("{TITLE} ({n}).lnk"),
        })
    })
}

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

fn starts(shortcut: &Path, program: &Path) -> bool {
    win32::shortcut_target(shortcut).is_some_and(|target| same(&target, program))
}

fn put_shortcut(folder: Option<&PathBuf>, program: &Path) -> Result<(), String> {
    let folder = folder.ok_or("Windows has no such folder")?;
    // Another install's shortcut stays as it is.
    let at = shortcuts(folder)
        .find(|at| !at.exists() || starts(at, program))
        .ok_or("no free name")?;
    win32::write_shortcut(&at, program, TITLE).map_err(|e| e.to_string())
}

impl System for Windows {
    fn register(&self, dir: &Path, bytes: u64, lang: Lang) -> Result<(), String> {
        let text = |name: &str, data: String| Value::new(name, Data::String(data), When::Always);
        let number = |name: &str, data| Value::new(name, Data::Dword(data), When::Always);
        let setup = dir.join(SETUP).display().to_string();
        let values = [
            text("DisplayName", TITLE.to_owned()),
            text("DisplayVersion", env!("CARGO_PKG_VERSION").to_owned()),
            text("DisplayIcon", dir.join(PROGRAM).display().to_string()),
            text("InstallLocation", dir.display().to_string()),
            text(
                "UninstallString",
                format!("\"{setup}\" --uninstall --lang {}", lang.key()),
            ),
            number("EstimatedSize", (bytes >> 10) as u32),
            number("NoModify", 1),
            number("NoRepair", 1),
        ];
        let result = write_verified(Hive::CurrentUser, &self.app_key(dir), &values);
        // Not from the tests, which have keys of their own.
        if self.keys.is_empty() {
            win32::refresh_icons();
        }
        result.map_err(|wrong| format!("{wrong:?}"))
    }

    fn shortcuts(&self, dir: &Path, desktop: bool) -> Result<(), String> {
        let program = dir.join(PROGRAM);
        let menu = put_shortcut(self.start_menu.as_ref(), &program);
        if desktop {
            put_shortcut(self.desktop.as_ref(), &program)?;
        }
        menu
    }

    fn games(&self) -> Vec<PathBuf> {
        let folders = [&self.start_menu, &self.desktop].into_iter().flatten();
        let programs = folders
            .flat_map(|folder| shortcuts(folder))
            .filter_map(|at| win32::shortcut_target(&at));
        let mut games: Vec<PathBuf> = Vec::new();
        for program in programs {
            let named = program.file_name().is_some_and(|name| name == PROGRAM);
            let Some(dir) = program.parent().filter(|_| named) else {
                continue;
            };
            if !games.iter().any(|g| same(g, dir)) && installed(dir).is_some() {
                games.push(dir.to_owned());
            }
        }
        games
    }

    fn running(&self, dir: &Path) -> bool {
        [dir.join(PROGRAM), dir.join(GAME).join("TOURCARS.EXE")]
            .iter()
            .any(|program| !process::find_running(program).is_empty())
    }

    fn forget(&self, dir: &Path) {
        // Each on its own: one that fails is only a leftover.
        let _ = delete_tree(Hive::CurrentUser, &self.app_key(dir));
        let program = dir.join(PROGRAM);
        for folder in [&self.desktop, &self.start_menu].into_iter().flatten() {
            for at in shortcuts(folder).filter(|at| starts(at, &program)) {
                let _ = std::fs::remove_file(at);
            }
        }
    }

    fn play(&self, dir: &Path) -> Result<(), String> {
        Command::new(dir.join(PROGRAM))
            .current_dir(dir)
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use disc_image::testing::Folder;
    use rea_launcher_win32::reg::Key;

    use super::*;

    /// Removes the test's keys even when it fails.
    struct Keys(String);

    impl Drop for Keys {
        fn drop(&mut self) {
            let _ = delete_tree(Hive::CurrentUser, self.0.trim_end_matches('\\'));
        }
    }

    fn string(key: &str, name: &str) -> Option<String> {
        let key = Key::open_read(Hive::CurrentUser, key).unwrap()?;
        key.string(name).unwrap()
    }

    #[test]
    fn what_is_put_in_windows_is_taken_out_and_no_more() {
        let dir = Folder::new("toca área de trabalho");
        let keys = Keys(format!(
            "Software\\toca-setup-test-{}\\",
            std::process::id()
        ));
        let (desktop, menu) = (dir.0.join("Desktop"), dir.0.join("Menu"));
        for folder in [&desktop, &menu] {
            std::fs::create_dir(folder).unwrap();
        }
        let windows = Windows {
            desktop: Some(desktop.clone()),
            start_menu: Some(menu.clone()),
            keys: keys.0.clone(),
        };
        let (one, two) = (dir.0.join("One Ação"), dir.0.join("Two"));
        // Done twice, it is still one.
        for (game, on_desktop) in [(&one, true), (&one, true), (&two, false)] {
            windows.register(game, 5 << 20, Lang::Portuguese).unwrap();
            windows.shortcuts(game, on_desktop).unwrap();
        }
        let in_menu: Vec<_> = shortcuts(&menu).take(3).collect();
        let on_desktop: Vec<_> = shortcuts(&desktop).take(2).collect();
        assert!(starts(&in_menu[0], &one.join(PROGRAM)) && starts(&in_menu[1], &two.join(PROGRAM)));
        assert!(!in_menu[2].exists() && !on_desktop[1].exists());
        assert!(starts(&on_desktop[0], &one.join(PROGRAM)));
        let command = string(&windows.app_key(&one), "UninstallString").unwrap();
        assert!(command.starts_with(&format!("\"{}\"", one.join(SETUP).display())));
        assert!(command.ends_with("--uninstall --lang pt"));

        // Only one of them still has the game.
        std::fs::create_dir(&one).unwrap();
        std::fs::write(
            one.join(crate::uninstall::LIST),
            crate::uninstall::list(&[PROGRAM.to_owned()]),
        )
        .unwrap();
        std::fs::write(one.join(PROGRAM), b"play").unwrap();
        assert_eq!(windows.games(), std::slice::from_ref(&one));

        windows.forget(&one);
        assert!(!in_menu[0].exists() && in_menu[1].exists() && !on_desktop[0].exists());
        assert_eq!(string(&windows.app_key(&one), "DisplayName"), None);
        assert!(string(&windows.app_key(&two), "DisplayName").is_some());
    }
}
