//! The words of one row: the title, and behind it, quieter, whose it is. The name gives way first, then the end of the title.
//!
//! Only this file knows how a waiting row looks.

use super::Item;
use crate::layout::{Font, lines, measure};

/// From a title to the name behind it.
const APART: f64 = 14.0;
/// A name that has less room than this is left out.
const LEAST: f64 = 60.0;

/// A piece of text on one line of a row.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub x: f64,
    pub line: usize,
    pub kind: Kind,
    pub font: Font,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Title,
    By,
    When,
}

/// All words of a row, from its left edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Runs {
    pub runs: Vec<Run>,
    pub lines: usize,
    pub size: f64,
    pub lead: f64,
}

/// A row that waits, in at most so many lines.
pub(super) fn waiting<Act>(
    item: &Item<Act>,
    width: f64,
    size: f64,
    most: usize,
    when: bool,
) -> Runs {
    let title = fit(&item.title, width, size, most, Font::Text);
    let mut line = title.lines.len() - 1;
    let mut x = measure(&title.lines[line], size, title.font);
    let mut runs: Vec<Run> = (0..)
        .zip(title.lines)
        .map(|(line, text)| Run {
            text,
            x: 0.0,
            line,
            kind: Kind::Title,
            font: title.font,
        })
        .collect();
    let wide = |text: &str| measure(text, size, Font::Text);
    let quiet = [
        (Kind::By, item.by.as_str()),
        (Kind::When, if when { &item.when } else { "" }),
    ];
    for (kind, text) in quiet.into_iter().filter(|(_, text)| !text.is_empty()) {
        let mut text = text.to_owned();
        if x + APART + wide(&text) > width {
            if line + 1 < most {
                line += 1;
                x = -APART;
            } else if width - x - APART > LEAST {
                text = shortened(&text, width - x - APART, wide);
            } else {
                break;
            }
        }
        let own = wide(&text);
        runs.push(Run {
            text,
            x: x + APART,
            line,
            kind,
            font: Font::Text,
        });
        x += APART + own;
    }
    Runs {
        runs,
        lines: line + 1,
        size,
        lead: size * 1.26,
    }
}

/// A row in the light: the whole title, large, in balanced lines.
pub(super) fn shining<Act>(item: &Item<Act>, width: f64, size: f64) -> Runs {
    let wide = |text: &str| measure(text, size, Font::Strong);
    let found = (1..=4)
        .filter_map(|n| lines(&item.title, n, wide))
        .find(|found| found.width <= width);
    let all = found.map_or_else(
        || fit(&item.title, width, size, 4, Font::Strong).lines,
        |found| found.lines,
    );
    let count = all.len();
    let runs = (0..).zip(all).map(|(line, text)| Run {
        text,
        x: 0.0,
        line,
        kind: Kind::Title,
        font: Font::Strong,
    });
    Runs {
        runs: runs.collect(),
        lines: count,
        size,
        lead: size * 1.2,
    }
}

struct Fitted {
    lines: Vec<String>,
    font: Font,
}

/// As few lines as possible, each as full as it goes. Narrow letters come before a word is lost.
fn fit(text: &str, width: f64, size: f64, most: usize, font: Font) -> Fitted {
    let wide = |text: &str| measure(text, size, font);
    let mut out: Vec<String> = Vec::new();
    for word in text.split(' ') {
        let next = out.last().map(|last| format!("{last} {word}"));
        match next {
            Some(next) if wide(&next) <= width => {
                out.pop();
                out.push(next);
            }
            _ => out.push(word.to_owned()),
        }
    }
    let fits = out.len() <= most && out.iter().all(|line| wide(line) <= width);
    if fits {
        return Fitted { lines: out, font };
    }
    if font == Font::Text {
        return fit(text, width, size, most, Font::Tight);
    }
    let cut = out.len() > most;
    out.truncate(most);
    if cut && let Some(end) = out.last_mut() {
        while end.contains(' ') && wide(&format!("{end}…")) > width {
            let at = end.rfind(' ').unwrap_or(end.len());
            end.truncate(at);
        }
        let loose = |c: char| c.is_whitespace() || [',', ':', ';', '&', '.', '–', '-'].contains(&c);
        let kept = end.trim_end_matches(loose).len();
        end.truncate(kept);
        end.push('…');
    }
    // One word that is wider than the row loses its end too.
    for line in &mut out {
        if wide(line) > width {
            *line = shortened(line, width, wide);
        }
    }
    Fitted { lines: out, font }
}

/// As many letters as fit, and "…".
pub(super) fn shortened(text: &str, width: f64, wide: impl Fn(&str) -> f64) -> String {
    let mut text = text.trim_end_matches('…').to_owned();
    while !text.is_empty() && wide(&format!("{text}…")) > width {
        text.pop();
        let kept = text.trim_end().len();
        text.truncate(kept);
    }
    text + "…"
}
