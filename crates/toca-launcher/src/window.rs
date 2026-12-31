//! The launcher's window: what it shows and what the player's clicks do.
//! The system's side (pads, folders, the game) comes through [`Platform`].

use rea_launcher_ui::egui::{
    self, Align, Color32, Frame, Label, Layout, Margin, Mesh, Rect, Response, RichText, Sense,
    Slider, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use rea_launcher_ui::theme::{body, decal, size};
use rea_launcher_ui::widgets::{self, Chip, LookCard};
use toca_window::lang::{LANGUAGES, Lang};
use toca_window::look::{ACCENT, BASE, INK, LINE, MUTED, PANEL, RED, WARNING};

use crate::keys;
use crate::motors::Other;
use crate::settings::{self, Filter, Look, Rumble, Settings};
use crate::text::{Row, Words, words};

pub const TITLE: &str = "TOCA Touring Car Championship";
pub const SIZE: Vec2 = vec2(880.0, 720.0);

/// The part of the 640x480 title screen behind the title: the two cars.
const SCENE: Rect = Rect {
    min: pos2(0.0, 196.0),
    max: pos2(640.0, 440.0),
};
const SIDE: f32 = 32.0;
/// Where an option's choices start, right of its name.
const NAMES: f32 = 200.0;
/// Room for the scroll bar in the tabs that are long enough for one.
const SCROLL_BAR: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Play,
    Picture,
    Controls,
    Advanced,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Play, Tab::Picture, Tab::Controls, Tab::Advanced];

    pub fn step(self, by: isize) -> Tab {
        let at = self as isize + by;
        Tab::ALL[at.rem_euclid(Tab::ALL.len() as isize) as usize]
    }
}

/// The controllers connected now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pads {
    pub xbox: bool,
    pub other: Option<Other>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motor {
    Xbox,
    Other,
}

pub struct State {
    pub settings: Settings,
    pub lang: Lang,
    pub tab: Tab,
    pub pads: Pads,
    pub screen: Option<(u32, u32)>,
    /// The game's files are all here.
    pub complete: bool,
    /// The keyboard's, in `keys::DEFAULT`'s order.
    pub keys: [u32; 9],
    pub error: Option<String>,
    /// Enter belongs to the button in focus, not to Play.
    pub on_button: bool,
    tested: Option<bool>,
    copied: bool,
    credits: bool,
}

impl State {
    pub fn new(settings: Settings, lang: Lang) -> State {
        State {
            lang: settings.lang.unwrap_or(lang),
            settings,
            tab: Tab::Play,
            pads: Pads::default(),
            screen: None,
            complete: true,
            keys: keys::DEFAULT,
            error: None,
            on_button: false,
            tested: None,
            copied: false,
            credits: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    Game,
    Licences,
}

pub struct Platform<'a> {
    /// Shakes a pad at a strength in percent; whether it took it.
    pub rumble: &'a mut dyn FnMut(Motor, u32) -> bool,
    pub show: &'a mut dyn FnMut(Folder),
}

/// Draws the whole window; true when Play was pressed.
pub fn draw(
    ui: &mut Ui,
    state: &mut State,
    art: Option<&TextureHandle>,
    platform: &mut Platform<'_>,
) -> bool {
    let w = words(state.lang);
    state.on_button = false;
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, BASE);
    if let Some(art) = art {
        scene(ui, full, art);
    }
    let footer = Rect::from_min_max(
        pos2(full.left() + SIDE, full.bottom() - 72.0),
        pos2(full.right() - SIDE, full.bottom() - 20.0),
    );
    let middle = Rect::from_min_max(
        pos2(footer.left(), full.top() + 132.0),
        pos2(footer.right(), footer.top() - 12.0),
    );
    ui.scope_builder(UiBuilder::new().max_rect(middle), |ui| {
        ui.label(RichText::new(TITLE).font(decal(40.0)).color(INK));
        ui.add_space(-4.0);
        let (status, color) = match &state.error {
            Some(error) => (error.as_str(), WARNING),
            None if !state.complete => (w.incomplete, WARNING),
            None => (w.ready, INK),
        };
        ui.label(RichText::new(status).font(body(14.0)).color(color));
        ui.add_space(4.0);
        let top = ui.cursor().top();
        let tabs: Vec<_> = Tab::ALL.into_iter().zip(w.tabs).collect();
        widgets::tabs_bar(ui, &tabs, &mut state.tab);
        languages(ui, state, top);
        ui.add_space(8.0);
        widgets::tab_body(ui, state.tab, |ui| match state.tab {
            Tab::Play => play_tab(ui, state, w),
            Tab::Picture => picture_tab(ui, state, w),
            Tab::Controls => controls_tab(ui, state, w, platform),
            Tab::Advanced => advanced_tab(ui, state, w, platform),
        });
    });

    let hint = RichText::new(w.saved).font(body(size::NOTE)).color(MUTED);
    let left = Rect::from_min_max(footer.min, pos2(footer.right() - 200.0, footer.bottom()));
    let middle = Layout::left_to_right(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(left).layout(middle), |ui| {
        ui.label(hint);
    });
    let size = vec2(widgets::PLAY_WIDTH, footer.height());
    let plate = Rect::from_min_size(pos2(footer.right() - size.x, footer.top()), size);
    let play = widgets::play_plate(ui, plate, w.play, state.complete);
    state.complete && play.clicked()
}

/// The game's title screen behind the header, fading into the window.
fn scene(ui: &Ui, full: Rect, art: &TextureHandle) {
    let height = full.width() * SCENE.height() / SCENE.width();
    let strip = Rect::from_min_size(full.min, vec2(full.width(), height));
    let whole = art.size_vec2();
    let uv = Rect::from_min_max(
        pos2(SCENE.left() / whole.x, SCENE.top() / whole.y),
        pos2(SCENE.right() / whole.x, SCENE.bottom() / whole.y),
    );
    ui.painter().image(art.id(), strip, uv, Color32::WHITE);
    let tone = |alpha| Color32::from_rgba_unmultiplied(BASE.r(), BASE.g(), BASE.b(), alpha);
    let mut shade = Mesh::default();
    shade.colored_vertex(strip.left_top(), tone(90));
    shade.colored_vertex(strip.right_top(), tone(90));
    shade.colored_vertex(strip.left_bottom(), tone(255));
    shade.colored_vertex(strip.right_bottom(), tone(255));
    shade.add_triangle(0, 1, 2);
    shade.add_triangle(1, 2, 3);
    ui.painter().add(shade);
}

/// The two languages, at the right end of the tabs' line.
fn languages(ui: &mut Ui, state: &mut State, top: f32) {
    let right = ui.max_rect().right();
    let rect = Rect::from_min_max(pos2(right - 160.0, top), pos2(right, top + 28.0));
    let layout = Layout::right_to_left(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), |ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        for (lang, name) in LANGUAGES.into_iter().rev() {
            let chosen = state.lang == lang;
            // The whole name is for screen readers; the row has no room.
            let short = name.split(' ').next().unwrap_or(name);
            let color = if chosen { ACCENT } else { MUTED };
            let text = RichText::new(short).font(body(size::NOTE)).color(color);
            let text = if chosen { text.underline() } else { text };
            let r = ui
                .add(Label::new(text).sense(Sense::click()))
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            r.widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, true, chosen, name));
            if r.has_focus() {
                widgets::focus_ring(ui.painter(), r.rect, INK);
            }
            if r.clicked() {
                state.lang = lang;
                state.settings.lang = Some(lang);
                state.error = None;
            }
        }
    });
}

/// Three cards side by side; the one clicked.
fn cards<T: Copy + PartialEq>(
    ui: &mut Ui,
    height: f32,
    chosen: T,
    cards: [(T, &Row); 3],
) -> Option<T> {
    let gap = 10.0;
    let width = (ui.available_width() - 2.0 * gap) / 3.0;
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (value, row) in cards {
            let card = LookCard {
                title: row.0,
                note: row.1,
                detail: None,
                selected: chosen == value,
                badge: None,
                title_size: 0.0,
                disabled: None,
            };
            if widgets::look_card(ui, vec2(width, height), &card).clicked() {
                clicked = Some(value);
            }
        }
    });
    clicked
}

fn plate(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .corner_radius(8)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

/// An option: its name on the left, its choices and a line on the right.
/// A value the file has and the list doesn't gets a choice of its own.
fn option<T: Copy + PartialEq>(
    ui: &mut Ui,
    row: &Row,
    choices: &[(T, &str)],
    value: &mut T,
    name: impl Fn(T) -> String,
) {
    let unlisted = (!choices.iter().any(|(v, _)| v == value)).then(|| (*value, name(*value)));
    let chips: Vec<_> = choices
        .iter()
        .map(|&(v, label)| Chip::new(v, label))
        .chain(unlisted.iter().map(|(v, label)| Chip::new(*v, label)))
        .collect();
    ui.horizontal_top(|ui| {
        name_column(ui, row.0, 30.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let r = widgets::chips_with(ui, &chips, value);
            widgets::name_control(&r, Some(row.0), Some(row.1));
            widgets::note(ui, row.1);
        });
    });
    ui.add_space(5.0);
}

fn name_column(ui: &mut Ui, name: &str, height: f32) {
    let text = RichText::new(name).font(body(size::LABEL)).color(INK);
    let column = Layout::left_to_right(Align::Center);
    ui.allocate_ui_with_layout(vec2(NAMES, height), column, |ui| {
        ui.set_min_size(vec2(NAMES, height));
        ui.label(text);
    });
}

fn play_tab(ui: &mut Ui, state: &mut State, w: &Words) {
    widgets::heading(ui, w.how);
    ui.add_space(4.0);
    let looks = [
        (Look::Recommended, &w.recommended),
        (Look::Original, &w.original),
        (Look::Custom, &w.custom),
    ];
    if let Some(look) = cards(ui, 84.0, state.settings.look(), looks) {
        state.settings.set_look(look);
        if look == Look::Custom {
            state.tab = Tab::Picture;
        }
    }
    ui.add_space(12.0);
    plate(ui, |ui| {
        for (name, value) in [
            (w.picture, picture_summary(state, w)),
            (w.controller, pad_names(state, w)),
            (w.rumble, rumble_summary(state, w)),
        ] {
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).font(body(size::LABEL)).color(MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(value).font(body(size::LABEL)).color(INK));
                });
            });
        }
    });
    if state.pads == Pads::default() {
        ui.add_space(4.0);
        widgets::note(ui, w.wake_pad);
    }
}

/// A height in lines by the name players know.
fn size_name(height: u32) -> String {
    match height {
        480 => "640×480".to_owned(),
        1080 => "Full HD".to_owned(),
        2160 => "4K".to_owned(),
        lines => format!("{lines}p"),
    }
}

fn picture_summary(state: &State, w: &Words) -> String {
    let p = state.settings.picture();
    let size = match (p.height, state.screen) {
        (0, None) => w.my_screen.to_owned(),
        (0, Some((_, lines))) => size_name(lines),
        (height, _) => size_name(height),
    };
    let fps = match p.fps {
        0 => format!("FPS {}", w.monitor_fps.to_lowercase()),
        fps => format!("{fps} FPS"),
    };
    let format = if p.widescreen { "16:9" } else { "4:3" };
    let mut parts = vec![size, format.to_owned(), fps];
    match state.settings.crt {
        0 => {}
        1 => parts.push(w.lines.to_owned()),
        _ => parts.push(w.tube.to_owned()),
    }
    parts.join(", ")
}

fn pad_names(state: &State, w: &Words) -> String {
    let other = state.pads.other.map(|kind| match kind {
        Other::DualSense => "DualSense",
        Other::PlayStation => "PlayStation",
        Other::Unknown => w.other_pad,
    });
    let names: Vec<_> = state
        .pads
        .xbox
        .then_some("Xbox")
        .into_iter()
        .chain(other)
        .collect();
    if names.is_empty() {
        w.no_pad.to_owned()
    } else {
        names.join(" + ")
    }
}

fn rumble_summary(state: &State, w: &Words) -> String {
    let s = &state.settings;
    let kind = match s.rumble {
        Rumble::Original => w.rumble_original.0,
        Rumble::Reduced => w.rumble_reduced.0,
        Rumble::Off => return w.rumble_off.0.to_owned(),
    };
    match (state.pads.xbox, state.pads.other) {
        (true, Some(_)) => format!("{kind}, {}% / {}%", s.rumble_xbox, s.rumble_dualsense),
        (false, Some(_)) => format!("{kind}, {}%", s.rumble_dualsense),
        _ => format!("{kind}, {}%", s.rumble_xbox),
    }
}

fn picture_tab(ui: &mut Ui, state: &mut State, w: &Words) {
    let mut p = state.settings.picture();
    let own = match state.screen {
        Some((width, height)) => format!("{} ({width}×{height})", w.my_screen),
        None => w.my_screen.to_owned(),
    };
    let sizes = [
        (0, own.as_str()),
        (480, "640×480"),
        (720, "720p"),
        (1080, "Full HD"),
        (1440, "1440p"),
        (2160, "4K"),
    ];
    option(ui, &w.resolution, &sizes, &mut p.height, size_name);
    let rates = [(30, "30 FPS"), (60, "60 FPS"), (0, w.monitor_fps)];
    option(ui, &w.fps, &rates, &mut p.fps, |n| format!("{n} FPS"));
    let formats = [(true, "16:9 (widescreen)"), (false, "4:3")];
    let none = |_| String::new();
    option(ui, &w.format, &formats, &mut p.widescreen, none);
    let samples = [(1, w.off), (2, "2×"), (4, "4×"), (8, "8×")];
    option(ui, &w.antialiasing, &samples, &mut p.msaa, |n| {
        format!("{n}×")
    });
    let filters = [
        (Filter::Off, w.off),
        (Filter::Smooth, w.smooth),
        (Filter::Anisotropic, "Anisotrópico 16×"),
    ];
    let filters = filters.map(|(v, name)| match v {
        Filter::Anisotropic => (v, state.lang.pick(name, "Anisotropic 16×")),
        _ => (v, name),
    });
    option(ui, &w.textures, &filters, &mut p.filter, |_| String::new());
    state.settings.set_picture(p);
    let monitors = [(0, w.off), (1, w.lines), (2, w.tube)];
    let crt = &mut state.settings.crt;
    option(ui, &w.crt, &monitors, crt, |n| n.to_string());
}

/// An outline button that keeps Enter for itself while it has the focus.
fn button(ui: &mut Ui, on_button: &mut bool, text: &str) -> bool {
    let r: Response = widgets::outline_button(ui, text);
    *on_button |= r.has_focus();
    r.clicked()
}

fn controls_tab(ui: &mut Ui, state: &mut State, w: &Words, platform: &mut Platform<'_>) {
    ui.set_max_width(ui.available_width() - SCROLL_BAR);
    widgets::heading(ui, w.rumble);
    ui.add_space(4.0);
    let kinds = [
        (Rumble::Original, &w.rumble_original),
        (Rumble::Reduced, &w.rumble_reduced),
        (Rumble::Off, &w.rumble_off),
    ];
    if let Some(kind) = cards(ui, 84.0, state.settings.rumble, kinds) {
        state.settings.rumble = kind;
        state.tested = None;
    }
    ui.add_space(8.0);
    if state.settings.rumble == Rumble::Off {
        widgets::note(ui, w.strength_off);
    } else {
        widgets::heading(ui, w.strength);
        strength(ui, state, w, Motor::Xbox, platform);
        strength(ui, state, w, Motor::Other, platform);
        if state.tested == Some(false) {
            widgets::error_note(ui, w.test_failed);
        } else {
            widgets::note(ui, w.test_note);
        }
    }
    ui.add_space(12.0);
    commands(ui, state, w);
    ui.add_space(4.0);
    widgets::note(ui, w.buttons_note);
}

/// What drives the car: the keys, or the buttons while a controller is
/// connected.
fn commands(ui: &mut Ui, state: &State, w: &Words) {
    let pad = state.pads != Pads::default();
    widgets::heading(ui, if pad { w.buttons } else { w.keys });
    ui.add_space(4.0);
    let mut rows = Vec::new();
    if pad {
        rows.push(["", "Xbox", "DualSense"].map(str::to_owned));
        let buttons = w.actions.iter();
        rows.extend(buttons.map(|&(action, xbox, sense)| [action, xbox, sense].map(str::to_owned)));
    } else {
        rows.push(["", w.keyboard, ""].map(str::to_owned));
        let [throttle, brake, left, right, rest @ ..] = state.keys;
        let mut named = vec![
            keys::name(throttle, state.lang),
            keys::name(brake, state.lang),
            keys::steering(left, right, state.lang),
        ];
        named.extend(rest.map(|key| keys::name(key, state.lang)));
        named.push("Esc".to_owned());
        let actions = w.actions.iter().zip(named);
        rows.extend(actions.map(|(row, key)| [row.0.to_owned(), key, String::new()]));
    }
    plate(ui, |ui| {
        egui::Grid::new(("commands", pad))
            .num_columns(3)
            .min_col_width(NAMES)
            .spacing(vec2(24.0, 6.0))
            .show(ui, |ui| {
                for (i, row) in rows.iter().enumerate() {
                    for (column, text) in row.iter().enumerate() {
                        let color = if i == 0 || column == 0 { MUTED } else { INK };
                        ui.label(RichText::new(text).font(body(size::LABEL)).color(color));
                    }
                    ui.end_row();
                }
            });
    });
}

/// A pad's strength: its name, a slider, the number and the test.
fn strength(ui: &mut Ui, state: &mut State, w: &Words, motor: Motor, platform: &mut Platform<'_>) {
    let (name, percent, most, connected) = match motor {
        Motor::Xbox => (
            "Xbox",
            &mut state.settings.rumble_xbox,
            150,
            state.pads.xbox,
        ),
        Motor::Other => (
            w.others_strength,
            &mut state.settings.rumble_dualsense,
            250,
            state.pads.other.is_some(),
        ),
    };
    ui.scope(|ui| {
        // Everything on the line as tall as the button: one middle.
        ui.spacing_mut().interact_size.y = 34.0;
        ui.spacing_mut().slider_width = 260.0;
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.bg_fill = LINE;
        visuals.selection.bg_fill = RED;
        ui.horizontal(|ui| {
            name_column(ui, name, 34.0);
            // On a copy: a slider rounds what it is given to its steps.
            let mut chosen = *percent;
            let slider = Slider::new(&mut chosen, 50..=most)
                .step_by(5.0)
                .trailing_fill(true)
                .show_value(false);
            let r = ui.add(slider);
            widgets::name_control(&r, Some(name), Some(w.strength));
            if r.changed() && (r.dragged() || r.clicked() || r.has_focus()) {
                *percent = chosen;
            }
            let shown = RichText::new(format!("{percent}%"))
                .font(body(size::LABEL))
                .color(INK);
            ui.add_sized(vec2(56.0, 34.0), Label::new(shown));
            if !connected {
                widgets::note(ui, w.not_connected);
            } else if button(ui, &mut state.on_button, w.test) {
                state.tested = Some((platform.rumble)(motor, *percent));
            }
        });
    });
}

fn advanced_tab(ui: &mut Ui, state: &mut State, w: &Words, platform: &mut Platform<'_>) {
    ui.set_max_width(ui.available_width() - SCROLL_BAR);
    let none = |_| String::new();
    let switch = [(true, w.on), (false, w.off)];
    let spins = [(false, w.spins_original), (true, w.spins_fewer)];
    option(ui, &w.spins, &spins, &mut state.settings.fewer_spins, none);
    let mut p = state.settings.picture();
    let distances = [(10, w.original_word), (25, w.distance_far)];
    option(ui, &w.distance, &distances, &mut p.distance, |n| {
        format!("{}×", settings::decimal(n))
    });
    option(ui, &w.detailed, &switch, &mut p.detailed, none);
    state.settings.set_picture(p);
    let flash = &mut state.settings.storm_flash;
    option(ui, &w.flash, &switch, flash, none);
    option(ui, &w.intro, &switch, &mut state.settings.intro, none);

    ui.add_space(4.0);
    widgets::heading(ui, w.help);
    ui.add_space(2.0);
    let on_button = &mut state.on_button;
    ui.horizontal(|ui| {
        if button(ui, on_button, w.open_folder) {
            (platform.show)(Folder::Game);
        }
        if button(ui, on_button, w.copy) {
            ui.ctx()
                .copy_text(report(&state.settings, state.pads, state.screen));
            state.copied = true;
        }
        if button(ui, on_button, w.credits) {
            state.credits = !state.credits;
        }
    });
    if state.copied {
        widgets::note(ui, w.copied);
    }
    if state.credits {
        ui.add_space(6.0);
        plate(ui, |ui| {
            for line in w.credit_lines {
                widgets::note(ui, line);
            }
            ui.add_space(4.0);
            if button(ui, on_button, w.licences) {
                (platform.show)(Folder::Licences);
            }
        });
    }
}

/// What helps to help the player; nothing about who they are.
fn report(settings: &Settings, pads: Pads, screen: Option<(u32, u32)>) -> String {
    let screen = screen.map_or("?".to_owned(), |(w, h)| format!("{w}x{h}"));
    format!(
        "{TITLE}\nlauncher={}\nscreen={screen}\npads={pads:?}\n{}",
        env!("CARGO_PKG_VERSION"),
        settings.report()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_says_what_will_be_played() {
        let mut s = State::new(Settings::default(), Lang::Portuguese);
        let w = words(s.lang);
        s.screen = Some((3840, 2160));
        assert_eq!(picture_summary(&s, w), "4K, 16:9, 60 FPS");
        assert_eq!(pad_names(&s, w), "Nenhum (teclado)");
        s.settings.set_look(Look::Original);
        s.settings.crt = 2;
        assert_eq!(picture_summary(&s, w), "640×480, 4:3, 30 FPS, Tubo (CRT)");
        s.pads.other = Some(Other::PlayStation);
        s.settings.rumble = Rumble::Reduced;
        s.settings.rumble_dualsense = 180;
        assert_eq!(rumble_summary(&s, w), "Reduzida, 180%");
        s.pads.xbox = true;
        assert_eq!(pad_names(&s, w), "Xbox + PlayStation");
        assert_eq!(rumble_summary(&s, w), "Reduzida, 100% / 180%");
    }

    #[test]
    fn the_tabs_go_round() {
        assert_eq!(Tab::Advanced.step(1), Tab::Play);
        assert_eq!(Tab::Play.step(-1), Tab::Advanced);
        assert_eq!(Tab::Play.step(1), Tab::Picture);
    }

    #[test]
    fn the_details_name_nobody() {
        let text = report(&Settings::default(), Pads::default(), None);
        assert!(text.contains("fps=60") && !text.contains('\\'), "{text}");
    }
}
