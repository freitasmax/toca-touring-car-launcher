//! The discs the installer knows, and what of them is the game.

use std::path::Path;

use disc_image::{Disc, Entry};

use crate::hex;
use crate::install::Failure;

const PROGRAM: &str = "TOURCARS.EXE";

/// A disc whose files were checked.
#[derive(Debug, PartialEq, Eq)]
pub struct Edition {
    /// For the player, in Portuguese and English.
    pub about: (&'static str, &'static str),
    /// The SHA-256 of the disc's `TOURCARS.EXE`.
    pub program: &'static str,
    /// `install::Digest` of the game's files: tells a damaged image.
    pub digest: &'static str,
    /// The music tracks on the disc.
    pub music: usize,
}

pub static EDITIONS: [Edition; 1] = [Edition {
    about: ("Edição de 1997, versão 1.0", "1997 edition, version 1.0"),
    program: "785014f131fe23e6b880a70be6a9b0f955a84c314a56bfa1591e95968fd722bd",
    digest: "b4158379d3f50ad4fcc05384faa00c98d27f4254f659c236afafccb3e00b0bc6",
    music: 5,
}];

/// The game itself. The rest of the disc is the 1997 installer, DirectX,
/// drivers and help pages.
const FILES: [&str; 2] = [PROGRAM, "MSS32.DLL"];
/// What the game looks for on the hard disk and on the CD.
const BOTH: [&str; 2] = ["DATA", "FE"];
/// What it looks for on the CD only.
const DISC_ONLY: [&str; 2] = ["SPEECH", "VIDEO"];

/// Room for the converted films, the engine and the saved games.
const EXTRAS: u64 = 64 << 20;

/// A file or folder of the game.
#[derive(Debug, Clone)]
pub struct Part {
    /// From the disc's root.
    pub path: String,
    pub entry: Entry,
    /// Whether the game's own folder holds it too.
    pub in_game: bool,
}

/// A known disc in the player's image.
#[derive(Debug)]
pub struct Found {
    pub disc: Disc,
    pub edition: &'static Edition,
    pub parts: Vec<Part>,
}

impl Found {
    /// The bytes read from the image.
    pub fn bytes(&self) -> u64 {
        let files: u64 = self.parts.iter().map(|p| p.entry.size).sum();
        files + self.music().iter().map(|a| a.length).sum::<u64>()
    }

    /// The disk space the installed game takes.
    pub fn room(&self) -> u64 {
        let twice = self.parts.iter().filter(|p| p.in_game);
        self.bytes() + twice.map(|p| p.entry.size).sum::<u64>() + EXTRAS
    }

    /// The disc's films, as paths from its root.
    pub fn films(&self) -> Vec<String> {
        let film = |path: &str| {
            let path = path.to_ascii_uppercase();
            path.starts_with("VIDEO/") && path.ends_with(".AVI")
        };
        let files = self.parts.iter().filter(|p| !p.entry.folder);
        files.map(|p| p.path.clone()).filter(|p| film(p)).collect()
    }

    /// The disc's music; none when the image can't hold it (an ISO).
    pub fn music(&self) -> &[disc_image::Audio] {
        self.disc.image().media().audio.as_deref().unwrap_or(&[])
    }

    /// Whether the player must be told that music will be missing.
    pub fn lacks_music(&self) -> bool {
        self.music().len() < self.edition.music
    }
}

/// Looks for the game in the ISO, BIN or CUE the player chose.
pub fn examine(chosen: &Path) -> Result<Found, Failure> {
    examine_among(chosen, &EDITIONS)
}

pub fn examine_among(chosen: &Path, editions: &'static [Edition]) -> Result<Found, Failure> {
    let mut disc = Disc::open(chosen)?;
    let program = disc.file(PROGRAM).cloned().ok_or(Failure::NotTheGame)?;
    let sha256 = hex(&disc.copy(&program, &mut std::io::sink())?);
    let Some(edition) = editions.iter().find(|e| e.program == sha256) else {
        return Err(Failure::UnknownEdition(sha256));
    };
    let parts = disc.entries().iter().filter_map(part).collect();
    Ok(Found {
        disc,
        edition,
        parts,
    })
}

fn part(entry: &Entry) -> Option<Part> {
    let among = |names: &[&str], name: &str| names.iter().any(|n| n.eq_ignore_ascii_case(name));
    let in_game = match entry.path.split_once('/') {
        None if !entry.folder => among(&FILES, &entry.path).then_some(true)?,
        first => {
            let first = first.map_or(entry.path.as_str(), |(first, _)| first);
            let both = among(&BOTH, first);
            (both || among(&DISC_ONLY, first)).then_some(both)?
        }
    };
    Some(Part {
        path: entry.path.clone(),
        entry: entry.clone(),
        in_game,
    })
}
