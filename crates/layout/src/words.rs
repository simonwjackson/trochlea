//! The words of the video in the light: what it is, whose it is, why he sees it, Play, and "Not for me".
//!
//! They stand together, right under or over their own picture, on its side of the cut. Nothing of them ever stands across
//! the cut. There are three ways to stand. The lowest one that keeps the title large is taken; where there is height to
//! spare, the one with the largest title.

use serde::Serialize;

use crate::{
    Shape, State,
    letters::{Font, measure},
    scale::{CAP, CUT, Scale, room},
    titles::{Lines, lines},
};

/// The title steps down in size before a word of it is lost.
const SIZES: [f64; 4] = [1.0, 0.93, 0.86, 0.78];
const MOST: usize = 5;
/// What a smaller title and each line after the second are worth, in px of height.
const SMALLER: f64 = 75.0;
const THIRD: f64 = 10.0;
/// What stands between Play and the quieter words beside it.
const APART: f64 = 24.0;
const APART_IN_A_STACK: f64 = 16.0;

/// How the words stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Title, Play and "Not for me" beside each other, in a wide window.
    Row,
    /// The title, and beside it Play over "Not for me".
    Beside,
    /// The title over Play. `true`: "Not for me" fits beside Play.
    Stack(bool),
}

/// The words in some width, from their own corner.
#[derive(Clone, Debug)]
pub(crate) struct Block {
    kind: Kind,
    title: BigTitle,
    facts: Facts,
    facts_at: f64,
    pub width: f64,
    pub height: f64,
    column: f64,
    price: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct BigTitle {
    lines: Vec<String>,
    size: f64,
    lead: f64,
}

/// Whose it is and why he sees it.
#[derive(Clone, Debug)]
struct Facts {
    who: Vec<String>,
    why: Vec<String>,
    /// Where the reason begins when both share one line.
    beside: Option<f64>,
    width: f64,
    height: f64,
}

/// Play, and "Not for me", which is the quietest thing here.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Actions {
    size: f64,
    triangle: f64,
    pub width: f64,
    high: f64,
    refuse: Option<Refuse>,
    /// Both over each other.
    tall: f64,
}

#[derive(Clone, Copy, Debug)]
struct Refuse {
    width: f64,
    size: f64,
    eye: f64,
}

impl Actions {
    fn of(video: &Shape, scale: &Scale) -> Self {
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
        let (least, side): (f64, f64) = if scale.beside {
            (112.0, 22.0)
        } else {
            (96.0, 17.0)
        };
        let wide = measure(&video.act, size, Font::Strong) + sign + 2.0 * side;
        let refuse = video.refuse.as_deref().map(|text| Refuse {
            width: eye + 7.0 + measure(text, fact, Font::Text),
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

    /// The width of both beside each other.
    fn row(&self, apart: f64) -> f64 {
        self.width + self.refuse.map_or(0.0, |refuse| apart + refuse.width)
    }

    /// The width of both over each other.
    pub fn column(&self) -> f64 {
        self.width
            .max(self.refuse.map_or(0.0, |refuse| refuse.width))
    }
}

/// The words of one video in one window. What does not depend on the width is worked out once.
#[derive(Clone, Debug)]
pub(crate) struct Said {
    title: String,
    who: String,
    why: String,
    refused: bool,
    act: String,
    refuse: Option<String>,
    /// Each size of the title in one line, in two, and so on.
    titles: [Vec<Option<Lines>>; 4],
    who_width: f64,
    why_width: f64,
    pub actions: Actions,
}

impl Said {
    /// `short` is the title without the name of the show.
    pub fn of(video: &Shape, short: &str, scale: &Scale) -> Self {
        let titles = SIZES.map(|part| {
            let size = scale.focus.size * part;
            let set = |n: usize| lines(short, n, |word| measure(word, size, Font::Strong));
            (1..=MOST).map(set).collect()
        });
        let fact = |text: &str| measure(text, scale.fact.size, Font::Text);
        Self {
            title: short.to_owned(),
            who_width: fact(&video.who),
            why_width: fact(&video.why),
            who: video.who.clone(),
            why: video.why.clone(),
            refused: video.state == State::Refused,
            act: video.act.clone(),
            refuse: video.refuse.clone(),
            titles,
            actions: Actions::of(video, scale),
        }
    }

    /// How the words stand in a width. `spare` is the height that is there anyway.
    pub fn arrange(&self, scale: &Scale, width: f64, spare: f64) -> Block {
        let act = self.actions;
        let gap = 1.9 * room(scale.fact.size) + 4.0;
        let (row, column) = (act.row(APART), act.column());
        let mut best: Option<Block> = None;
        let mut offer = |block: Block| {
            let price = |block: &Block| block.height.max(spare) + block.price;
            if best
                .as_ref()
                .is_none_or(|best| price(&block) < price(best) - 0.5)
            {
                best = Some(block);
            }
        };
        if scale.beside {
            for text in self.texts(scale, width - gap - row) {
                let (height, width) = (text.height.max(act.high), text.width + gap + row);
                offer(Block {
                    kind: Kind::Row,
                    height,
                    width,
                    ..text
                });
            }
        }
        if act.refuse.is_some() {
            for text in self.texts(scale, width - gap - column) {
                let (height, width) = (text.height.max(act.tall), text.width + gap + column);
                offer(Block {
                    kind: Kind::Beside,
                    height,
                    width,
                    ..text
                });
            }
        }
        for text in self.texts(scale, width) {
            let both = act.row(APART_IN_A_STACK);
            let fits = act.refuse.is_none() || both <= width;
            let (high, wide) = if fits {
                (act.high, both)
            } else {
                (act.tall, column)
            };
            let (height, width) = (text.height + scale.words.act + high, text.width.max(wide));
            offer(Block {
                kind: Kind::Stack(fits),
                height,
                width,
                ..text
            });
        }
        best.unwrap_or_else(|| self.cut_short(scale, width))
    }

    /// Every way to set title and facts in a width: the title in fewer or more lines, larger or smaller.
    fn texts(&self, scale: &Scale, width: f64) -> Vec<Block> {
        if width < 90.0 {
            return Vec::new();
        }
        let facts = self.facts(scale, width);
        let set = |(part, titles): (&f64, &Vec<Option<Lines>>)| {
            let (n, lines) = (1..).zip(titles).find_map(|(n, lines)| {
                let lines = lines.as_ref().filter(|lines| lines.width <= width)?;
                Some((n, lines))
            })?;
            let price = SMALLER * (1.0 - part) + THIRD * f64::from((n - 2).max(0));
            let size = scale.focus.size * part;
            Some(self.block(
                lines.lines.clone(),
                lines.width,
                size,
                scale,
                facts.clone(),
                price,
            ))
        };
        SIZES.iter().zip(&self.titles).filter_map(set).collect()
    }

    fn block(
        &self,
        lines: Vec<String>,
        wide: f64,
        size: f64,
        scale: &Scale,
        facts: Facts,
        price: f64,
    ) -> Block {
        let lead = size * if lines.len() > 1 { 1.13 } else { 1.18 };
        let title = CAP * size + (lines.len() as f64 - 1.0) * lead;
        let facts_at = title + scale.words.between;
        Block {
            kind: Kind::Stack(false),
            width: wide.max(facts.width),
            height: facts_at + facts.height,
            title: BigTitle { lines, size, lead },
            facts,
            facts_at,
            column: self.actions.column(),
            price,
        }
    }

    /// Whose it is and why he sees it share one line. When they do not fit, the reason takes its own line, and as many as
    /// it needs before it loses a word.
    fn facts(&self, scale: &Scale, width: f64) -> Facts {
        let size = scale.fact.size;
        let eye = if self.refused {
            (1.3 * size + 0.5).floor() + 8.0
        } else {
            0.0
        };
        let gap = 0.85 * size;
        let who = eye + self.who_width;
        let one_line = who
            + if self.why.is_empty() {
                0.0
            } else {
                gap + self.why_width
            };
        let (reason, there) = (self.why.clone(), !self.why.is_empty());
        if one_line <= width {
            return Facts {
                who: vec![self.who.clone()],
                why: if there { vec![reason] } else { Vec::new() },
                beside: there.then_some(who + gap),
                width: one_line,
                height: CAP * size,
            };
        }
        let wide = |text: &str| measure(text, size, Font::Text);
        let who = broken(&self.who, width - eye, wide);
        let why = if there {
            broken(&self.why, width, wide)
        } else {
            Vec::new()
        };
        let widest = who
            .iter()
            .map(|line| eye + wide(line))
            .chain(why.iter().map(|line| wide(line)));
        Facts {
            width: width.min(widest.fold(f64::NEG_INFINITY, f64::max)),
            height: CAP * size + ((who.len() + why.len()) as f64 - 1.0) * scale.fact.lead,
            who,
            why,
            beside: None,
        }
    }

    /// When nothing fits, the smallest title loses words.
    fn cut_short(&self, scale: &Scale, width: f64) -> Block {
        let size = scale.focus.size * SIZES[SIZES.len() - 1];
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
        let block = self.block(lines, wide, size, scale, self.facts(scale, width), 99.0);
        Block {
            height: block.height + scale.words.act + self.actions.tall,
            ..block
        }
    }

    /// The same words somewhere on the page. `end`: where the actions may end when they stand at the far end of it, as on a
    /// phone under the first video.
    pub fn place(&self, block: &Block, scale: &Scale, x: f64, y: f64, end: Option<f64>) -> Focus {
        let (act, high) = (self.actions, self.actions.high);
        let stack = matches!(block.kind, Kind::Stack(_));
        let end = end.filter(|_| !stack);
        let taken = if block.kind == Kind::Row {
            act.row(APART)
        } else {
            block.column
        };
        let plate_x = match end {
            Some(end) => {
                end - if block.kind == Kind::Row {
                    act.row(APART)
                } else {
                    act.width
                }
            }
            None if stack => x,
            None => x + block.width - taken,
        };
        let text = if stack {
            block.facts_at + block.facts.height
        } else {
            block.height
        };
        let plate_y = match block.kind {
            Kind::Stack(_) => y + text + scale.words.act,
            Kind::Row => y + block.height / 2.0 - high / 2.0,
            Kind::Beside => y + (block.height - act.tall) / 2.0,
        };
        let plate_y = (plate_y + 0.5).floor();
        // One side of Play is a piece of the cut: the side away from the words beside it.
        let (lean, wide) = (CUT * high, act.width);
        let (right, low) = (plate_x + wide, plate_y + high);
        let outline = if end.is_some() {
            [
                (plate_x, plate_y),
                (right, plate_y),
                (right, low),
                (plate_x + lean, low),
            ]
        } else {
            [
                (plate_x, plate_y),
                (right - lean, plate_y),
                (right, low),
                (plate_x, low),
            ]
        };
        let under = !matches!(block.kind, Kind::Row | Kind::Stack(true));
        let refuse = act.refuse.zip(self.refuse.clone()).map(|(refuse, text)| {
            let (x, y) = if under {
                let x = end.map_or(plate_x, |end| end - refuse.width);
                (x, low + 1.25 * room(refuse.size) + CAP * refuse.size / 2.0)
            } else {
                let apart = if block.kind == Kind::Row {
                    APART
                } else {
                    APART_IN_A_STACK
                };
                (right + apart, plate_y + high / 2.0)
            };
            Quiet {
                text,
                x,
                middle: y,
                width: refuse.width,
                size: refuse.size,
                eye: refuse.eye,
            }
        });
        let title_y = y + if stack {
            0.0
        } else {
            (block.height - (block.facts_at + block.facts.height)) / 2.0
        };
        Focus {
            title: block.title.lines.clone(),
            title_at: (x, title_y),
            title_size: block.title.size,
            title_lead: block.title.lead,
            facts_at: (x, title_y + block.facts_at),
            facts_size: scale.fact.size,
            who: block.facts.who.clone(),
            why: block.facts.why.clone(),
            why_beside: block.facts.beside,
            refused: self.refused,
            plate: Plate {
                text: self.act.clone(),
                x: plate_x,
                y: plate_y,
                width: wide,
                height: high,
                size: act.size,
                triangle: act.triangle,
                outline,
            },
            refuse,
        }
    }
}

/// In as few lines as hold it. Only a single word that is wider than the whole side loses its end.
fn broken(text: &str, width: f64, wide: impl Fn(&str) -> f64) -> Vec<String> {
    let mut out = vec![text.to_owned()];
    for n in 2..=text.split(' ').count() {
        if out
            .iter()
            .map(|line| wide(line))
            .fold(f64::NEG_INFINITY, f64::max)
            <= width
        {
            break;
        }
        if let Some(found) = lines(text, n, &wide) {
            out = found.lines;
        }
    }
    let short = |mut line: String| {
        if wide(&line) <= width {
            return line;
        }
        while !line.is_empty() && wide(&format!("{line}…")) > width {
            line.pop();
        }
        line + "…"
    };
    out.into_iter().map(short).collect()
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
    /// The side of the triangle before the text.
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
