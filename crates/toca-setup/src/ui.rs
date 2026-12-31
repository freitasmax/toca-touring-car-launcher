//! The installer's window on the screen, with the system's dialogs.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rea_launcher_ui::eframe;
use rea_launcher_ui::egui::{self, ViewportCommand};
use rea_launcher_ui::theme;
use rea_launcher_ui::window::WindowFit;
use rea_launcher_win32::instance::{Window as Existing, single};
use rea_launcher_win32::{dialog, display, wine};
use toca_from_disc::PAYLOAD;
use toca_from_disc::edition::EDITIONS;
use toca_from_disc::system::Windows;
use toca_from_disc::text::{Lang, words};
use toca_from_disc::uninstall::Places;
use toca_from_disc::win32;
use toca_from_disc::window::{self, Platform, Setup, State};
use toca_window::look::{METRICS, PALETTE};
use toca_window::onscreen;

/// Where the game goes and where the player's things wait for it.
fn places() -> Places {
    let disk = std::env::var_os("SystemDrive").unwrap_or_else(|| "C:".into());
    let mut disk = PathBuf::from(disk);
    disk.push("\\");
    let own = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    Places {
        disk,
        kept: own.unwrap_or_else(std::env::temp_dir).join(window::TITLE),
    }
}

/// Shows the window, to install or to uninstall the game in `game`, until the player is done; an error when none can be
/// made (neither OpenGL nor Direct3D).
pub fn run(lang: Lang, game: Option<PathBuf>) -> Result<(), String> {
    let words = words(lang);
    let what = if game.is_some() {
        words.uninstaller
    } else {
        words.installer
    };
    let title = format!("{} - {what}", window::TITLE);
    // Two copies at a time would get in each other's way.
    let _only = match single("toca-touring-car-setup") {
        Ok(guard) => guard,
        Err(running) => {
            running.bring_to_front(Existing::Own(&title));
            return Ok(());
        }
    };
    let screen = display::screen_size();
    let fit = WindowFit::new(
        window::SIZE,
        wine::is_wine(),
        screen,
        display::wine_dpi_scale(),
    )
    .with_native_fit(true);
    let options = fit.clone();
    let setup = Setup {
        editions: &EDITIONS,
        payload: PAYLOAD,
        places: places(),
        program: std::env::current_exe().ok(),
        system: Arc::new(Windows::new()),
    };
    let state = match game {
        None => State::new(lang, setup),
        Some(dir) => State::uninstall(lang, setup, dir),
    };
    onscreen::run(
        &title,
        || options.native_options(&title),
        |line| eprintln!("{line}"),
        |cc| {
            theme::install_with(&cc.egui_ctx, &PALETTE, &METRICS);
            Box::new(Window { state, fit })
        },
    )
    .map(drop)
}

struct Window {
    state: State,
    fit: WindowFit,
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.fit.first_frame(&ctx);
        let mut platform = Platform {
            pick_disc: &mut |words| {
                win32::pick_file(
                    words.pick_disc,
                    &[
                        (words.disc_images, "*.cue;*.bin;*.iso"),
                        (words.all_files, "*.*"),
                    ],
                )
            },
            pick_folder: &mut |words| dialog::pick_folder(words.pick_folder),
        };
        let done = window::draw(ui, &mut self.state, &mut platform);
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing && !self.state.left() && !self.state.close() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        } else if done || self.state.left() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if self.state.busy() {
            // The work has its own thread and sends no events here.
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}
