//! Installs TOCA Touring Car Championship from the player's own CD image.

pub mod edition;
pub mod films;
pub mod install;
pub mod system;
pub mod text;
pub mod uninstall;
pub mod update;
pub mod win32;
pub mod window;

use std::fmt::Write;

/// What the shortcuts start.
pub const PROGRAM: &str = "Jogar TOCA.exe";
/// The installer, left with the game to uninstall it.
pub const SETUP: &str = "TOCASetup.exe";

/// What is installed with the game: names in its folder, and their bytes.
pub type Payload = [(&'static str, &'static [u8])];

pub static PAYLOAD: &Payload = include!(concat!(env!("OUT_DIR"), "/payload.rs"));

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, b| {
        let _ = write!(text, "{b:02x}");
        text
    })
}
