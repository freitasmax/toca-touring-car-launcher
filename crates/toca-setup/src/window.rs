//! The installer's window: what it shows, what the player's choices do and
//! the work behind them. It is tested headless; `ui` in the program puts it
//! on the screen with the system's file and folder dialogs.
//!
//! Four pages in a row (the disc, the folder, the copy, done), one for a
//! file that can't be installed from, three to update a game installed before
//! and three to uninstall. The work runs on a thread of its own, so the window
//! always answers.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use rea_launcher_ui::egui::{
    self, Align, Align2, CornerRadius, Frame, Key, Layout, Margin, Rect, RichText, Sense, Stroke,
    Ui, UiBuilder, Vec2, pos2, vec2,
};
use rea_launcher_ui::theme::{body, decal, semibold};
use rea_launcher_ui::widgets;
use rea_launcher_win32::disk::free_space;
use toca_window::look::{ACCENT, BASE, INK, LINE, MUTED, PANEL, RED};

use crate::Payload;
use crate::edition::{Edition, Found, examine_among};
use crate::install::{Extras, Failure, Progress, Step, install, problem};
use crate::text::{LANGUAGES, Lang, Words, about, details, failure, free_size, words};
use crate::uninstall::{self, Places};
use crate::update::update;

pub const TITLE: &str = "TOCA Touring Car Championship";
/// The window's design size in points.
pub const SIZE: Vec2 = vec2(720.0, 520.0);

const HEADER: f32 = 80.0;
const FOOTER: f32 = 66.0;
const SIDE: f32 = 28.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Disc,
    /// The file can't be installed from.
    Refused,
    Folder,
    Installing,
    Done,
    /// The game is installed already: whether to update it.
    Update,
    Updating,
    Updated,
    /// Whether to uninstall.
    Remove,
    Removing,
    Removed,
}

impl Page {
    /// Which of `Words::steps` it belongs to.
    fn step(self) -> Option<usize> {
        match self {
            Page::Disc | Page::Refused => Some(0),
            Page::Folder => Some(1),
            Page::Installing => Some(2),
            Page::Done => Some(3),
            Page::Update | Page::Updating | Page::Updated => None,
            Page::Remove | Page::Removing | Page::Removed => None,
        }
    }

    fn uninstalls(self) -> bool {
        matches!(self, Page::Remove | Page::Removing | Page::Removed)
    }
}

/// The folder to install in, as it was when last looked at.
struct Target {
    path: PathBuf,
    free: Option<u64>,
}

enum Event {
    Examined(Result<Found, Failure>),
    Progress(Progress),
    /// The disc comes back with the result.
    Installed(Box<Found>, Result<Notes, Failure>),
    Updated(Result<Notes, Failure>),
    /// Whether nothing is left.
    Removed(Result<bool, Failure>),
}

/// What didn't work after the game was installed; none of it stops the
/// player from playing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Notes {
    no_films: bool,
    no_shortcut: bool,
    not_listed: bool,
}

/// What the work needs of Windows; the tests have their own.
pub trait System: Send + Sync {
    /// Puts the game in Windows' list of apps.
    fn register(&self, dir: &Path, bytes: u64, lang: Lang) -> Result<(), String>;
    /// Puts the game in the Start menu and, if wanted, on the desktop.
    fn shortcuts(&self, dir: &Path, desktop: bool) -> Result<(), String>;
    /// The folders of the games installed before.
    fn games(&self) -> Vec<PathBuf>;
    /// Whether the game or the launcher in `dir` runs.
    fn running(&self, dir: &Path) -> bool;
    /// Takes the game in `dir` out of Windows.
    fn forget(&self, dir: &Path);
    fn play(&self, dir: &Path) -> Result<(), String>;
}

/// What the window works with.
#[derive(Clone)]
pub struct Setup {
    pub editions: &'static [Edition],
    pub payload: &'static Payload,
    pub places: Places,
    /// This program, left with the game to uninstall it.
    pub program: Option<PathBuf>,
    pub system: Arc<dyn System>,
}

/// Work on its own thread.
struct Job {
    events: Receiver<Event>,
    stop: Arc<AtomicBool>,
}

impl Job {
    fn start(work: impl FnOnce(&Sender<Event>, &AtomicBool) + Send + 'static) -> Job {
        let (to, events) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        thread::spawn(move || work(&to, &stopped));
        Job { events, stop }
    }
}

/// What the window asks of the system: a file, or a folder; `None` when the
/// player gave up.
pub struct Platform<'a> {
    pub pick_disc: &'a mut dyn FnMut(&Words) -> Option<PathBuf>,
    pub pick_folder: &'a mut dyn FnMut(&Words) -> Option<PathBuf>,
}

pub struct State {
    pub lang: Lang,
    pub page: Page,
    setup: Setup,
    media: Option<PathBuf>,
    found: Option<Box<Found>>,
    /// The folder the player chose; the usual one until then.
    folder: Option<PathBuf>,
    target: Option<Target>,
    /// Why the game can't go there.
    problem: Option<Failure>,
    failure: Option<Failure>,
    shortcut: bool,
    notes: Notes,
    wont_start: bool,
    /// Keeps the saves and settings of a game that is uninstalled.
    keep: bool,
    /// Something of the player's stayed in the folder.
    others_left: bool,
    copied: bool,
    progress: Option<Progress>,
    /// Whether the disc being installed has music.
    has_music: bool,
    job: Option<Job>,
    /// The window was closed in the middle of a copy: it goes once the copy
    /// has been undone.
    leaving: bool,
}

impl State {
    /// The window that installs, or updates a game that is installed.
    pub fn new(lang: Lang, setup: Setup) -> State {
        let games = match setup.payload.is_empty() {
            true => Vec::new(),
            false => setup.system.games(),
        };
        let mut state = State::with(lang, setup);
        if let Some(dir) = games.into_iter().next() {
            state.page = Page::Update;
            state.target = Some(Target {
                path: dir,
                free: None,
            });
        }
        state
    }

    fn with(lang: Lang, setup: Setup) -> State {
        State {
            lang,
            page: Page::Disc,
            setup,
            media: None,
            found: None,
            folder: None,
            target: None,
            problem: None,
            failure: None,
            shortcut: true,
            notes: Notes::default(),
            wont_start: false,
            keep: true,
            others_left: false,
            copied: false,
            progress: None,
            has_music: true,
            job: None,
            leaving: false,
        }
    }

    /// The window that uninstalls the game in `dir`.
    pub fn uninstall(lang: Lang, setup: Setup, dir: PathBuf) -> State {
        State {
            page: Page::Remove,
            target: Some(Target {
                path: dir,
                free: None,
            }),
            ..State::with(lang, setup)
        }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// The player closes the window; false while a copy has to be undone, or
    /// an update or a removal ended, first.
    pub fn close(&mut self) -> bool {
        if !matches!(
            self.page,
            Page::Installing | Page::Updating | Page::Removing
        ) {
            return true;
        }
        self.leaving = true;
        self.stop();
        false
    }

    /// Whether the window can go now, after a `close` that couldn't be done
    /// at once.
    pub fn left(&self) -> bool {
        self.leaving && !self.busy()
    }

    fn stop(&self) {
        if let Some(job) = &self.job {
            job.stop.store(true, Relaxed);
        }
    }

    fn stopping(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.stop.load(Relaxed))
    }

    fn examine(&mut self, media: PathBuf) {
        self.found = None;
        self.failure = None;
        self.copied = false;
        self.page = Page::Disc;
        self.media = Some(media.clone());
        let editions = self.setup.editions;
        self.job = Some(Job::start(move |to, _| {
            // Nobody listens once the window is closed.
            let _ = to.send(Event::Examined(examine_among(&media, editions)));
        }));
    }

    /// Looks at the folder again: what is in it and the disk's free space.
    fn look_at_folder(&mut self) {
        let path = self.folder.clone().unwrap_or_else(|| {
            self.setup
                .places
                .disk
                .join(words(self.lang).games)
                .join(TITLE)
        });
        self.target = Some(Target {
            free: free_space(&path),
            path,
        });
        self.problem = self.folder_problem();
    }

    fn choose_folder(&mut self, picked: PathBuf) {
        let own = picked
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(TITLE));
        // In a folder of its own: never loose among the player's files.
        self.folder = Some(if own { picked } else { picked.join(TITLE) });
        self.failure = None;
        self.look_at_folder();
    }

    /// Why the game can't go in the chosen folder.
    fn folder_problem(&self) -> Option<Failure> {
        let (target, found) = (self.target.as_ref()?, self.found.as_ref()?);
        if let Some(why) = problem(found, &target.path) {
            return Some(why);
        }
        let needed = found.room();
        target
            .free
            .filter(|&free| free < needed)
            .map(|free| Failure::NoSpace {
                needed,
                free: Some(free),
            })
    }

    fn install(&mut self) {
        self.look_at_folder();
        if self.problem.is_some() {
            return;
        }
        let (Some(mut found), Some(target)) = (self.found.take(), &self.target) else {
            return;
        };
        let path = target.path.clone();
        let Setup {
            payload,
            places,
            program,
            system,
            ..
        } = self.setup.clone();
        let extras = Extras {
            payload,
            setup: program,
            kept: Some(places.kept),
        };
        let (lang, shortcut) = (self.lang, self.shortcut);
        self.failure = None;
        self.progress = None;
        self.has_music = !found.music().is_empty();
        self.page = Page::Installing;
        self.job = Some(Job::start(move |to, stop| {
            let result = install(&mut found, &path, &extras, |p| {
                let _ = to.send(Event::Progress(p));
                if stop.load(Relaxed) {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            });
            let result = result.map(|done| {
                if payload.is_empty() {
                    return Notes::default();
                }
                Notes {
                    not_listed: system.register(&path, found.room(), lang).is_err(),
                    no_shortcut: system.shortcuts(&path, shortcut).is_err(),
                    no_films: !done.films,
                }
            });
            let _ = to.send(Event::Installed(found, result));
        }));
    }

    fn update_game(&mut self) {
        let Some(dir) = self.target.as_ref().map(|t| t.path.clone()) else {
            return;
        };
        let (setup, lang) = (self.setup.clone(), self.lang);
        self.failure = None;
        self.page = Page::Updating;
        self.job = Some(Job::start(move |to, _| {
            let system = &setup.system;
            let result = if system.running(&dir) {
                Err(Failure::Running)
            } else {
                update(&dir, setup.payload, setup.program.as_deref())
            };
            let result = result.map(|()| Notes {
                not_listed: system.register(&dir, size_of_game(&dir), lang).is_err(),
                ..Notes::default()
            });
            let _ = to.send(Event::Updated(result));
        }));
    }

    fn remove(&mut self) {
        let Some(dir) = self.target.as_ref().map(|t| t.path.clone()) else {
            return;
        };
        let (setup, keep) = (self.setup.clone(), self.keep);
        self.failure = None;
        self.page = Page::Removing;
        self.job = Some(Job::start(move |to, _| {
            let result = if setup.system.running(&dir) {
                Err(Failure::Running)
            } else {
                uninstall::remove(&dir, keep, &setup.places)
            };
            if result.is_ok() {
                setup.system.forget(&dir);
            }
            let _ = to.send(Event::Removed(result));
        }));
    }

    /// Takes in what the work has to tell; once a frame.
    pub fn update(&mut self) {
        while let Some(event) = self.job.as_ref().and_then(|j| j.events.try_recv().ok()) {
            match event {
                Event::Progress(p) => self.progress = Some(p),
                Event::Examined(result) => {
                    self.job = None;
                    match result {
                        Ok(found) => self.found = Some(Box::new(found)),
                        Err(e) => self.refuse(e),
                    }
                }
                Event::Installed(found, result) => {
                    self.job = None;
                    self.found = Some(found);
                    match result {
                        Ok(notes) => {
                            self.notes = notes;
                            self.page = Page::Done;
                        }
                        Err(e @ (Failure::Image(_) | Failure::DamagedImage)) => self.refuse(e),
                        Err(e) => {
                            self.failure = Some(e);
                            self.page = Page::Folder;
                            self.look_at_folder();
                        }
                    }
                }
                Event::Updated(result) => {
                    self.job = None;
                    match result {
                        Ok(notes) => {
                            self.notes = notes;
                            self.page = Page::Updated;
                        }
                        Err(e) => {
                            self.failure = Some(e);
                            self.page = Page::Update;
                        }
                    }
                }
                Event::Removed(result) => {
                    self.job = None;
                    match result {
                        Ok(all) => {
                            self.others_left = !all;
                            self.page = Page::Removed;
                        }
                        Err(e) => {
                            self.failure = Some(e);
                            self.page = Page::Remove;
                        }
                    }
                }
            }
        }
    }

    fn refuse(&mut self, why: Failure) {
        self.found = None;
        self.failure = Some(why);
        self.page = Page::Refused;
    }
}

/// In bytes, for Windows' list of apps.
fn size_of_game(dir: &Path) -> u64 {
    let files = uninstall::installed(dir).unwrap_or_default();
    let sizes = files.iter().filter(|name| !name.ends_with('/'));
    sizes
        .filter_map(|name| dir.join(name).metadata().ok())
        .map(|m| m.len())
        .sum()
}

/// How much of the whole is done: the check reads the files back much
/// faster than the disc's were read and written.
fn fraction(p: Progress) -> f32 {
    const COPIED: f64 = 0.6;
    const CHECKED: f64 = 0.75;
    let part = p.done as f64 / p.total.max(1) as f64;
    let all = match p.step {
        Step::Copying | Step::Music => part * COPIED,
        Step::Checking => COPIED + part * (CHECKED - COPIED),
        Step::Films => CHECKED + part * (1.0 - CHECKED),
    };
    all as f32
}

/// What a click asks for, done once the page has been drawn.
enum Click {
    PickDisc,
    PickFolder,
    ToDisc,
    ToFolder,
    Install,
    Stop,
    Play,
    Update,
    Remove,
    Close,
}

/// Draws the window; true when the player is done with it.
pub fn draw(ui: &mut Ui, state: &mut State, platform: &mut Platform<'_>) -> bool {
    state.update();
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, BASE);
    let header = Rect::from_min_size(full.min, vec2(full.width(), HEADER));
    let footer = Rect::from_min_max(pos2(full.left(), full.bottom() - FOOTER), full.max);
    let middle = Rect::from_min_max(header.left_bottom(), footer.right_top());

    draw_header(ui, header, state);
    let words = words(state.lang);
    let mut click = None;
    let inside = middle.shrink2(vec2(SIDE, 14.0));
    ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
        if let Some(step) = state.page.step() {
            steps(ui, words, step);
        }
        ui.add_space(12.0);
        widgets::tab_body(ui, state.page, |ui| match state.page {
            Page::Disc => disc_page(ui, state, words, &mut click),
            Page::Refused => refused_page(ui, state, words),
            Page::Folder => folder_page(ui, state, words, &mut click),
            Page::Installing => installing_page(ui, state, words),
            Page::Done => done_page(ui, state, words),
            Page::Update => update_page(ui, state, words),
            Page::Updating => title(ui, words.updating, ""),
            Page::Updated => updated_page(ui, state, words),
            Page::Remove => remove_page(ui, state, words),
            Page::Removing => title(ui, words.removing, ""),
            Page::Removed => removed_page(ui, state, words),
        });
    });
    draw_footer(ui, footer, state, words, &mut click);

    match click {
        None => {}
        Some(Click::Close) => return state.close(),
        Some(Click::Stop) => state.stop(),
        Some(Click::Install) => state.install(),
        Some(Click::Update) => state.update_game(),
        Some(Click::Remove) => state.remove(),
        Some(Click::Play) => {
            let dir = state.target.as_ref().map(|t| &t.path);
            if dir.is_some_and(|dir| state.setup.system.play(dir).is_ok()) {
                return true;
            }
            state.wont_start = true;
        }
        Some(Click::ToDisc) => {
            state.failure = None;
            state.page = Page::Disc;
        }
        Some(Click::ToFolder) => {
            state.page = Page::Folder;
            state.look_at_folder();
        }
        Some(Click::PickDisc) => {
            if let Some(media) = (platform.pick_disc)(words) {
                state.examine(media);
            }
        }
        Some(Click::PickFolder) => {
            if let Some(folder) = (platform.pick_folder)(words) {
                state.choose_folder(folder);
            }
        }
    }
    false
}

fn draw_header(ui: &mut Ui, rect: Rect, state: &mut State) {
    let words = words(state.lang);
    let line = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 3.0), rect.max);
    ui.painter().rect_filled(line, 0.0, RED);
    let inside = rect.shrink2(vec2(SIDE, 10.0));
    let half = |left: f32, right: f32| {
        Rect::from_min_max(pos2(left, inside.top()), pos2(right, inside.bottom()))
    };
    // The chips are as wide as they were last time: flush right.
    let width_id = egui::Id::unique("languages");
    let width = ui.data(|d| d.get_temp(width_id)).unwrap_or(250.0_f32);
    let middle = inside.right() - width;
    ui.scope_builder(
        UiBuilder::new().max_rect(half(inside.left(), middle)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(TITLE).font(decal(30.0)).color(INK));
            let what = match state.page.uninstalls() {
                false => words.installer,
                true => words.uninstaller,
            };
            ui.label(RichText::new(what).font(body(14.0)).color(MUTED));
        },
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(half(middle, inside.right()))
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            let row = widgets::chips(ui, &LANGUAGES, &mut state.lang, None);
            // Both names: who can't read the one shown finds the other.
            widgets::name_control(&row, Some("Idioma / Language"), None);
            if row.changed() && state.page == Page::Folder {
                state.look_at_folder();
            }
            let now = row.rect.width();
            if (now - width).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(width_id, now));
                ui.ctx().request_repaint();
            }
        },
    );
}

/// "1. Disc", "2. Folder"...: the ones behind ticked, this one in red.
fn steps(ui: &mut Ui, words: &Words, now: usize) {
    ui.horizontal(|ui| {
        for (i, name) in words.steps.iter().enumerate() {
            let color = if i == now { ACCENT } else { MUTED };
            if i < now {
                tick(ui, 16.0);
                ui.label(RichText::new(*name).font(body(14.0)).color(color));
            } else {
                let text = format!("{}. {name}", i + 1);
                ui.label(RichText::new(text).font(semibold(14.0)).color(color));
            }
            ui.add_space(12.0);
        }
    });
}

/// A red check mark.
fn tick(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * size;
    ui.painter().line(
        vec![at(0.12, 0.55), at(0.40, 0.80), at(0.88, 0.25)],
        Stroke::new(2.0, ACCENT),
    );
}

fn title(ui: &mut Ui, text: &str, note: &str) {
    ui.label(RichText::new(text).font(semibold(22.0)).color(INK));
    ui.add_space(-4.0);
    ui.label(RichText::new(note).font(body(15.0)).color(MUTED));
    ui.add_space(8.0);
}

fn plate(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(6.0);
    Frame::new()
        .fill(PANEL)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            add(ui);
        });
    ui.add_space(4.0);
}

fn text(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(body(15.0)).color(INK));
}

/// A path in its box, its middle left out when it doesn't fit, and the
/// button that changes it.
fn path_row(ui: &mut Ui, path: Option<&Path>, words: &Words, button: bool) -> bool {
    const HEIGHT: f32 = 36.0;
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), HEIGHT),
        Layout::right_to_left(Align::Center),
        |ui| {
            let clicked = button && widgets::outline_button(ui, words.choose).clicked();
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0, LINE),
                egui::StrokeKind::Inside,
            );
            let inside = rect.shrink2(vec2(12.0, 0.0));
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(inside)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    let (shown, color) = match path {
                        Some(path) => (path.display().to_string(), INK),
                        None => (words.no_file.to_owned(), MUTED),
                    };
                    let fitted = fit(ui, &shown, inside.width());
                    let label = ui.label(RichText::new(fitted).font(body(15.0)).color(color));
                    // A screen reader gets all of it.
                    ui.ctx().accesskit_node_builder(label.id, |node| {
                        node.set_value(shown.clone());
                    });
                    if path.is_some() {
                        label.on_hover_text(shown);
                    }
                },
            );
            clicked
        },
    )
    .inner
}

/// `text` in at most `width`: the start and the end of a path say the most.
fn fit(ui: &Ui, text: &str, width: f32) -> String {
    let fits = |s: &str| {
        let line = ui.painter().layout_no_wrap(s.to_owned(), body(15.0), INK);
        line.size().x <= width
    };
    if fits(text) {
        return text.to_owned();
    }
    let letters: Vec<char> = text.chars().collect();
    let short = |keep: usize| {
        let (start, end) = (keep / 3, keep - keep / 3);
        let end = &letters[letters.len() - end..];
        format!(
            "{}...{}",
            letters[..start].iter().collect::<String>(),
            end.iter().collect::<String>()
        )
    };
    let (mut low, mut high) = (0, letters.len());
    while low + 1 < high {
        let middle = (low + high) / 2;
        if fits(&short(middle)) {
            low = middle;
        } else {
            high = middle;
        }
    }
    short(low)
}

fn disc_page(ui: &mut Ui, state: &State, words: &Words, click: &mut Option<Click>) {
    title(ui, words.disc, words.disc_note);
    if path_row(ui, state.media.as_deref(), words, !state.busy()) {
        *click = Some(Click::PickDisc);
    }
    if state.busy() {
        ui.add_space(6.0);
        text(ui, words.reading);
    } else if let Some(found) = &state.found {
        plate(ui, |ui| {
            ui.horizontal(|ui| {
                tick(ui, 18.0);
                ui.label(RichText::new(words.found).font(semibold(16.0)).color(INK));
            });
            widgets::note(ui, &about_disc(state.lang, found));
        });
        if found.lacks_music() {
            widgets::error_note(ui, words.no_music);
        }
    }
    ui.add_space(6.0);
    widgets::note(ui, words.only_read);
}

/// "1997, version 1.0, with 5 songs".
fn about_disc(lang: Lang, found: &Found) -> String {
    let (pt, en) = found.edition.about;
    match found.music().len() {
        0 => lang.pick(pt, en).to_owned(),
        n => lang.pick(
            format!("{pt}, com {n} músicas"),
            format!("{en}, with {n} songs"),
        ),
    }
}

fn refused_page(ui: &mut Ui, state: &mut State, words: &Words) {
    let Some(why) = &state.failure else { return };
    let Failure::UnknownEdition(sha256) = why else {
        title(ui, words.unusable, &failure(state.lang, why));
        path_row(ui, state.media.as_deref(), words, false);
        return;
    };
    title(ui, words.unknown, words.unknown_note);
    path_row(ui, state.media.as_deref(), words, false);
    let details = details(sha256);
    let mut copied = state.copied;
    plate(ui, |ui| {
        text(ui, words.unknown_help);
        ui.add_space(4.0);
        widgets::note(ui, &details);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if widgets::outline_button(ui, words.copy_details).clicked() {
                ui.ctx().copy_text(details.clone());
                copied = true;
            }
            if copied {
                tick(ui, 16.0);
                widgets::note(ui, words.copied);
            }
        });
    });
    state.copied = copied;
}

fn folder_page(ui: &mut Ui, state: &mut State, words: &Words, click: &mut Option<Click>) {
    title(ui, words.folder, words.folder_note);
    let (Some(target), Some(found)) = (&state.target, &state.found) else {
        return;
    };
    if path_row(ui, Some(&target.path), words, true) {
        *click = Some(Click::PickFolder);
    }
    plate(ui, |ui| {
        text(ui, &format!("{} {}", words.needed, about(found.room())));
        if let Some(free) = target.free {
            widgets::note(ui, &format!("{} {}", words.free, free_size(free)));
        }
    });
    if !state.setup.payload.is_empty() {
        widgets::toggle(ui, &mut state.shortcut, words.shortcut, None);
    }
    match state.problem.as_ref().or(state.failure.as_ref()) {
        None => {}
        // The player's own doing, or an update to offer: no error.
        Some(e @ (Failure::Cancelled | Failure::Installed)) => {
            widgets::note(ui, &failure(state.lang, e));
        }
        Some(e) => {
            widgets::error_note(ui, &failure(state.lang, e));
        }
    }
}

fn installing_page(ui: &mut Ui, state: &State, words: &Words) {
    title(ui, words.installing, words.installing_note);
    let progress = state.progress.unwrap_or(Progress {
        step: Step::Copying,
        done: 0,
        total: 1,
    });
    let doing = match progress.step {
        _ if state.stopping() => words.stopping,
        Step::Copying => words.copying,
        Step::Music => words.music,
        Step::Checking => words.checking,
        Step::Films => words.films,
    };
    let done = fraction(progress);
    ui.horizontal(|ui| {
        text(ui, doing);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            text(ui, &format!("{}%", (done * 100.0) as u32));
        });
    });
    let bar = widgets::progress_bar(ui, done);
    widgets::name_control(&bar, Some(doing), None);
    ui.add_space(14.0);
    let now = progress.step as usize;
    for (i, task) in words.tasks.iter().enumerate() {
        if i == Step::Music as usize && !state.has_music {
            continue;
        }
        ui.horizontal(|ui| {
            if i < now {
                tick(ui, 18.0);
            } else {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                let color = if i == now { ACCENT } else { MUTED };
                ui.painter().circle_filled(rect.center(), 3.5, color);
            }
            let color = if i == now { INK } else { MUTED };
            ui.label(RichText::new(*task).font(body(15.0)).color(color));
        });
    }
}

fn done_page(ui: &mut Ui, state: &State, words: &Words) {
    title(ui, words.done, words.done_note);
    path_row(
        ui,
        state.target.as_ref().map(|t| t.path.as_path()),
        words,
        false,
    );
    if state.setup.payload.is_empty() {
        return;
    }
    plate(ui, |ui| text(ui, words.pad));
    for (wrong, note) in [
        (state.notes.no_films, words.no_films),
        (state.notes.no_shortcut, words.no_shortcut),
        (state.notes.not_listed, words.not_listed),
        (state.wont_start, words.wont_start),
    ] {
        if wrong {
            widgets::error_note(ui, note);
        }
    }
    if !state.notes.not_listed {
        widgets::note(ui, words.how_to_remove);
    }
}

fn update_page(ui: &mut Ui, state: &State, words: &Words) {
    title(ui, words.update_title, words.update_note);
    let dir = state.target.as_ref().map(|t| t.path.as_path());
    path_row(ui, dir, words, false);
    plate(ui, |ui| {
        ui.horizontal(|ui| {
            tick(ui, 18.0);
            text(ui, words.update_keeps);
        });
    });
    match &state.failure {
        Some(e) => widgets::error_note(ui, &failure(state.lang, e)),
        None => widgets::note(ui, words.update_close),
    };
}

fn updated_page(ui: &mut Ui, state: &State, words: &Words) {
    title(ui, words.updated, words.updated_note);
    let dir = state.target.as_ref().map(|t| t.path.as_path());
    path_row(ui, dir, words, false);
    plate(ui, |ui| text(ui, words.pad));
    for (wrong, note) in [
        (state.notes.not_listed, words.not_listed),
        (state.wont_start, words.wont_start),
    ] {
        if wrong {
            widgets::error_note(ui, note);
        }
    }
}

fn remove_page(ui: &mut Ui, state: &mut State, words: &Words) {
    title(ui, words.remove, words.remove_note);
    path_row(
        ui,
        state.target.as_ref().map(|t| t.path.as_path()),
        words,
        false,
    );
    plate(ui, |ui| {
        widgets::toggle(ui, &mut state.keep, words.keep, None);
        widgets::note(ui, words.keep_note);
    });
    widgets::note(ui, words.disc_stays);
    if let Some(e) = &state.failure {
        widgets::error_note(ui, &failure(state.lang, e));
    }
}

fn removed_page(ui: &mut Ui, state: &State, words: &Words) {
    let note = if state.keep {
        words.removed_kept
    } else {
        words.removed_all
    };
    title(ui, words.removed, note);
    if state.others_left {
        text(ui, words.others_left);
        path_row(
            ui,
            state.target.as_ref().map(|t| t.path.as_path()),
            words,
            false,
        );
    }
}

/// The buttons, the way on in red at the right. Enter presses it too.
fn draw_footer(
    ui: &mut Ui,
    rect: Rect,
    state: &State,
    words: &'static Words,
    click: &mut Option<Click>,
) {
    ui.painter()
        .hline(rect.x_range(), rect.top(), Stroke::new(1.0, PANEL));
    let on = |ready: bool, click: Click, name: &'static str| ready.then_some((click, name));
    let (aside, main) = match state.page {
        Page::Disc if state.found.as_ref().is_some_and(|f| f.lacks_music()) => (
            Some((Click::PickDisc, words.other)),
            Some((Click::ToFolder, words.without_music)),
        ),
        Page::Disc if state.found.is_some() => (
            Some((Click::Close, words.cancel)),
            Some((Click::ToFolder, words.next)),
        ),
        Page::Disc => (
            Some((Click::Close, words.cancel)),
            on(!state.busy(), Click::PickDisc, words.choose),
        ),
        Page::Refused => (
            Some((Click::Close, words.cancel)),
            Some((Click::PickDisc, words.other_file)),
        ),
        Page::Folder
            if matches!(state.problem, Some(Failure::Installed))
                && !state.setup.payload.is_empty() =>
        {
            (
                Some((Click::ToDisc, words.back)),
                Some((Click::Update, words.update)),
            )
        }
        Page::Folder => (
            Some((Click::ToDisc, words.back)),
            on(state.problem.is_none(), Click::Install, words.install),
        ),
        Page::Installing => (on(!state.stopping(), Click::Stop, words.cancel), None),
        Page::Done if state.setup.payload.is_empty() => (None, Some((Click::Close, words.close))),
        Page::Done => (
            Some((Click::Close, words.close)),
            Some((Click::Play, words.play)),
        ),
        Page::Update => (
            Some((Click::ToDisc, words.install_new)),
            Some((Click::Update, words.update)),
        ),
        Page::Updating => (None, None),
        Page::Updated => (
            Some((Click::Close, words.close)),
            Some((Click::Play, words.play)),
        ),
        Page::Remove => (
            Some((Click::Close, words.cancel)),
            Some((Click::Remove, words.uninstall)),
        ),
        Page::Removing => (None, None),
        Page::Removed => (None, Some((Click::Close, words.close))),
    };
    // Enter on a control that has the focus is that control's.
    // Never to delete: it may still be down from starting the program.
    let enter = state.page != Page::Remove
        && ui.memory(|m| m.focused().is_none())
        && ui.input(|i| i.key_pressed(Key::Enter));
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(SIDE, 0.0)))
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            if let Some((what, name)) = main
                && (widgets::primary_button(ui, name).clicked() || enter)
            {
                *click = Some(what);
            }
            if let Some((what, name)) = aside
                && quiet_button(ui, name)
            {
                *click = Some(what);
            }
        },
    );
}

/// A button that doesn't call for attention beside the red one.
fn quiet_button(ui: &mut Ui, name: &str) -> bool {
    let line = ui
        .painter()
        .layout_no_wrap(name.to_owned(), semibold(15.0), INK);
    let size = vec2((line.size().x + 24.0).max(92.0), 34.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if response.hovered() { PANEL } else { BASE };
    ui.painter().rect(
        rect,
        CornerRadius::same(6),
        fill,
        Stroke::new(1.0, LINE),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        name,
        semibold(15.0),
        INK,
    );
    if response.has_focus() {
        widgets::focus_ring(ui.painter(), rect, INK);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, name));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
