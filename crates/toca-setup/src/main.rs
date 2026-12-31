//! `TOCASetup`: the window, or with `--media` the same work from the command
//! line. Windows starts it with `--uninstall` from the game's folder.
#![windows_subsystem = "windows"]

mod ui;

use std::env;
use std::fs;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use rea_launcher::paths;
use toca_from_disc::edition::examine;
use toca_from_disc::install::{Extras, Failure, Step, install};
use toca_from_disc::system::Windows;
use toca_from_disc::text::{Lang, failure, megabytes};
use toca_from_disc::update::update;
use toca_from_disc::window::System;
use toca_from_disc::{PAYLOAD, SETUP};

const USAGE: &str = "\
TOCASetup [--lang <pt|en>] [--media <CUE, BIN or ISO> [--to <folder>]]
TOCASetup --update <folder> [--lang <pt|en>]
TOCASetup --uninstall [--lang <pt|en>]

Without --media it opens its window.

  --media  the image of your TOCA disc (only read)
  --to     install the game in this folder; without it the disc is only checked.
           No shortcut is made, and Windows' list of apps doesn't show it
  --update  replaces the installer's files in the game installed in this folder
  --uninstall  asks whether to remove the game installed in this program's folder
  --lang   the language of the messages (Windows' own unless given)";

struct Args {
    /// None: the window.
    media: Option<PathBuf>,
    to: Option<PathBuf>,
    lang: Option<Lang>,
    update: Option<PathBuf>,
    uninstall: bool,
    /// The game's folder, from the uninstaller that is in it: it can't
    /// delete itself, so a copy elsewhere does the work.
    from: Option<PathBuf>,
}

fn parse() -> Result<Args, String> {
    let (mut media, mut to, mut lang) = (None, None, None);
    let (mut uninstall, mut from, mut update) = (false, None, None);
    let mut args = env::args_os().skip(1);
    while let Some(flag) = args.next() {
        let flag = flag.to_string_lossy().into_owned();
        if flag == "--uninstall" {
            uninstall = true;
            continue;
        }
        let value = args.next().ok_or(format!("{flag}: a value is missing"));
        match flag.as_str() {
            "--media" => media = Some(PathBuf::from(value?)),
            "--from" => from = Some(PathBuf::from(value?)),
            "--update" => update = Some(PathBuf::from(value?)),
            "--to" => to = Some(PathBuf::from(value?)),
            "--lang" => {
                let value = value?.to_string_lossy().into_owned();
                let known = Lang::from_key(&value);
                lang = Some(known.ok_or(format!("--lang: {value} is not pt or en"))?);
            }
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    if media.is_none() && to.is_some() {
        return Err("--media is missing".to_owned());
    }
    Ok(Args {
        media,
        to,
        lang,
        update,
        uninstall,
        from,
    })
}

fn system_language() -> Lang {
    Lang::from_windows(toca_from_disc::win32::ui_language())
}

fn tell(text: &str) {
    use rea_launcher_win32::dialog::{Icon, message};
    message(toca_from_disc::window::TITLE, text, Icon::Error);
}

fn window(lang: Lang, uninstall: Option<PathBuf>) -> ExitCode {
    let Err(e) = ui::run(lang, uninstall) else {
        return ExitCode::SUCCESS;
    };
    let text = lang.pick(
        "Não foi possível abrir a janela do instalador. Atualize o driver da placa de vídeo e tente de novo.",
        "The installer's window can't be opened. Update your graphics driver and try again.",
    );
    tell(&format!("{text}\n({e})"));
    ExitCode::FAILURE
}

/// Starts the uninstaller again from the temporary folder, to remove the
/// folder this one is in.
fn uninstall_from_a_copy(lang: Lang) -> ExitCode {
    let start = || {
        let own = env::current_exe()?;
        let game = own.parent().unwrap_or(&own).to_owned();
        let folder = env::temp_dir().join("TOCASetup");
        fs::create_dir_all(&folder)?;
        let copy = folder.join(SETUP);
        fs::write(&copy, fs::read(&own)?)?;
        Command::new(copy)
            .args(["--uninstall", "--lang", lang.key(), "--from"])
            .arg(game)
            .current_dir(&folder)
            .spawn()
    };
    match start() {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            let text = lang.pick(
                "Não foi possível abrir o desinstalador. Tente de novo.",
                "The uninstaller can't be opened. Try again.",
            );
            tell(&format!("{text}\n({e})"));
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    if env::args_os().len() > 1 {
        rea_launcher_win32::console::attach_parent();
    }
    let args = match parse() {
        Ok(args) => args,
        Err(_) if env::args().nth(1).as_deref() == Some("--help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("{e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let lang = args.lang.unwrap_or_else(system_language);
    if args.uninstall {
        let Some(dir) = args.from else {
            return uninstall_from_a_copy(lang);
        };
        return window(lang, Some(dir));
    }
    let fail = |e| {
        eprintln!("{}", failure(lang, &e));
        ExitCode::FAILURE
    };
    if let Some(dir) = args.update {
        let running = Windows::new().running(&dir);
        let result = match (running, std::path::absolute(&dir)) {
            (true, _) => Err(Failure::Running),
            (false, Err(e)) => Err(Failure::Write(dir, e)),
            (false, Ok(dir)) => update(&dir, PAYLOAD, env::current_exe().ok().as_deref()),
        };
        return match result {
            Ok(()) => {
                println!("{}", lang.pick("Atualizado.", "Updated."));
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        };
    }
    let Some(media) = args.media else {
        return window(lang, None);
    };
    let mut found = match examine(&media) {
        Ok(found) => found,
        Err(e) => return fail(e),
    };
    let size = megabytes(found.bytes());
    println!(
        "{}: {}, {size}",
        lang.pick("Jogo encontrado", "Game found"),
        lang.pick(found.edition.about.0, found.edition.about.1)
    );
    println!(
        "{}: {}",
        lang.pick("Lido de", "Read from"),
        found.disc.image().path().display()
    );
    println!("{}: {}", lang.pick("Músicas", "Songs"), found.music().len());
    let Some(to) = args.to else {
        return ExitCode::SUCCESS;
    };
    let to = match env::current_dir()
        .map_err(|e| e.to_string())
        .and_then(|cwd| paths::resolve(&to, &cwd))
    {
        Ok(to) => to,
        Err(e) => {
            eprintln!("--to: {e}");
            return ExitCode::from(2);
        }
    };
    let mut shown = None;
    let extras = Extras {
        payload: PAYLOAD,
        setup: env::current_exe().ok(),
        kept: None,
    };
    let result = install(&mut found, &to, &extras, |p| {
        let tenth = p.done * 10 / p.total.max(1);
        if shown != Some((p.step, tenth)) {
            shown = Some((p.step, tenth));
            let step = match p.step {
                Step::Copying => lang.pick("Copiando", "Copying"),
                Step::Music => lang.pick("Músicas", "Music"),
                Step::Checking => lang.pick("Conferindo", "Checking"),
                Step::Films => lang.pick("Vídeos", "Videos"),
            };
            println!("{step}: {}%", tenth * 10);
        }
        ControlFlow::Continue(())
    });
    match result {
        Ok(_) => {
            println!("{} {}", lang.pick("Pronto:", "Done:"), to.display());
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}
