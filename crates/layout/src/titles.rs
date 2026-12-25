//! Titles: how they are shortened, how they break into lines, and how wide a panel must be to hold them (D64).

use crate::letters::{Font, measure};

/// Behind these marks a title mostly carries the name of the show.
const MARKS: [&str; 5] = [" | ", " - ", " – ", " — ", " ("];
/// A part with fewer words is mostly the name of a guest, and then the next part stays with it.
const SAYS: usize = 3;

/// The first part of a title, without the name of the show behind it, unless that says too little (D64).
#[must_use]
pub fn shorten(title: &str) -> &str {
    let mut from = 0;
    while let Some((at, mark)) = MARKS
        .iter()
        .filter_map(|mark| Some((from + title[from..].find(mark)?, mark)))
        .min_by_key(|(at, _)| *at)
    {
        let first = title[..at].trim();
        if first.split(' ').count() >= SAYS {
            return first;
        }
        from = at + mark.len();
    }
    title
}

/// The lines of a text, and the width of the widest.
#[derive(Clone, Debug, PartialEq)]
pub struct Lines {
    pub lines: Vec<String>,
    pub width: f64,
}

/// The balanced break into `n` lines: the widest line is as narrow as it can be. Among equals the lines are most alike, so
/// that no word stands alone. Nothing when there are fewer words than lines. `wide` says how wide a text is, mostly
/// `measure`.
pub fn lines(text: &str, n: usize, wide: impl Fn(&str) -> f64) -> Option<Lines> {
    let words: Vec<&str> = text.split(' ').collect();
    let breaks = Breaks::of(&words, wide(" "), &wide);
    let (ends, width) = breaks.best(n)?;
    let mut lines = Vec::with_capacity(n);
    let mut from = 0;
    for to in ends {
        lines.push(words[from..to].join(" "));
        from = to;
    }
    Some(Lines { lines, width })
}

/// The widths of the words of a text, so that it can be broken in several ways without measuring it again.
struct Breaks {
    /// How far each word begins from the first one.
    starts: Vec<f64>,
    gap: f64,
}

impl Breaks {
    fn of(words: &[&str], gap: f64, wide: &impl Fn(&str) -> f64) -> Self {
        let mut starts = Vec::with_capacity(words.len() + 1);
        let mut at = 0.0;
        starts.push(at);
        for word in words {
            at = at + wide(word) + gap;
            starts.push(at);
        }
        Self { starts, gap }
    }

    /// The word after the last one of each line, and the width of the widest line.
    fn best(&self, n: usize) -> Option<(Vec<usize>, f64)> {
        #[derive(Clone, Copy)]
        struct Way {
            widest: f64,
            from: usize,
            uneven: f64,
        }
        let words = self.starts.len() - 1;
        let span = |from: usize, to: usize| self.starts[to] - self.starts[from] - self.gap;
        // best[lines][words]: the best way to set so many words in so many lines.
        let mut best = vec![vec![None::<Way>; words + 1]; n + 1];
        best[0][0] = Some(Way {
            widest: 0.0,
            from: 0,
            uneven: 0.0,
        });
        for line in 1..=n {
            for to in 1..=words {
                for from in line - 1..to {
                    let Some(before) = best[line - 1][from] else {
                        continue;
                    };
                    let wide = span(from, to);
                    let (widest, uneven) = (before.widest.max(wide), before.uneven + wide * wide);
                    let better = best[line][to].is_none_or(|had| {
                        widest < had.widest - 0.01
                            || widest < had.widest + 0.01 && uneven < had.uneven
                    });
                    if better {
                        best[line][to] = Some(Way {
                            widest,
                            from,
                            uneven,
                        });
                    }
                }
            }
        }
        let width = best[n][words]?.widest;
        let (mut ends, mut to) = (vec![words; n], words);
        for line in (1..=n).rev() {
            ends[line - 1] = to;
            to = best[line][to]?.from;
        }
        Some((ends, width))
    }
}

/// A title that is too long ends at its last whole sentence, if that says something: two words before a colon, three before
/// another mark.
fn sentences(text: &str) -> Vec<String> {
    const SHORT_FORMS: [&str; 7] = ["vs.", "ft.", "feat.", "mr.", "mrs.", "dr.", "st."];
    let words: Vec<&str> = text.split(' ').collect();
    let mut found = Vec::new();
    for to in (1..words.len()).rev() {
        let word = words[to - 1];
        let part = || words[..to].join(" ");
        if word.ends_with(['?', '!', '.'])
            && to >= 3
            && !SHORT_FORMS.contains(&word.to_lowercase().as_str())
        {
            found.push(part());
        } else if word.ends_with(':') && to >= 2 {
            let mut part = part();
            part.pop();
            found.push(part);
        }
    }
    found
}

/// One step of the ladder. Each step is worse than the one before it, and an ellipsis is the last way out.
struct Step {
    font: Font,
    /// Only whole sentences of the title.
    sentences: bool,
    price: f64,
}

const fn step(font: Font, sentences: bool, price: f64) -> Step {
    Step {
        font,
        sentences,
        price,
    }
}

const STEPS: [Step; 4] = [
    step(Font::Text, false, 0.0),
    step(Font::Tight, false, 0.8),
    step(Font::Text, true, 3.5),
    step(Font::Tight, true, 4.0),
];
/// What the ellipsis costs.
const LAST: f64 = 14.0;
/// What a title costs that is whole in narrow letters. More than this loses words.
pub(crate) const WHOLE: f64 = 0.8;

impl Step {
    fn texts(&self, text: &str) -> Vec<String> {
        if self.sentences {
            sentences(text)
        } else {
            vec![text.to_owned()]
        }
    }
}

/// The width that one line and two lines of a title ask for, on each step of the ladder.
pub(crate) type Needs = [[f64; 2]; 4];

pub(crate) fn needs(text: &str, size: f64) -> Needs {
    STEPS.each_ref().map(|step| {
        let texts = step.texts(text);
        let wide = |word: &str| measure(word, size, step.font);
        let widths = |n: usize| {
            let each = texts.iter().filter_map(|text| {
                let words: Vec<&str> = text.split(' ').collect();
                Some(Breaks::of(&words, wide(" "), &wide).best(n)?.1)
            });
            each.fold(f64::INFINITY, f64::min)
        };
        let one = widths(1);
        [one + 0.5, one.min(widths(2)) + 0.5]
    })
}

pub(crate) fn price(needs: &Needs, width: f64, lines: u8) -> f64 {
    let fits = needs
        .iter()
        .position(|need| width >= need[usize::from(lines) - 1]);
    fits.map_or(LAST, |step| STEPS[step].price)
}

/// The lines that are drawn, and how the title got there.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Title {
    pub lines: Vec<String>,
    pub font: Font,
    /// 0 is the whole title, 1 the same in narrow letters, 2 and 3 a whole sentence of it, and 4 ends in "…".
    pub step: u8,
}

/// Where a line breaks at a bar or a dash, the break says the same.
fn bare(line: String) -> String {
    let ends = [" |", " –", " —", " -"]
        .iter()
        .find_map(|mark| line.strip_suffix(mark));
    ends.map(str::to_owned).unwrap_or(line)
}

fn is_loose(letter: char) -> bool {
    letter.is_whitespace() || [',', ':', ';', '&', '.', '–', '-'].contains(&letter)
}

pub(crate) fn set(text: &str, size: f64, width: f64, most: u8) -> Title {
    let most = usize::from(most);
    let parts = parts(text);
    if most >= 2 && parts.len() == 2 {
        // Two parts break where they are two.
        for (step, font) in [(0, Font::Text), (1, Font::Tight)] {
            let fits = parts
                .iter()
                .all(|part| measure(part, size, font) + 0.5 <= width);
            if fits && measure(text, size, font) > width {
                let lines = parts.iter().map(|part| (*part).to_owned()).collect();
                return Title { lines, font, step };
            }
        }
    }
    for (number, step) in (0..).zip(&STEPS) {
        for text in step.texts(text) {
            for n in 1..=most {
                if let Some(found) = lines(&text, n, |word| measure(word, size, step.font))
                    && found.width + 0.5 <= width
                {
                    return Title {
                        lines: found.lines.into_iter().map(bare).collect(),
                        font: step.font,
                        step: number,
                    };
                }
            }
        }
    }
    let wide = |text: &str| measure(text, size, Font::Tight);
    let mut words: Vec<&str> = text.split(' ').collect();
    let ends = |lines: Vec<String>| Title {
        lines,
        font: Font::Tight,
        step: 4,
    };
    while words.len() > 1 {
        words.pop();
        let text = words.join(" ").trim_end_matches(is_loose).to_owned() + "…";
        for n in 1..=most {
            if let Some(found) = lines(&text, n, wide)
                && found.width <= width
            {
                return ends(found.lines.into_iter().map(bare).collect());
            }
        }
    }
    let mut first = words[0].to_owned();
    while first.chars().nth(1).is_some() && wide(&format!("{first}…")) > width {
        first.pop();
    }
    if first != words[0] {
        first.push('…');
    }
    ends(vec![first])
}

/// A title and the name of its show, or whatever stands between bars and dashes.
fn parts(text: &str) -> Vec<&str> {
    let (mut parts, mut rest) = (Vec::new(), text);
    while let Some((at, mark)) = MARKS[..4]
        .iter()
        .filter_map(|mark| Some((rest.find(mark)?, mark)))
        .min_by_key(|(at, _)| *at)
    {
        parts.push(&rest[..at]);
        rest = &rest[at + mark.len()..];
    }
    parts.push(rest);
    parts
}

#[cfg(test)]
#[path = "titles_tests.rs"]
mod tests;
