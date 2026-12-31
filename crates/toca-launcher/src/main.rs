//! The launcher: the options, and the game. Installed as "Jogar TOCA.exe".
//!
//! `/direto` starts the game without the window.
#![windows_subsystem = "windows"]

mod game;
mod keys;
mod motors;
mod picture;
mod settings;
mod text;
mod window;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use rea_launcher::pad::motor_speed;
use rea_launcher_ui::egui::{self, Key, TextureHandle, TextureOptions, ViewportCommand};
use rea_launcher_ui::pad::{self, Nav, PadNav};
use rea_launcher_ui::window::WindowFit;
use rea_launcher_ui::{eframe, theme};
use rea_launcher_win32::dialog::{self, Icon};
use rea_launcher_win32::instance::{Window as Existing, single};
use rea_launcher_win32::{display, wine, xinput};
use toca_window::lang::Lang;
use toca_window::look::{METRICS, PALETTE};
use toca_window::onscreen;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

use game::Game;
use motors::Motors;
use settings::Settings;
use text::words;
use window::{Folder, Motor, Pads, Platform, State, TITLE};

/// Tells RivaTuner Statistics Server (MSI Afterburner's overlay) to leave
/// this window alone; the game is another program and keeps the overlay.
/// The name and the zero are RivaTuner's own; `build.rs` exports it.
#[used]
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static RTSSHooksCompatibility: u32 = 0;

struct Window<'a> {
    state: State,
    fit: WindowFit,
    art: Option<TextureHandle>,
    game: &'a Game,
    /// Dropped with the window, before the game starts.
    motors: Motors,
    looked: Option<Instant>,
    nav: PadNav,
    /// The pad's own steps (Play, tabs) waiting for this frame.
    pending: Vec<Nav>,
    play: &'a mut bool,
    lang: &'a mut Lang,
}

impl Window<'_> {
    fn play(&mut self, ctx: &egui::Context) {
        let w = words(self.state.lang);
        if !self.state.complete {
            return;
        }
        if self.game.is_running() {
            self.state.error = Some(w.running.to_owned());
        } else if let Err(e) = self.state.settings.save(&self.game.settings()) {
            self.state.error = Some(format!("{} ({e})", w.cant_save));
        } else {
            *self.play = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

impl eframe::App for Window<'_> {
    /// The pad, as keys: the d-pad moves the focus, A presses the control
    /// in focus; Start and LB/RB are handled in `ui`.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let navs = self.nav.update(xinput::buttons() | self.motors.buttons());
        // A pad in the player's hands while another window is in front.
        if !raw.focused {
            return;
        }
        pad::inject(ctx, raw, &navs);
        self.pending.extend(navs);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.fit.first_frame(&ctx);
        // Asking for a pad that isn't there takes a moment: not every frame.
        let again = |at: Instant| at.elapsed() > Duration::from_secs(1);
        if self.looked.is_none_or(again) {
            self.state.pads.xbox = xinput::connected() > 0;
            self.looked = Some(Instant::now());
        }
        self.state.pads = Pads {
            other: self.motors.pad(),
            ..self.state.pads
        };
        let (motors, game) = (&self.motors, self.game);
        let mut platform = Platform {
            rumble: &mut |motor, percent| {
                // As a kerb's knock would feel: the strongest still differs.
                let percent = percent * 2 / 5;
                match motor {
                    Motor::Xbox => xinput::test_rumble(percent, motors::TEST) > 0,
                    Motor::Other => motors.test(motor_speed(percent)),
                }
            },
            show: &mut |folder| {
                let folder = match folder {
                    Folder::Game => game.folder.clone(),
                    Folder::Licences => game.licences(),
                };
                game::show_folder(&folder);
            },
        };
        let clicked = window::draw(ui, &mut self.state, self.art.as_ref(), &mut platform);
        *self.lang = self.state.lang;
        let enter = ctx.input(|i| i.key_pressed(Key::Enter)) && !self.state.on_button;
        let mut play = clicked || enter;
        // Taken, so a second egui pass in one frame can't play twice.
        for nav in std::mem::take(&mut self.pending) {
            match nav {
                Nav::Play => play = true,
                Nav::NextTab => self.state.tab = self.state.tab.step(1),
                Nav::PreviousTab => self.state.tab = self.state.tab.step(-1),
                _ => {}
            }
        }
        for (key, by) in [(Key::PageDown, 1), (Key::PageUp, -1)] {
            if ctx.input(|i| i.key_pressed(key)) {
                self.state.tab = self.state.tab.step(by);
            }
        }
        if play && !*self.play {
            self.play(&ctx);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !*self.play {
            // Nobody is left to hear that it failed.
            let _ = self.state.settings.save(&self.game.settings());
        }
        // A pad sends no events: look again soon.
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}

/// The window, until it is closed; whether to play. `lang` follows the
/// player's choice.
fn choose(game: &Game, settings: Settings, lang: &mut Lang) -> Result<bool, String> {
    let art = std::fs::read(game.title_screen()).ok();
    let art = art.and_then(|file| picture::read(&file));
    let mut state = State::new(settings, *lang);
    state.screen = display::screen_size();
    state.complete = game.is_complete();
    state.keys = keys::in_use(std::fs::read(game.config()).ok().as_deref());
    let fit = WindowFit::new(
        window::SIZE,
        wine::is_wine(),
        state.screen,
        display::wine_dpi_scale(),
    )
    .with_native_fit(true);
    let options = fit.clone();
    let mut play = false;
    onscreen::run(
        TITLE,
        || options.native_options(TITLE),
        |line| eprintln!("{line}"),
        |cc| {
            theme::install_with(&cc.egui_ctx, &PALETTE, &METRICS);
            let art = art.map(|p| {
                let image = egui::ColorImage::from_rgb([p.width, p.height], &p.rgb);
                cc.egui_ctx
                    .load_texture("title", image, TextureOptions::LINEAR)
            });
            Box::new(Window {
                state,
                fit,
                art,
                game,
                motors: Motors::start(&game.pads_library()),
                looked: None,
                nav: PadNav::default(),
                pending: Vec::new(),
                play: &mut play,
                lang,
            })
        },
    )?;
    Ok(play)
}

fn main() -> ExitCode {
    let own = std::env::current_exe().unwrap_or_default();
    let folder = own.parent().map(PathBuf::from).unwrap_or_default();
    let game = Game { folder };
    let settings = Settings::load(&game.settings());
    // SAFETY: a plain query.
    let system = Lang::from_windows(unsafe { GetUserDefaultUILanguage() });
    let mut lang = settings.lang.unwrap_or(system);
    let fail = |lang: Lang, pick: fn(&text::Words) -> &'static str, why: &str| {
        let text = format!("{}\n({why})", pick(words(lang)));
        dialog::message(TITLE, &text, Icon::Error);
        ExitCode::FAILURE
    };

    let only = match single("toca-touring-car-launcher") {
        Ok(guard) => guard,
        Err(running) => {
            if !running.bring_to_front(Existing::Own(TITLE)) {
                dialog::message(TITLE, words(lang).running, Icon::Warning);
            }
            return ExitCode::SUCCESS;
        }
    };
    let direct = std::env::args().skip(1).any(|a| a == "/direto");
    if !direct {
        match choose(&game, settings, &mut lang) {
            Ok(true) => {}
            Ok(false) => return ExitCode::SUCCESS,
            Err(e) => return fail(lang, |w| w.no_window, &e),
        }
    }
    let played = game.play();
    drop(only);
    match played {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(lang, |w| w.cant_play, &e),
    }
}
