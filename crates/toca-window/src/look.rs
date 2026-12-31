//! TOCA's colours for the family's design: racing red on asphalt. The Colin
//! McRae Rally launcher wears the same one in blue and gold.

use rea_launcher_ui::egui::Color32;
use rea_launcher_ui::theme::{ButtonText, Metrics, Palette, tint};

pub const BASE: Color32 = Color32::from_rgb(0x17, 0x18, 0x1c);
pub const PANEL: Color32 = Color32::from_rgb(0x22, 0x24, 0x29);
pub const LINE: Color32 = Color32::from_rgb(0x86, 0x8a, 0x94);
/// Buttons, the header's line, the progress bar: white is read on it.
pub const RED: Color32 = Color32::from_rgb(0xd4, 0x2f, 0x34);
pub const RED_HOVER: Color32 = Color32::from_rgb(0xbd, 0x27, 0x2c);
/// The same red as text and thin marks, light enough to be read.
pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0x7a, 0x7c);
pub const INK: Color32 = Color32::from_rgb(0xf4, 0xf4, 0xf6);
pub const MUTED: Color32 = Color32::from_rgb(0xb4, 0xb7, 0xbf);
/// Warnings and errors: amber, never to be taken for the red of a button.
pub const WARNING: Color32 = Color32::from_rgb(0xff, 0xc1, 0x5e);

pub const PALETTE: Palette = Palette {
    base: BASE,
    panel: PANEL,
    line: LINE,
    ink: INK,
    muted: MUTED,
    action: RED,
    action_hover: RED_HOVER,
    on_action: Color32::WHITE,
    select: RED,
    on_select: Color32::WHITE,
    error: WARNING,
    disabled_ink: Color32::from_rgb(0x8a, 0x8d, 0x96),
    disabled_line: Color32::from_rgb(0x4a, 0x4d, 0x55),
    focus: INK,
    selection: tint(RED, 128),
};

pub const METRICS: Metrics = Metrics {
    button_text: ButtonText::Ink,
    ..Metrics::DEFAULT
};

#[cfg(test)]
mod tests {
    use super::*;
    use rea_launcher_ui::theme::{contrast_problems, text_size_problems};

    #[test]
    fn the_palette_reads_well() {
        assert_eq!(contrast_problems(&PALETTE, &METRICS), Vec::<String>::new());
        assert_eq!(text_size_problems(&METRICS), Vec::<String>::new());
    }
}
