use std::fs;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use disc_image::testing::{Folder, Style, image};
use rea_launcher_ui::egui::accesskit::Role;
use rea_launcher_ui::testing::{self, Harness, Queryable};

use super::*;
use crate::PROGRAM;
use crate::install::Installed;
use crate::install::tests::{FILES as DISC, disc as cd, editions};
use crate::uninstall::SETTINGS;

const PAYLOAD: &Payload = &[(PROGRAM, b"play")];

/// A Windows that writes down what it is told.
#[derive(Default)]
struct Fake {
    calls: Mutex<Vec<String>>,
    fails: AtomicBool,
    runs: AtomicBool,
    games: Mutex<Vec<PathBuf>>,
}

impl Fake {
    fn note(&self, call: String) -> Result<(), String> {
        self.calls.lock().unwrap().push(call);
        match self.fails.load(Relaxed) {
            true => Err("no".to_owned()),
            false => Ok(()),
        }
    }

    fn calls(&self) -> Vec<String> {
        std::mem::take(&mut self.calls.lock().unwrap())
    }
}

impl System for Fake {
    fn register(&self, _: &Path, _: u64, lang: Lang) -> Result<(), String> {
        self.note(format!("register {}", lang.key()))
    }
    fn shortcuts(&self, _: &Path, desktop: bool) -> Result<(), String> {
        self.note(format!("shortcuts {desktop}"))
    }
    fn games(&self) -> Vec<PathBuf> {
        self.games.lock().unwrap().clone()
    }
    fn running(&self, _: &Path) -> bool {
        self.runs.load(Relaxed)
    }
    fn forget(&self, _: &Path) {
        let _ = self.note("forget".to_owned());
    }
    fn play(&self, _: &Path) -> Result<(), String> {
        self.note("play".to_owned())
    }
}

/// The window, and what the dialogs answer.
struct App {
    state: State,
    disc: Option<PathBuf>,
    folder: Option<PathBuf>,
    closed: bool,
    windows: Arc<Fake>,
}

type Window = Harness<'static, App>;

fn setup(dir: &Folder, windows: &Arc<Fake>) -> Setup {
    Setup {
        editions: editions(None),
        payload: PAYLOAD,
        places: Places {
            disk: dir.0.clone(),
            kept: dir.0.join("kept"),
        },
        program: Some(dir.write("s.exe", b"setup")),
        system: windows.clone(),
    }
}

fn open(dir: &Folder, lang: Lang, disc: &str) -> Window {
    let windows = Arc::new(Fake::default());
    let state = State::new(lang, setup(dir, &windows));
    show(dir, state, disc, windows)
}

fn show(dir: &Folder, state: State, disc: &str, windows: Arc<Fake>) -> Window {
    let app = App {
        state,
        windows,
        disc: Some(dir.0.join(disc)),
        folder: None,
        closed: false,
    };
    testing::harness_sized(
        &toca_window::look::PALETTE,
        &toca_window::look::METRICS,
        SIZE,
        app,
        |ui, app| {
            let mut platform = Platform {
                pick_disc: &mut |_| app.disc.clone(),
                pick_folder: &mut |_| app.folder.clone(),
            };
            app.closed |= draw(ui, &mut app.state, &mut platform);
        },
    )
}

/// An ISO, so without the music.
fn disc(dir: &Folder) {
    dir.write("disc.iso", &image(&DISC, Style::Iso));
}

/// Lets the work on the other thread end, then draws what came of it.
fn settle(ui: &mut Window) {
    let start = Instant::now();
    loop {
        ui.run();
        if !ui.state().state.busy() {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "stuck");
        thread::sleep(Duration::from_millis(5));
    }
    ui.run();
}

/// The footer's button is the last of its name.
fn press(ui: &mut Window, name: &str) {
    ui.get_all_by_role_and_label(Role::Button, name)
        .last()
        .expect("the button")
        .click();
    ui.run();
    settle(ui);
}

fn says(ui: &Window, text: &str) -> bool {
    ui.query_all_by_label_contains(text).next().is_some()
}

fn has_button(ui: &Window, name: &str) -> bool {
    ui.query_all_by_role_and_label(Role::Button, name)
        .next()
        .is_some()
}

#[test]
fn from_the_disc_to_an_installed_game() {
    for (lang, games) in [(Lang::Portuguese, "Jogos"), (Lang::English, "Games")] {
        let dir = Folder::new("window");
        cd(&dir);
        let w = words(lang);
        let mut ui = open(&dir, lang, "t.cue");
        assert!(says(&ui, w.disc) && says(&ui, w.only_read) && !has_button(&ui, w.next));
        press(&mut ui, w.choose);
        assert!(
            says(&ui, w.found)
                && says(
                    &ui,
                    lang.pick(
                        "Edição de teste, com 1 músicas",
                        "Test edition, with 1 songs"
                    )
                )
        );
        press(&mut ui, w.next);
        let target = dir.0.join(games).join(TITLE);
        assert!(says(&ui, w.folder) && says(&ui, &target.display().to_string()));
        press(&mut ui, w.install);
        assert!(says(&ui, w.done) && target.join("music/track02.wav").is_file());
        assert_eq!(
            ui.state().windows.calls(),
            [
                format!("register {}", lang.key()),
                "shortcuts true".to_owned()
            ]
        );
        assert!(!ui.state().closed);
        press(&mut ui, w.play);
        assert_eq!(ui.state().windows.calls(), ["play"]);
        assert!(ui.state().closed);
    }
}

#[test]
fn the_language_changes_everything_and_the_usual_folder() {
    let dir = Folder::new("language");
    disc(&dir);
    let mut ui = open(&dir, Lang::Portuguese, "disc.iso");
    press(&mut ui, "Escolher...");
    press(&mut ui, "Continuar sem música");
    ui.get_by_label("English").click();
    ui.run();
    assert!(says(&ui, "Where should it go?") && says(&ui, "Games"));
    assert!(!says(&ui, "Onde instalar?") && !says(&ui, "Jogos"));
    // A folder the player chose stays, whatever the language.
    ui.state_mut().folder = Some(dir.0.clone());
    ui.get_all_by_role_and_label(Role::Button, "Choose...")
        .next()
        .unwrap()
        .click();
    ui.run();
    ui.get_by_label("Português (BR)").click();
    ui.run();
    let target = ui.state().state.target.as_ref().unwrap().path.clone();
    assert_eq!(target, dir.0.join(TITLE));
}

#[test]
fn enter_goes_on() {
    let dir = Folder::new("enter");
    disc(&dir);
    let mut ui = open(&dir, Lang::English, "disc.iso");
    for page in [Page::Disc, Page::Folder, Page::Done] {
        ui.key_press(Key::Enter);
        ui.run();
        settle(&mut ui);
        assert_eq!(ui.state().state.page, page);
    }
}

#[test]
fn a_file_that_wont_do_says_why_and_another_can_be_chosen() {
    let dir = Folder::new("refused");
    disc(&dir);
    dir.write("other.iso", &image(&[("a.txt", b"x")], Style::Iso));
    dir.write(
        "edition.iso",
        &image(&[("TOURCARS.EXE", b"new")], Style::Iso),
    );
    dir.write("photo.iso", b"not a disc");
    let mut ui = open(&dir, Lang::Portuguese, "photo.iso");
    press(&mut ui, "Escolher...");
    assert!(says(&ui, "Não foi possível usar este arquivo"));
    assert!(!has_button(&ui, "Copiar detalhes"));

    ui.state_mut().disc = Some(dir.0.join("other.iso"));
    press(&mut ui, "Escolher outro arquivo");
    assert!(says(&ui, "não é o do TOCA"));

    ui.state_mut().disc = Some(dir.0.join("edition.iso"));
    press(&mut ui, "Escolher outro arquivo");
    assert!(says(&ui, "Não reconhecemos este disco") && says(&ui, "SHA-256"));
    press(&mut ui, "Copiar detalhes");
    assert!(says(&ui, "Detalhes copiados."));

    // Giving up in the dialog changes nothing.
    ui.state_mut().disc = None;
    press(&mut ui, "Escolher outro arquivo");
    assert_eq!(ui.state().state.page, Page::Refused);
    ui.state_mut().disc = Some(dir.0.join("disc.iso"));
    press(&mut ui, "Escolher outro arquivo");
    assert!(says(&ui, "Jogo encontrado"));
}

#[test]
fn a_folder_with_files_or_a_full_disk_stops_before_the_copy() {
    let dir = Folder::new("folder");
    disc(&dir);
    let used = dir.0.join("Games").join(TITLE);
    fs::create_dir_all(&used).unwrap();
    fs::write(used.join("mine.txt"), b"mine").unwrap();
    let mut ui = open(&dir, Lang::English, "disc.iso");
    press(&mut ui, "Choose...");
    press(&mut ui, "Continue without music");
    assert!(says(&ui, "already has files") && !has_button(&ui, "Install"));
    // Another folder gets one of the game's own in it.
    ui.state_mut().folder = Some(dir.0.join("Games").join("New"));
    press(&mut ui, "Choose...");
    assert!(has_button(&ui, "Install"));
    let state = &mut ui.state_mut().state;
    state.target.as_mut().unwrap().free = Some(5 << 20);
    state.problem = state.folder_problem();
    ui.run();
    assert!(says(&ui, "Not enough space") && !has_button(&ui, "Install"));
    press(&mut ui, "Back");
    press(&mut ui, "Continue without music");
    press(&mut ui, "Install");
    assert!(dir.0.join("Games/New").join(TITLE).join(PROGRAM).is_file());
    assert_eq!(fs::read(used.join("mine.txt")).unwrap(), b"mine");
}

/// A window in the middle of a copy that goes on until it is told to stop.
fn copying(dir: &Folder) -> Window {
    disc(dir);
    let mut ui = open(dir, Lang::Portuguese, "disc.iso");
    press(&mut ui, "Escolher...");
    press(&mut ui, "Continuar sem música");
    let state = &mut ui.state_mut().state;
    let mut found = state.found.take().unwrap();
    let path = state.target.as_ref().unwrap().path.clone();
    state.page = Page::Installing;
    state.job = Some(Job::start(move |to, stop| {
        let result = install(&mut found, &path, &Extras::default(), |p| {
            to.send(Event::Progress(p)).unwrap();
            while p.done > 0 && !stop.load(Relaxed) {
                thread::sleep(Duration::from_millis(1));
            }
            match p.done {
                0 => ControlFlow::Continue(()),
                _ => ControlFlow::Break(()),
            }
        });
        to.send(Event::Installed(
            found,
            result.map(|_: Installed| Notes::default()),
        ))
        .unwrap();
    }));
    ui.run();
    ui
}

#[test]
fn a_cancelled_copy_is_undone_and_can_be_started_again() {
    let dir = Folder::new("cancel");
    let mut ui = copying(&dir);
    assert!(says(&ui, "Instalando...") && says(&ui, "Conferir os arquivos copiados"));
    press(&mut ui, "Cancelar");
    assert!(says(&ui, "Onde instalar?") && says(&ui, "Instalação cancelada"));
    assert!(!dir.0.join("Jogos").exists());
    press(&mut ui, "Instalar");
    assert!(says(&ui, "Tudo pronto!"));
}

#[test]
fn closing_in_the_middle_of_a_copy_undoes_it_first() {
    let dir = Folder::new("close");
    let mut ui = copying(&dir);
    let state = &mut ui.state_mut().state;
    assert!(!state.close() && !state.left());
    settle(&mut ui);
    assert!(ui.state().state.left() && !dir.0.join("Jogos").exists());
    // On any other page there is nothing to wait for.
    assert!(ui.state_mut().state.close());
}

#[test]
fn the_whole_goes_from_nothing_to_all() {
    let at = |step, done| {
        fraction(Progress {
            step,
            done,
            total: 10,
        })
    };
    assert_eq!(at(Step::Copying, 0), 0.0);
    assert_eq!(at(Step::Copying, 10), at(Step::Checking, 0));
    assert_eq!(at(Step::Checking, 10), at(Step::Films, 0));
    assert_eq!(at(Step::Films, 10), 1.0);
}

#[test]
fn what_windows_refuses_is_told_and_the_game_is_installed_anyway() {
    let dir = Folder::new("refuses");
    disc(&dir);
    let mut ui = open(&dir, Lang::English, "disc.iso");
    ui.state().windows.fails.store(true, Relaxed);
    for name in ["Choose...", "Continue without music", "Install"] {
        press(&mut ui, name);
    }
    assert!(says(&ui, "All done!") && says(&ui, "shortcuts couldn't be created"));
    assert!(says(&ui, "couldn't be added") && !says(&ui, "use Apps in"));
    press(&mut ui, "Play now");
    assert!(!ui.state().closed && says(&ui, "couldn't be opened"));
}

#[test]
fn without_the_desktop_shortcut_only_the_menu_has_one() {
    let dir = Folder::new("no shortcut");
    disc(&dir);
    let mut ui = open(&dir, Lang::Portuguese, "disc.iso");
    press(&mut ui, "Escolher...");
    press(&mut ui, "Continuar sem música");
    ui.get_by_role_and_label(Role::Switch, "Criar atalho na área de trabalho")
        .click();
    ui.run();
    press(&mut ui, "Instalar");
    assert_eq!(
        ui.state().windows.calls(),
        ["register pt", "shortcuts false"]
    );
}

/// A game installed by the window, and the window that uninstalls it.
fn uninstaller(dir: &Folder) -> (Window, PathBuf) {
    disc(dir);
    let mut ui = open(dir, Lang::Portuguese, "disc.iso");
    for name in ["Escolher...", "Continuar sem música", "Instalar"] {
        press(&mut ui, name);
    }
    let game = dir.0.join("Jogos").join(TITLE);
    fs::write(game.join("game/TOURCARS.CFG"), b"records").unwrap();
    fs::write(game.join(SETTINGS), b"fps=30").unwrap();
    let windows = Arc::new(Fake::default());
    let state = State::uninstall(Lang::Portuguese, setup(dir, &windows), game.clone());
    (show(dir, state, "disc.iso", windows), game)
}

#[test]
fn uninstalling_keeps_the_saves_unless_told_otherwise() {
    for keep in [true, false] {
        let dir = Folder::new("uninstall");
        let (mut ui, game) = uninstaller(&dir);
        assert!(says(&ui, "Desinstalar o TOCA?") && !says(&ui, "1. Disco"));
        // Enter alone deletes nothing.
        ui.key_press(Key::Enter);
        ui.run();
        assert_eq!(ui.state().state.page, Page::Remove);
        if !keep {
            ui.get_by_role_and_label(Role::Switch, "Manter meus recordes e configurações")
                .click();
            ui.run();
        }
        press(&mut ui, "Desinstalar");
        assert!(says(&ui, "Jogo removido") && !game.exists());
        assert_eq!(says(&ui, "foram mantidos"), keep);
        assert_eq!(ui.state().windows.calls(), ["forget"]);
        assert_eq!(dir.0.join("kept/TOURCARS.CFG").exists(), keep);
        assert!(dir.0.join("disc.iso").exists());
        press(&mut ui, "Fechar");
        assert!(ui.state().closed);
    }
}

#[test]
fn a_game_that_runs_isnt_uninstalled() {
    let dir = Folder::new("runs");
    let (mut ui, game) = uninstaller(&dir);
    ui.state().windows.runs.store(true, Relaxed);
    press(&mut ui, "Desinstalar");
    assert!(says(&ui, "está aberto") && game.join(SETTINGS).exists());
    assert!(ui.state().windows.calls().is_empty());
    ui.state().windows.runs.store(false, Relaxed);
    press(&mut ui, "Desinstalar");
    assert!(says(&ui, "Jogo removido") && !game.exists());
}

#[test]
fn installing_again_finds_the_game_or_the_kept_settings() {
    let dir = Folder::new("again");
    let (mut uninstall, game) = uninstaller(&dir);
    let mut ui = open(&dir, Lang::Portuguese, "disc.iso");
    press(&mut ui, "Escolher...");
    press(&mut ui, "Continuar sem música");
    assert!(says(&ui, "já está instalado") && !has_button(&ui, "Instalar"));
    assert!(has_button(&ui, "Atualizar"));
    press(&mut uninstall, "Desinstalar");
    for name in ["Voltar", "Continuar sem música", "Instalar"] {
        press(&mut ui, name);
    }
    assert_eq!(fs::read(game.join(SETTINGS)).unwrap(), b"fps=30");
    assert!(game.join("game/TOURCARS.CFG").is_file());
}

#[test]
fn a_game_installed_before_is_updated_without_the_disc() {
    for lang in [Lang::Portuguese, Lang::English] {
        let dir = Folder::new("update");
        let (_, game) = uninstaller(&dir);
        fs::write(game.join(PROGRAM), b"old").unwrap();
        let windows = Arc::new(Fake::default());
        windows.games.lock().unwrap().push(game.clone());
        let state = State::new(lang, setup(&dir, &windows));
        let mut ui = show(&dir, state, "none", windows);
        let w = words(lang);
        assert!(says(&ui, w.update_title) && says(&ui, w.installer));

        ui.state().windows.runs.store(true, Relaxed);
        press(&mut ui, w.update);
        assert!(says(&ui, &failure(lang, &Failure::Running)));
        assert_eq!(fs::read(game.join(PROGRAM)).unwrap(), b"old");
        assert!(ui.state().windows.calls().is_empty());

        ui.state().windows.runs.store(false, Relaxed);
        press(&mut ui, w.update);
        assert!(says(&ui, w.updated));
        assert_eq!(fs::read(game.join(PROGRAM)).unwrap(), b"play");
        assert_eq!(
            fs::read(game.join("game/TOURCARS.CFG")).unwrap(),
            b"records"
        );
        let calls = [format!("register {}", lang.key())];
        assert_eq!(ui.state().windows.calls(), calls);
        press(&mut ui, w.play);
        assert!(ui.state().closed);
    }
}

#[test]
fn the_player_may_install_in_another_folder_instead() {
    let dir = Folder::new("another");
    let (_, game) = uninstaller(&dir);
    let windows = Arc::new(Fake::default());
    windows.games.lock().unwrap().push(game);
    let state = State::new(Lang::Portuguese, setup(&dir, &windows));
    let mut ui = show(&dir, state, "disc.iso", windows);
    press(&mut ui, "Instalar em outra pasta");
    assert!(says(&ui, "Onde está o seu jogo?"));
    press(&mut ui, "Escolher...");
    press(&mut ui, "Continuar sem música");
    // The usual folder has the game: the same offer, and it works from here.
    press(&mut ui, "Atualizar");
    assert!(says(&ui, "Tudo atualizado!"));
}

#[test]
fn what_to_send_about_an_unknown_disc_fits_the_window() {
    for lang in [Lang::Portuguese, Lang::English] {
        let dir = Folder::new("unknown");
        dir.write(
            "edition.iso",
            &image(&[("TOURCARS.EXE", b"new")], Style::Iso),
        );
        let mut ui = open(&dir, lang, "edition.iso");
        let words = words(lang);
        press(&mut ui, words.choose);
        press(&mut ui, words.copy_details);
        let window = ui.ctx.content_rect();
        for text in [words.copy_details, words.copied, "SHA-256"] {
            let at = ui.get_all_by_label_contains(text).next().unwrap().rect();
            assert!(
                at.right() <= window.right() - SIDE && at.bottom() <= window.bottom() - FOOTER,
                "{text}: {at:?} in {window:?}"
            );
        }
    }
}

#[test]
fn an_iso_says_that_the_music_is_missing_and_offers_another_file() {
    for lang in [Lang::Portuguese, Lang::English] {
        let dir = Folder::new("toca no music");
        disc(&dir);
        cd(&dir);
        let mut ui = open(&dir, lang, "disc.iso");
        let w = words(lang);
        press(&mut ui, w.choose);
        assert!(says(&ui, w.no_music) && has_button(&ui, w.without_music));
        ui.state_mut().disc = Some(dir.0.join("t.cue"));
        press(&mut ui, w.other);
        assert!(!says(&ui, w.no_music) && has_button(&ui, w.next));
    }
}

/// Every page fits its window, in both languages.
#[test]
fn every_page_fits() {
    for lang in [Lang::Portuguese, Lang::English] {
        let dir = Folder::new("toca pages");
        disc(&dir);
        cd(&dir);
        let w = words(lang);
        let check = |ui: &Window, name: &str| {
            let window = ui.ctx.content_rect();
            for node in ui.query_all_by_label_contains("") {
                let at = node.rect();
                assert!(
                    at.right() <= window.right() && at.bottom() <= window.bottom(),
                    "{name}: {node:?} at {at:?}"
                );
            }
        };
        let mut ui = open(&dir, lang, "disc.iso");
        check(&ui, "1-disco");
        press(&mut ui, w.choose);
        check(&ui, "2-iso-sem-musica");
        ui.state_mut().disc = Some(dir.0.join("t.cue"));
        press(&mut ui, w.other);
        check(&ui, "3-encontrado");
        press(&mut ui, w.next);
        check(&ui, "4-pasta");
        let state = &mut ui.state_mut().state;
        state.page = Page::Installing;
        state.has_music = true;
        state.progress = Some(Progress {
            step: Step::Checking,
            done: 1,
            total: 2,
        });
        ui.run();
        check(&ui, "5-instalando");
        ui.state_mut().state.page = Page::Folder;
        ui.run();
        press(&mut ui, w.install);
        check(&ui, "6-pronto");
        let state = &mut ui.state_mut().state;
        state.notes = Notes {
            no_films: true,
            no_shortcut: true,
            not_listed: true,
        };
        ui.run();
        check(&ui, "7-pronto-com-avisos");
        let game = ui.state().state.target.as_ref().unwrap().path.clone();
        let windows = Arc::new(Fake::default());
        let state = State::uninstall(lang, setup(&dir, &windows), game);
        let mut ui = show(&dir, state, "disc.iso", windows);
        check(&ui, "8-desinstalar");
        let page = std::mem::replace(&mut ui.state_mut().state.page, Page::Update);
        ui.run();
        check(&ui, "atualizar");
        ui.state_mut().state.failure = Some(Failure::Running);
        ui.run();
        check(&ui, "atualizar-com-erro");
        ui.state_mut().state.notes.not_listed = true;
        ui.state_mut().state.page = Page::Updated;
        ui.run();
        check(&ui, "atualizado");
        ui.state_mut().state.failure = None;
        ui.state_mut().state.page = page;
        ui.run();
        press(&mut ui, w.uninstall);
        check(&ui, "9-removido");
    }
}
