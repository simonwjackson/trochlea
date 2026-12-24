//! Which scripts somebody reads. Titles in others are never picked (D15).

use unicode_script::{Script, UnicodeScript};

/// The scripts of his language, and always Latin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reads(Vec<Script>);

/// How many of a hundred letters may be of another script: a name in a title is no foreign title.
const FOREIGN_AT_MOST: usize = 10;

impl Reads {
    /// From the name of a language as a system gives it, such as `ja_JP.UTF-8` or `uk`.
    #[must_use]
    pub fn of_language(name: &str) -> Self {
        use Script::{
            Arabic, Armenian, Bengali, Bopomofo, Cyrillic, Devanagari, Ethiopic, Georgian, Greek,
            Gujarati, Gurmukhi, Han, Hangul, Hebrew, Hiragana, Kannada, Katakana, Khmer, Lao,
            Latin, Malayalam, Myanmar, Oriya, Sinhala, Tamil, Telugu, Thai, Tibetan,
        };
        let language: String = name
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect::<String>()
            .to_ascii_lowercase();
        let own: &[Script] = match language.as_str() {
            "ru" | "uk" | "be" | "bg" | "sr" | "mk" | "kk" | "ky" | "mn" | "tg" => &[Cyrillic],
            "el" => &[Greek],
            "ja" => &[Han, Hiragana, Katakana],
            "zh" => &[Han, Bopomofo],
            "ko" => &[Hangul, Han],
            "ar" | "fa" | "ur" | "ps" | "ckb" | "ug" => &[Arabic],
            "he" | "iw" | "yi" => &[Hebrew],
            "hi" | "mr" | "ne" | "sa" => &[Devanagari],
            "bn" | "as" => &[Bengali],
            "pa" => &[Gurmukhi],
            "gu" => &[Gujarati],
            "or" => &[Oriya],
            "ta" => &[Tamil],
            "te" => &[Telugu],
            "kn" => &[Kannada],
            "ml" => &[Malayalam],
            "si" => &[Sinhala],
            "th" => &[Thai],
            "lo" => &[Lao],
            "bo" | "dz" => &[Tibetan],
            "my" => &[Myanmar],
            "km" => &[Khmer],
            "ka" => &[Georgian],
            "hy" => &[Armenian],
            "am" | "ti" => &[Ethiopic],
            _ => &[],
        };
        Self([Latin].iter().chain(own).copied().collect())
    }

    /// Whether he can read this title. One without any letter, such as "1984", everybody can.
    #[must_use]
    pub fn can_read(&self, title: &str) -> bool {
        let (mut letters, mut foreign) = (0_usize, 0_usize);
        for c in title.chars().filter(|c| c.is_alphabetic()) {
            letters += 1;
            let script = c.script();
            // Common and inherited letters belong to every script.
            if !matches!(script, Script::Common | Script::Inherited) && !self.0.contains(&script) {
                foreign += 1;
            }
        }
        foreign * 100 <= letters * FOREIGN_AT_MOST
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d15_a_title_in_a_script_he_does_not_read_is_never_picked() {
        let english = Reads::of_language("en_US.UTF-8");
        for title in [
            "Firing 200 bowls",
            "Café à Zürich, straße",
            "1984",
            "🔥🔥🔥",
            "What the word Ω means in a circuit",
        ] {
            assert!(english.can_read(title), "{title}");
        }
        for title in [
            "Как починить часы",
            "時計を直す",
            "Clock 時計 часы ώρα",
            "घड़ी",
        ] {
            assert!(!english.can_read(title), "{title}");
        }
    }

    #[test]
    fn d15_others_get_their_own_script_and_latin_too() {
        let japanese = Reads::of_language("ja_JP.UTF-8");
        assert!(
            japanese.can_read("時計を直すカフェ") && japanese.can_read("How clocks are repaired")
        );
        assert!(!japanese.can_read("Как починить часы"));
        assert!(Reads::of_language("uk").can_read("Як полагодити годинник"));
        assert_eq!(Reads::of_language("C"), Reads::of_language("en"));
    }
}
