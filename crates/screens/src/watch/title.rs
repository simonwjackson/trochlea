//! The title of the video that is open.

use crate::layout::{CAP, Font, lines, measure, shorten};

#[derive(Clone, Debug, PartialEq)]
pub struct Title {
    pub lines: Vec<String>,
    pub x: f64,
    /// The top of the first capitals.
    pub y: f64,
    pub width: f64,
    pub size: f64,
    pub lead: f64,
}

impl Title {
    /// The lower edge of the last capitals.
    pub(super) fn end(&self) -> f64 {
        let more = self.lines.len().saturating_sub(1) as f64;
        more.mul_add(self.lead, CAP.mul_add(self.size, self.y))
    }
}

/// Above the picture there is room for a long title.
pub(super) fn whole_or_shortened(title: &str) -> &str {
    if title.chars().count() < 110 {
        title
    } else {
        shorten(title)
    }
}

/// In as few lines as hold it. A title that does not fit steps down a little, and then loses its last words.
pub(super) fn titled(text: &str, width: f64, most: usize, size: f64, lead: f64) -> Title {
    let of = |lines: Vec<String>, wide: f64, size: f64| Title {
        lines,
        x: 0.0,
        y: 0.0,
        width: wide,
        size,
        lead: size * lead,
    };
    for size in [size, size * 0.94] {
        for n in 1..=most {
            if let Some(found) = lines(text, n, |text| measure(text, size, Font::Strong))
                && found.width <= width
            {
                return of(found.lines, found.width, size);
            }
        }
    }
    let size = size * 0.94;
    let wide = |text: &str| measure(text, size, Font::Strong);
    let mut words: Vec<&str> = text.split(' ').collect();
    while words.len() > 1 {
        words.pop();
        let kept = words.join(" ");
        let kept = kept.trim_end_matches([' ', ',', ':', ';', '&', '.']);
        let short = format!("{kept}…");
        for n in 1..=most {
            if let Some(found) = lines(&short, n, wide)
                && found.width <= width
            {
                return of(found.lines, found.width, size);
            }
        }
    }
    // One word that is wider than all there is.
    let mut word = words.concat();
    while !word.is_empty() && wide(&format!("{word}…")) > width {
        word.pop();
    }
    let short = if word == words.concat() {
        word
    } else {
        word + "…"
    };
    let end = wide(&short);
    of(vec![short], end, size)
}
