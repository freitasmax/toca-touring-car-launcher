//! What the player chose, kept in `tocafix.ini`, the file the engine reads
//! when the game starts. Only the launcher's own keys are written: the
//! engine keeps others there.

use std::io;
use std::path::Path;
use std::ptr::null;

use rea_launcher_win32::wide::{from_wide, wide};
use toca_window::lang::Lang;
use windows_sys::Win32::System::WindowsProgramming::{
    GetPrivateProfileStringW, WritePrivateProfileStringW,
};

/// The part of the settings the three cards are about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picture {
    /// 0: the monitor's own rate.
    pub fps: u32,
    /// Lines; 0: the screen's own. 480 is the game's 640x480.
    pub height: u32,
    pub widescreen: bool,
    /// Samples; 1 is off.
    pub msaa: u32,
    pub filter: Filter,
    /// In tenths of the game's own distance.
    pub distance: u32,
    /// Every car always in full detail.
    pub detailed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Off,
    Smooth,
    Anisotropic,
}

pub const RECOMMENDED: Picture = Picture {
    fps: 60,
    height: 0,
    widescreen: true,
    msaa: 4,
    filter: Filter::Anisotropic,
    distance: 25,
    detailed: true,
};

pub const ORIGINAL: Picture = Picture {
    fps: 30,
    height: 480,
    widescreen: false,
    msaa: 1,
    filter: Filter::Off,
    distance: 10,
    detailed: false,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Recommended,
    Original,
    Custom,
}

/// The engine's `vibration`: 2, 1 and 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rumble {
    Original,
    /// Without the tarmac's constant hum.
    Reduced,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    look: Look,
    /// The player's own picture, kept while another card is chosen.
    own: Picture,
    pub crt: u32,
    pub storm_flash: bool,
    pub fewer_spins: bool,
    pub intro: bool,
    pub rumble: Rumble,
    pub rumble_xbox: u32,
    pub rumble_dualsense: u32,
    pub lang: Option<Lang>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            look: Look::Recommended,
            own: RECOMMENDED,
            crt: 0,
            storm_flash: true,
            fewer_spins: false,
            intro: true,
            rumble: Rumble::Original,
            rumble_xbox: 100,
            rumble_dualsense: 100,
            lang: None,
        }
    }
}

fn look_of(picture: &Picture) -> Look {
    match *picture {
        RECOMMENDED => Look::Recommended,
        ORIGINAL => Look::Original,
        _ => Look::Custom,
    }
}

impl Settings {
    pub fn look(&self) -> Look {
        self.look
    }

    /// Takes a card. "As in 1997" also brings back the game's own spins and
    /// lightning; the old monitor is a taste of its own and stays.
    pub fn set_look(&mut self, look: Look) {
        self.look = look;
        if look == Look::Original {
            self.fewer_spins = false;
            self.storm_flash = true;
        }
    }

    pub fn picture(&self) -> Picture {
        match self.look {
            Look::Recommended => RECOMMENDED,
            Look::Original => ORIGINAL,
            Look::Custom => self.own,
        }
    }

    /// A picture chosen by hand becomes the player's own.
    pub fn set_picture(&mut self, picture: Picture) {
        if picture != self.picture() {
            self.own = picture;
            self.look = Look::Custom;
        }
    }

    pub fn load(ini: &Path) -> Settings {
        let base = Settings::default();
        let read = |section, key| read(ini, section, key);
        let number = |section, key, usual: u32| {
            read(section, key)
                .and_then(|v| v.parse().ok())
                .unwrap_or(usual)
        };
        let switch = |section, key, usual: bool| number(section, key, usual.into()) != 0;
        let picture = Picture {
            fps: number("render", "fps", RECOMMENDED.fps),
            height: number("render", "height", RECOMMENDED.height),
            widescreen: switch("render", "widescreen", RECOMMENDED.widescreen),
            msaa: number("render", "msaa", RECOMMENDED.msaa).max(1),
            filter: match (
                switch("render", "texture_filter", true),
                number("render", "anisotropy", 16),
            ) {
                (false, _) => Filter::Off,
                (true, 0 | 1) => Filter::Smooth,
                _ => Filter::Anisotropic,
            },
            distance: read("render", "draw_distance")
                .and_then(|v| tenths(&v))
                .unwrap_or(RECOMMENDED.distance),
            detailed: switch("render", "car_lod_max", RECOMMENDED.detailed),
        };
        let look = look_of(&picture);
        let own = match look {
            Look::Custom => Some(picture),
            _ => read(OWN_SECTION, "own").and_then(|v| parse(&v)),
        };
        Settings {
            look,
            own: own.unwrap_or(base.own),
            crt: number("render", "crt", base.crt),
            storm_flash: switch("render", "storm_flash", base.storm_flash),
            fewer_spins: switch("physics", "reduce_canned_spins", base.fewer_spins),
            intro: switch("video", "intro", base.intro),
            rumble: match number("input", "vibration", 2) {
                0 => Rumble::Off,
                1 => Rumble::Reduced,
                _ => Rumble::Original,
            },
            rumble_xbox: number("input", "rumble_xbox", base.rumble_xbox),
            rumble_dualsense: number("input", "rumble_dualsense", base.rumble_dualsense),
            lang: read(OWN_SECTION, "language").and_then(|v| Lang::from_key(&v)),
        }
    }

    fn entries(&self) -> Vec<(&'static str, &'static str, String)> {
        let p = self.picture();
        let switch = |on: bool| u32::from(on).to_string();
        let rumble = match self.rumble {
            Rumble::Off => "0",
            Rumble::Reduced => "1",
            Rumble::Original => "2",
        };
        let anisotropy = match p.filter {
            Filter::Anisotropic => "16",
            _ => "1",
        };
        let mut entries = vec![
            ("render", "fps", p.fps.to_string()),
            ("render", "widescreen", switch(p.widescreen)),
            ("render", "height", p.height.to_string()),
            ("render", "msaa", p.msaa.to_string()),
            ("render", "texture_filter", switch(p.filter != Filter::Off)),
            ("render", "anisotropy", anisotropy.to_owned()),
            ("render", "crt", self.crt.to_string()),
            ("render", "draw_distance", decimal(p.distance)),
            ("render", "car_lod_max", switch(p.detailed)),
            ("render", "storm_flash", switch(self.storm_flash)),
            ("physics", "reduce_canned_spins", switch(self.fewer_spins)),
            ("video", "intro", switch(self.intro)),
            ("input", "vibration", rumble.to_owned()),
            ("input", "rumble_xbox", self.rumble_xbox.to_string()),
            (
                "input",
                "rumble_dualsense",
                self.rumble_dualsense.to_string(),
            ),
            (OWN_SECTION, "own", format(&self.own)),
        ];
        if let Some(lang) = self.lang {
            entries.push((OWN_SECTION, "language", lang.key().to_owned()));
        }
        entries
    }

    /// Writes what differs from the file.
    pub fn save(&self, ini: &Path) -> io::Result<()> {
        for (section, key, value) in self.entries() {
            if read(ini, section, key).as_deref() != Some(&value) {
                write(ini, section, key, &value)?;
            }
        }
        Ok(())
    }

    /// The settings as text, for whoever helps the player.
    pub fn report(&self) -> String {
        self.entries()
            .into_iter()
            .map(|(_, key, value)| format!("{key}={value}\n"))
            .collect()
    }
}

const OWN_SECTION: &str = "launcher";

/// "2.5" is 25.
fn tenths(text: &str) -> Option<u32> {
    let value: f32 = text.trim().parse().ok()?;
    (0.1..=100.0)
        .contains(&value)
        .then(|| (value * 10.0).round() as u32)
}

pub fn decimal(tenths: u32) -> String {
    match tenths % 10 {
        0 => (tenths / 10).to_string(),
        rest => format!("{}.{rest}", tenths / 10),
    }
}

fn format(p: &Picture) -> String {
    let filter = match p.filter {
        Filter::Off => 0,
        Filter::Smooth => 1,
        Filter::Anisotropic => 2,
    };
    let (wide, detailed) = (u32::from(p.widescreen), u32::from(p.detailed));
    let all = [p.fps, p.height, wide, p.msaa, filter, p.distance, detailed];
    all.map(|n| n.to_string()).join(",")
}

fn parse(text: &str) -> Option<Picture> {
    let numbers: Vec<u32> = text
        .split(',')
        .map(|n| n.trim().parse().ok())
        .collect::<Option<_>>()?;
    let [fps, height, wide, msaa, filter, distance, detailed] = numbers[..] else {
        return None;
    };
    Some(Picture {
        fps,
        height,
        widescreen: wide != 0,
        msaa: msaa.max(1),
        filter: match filter {
            0 => Filter::Off,
            1 => Filter::Smooth,
            _ => Filter::Anisotropic,
        },
        distance: distance.max(1),
        detailed: detailed != 0,
    })
}

/// As the engine reads it: Windows' own functions for these files.
fn read(ini: &Path, section: &str, key: &str) -> Option<String> {
    let mut value = [0u16; 128];
    // SAFETY: NUL-terminated strings, and the buffer's own length.
    let length = unsafe {
        GetPrivateProfileStringW(
            wide(section).as_ptr(),
            wide(key).as_ptr(),
            null(),
            value.as_mut_ptr(),
            value.len() as u32,
            wide(ini).as_ptr(),
        )
    };
    (length > 0).then(|| from_wide(&value).to_string_lossy().trim().to_owned())
}

fn write(ini: &Path, section: &str, key: &str, value: &str) -> io::Result<()> {
    // SAFETY: NUL-terminated strings that outlive the call.
    let written = unsafe {
        WritePrivateProfileStringW(
            wide(section).as_ptr(),
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            wide(ini).as_ptr(),
        )
    };
    if written == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    struct Ini(PathBuf);

    impl Ini {
        fn new(name: &str, text: &str) -> Ini {
            let name = format!("toca-launcher-{}-{name}.ini", std::process::id());
            let path = std::env::temp_dir().join(name);
            fs::write(&path, text).unwrap();
            Ini(path)
        }
    }

    impl Drop for Ini {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn a_new_game_starts_as_recommended() {
        let ini = Ini::new("new", "");
        let settings = Settings::load(&ini.0);
        assert_eq!(settings, Settings::default());
        assert_eq!(settings.picture(), RECOMMENDED);
        settings.save(&ini.0).unwrap();
        assert_eq!(Settings::load(&ini.0), settings);
        assert_eq!(read(&ini.0, "render", "draw_distance").unwrap(), "2.5");
        assert_eq!(read(&ini.0, "render", "crt").unwrap(), "0");
    }

    #[test]
    fn everything_chosen_is_found_again_and_the_rest_is_kept() {
        let ini = Ini::new(
            "all",
            "[input]\npad_assigned=10\n[cheats]\nenabled=0x000001\n",
        );
        let mut s = Settings::load(&ini.0);
        let own = Picture {
            fps: 0,
            height: 1440,
            widescreen: false,
            msaa: 8,
            filter: Filter::Smooth,
            distance: 10,
            detailed: false,
        };
        s.set_picture(own);
        s.crt = 2;
        s.storm_flash = false;
        s.fewer_spins = true;
        s.intro = false;
        s.rumble = Rumble::Reduced;
        s.rumble_xbox = 75;
        s.rumble_dualsense = 250;
        s.lang = Some(Lang::English);
        s.save(&ini.0).unwrap();
        assert_eq!(Settings::load(&ini.0), s);
        // The player's own picture outlives a try of another card.
        s.set_look(Look::Recommended);
        s.save(&ini.0).unwrap();
        let mut again = Settings::load(&ini.0);
        assert_eq!(again.look(), Look::Recommended);
        again.set_look(Look::Custom);
        assert_eq!(again.picture(), own);
        assert_eq!(read(&ini.0, "input", "pad_assigned").unwrap(), "10");
        assert_eq!(read(&ini.0, "cheats", "enabled").unwrap(), "0x000001");
    }

    #[test]
    fn as_in_1997_is_the_game_of_1997() {
        let mut s = Settings {
            crt: 2,
            fewer_spins: true,
            storm_flash: false,
            rumble: Rumble::Reduced,
            ..Settings::default()
        };
        s.set_look(Look::Original);
        assert_eq!(s.picture(), ORIGINAL);
        assert!(!s.fewer_spins && s.storm_flash);
        assert_eq!((s.crt, s.rumble), (2, Rumble::Reduced));
    }

    #[test]
    fn values_written_by_hand_are_respected() {
        let ini = Ini::new(
            "hand",
            "[render]\nfps=144\ndraw_distance=1.8\nmsaa=zero\nwidescreen= 0\n",
        );
        let s = Settings::load(&ini.0);
        assert_eq!(s.look(), Look::Custom);
        let p = s.picture();
        assert_eq!((p.fps, p.distance, p.msaa), (144, 18, 4));
        assert!(!p.widescreen);
        s.save(&ini.0).unwrap();
        assert_eq!(read(&ini.0, "render", "draw_distance").unwrap(), "1.8");
        for broken in ["", "1,2", "1,2,3,4,5,6,x", "1,2,3,4,5,6,7,8"] {
            assert_eq!(parse(broken), None);
        }
    }
}
