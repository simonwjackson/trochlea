//! The words of the video in the light: what it is, whose it is, why he sees it, Play, and "Not for me".
//!
//! Here is everything that both forms of the light share. `arrange` sets the words under or over a wide picture, and
//! `in_place` in the place where the picture waited.

use serde::Serialize;

use crate::{
    Shape, State,
    letters::{Font, measure},
    scale::{CAP, CUT, Scale, room},
    titles::{Lines, lines},
};

/// The title steps down in size before a word of it is lost.
pub(crate) const SIZES: [f64; 5] = [1.0, 0.93, 0.86, 0.78, 0.72];
const MOST: usize = 5;
/// What each line of a title after the second is worth, in px of height.
const THIRD: f64 = 10.0;
/// What a list keeps room for beside Play.
const IN_ITS_PLACE: &str = "Not for me";

/// How the title and the facts may be set.
#[derive(Clone, Copy, Debug)]
pub(crate) struct How {
    /// Narrower than this, nothing is set.
    pub least: f64,
    /// How many of `SIZES` may be used.
    pub sizes: usize,
    /// The letters of the facts.
    pub font: Font,
    /// What a smaller title is worth, in px of height.
    pub smaller: f64,
    /// From the title to the facts.
    pub between: f64,
}

/// The title over the facts, in some width.
#[derive(Clone, Debug)]
pub(crate) struct Text {
    /// Which of `SIZES`, and in how many lines.
    title: (usize, usize),
    /// The title when it lost words.
    short: Option<Vec<String>>,
    lead: f64,
    facts: Facts,
    facts_at: f64,
    pub width: f64,
    pub height: f64,
    pub price: f64,
}

/// Whose it is and why he sees it.
#[derive(Clone, Copy, Debug)]
struct Facts {
    font: Font,
    who: Way,
    why: Way,
    /// Where the reason begins when both share one line.
    beside: Option<f64>,
    width: f64,
    height: f64,
}

/// One way to break a fact.
#[derive(Clone, Copy, Debug)]
struct Way {
    /// The number of lines is one more.
    at: usize,
    /// Lines that are wider than this lose their end.
    most: Option<f64>,
}

/// A fact in one line, in two, and so on until each word has its own, with the width of the widest line.
#[derive(Clone, Debug)]
struct Fact {
    ways: Vec<(Vec<String>, f64)>,
    size: f64,
    font: Font,
}

impl Fact {
    fn of(text: &str, size: f64, font: Font) -> Self {
        let wide = |text: &str| measure(text, size, font);
        let widest = |lines: Vec<String>| {
            let width = lines
                .iter()
                .map(|line| wide(line))
                .fold(f64::NEG_INFINITY, f64::max);
            (lines, width)
        };
        let first = widest(vec![text.to_owned()]);
        let more =
            (2..=text.split(' ').count()).filter_map(|n| Some(widest(lines(text, n, wide)?.lines)));
        Self {
            ways: std::iter::once(first).chain(more).collect(),
            size,
            font,
        }
    }

    fn is_empty(&self) -> bool {
        self.ways[0].0[0].is_empty()
    }

    /// In as few lines as hold it, and how wide those are. Only a single word that is wider than the whole side loses its
    /// end.
    fn within(&self, width: f64) -> (Way, f64) {
        if let Some(at) = self.ways.iter().position(|way| way.1 <= width) {
            return (Way { at, most: None }, self.ways[at].1);
        }
        let way = Way {
            at: self.ways.len() - 1,
            most: Some(width),
        };
        let widths = self.lines(way);
        let widths = widths
            .iter()
            .map(|line| measure(line, self.size, self.font));
        (way, widths.fold(f64::NEG_INFINITY, f64::max))
    }

    fn lines(&self, way: Way) -> Vec<String> {
        if self.is_empty() {
            return Vec::new();
        }
        let lines = self.ways[way.at].0.clone();
        let Some(most) = way.most else {
            return lines;
        };
        let wide = |text: &str| measure(text, self.size, self.font);
        let short = |mut line: String| {
            if wide(&line) <= most {
                return line;
            }
            while !line.is_empty() && wide(&format!("{line}…")) > most {
                line.pop();
            }
            line + "…"
        };
        lines.into_iter().map(short).collect()
    }
}

/// Play, and "Not for me", which is the quietest thing here.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Actions {
    size: f64,
    triangle: f64,
    pub width: f64,
    pub high: f64,
    pub refuse: Option<Refuse>,
    /// Both over each other.
    pub tall: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Refuse {
    pub width: f64,
    size: f64,
    eye: f64,
}

impl Actions {
    /// `small`: in the place of a picture there is less room.
    fn of(video: &Shape, scale: &Scale, small: bool, listed: bool) -> Self {
        let larger = if scale.step > 1.0 {
            1.0 + (scale.step - 1.0) * 0.16
        } else {
            1.0
        };
        let size = if scale.beside { 17.0 } else { 16.0 } * scale.large.min(1.25) * larger;
        let (triangle, fact) = (0.75 * size, scale.fact.size);
        let eye = (1.3 * fact + 0.5).floor();
        // Undo stands where Play stood, and has no sign before it.
        let sign = if video.state == State::Refused {
            0.0
        } else {
            triangle + 8.0
        };
        let (least, side): (f64, f64) = match (small, scale.beside) {
            (true, _) => (84.0, 15.0),
            (false, true) => (112.0, 22.0),
            (false, false) => (96.0, 17.0),
        };
        let wide = measure(&video.act, size, Font::Strong) + sign + 2.0 * side;
        // In a list something shorter stands there, or nothing. The guide keeps the same room for it.
        let refuse = video.refuse.as_deref().map(|text| Refuse {
            width: eye + 7.0 + measure(if listed { IN_ITS_PLACE } else { text }, fact, Font::Text),
            size: fact,
            eye,
        });
        let high = scale.words.plate;
        Self {
            size,
            triangle,
            width: least.max(wide).ceil(),
            high,
            tall: high + refuse.map_or(0.0, |_| 1.25 * room(fact) + CAP * fact),
            refuse,
        }
    }

    pub fn refuse_width(&self) -> f64 {
        self.refuse.map_or(0.0, |refuse| refuse.width)
    }

    /// The width of both beside each other.
    pub fn row(&self, apart: f64) -> f64 {
        self.width + self.refuse.map_or(0.0, |refuse| apart + refuse.width)
    }

    /// The width of both over each other.
    pub fn column(&self) -> f64 {
        self.width.max(self.refuse_width())
    }

    /// The middle of "Not for me" when it stands under Play, whose lower edge is `low`.
    pub fn under(&self, low: f64) -> f64 {
        self.refuse.map_or(low, |refuse| {
            low + 1.25 * room(refuse.size) + CAP * refuse.size / 2.0
        })
    }
}

/// Where the actions stand on the page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Acts {
    /// The upper left corner of Play.
    pub plate: (f64, f64),
    /// Which side of Play is a piece of the cut: the side away from the words beside it.
    pub leans_left: bool,
    /// The left end of "Not for me", and half the height of its capitals.
    pub refuse: (f64, f64),
}

/// The words of one video in one window. What does not depend on the width is worked out once.
#[derive(Clone, Debug)]
pub(crate) struct Said {
    title: String,
    pub refused: bool,
    /// The reason is something to press: an arrow stands before it.
    presses: bool,
    act: String,
    refuse: Option<String>,
    /// For each of `SIZES` the title in one line, in two, and so on.
    titles: [Vec<Option<Lines>>; SIZES.len()],
    /// In the usual letters and in narrow ones.
    who: [Fact; 2],
    why: [Fact; 2],
    pub actions: Actions,
    pub small: Actions,
}

impl Said {
    /// `short` is the title without the name of the show.
    pub fn of(video: &Shape, short: &str, scale: &Scale, listed: bool) -> Self {
        let titles = SIZES.map(|part| {
            let size = scale.focus.size * part;
            let set = |n: usize| lines(short, n, |word| measure(word, size, Font::Strong));
            (1..=MOST).map(set).collect()
        });
        let fact = |text: &str| {
            [Font::Text, Font::Tight].map(|font| Fact::of(text, scale.fact.size, font))
        };
        Self {
            title: short.to_owned(),
            who: fact(&video.who),
            why: fact(&video.why),
            refused: video.state == State::Refused,
            presses: video.why.starts_with('↗'),
            act: video.act.clone(),
            refuse: video.refuse.clone(),
            titles,
            actions: Actions::of(video, scale, false, listed),
            small: Actions::of(video, scale, true, listed),
        }
    }

    /// Every way to set title and facts in a width: the title in fewer or more lines, larger or smaller.
    pub fn texts<'a>(
        &'a self,
        scale: &'a Scale,
        how: How,
        width: f64,
    ) -> impl Iterator<Item = Text> + 'a {
        let facts = (width >= how.least).then(|| self.facts(scale, width, how.font));
        facts.into_iter().flat_map(move |facts| {
            (0..how.sizes).filter_map(move |at| {
                let fits = |lines: &Option<Lines>| {
                    lines.as_ref().is_some_and(|lines| lines.width <= width)
                };
                let n = self.titles[at].iter().position(fits)?;
                let wide = self.titles[at][n].as_ref()?.width;
                let price = how.smaller * (1.0 - SIZES[at]) + THIRD * n.saturating_sub(1) as f64;
                Some(Self::text(scale, how, (at, n), n + 1, wide, facts, price))
            })
        })
    }

    fn text(
        scale: &Scale,
        how: How,
        title: (usize, usize),
        lines: usize,
        wide: f64,
        facts: Facts,
        price: f64,
    ) -> Text {
        let size = scale.focus.size * SIZES[title.0];
        let lead = size * if lines > 1 { 1.13 } else { 1.18 };
        let facts_at = CAP * size + (lines as f64 - 1.0) * lead + how.between;
        Text {
            title,
            short: None,
            lead,
            width: wide.max(facts.width),
            height: facts_at + facts.height,
            facts,
            facts_at,
            price,
        }
    }

    /// Whose it is and why he sees it share one line. When they do not fit, the reason takes its own line, and as many as
    /// it needs before it loses a word.
    fn facts(&self, scale: &Scale, width: f64, font: Font) -> Facts {
        let size = scale.fact.size;
        let (who, why) = (
            &self.who[usize::from(font == Font::Tight)],
            &self.why[usize::from(font == Font::Tight)],
        );
        let eye = if self.refused {
            (1.3 * size + 0.5).floor() + 8.0
        } else {
            0.0
        };
        let gap = 0.85 * size;
        let (start, there) = (eye + who.ways[0].1, !why.is_empty());
        let one_line = start + if there { gap + why.ways[0].1 } else { 0.0 };
        if one_line <= width {
            let whole = Way { at: 0, most: None };
            return Facts {
                font,
                who: whole,
                why: whole,
                beside: there.then_some(start + gap),
                width: one_line,
                height: CAP * size,
            };
        }
        let (who, who_wide) = who.within(width - eye);
        let (why, why_wide) = if there {
            why.within(width)
        } else {
            (Way { at: 0, most: None }, 0.0)
        };
        let count = who.at + 1 + if there { why.at + 1 } else { 0 };
        // "Following" on a line of its own can be pressed, as Play under it. So it keeps a little more room.
        let apart = if self.presses { 4.0 } else { 0.0 };
        Facts {
            font,
            who,
            why,
            beside: None,
            width: width.min((eye + who_wide).max(why_wide)),
            height: CAP * size + (count as f64 - 1.0) * scale.fact.lead + apart,
        }
    }

    /// When nothing fits, the smallest of the usual sizes loses words.
    pub fn cut_short(&self, scale: &Scale, how: How, width: f64) -> Text {
        let at = how.sizes - 1;
        let size = scale.focus.size * SIZES[at];
        let mut words: Vec<&str> = self.title.split(' ').collect();
        let mut found = None;
        while words.len() > 1 && found.is_none() {
            words.pop();
            let loose = |letter: char| {
                letter.is_whitespace() || [',', ':', ';', '&', '.'].contains(&letter)
            };
            let text = words.join(" ").trim_end_matches(loose).to_owned() + "…";
            found = lines(&text, MOST, |word| measure(word, size, Font::Strong))
                .filter(|lines| lines.width <= width);
        }
        let (lines, wide) = match found {
            Some(found) => (found.lines, found.width),
            None => (words.iter().map(|word| (*word).to_owned()).collect(), width),
        };
        let facts = self.facts(scale, width, how.font);
        Text {
            short: Some(lines.clone()),
            ..Self::text(scale, how, (at, 0), lines.len(), wide, facts, 99.0)
        }
    }

    /// The words with their places on the page: the title from `at`, and the actions where `acts` says.
    pub fn focus(
        &self,
        text: &Text,
        scale: &Scale,
        at: (f64, f64),
        actions: &Actions,
        acts: Acts,
    ) -> Focus {
        let (size, title) = (
            scale.focus.size * SIZES[text.title.0],
            &self.titles[text.title.0][text.title.1],
        );
        let title = text
            .short
            .clone()
            .or_else(|| title.as_ref().map(|lines| lines.lines.clone()));
        let tight = usize::from(text.facts.font == Font::Tight);
        let ((x, y), (width, high)) = (acts.plate, (actions.width, actions.high));
        let (lean, right, low) = (CUT * high, x + width, y + high);
        let outline = if acts.leans_left {
            [(x, y), (right, y), (right, low), (x + lean, low)]
        } else {
            [(x, y), (right - lean, y), (right, low), (x, low)]
        };
        let refuse = actions
            .refuse
            .zip(self.refuse.clone())
            .map(|(refuse, text)| Quiet {
                text,
                x: acts.refuse.0,
                middle: acts.refuse.1,
                width: refuse.width,
                size: refuse.size,
                eye: refuse.eye,
            });
        Focus {
            title: title.unwrap_or_default(),
            title_at: at,
            title_size: size,
            title_lead: text.lead,
            facts_at: (at.0, at.1 + text.facts_at),
            facts_size: scale.fact.size,
            facts_font: text.facts.font,
            who: self.who[tight].lines(text.facts.who),
            why: self.why[tight].lines(text.facts.why),
            why_beside: text.facts.beside,
            refused: self.refused,
            plate: Plate {
                text: self.act.clone(),
                x,
                y,
                width,
                height: high,
                size: actions.size,
                triangle: actions.triangle,
                outline,
            },
            refuse,
        }
    }
}

/// The words of the video in the light, with a place on the page. A place of a text is the top of its capitals.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Focus {
    pub title: Vec<String>,
    pub title_at: (f64, f64),
    pub title_size: f64,
    pub title_lead: f64,
    pub facts_at: (f64, f64),
    pub facts_size: f64,
    /// Narrow letters where the usual ones would need one more line.
    pub facts_font: Font,
    pub who: Vec<String>,
    pub why: Vec<String>,
    /// Where the reason begins, from `facts_at`, when it shares a line with whose it is. Else it stands under it.
    pub why_beside: Option<f64>,
    /// An eye that is crossed out stands before whose it was.
    pub refused: bool,
    pub plate: Plate,
    pub refuse: Option<Quiet>,
}

/// Play, or what stands in its place.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Plate {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub size: f64,
    /// The side of the triangle before the text. A refused video has none.
    pub triangle: f64,
    /// Its four corners. One side is a piece of the cut.
    pub outline: [(f64, f64); 4],
}

/// "Not for me", with an eye before it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Quiet {
    pub text: String,
    pub x: f64,
    /// Half the height of its capitals.
    pub middle: f64,
    pub width: f64,
    pub size: f64,
    pub eye: f64,
}
