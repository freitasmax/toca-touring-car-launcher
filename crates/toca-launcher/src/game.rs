//! The installed game: where its parts are, and running it.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use rea_launcher_win32::process::find_running;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_F4, VK_MENU};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// Tells the engine where the music, the films and its settings are.
const FOLDER_VARIABLE: &str = "TOCA_DADOS";
const ARGUMENTS: &str = r#""." "..\disc" 0"#;

pub struct Game {
    /// The folder the launcher was installed in, with everything else.
    pub folder: PathBuf,
}

impl Game {
    fn runtime(&self) -> PathBuf {
        self.folder.join("game")
    }

    pub fn program(&self) -> PathBuf {
        self.runtime().join("TOURCARS.EXE")
    }

    pub fn settings(&self) -> PathBuf {
        self.folder.join("tocafix.ini")
    }

    /// What the game itself saves, the keys among it.
    pub fn config(&self) -> PathBuf {
        self.runtime().join("TOURCARS.CFG")
    }

    pub fn title_screen(&self) -> PathBuf {
        self.runtime().join("FE/IMAGES/TITLE.BMP")
    }

    pub fn pads_library(&self) -> PathBuf {
        self.runtime().join("SDL3.dll")
    }

    pub fn licences(&self) -> PathBuf {
        self.folder.join("licencas")
    }

    /// The program and what makes it run on today's Windows.
    pub fn is_complete(&self) -> bool {
        self.program().is_file()
            && self.runtime().join("ddraw.dll").is_file()
            && self.folder.join("disc").is_dir()
    }

    pub fn is_running(&self) -> bool {
        !find_running(&self.program()).is_empty()
    }

    /// The game reads its command line letter by letter: these quotes, and
    /// no others, or it asks for its old Setup.exe and leaves.
    fn command(&self) -> Command {
        let mut command = Command::new(self.program());
        command
            .raw_arg(ARGUMENTS)
            .current_dir(self.runtime())
            .env(FOLDER_VARIABLE, &self.folder);
        command
    }

    /// Runs the game until the player leaves it.
    pub fn play(&self) -> Result<(), String> {
        let mut running = self.command().spawn().map_err(|e| e.to_string())?;
        while is_alive(&mut running) {
            std::thread::sleep(Duration::from_millis(50));
            if leaving(running.id()) {
                close(&mut running);
            }
        }
        Ok(())
    }
}

/// Alt+F4 with the game in front.
fn leaving(pid: u32) -> bool {
    // SAFETY: plain queries.
    unsafe {
        let down = |key: u16| GetAsyncKeyState(key.into()) < 0;
        if !down(VK_MENU) || !down(VK_F4) {
            return false;
        }
        let mut owner = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut owner);
        owner == pid
    }
}

fn is_alive(running: &mut Child) -> bool {
    matches!(running.try_wait(), Ok(None))
}

/// The game leaves by itself on Alt+F4; one that hangs is ended.
fn close(running: &mut Child) {
    let asked = Instant::now();
    while is_alive(running) {
        if asked.elapsed() > Duration::from_secs(2) {
            let _ = running.kill();
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Opens a folder in Explorer.
pub fn show_folder(folder: &Path) {
    let _ = Command::new("explorer.exe").arg(folder).spawn();
}
