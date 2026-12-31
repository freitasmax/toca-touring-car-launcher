//! The opening films. They are Indeo 4, which Windows 11 can't play; the
//! engine plays them as MJPEG. Our `converter.exe` decodes them with the
//! codec on the player's own disc, used from a scratch folder and deleted.

use std::fs;
use std::io;
use std::ops::ControlFlow;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use disc_image::Disc;
use sha2::{Digest as _, Sha256};

use crate::hex;
use crate::install::{DISC, Failure};

pub const CONVERTER: &str = "converter.exe";
/// Where the engine looks for them.
pub const FILMS: &str = "video";

/// Intel's codec, on the disc. A program from an image is run only when it
/// is the known one.
const CODEC: &str = "IR41_32.AX";
const CODEC_SHA256: &str = "4ea2b76f79f453506f18a3f4d867563e5a71584806fa0331d4d5474170b050bc";
const CODEC_SIZE: u64 = 788_992;
/// It takes a second or two.
const PATIENCE: Duration = Duration::from_secs(120);
const NO_WINDOW: u32 = 0x0800_0000;

/// The disc's codec, when it has the known one.
fn codec(disc: &mut Disc) -> Option<Vec<u8>> {
    let entry = disc
        .entries()
        .iter()
        .find(|e| {
            let name = e.path.rsplit('/').next().unwrap_or(&e.path);
            !e.folder && e.size == CODEC_SIZE && name.eq_ignore_ascii_case(CODEC)
        })?
        .clone();
    let mut bytes = Vec::new();
    disc.copy(&entry, &mut bytes).ok()?;
    (hex(&Sha256::digest(&bytes)) == CODEC_SHA256).then_some(bytes)
}

/// Converts the `films` (paths in the disc's folder) already copied to
/// `work`. False: the game goes without some of them. `step` hears of each
/// one done and may stop it.
pub fn convert(
    disc: &mut Disc,
    work: &Path,
    converter: &[u8],
    films: &[String],
    mut step: impl FnMut(usize) -> ControlFlow<()>,
) -> Result<bool, Failure> {
    let Some(codec) = codec(disc) else {
        return Ok(false);
    };
    let tools = work.join("tools");
    let write = |name: &str, bytes: &[u8]| {
        let to = tools.join(name);
        fs::write(&to, bytes).map_err(|e| Failure::Write(to, e))
    };
    for dir in [&tools, &work.join(FILMS)] {
        fs::create_dir_all(dir).map_err(|e| Failure::Write(dir.clone(), e))?;
    }
    write(CONVERTER, converter)?;
    write(CODEC, &codec)?;
    let mut all = true;
    for (i, film) in films.iter().enumerate() {
        let name = film.rsplit('/').next().unwrap_or(film);
        let to = work.join(FILMS).join(name);
        let mut done = || step(i);
        match run(&tools, &work.join(DISC).join(film), &to, &mut done) {
            Ok(Some(true)) => {}
            Ok(None) => return Err(Failure::Cancelled),
            // Refused, broken or held by an antivirus: only a film is lost.
            Ok(Some(false)) | Err(_) => {
                all = false;
                let _ = fs::remove_file(&to);
            }
        }
        if step(i + 1).is_break() {
            return Err(Failure::Cancelled);
        }
    }
    remove(&tools)?;
    Ok(all)
}

/// Whether one film was converted; `None` when stopped. The paths are whole.
fn run(
    tools: &Path,
    from: &Path,
    to: &Path,
    step: &mut impl FnMut() -> ControlFlow<()>,
) -> io::Result<Option<bool>> {
    let mut command = Command::new(tools.join(CONVERTER));
    command
        .arg(tools.join(CODEC))
        .args([from, to])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, NO_WINDOW);
    let mut child = command.spawn()?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status.success()));
        }
        let stopped = step().is_break();
        if stopped || start.elapsed() > PATIENCE {
            let _ = child.kill();
            let _ = child.wait();
            return Ok((!stopped).then_some(false));
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn remove(tools: &Path) -> Result<(), Failure> {
    let mut tries = 0;
    loop {
        match fs::remove_dir_all(tools) {
            Ok(()) => return Ok(()),
            // An antivirus may still hold them.
            Err(_) if tries < 20 => tries += 1,
            Err(e) => return Err(Failure::Write(tools.to_owned(), e)),
        }
        thread::sleep(Duration::from_millis(250));
    }
}
