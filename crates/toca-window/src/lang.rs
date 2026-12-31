//! The languages the windows speak.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Portuguese,
    English,
}

/// The languages as each names itself.
pub const LANGUAGES: [(Lang, &str); 2] = [
    (Lang::Portuguese, "Português (BR)"),
    (Lang::English, "English"),
];

impl Lang {
    pub fn from_key(key: &str) -> Option<Lang> {
        match key.to_ascii_lowercase().as_str() {
            "pt" | "pt-br" => Some(Lang::Portuguese),
            "en" => Some(Lang::English),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        self.pick("pt", "en")
    }

    /// Windows' own language, by its LANGID: Portuguese of any country, and
    /// English for all others.
    pub fn from_windows(id: u16) -> Lang {
        const PORTUGUESE: u16 = 0x16;
        if id & 0x3ff == PORTUGUESE {
            Lang::Portuguese
        } else {
            Lang::English
        }
    }

    /// The one of the two texts in this language.
    pub fn pick<T>(self, portuguese: T, english: T) -> T {
        match self {
            Lang::Portuguese => portuguese,
            Lang::English => english,
        }
    }
}
