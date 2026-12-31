//! The files on a player's CD image: an ISO, or a BIN with its CUE sheet.
//!
//! Nothing here belongs to one game. The image is opened for reading only and
//! is never mounted; what it says (names, sizes, places) is not trusted: a
//! name that could leave the folder it is copied to is refused, and so is
//! anything that lies outside the image.

mod audio;
pub mod cue;
pub mod image;
pub mod iso;
#[doc(hidden)]
pub mod testing;

use std::fmt;
use std::io;
use std::path::PathBuf;

pub use cue::Audio;
pub use image::Image;
pub use iso::{Disc, Entry};

/// The bytes of data in a sector.
pub const SECTOR: usize = 2048;

/// Why an image can't be read. The words for the player are the installer's.
#[derive(Debug)]
pub enum Error {
    /// The file couldn't be opened or read.
    Io(PathBuf, io::Error),
    /// Neither an ISO, a BIN nor a CUE of a data disc.
    NotADisc,
    /// The CUE sheet names a file that isn't beside it.
    MissingBin(String),
    /// The CUE sheet has no data track, or makes no sense.
    BadCue,
    /// The CUE sheet's music is in a file of another kind (MP3, WAV).
    MusicFormat(String),
    /// The image ends before the disc does.
    Truncated,
    /// The disc's own tables are broken, or hold a name that isn't safe.
    Damaged(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(path, e) => write!(f, "{}: {e}", path.display()),
            Error::NotADisc => f.write_str("not an ISO, BIN or CUE image of a data disc"),
            Error::MissingBin(name) => write!(f, "the CUE sheet's {name} is missing"),
            Error::BadCue => f.write_str("the CUE sheet has no data track"),
            Error::MusicFormat(name) => write!(f, "the music in {name} is not in BIN form"),
            Error::Truncated => f.write_str("the image ends before the disc does"),
            Error::Damaged(what) => write!(f, "damaged disc: {what}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
