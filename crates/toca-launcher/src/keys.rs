//! The keyboard's keys, as the game keeps them in `TOURCARS.CFG`: nine
//! virtual-key codes for the first player, in the order of [`DEFAULT`].

use toca_window::lang::Lang;

/// Throttle, brake, left, right, gear up, gear down, look back, camera and
/// horn, as the game sets them (0x46719b).
pub const DEFAULT: [u32; 9] = [0x26, 0x28, 0x25, 0x27, 0x46, 0x56, 0x5a, 0x43, 0x31];

/// Which device drives: 0 to 3 are keyboards.
const DEVICE: usize = 0xfc;
const KEYS: usize = 0x15c;

/// The keys that drive when no controller is connected. A player whose
/// controller is away gets the game's own ones, whatever the file has.
pub fn in_use(config: Option<&[u8]>) -> [u32; 9] {
    let number = |at: usize| {
        let bytes = config?.get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    if number(DEVICE).is_none_or(|device| device > 3) {
        return DEFAULT;
    }
    let mut keys = DEFAULT;
    for (i, key) in keys.iter_mut().enumerate() {
        match number(KEYS + i * 4) {
            Some(code @ 1..=0xff) => *key = code,
            _ => return DEFAULT,
        }
    }
    keys
}

/// A key by the name on it.
pub fn name(code: u32, lang: Lang) -> String {
    let named = match code {
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0d => "Enter",
        0x10 | 0xa0 | 0xa1 => "Shift",
        0x11 | 0xa2 | 0xa3 => "Ctrl",
        0x12 | 0xa4 | 0xa5 => "Alt",
        0x20 => lang.pick("Espaço", "Space"),
        0x25 => lang.pick("Seta para a esquerda", "Left arrow"),
        0x26 => lang.pick("Seta para cima", "Up arrow"),
        0x27 => lang.pick("Seta para a direita", "Right arrow"),
        0x28 => lang.pick("Seta para baixo", "Down arrow"),
        0x30..=0x39 | 0x41..=0x5a => return char::from(code as u8).to_string(),
        0x60..=0x69 => {
            let digit = code - 0x60;
            return format!("{digit} {}", lang.pick("(numérico)", "(keypad)"));
        }
        0x70..=0x7b => return format!("F{}", code - 0x6f),
        _ => return format!("{} {code}", lang.pick("Tecla", "Key")),
    };
    named.to_owned()
}

/// The two steering keys on one line.
pub fn steering(left: u32, right: u32, lang: Lang) -> String {
    if (left, right) == (0x25, 0x27) {
        let arrows = lang.pick("Setas para os lados", "Left and right arrows");
        return arrows.to_owned();
    }
    format!("{} / {}", name(left, lang), name(right, lang))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_own_keys_are_shown_and_a_broken_file_is_not() {
        let mut file = vec![0; 0x180];
        for (i, key) in DEFAULT.iter().enumerate() {
            file[KEYS + i * 4] = *key as u8;
        }
        file[KEYS] = 0x41;
        assert_eq!(in_use(Some(&file))[0], 0x41);
        assert_eq!(in_use(Some(&file))[1..], DEFAULT[1..]);
        // On a controller that is away the game goes back to its own keys.
        file[DEVICE] = 5;
        assert_eq!(in_use(Some(&file)), DEFAULT);
        file[DEVICE] = 0;
        file[KEYS + 8] = 0;
        assert_eq!(in_use(Some(&file)), DEFAULT);
        assert_eq!(in_use(Some(&file[..0x160])), DEFAULT);
        assert_eq!(in_use(None), DEFAULT);
    }

    #[test]
    fn keys_go_by_their_names() {
        let pt = Lang::Portuguese;
        assert_eq!(name(0x46, pt), "F");
        assert_eq!(name(0x31, pt), "1");
        assert_eq!(name(0x26, pt), "Seta para cima");
        assert_eq!(name(0x65, pt), "5 (numérico)");
        assert_eq!(name(0x74, pt), "F5");
        assert_eq!(steering(0x25, 0x27, pt), "Setas para os lados");
        assert_eq!(steering(0x4a, 0x4c, pt), "J / L");
    }
}
