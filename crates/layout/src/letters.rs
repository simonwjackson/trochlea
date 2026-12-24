//! How wide a text is, without a toolkit.
//!
//! The width of a text is the sum of the widths of its letters, from the same three font files that the screens draw with.
//! A toolkit also moves some pairs of letters closer together. In 251 titles, names and reasons of real days that made a
//! text up to 1.8 % narrower, and never wider. So what fits here also fits on the screen, and is never cut.

use std::sync::LazyLock;

/// Medium letters for titles and facts.
pub const PAGE: &[u8] = include_bytes!("../fonts/AsapPage-Text.ttf");
/// Bold letters for the title in the light, and for Play.
pub const PAGE_STRONG: &[u8] = include_bytes!("../fonts/AsapPage-Strong.ttf");
/// Narrower letters, for a title that needs a little room.
pub const PAGE_TIGHT: &[u8] = include_bytes!("../fonts/AsapPageTight-Text.ttf");

/// Which of the three fonts a text has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Font {
    Text,
    Strong,
    Tight,
}

const LATIN: std::ops::Range<u32> = 0x20..0x250;
const MARKS: std::ops::Range<u32> = 0x2010..0x2123;
/// Letters that the fonts do not have come from another font of the system. These are guesses, and wide ones.
const ELSEWHERE: f64 = 0.55;
const SQUARE: f64 = 1.0;
const AWAY: f64 = 1.05;

/// The widths of the letters of one font, as parts of its size.
struct Letters {
    latin: Vec<f64>,
    marks: Vec<f64>,
}

impl Letters {
    fn of(file: &[u8]) -> Self {
        // A file that is part of the program can be read. A test reads all three.
        let face = ttf_parser::Face::parse(file, 0).ok();
        let width = |code: u32| {
            let (face, letter) = (face.as_ref()?, char::from_u32(code)?);
            let moves = face.glyph_hor_advance(face.glyph_index(letter)?)?;
            let part = f64::from(moves) / f64::from(face.units_per_em());
            Some((part * 1000.0).round() / 1000.0)
        };
        let or_a_guess = |code: u32| width(code).unwrap_or(ELSEWHERE);
        Self {
            latin: LATIN.map(or_a_guess).collect(),
            marks: MARKS.map(or_a_guess).collect(),
        }
    }

    fn width(&self, letter: char) -> f64 {
        let code = u32::from(letter);
        if LATIN.contains(&code) {
            self.latin[(code - LATIN.start) as usize]
        } else if MARKS.contains(&code) {
            self.marks[(code - MARKS.start) as usize]
        } else if letter == '↗' {
            AWAY
        } else if letter > '\u{2e80}' {
            SQUARE
        } else {
            ELSEWHERE
        }
    }
}

static TEXT: LazyLock<Letters> = LazyLock::new(|| Letters::of(PAGE));
static STRONG: LazyLock<Letters> = LazyLock::new(|| Letters::of(PAGE_STRONG));
static TIGHT: LazyLock<Letters> = LazyLock::new(|| Letters::of(PAGE_TIGHT));

/// The width of a text of this size, in px.
#[must_use]
pub fn measure(text: &str, size: f64, font: Font) -> f64 {
    let letters: &Letters = match font {
        Font::Text => &TEXT,
        Font::Strong => &STRONG,
        Font::Tight => &TIGHT,
    };
    text.chars()
        .map(|letter| letters.width(letter))
        .sum::<f64>()
        * size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_fonts_can_be_read_and_differ() {
        let word = |font| measure("Harbor", 1.0, font);
        assert!((word(Font::Text) - (0.611 + 0.481 + 0.309 + 0.493 + 0.49 + 0.309)).abs() < 1e-9);
        assert!(word(Font::Strong) >= word(Font::Text) && word(Font::Tight) < word(Font::Text));
    }

    #[test]
    fn letters_of_other_fonts_get_room() {
        assert!((measure("島", 10.0, Font::Text) - 10.0).abs() < 1e-9);
        assert!((measure("ж", 10.0, Font::Text) - 5.5).abs() < 1e-9);
        assert!((measure("↗", 10.0, Font::Text) - 10.5).abs() < 1e-9);
    }
}
