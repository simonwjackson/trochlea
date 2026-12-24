//! Pages of words: the start, the first night, settings, the import, what is not for him, a damaged library.
//!
//! Left of the cut stands what it is. Across the cut stands what he can do about it, on the same line. So a page is a short
//! column of pairs, and needs no boxes and no rules. A port of `docs/design/layout/say.mjs`.

use crate::{
    layout::{CAP, CUT, DOWN, Font, Scale, Window, lines, measure, plate as plate_height, room},
    pieces::{
        HIT, Lean, Line, Mark, Plate, Press, Rect, SMALL_MARK, Tone, Words, chosen, plate_size,
    },
};

/// A line of words is never wider than this.
const READ: f64 = 480.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Saying<Act> {
    pub manner: Manner,
    pub pairs: Vec<Pair<Act>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Manner {
    /// There is nothing to show yet, so the cut stands open and light falls through. The words are the page.
    Door,
    /// A page with a name.
    Page { name: String },
    /// Many short pairs. The page may roll. The cut stands still, and what stands across it slides along it.
    List { name: String, find: Option<Find> },
}

/// A line to type in. The pairs are those that fit.
#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub hint: String,
    pub typed: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pair<Act> {
    pub what: String,
    pub text: Option<String>,
    /// The plate of the page.
    pub act: Option<Way<Act>>,
    /// A quiet way on.
    pub word: Option<Way<Act>>,
    pub choices: Option<Choices<Act>>,
    /// He did something about it, and can still undo that.
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Way<Act> {
    pub text: String,
    pub mark: Option<Mark>,
    pub label: Option<String>,
    pub act: Act,
}

/// Words side by side. The chosen one stands on bone.
#[derive(Clone, Debug, PartialEq)]
pub struct Choices<Act> {
    pub all: Vec<(String, Act)>,
    pub on: usize,
}

/// A finished page. All places are px from its top left corner, below what the system covers.
#[derive(Clone, Debug, PartialEq)]
pub struct Said<Act> {
    pub scale: Scale,
    pub height: f64,
    pub length: f64,
    pub door: bool,
    pub cut: Line,
    pub words: Vec<Words>,
    pub field: Option<Field>,
    /// What stands across the cut. When the page rolls, it slides along the cut.
    pub presses: Vec<Press<Act>>,
    pub cells: Vec<Cell<Act>>,
    pub plate: Option<Plate<Act>>,
}

impl<Act> Said<Act> {
    /// How far the page rolls.
    #[must_use]
    pub fn rolls(&self) -> f64 {
        let more = self.length - self.height;
        // Less than a px is no reason to roll.
        if more > 1.0 { more } else { 0.0 }
    }
}

/// The line to type in.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub hint: String,
    pub typed: String,
    pub x: f64,
    pub middle: f64,
    pub size: f64,
    pub mark: f64,
    pub width: f64,
}

/// One of several choices.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell<Act> {
    pub text: String,
    pub rect: Rect,
    pub size: f64,
    pub on: bool,
    /// What the choice is about.
    pub label: String,
    pub act: Act,
}

impl<Act> Cell<Act> {
    /// Where a finger finds it.
    #[must_use]
    pub fn hit(&self) -> Rect {
        let Rect {
            x,
            y,
            width,
            height,
        } = self.rect;
        Rect {
            x,
            y: y + height / 2.0 - HIT / 2.0,
            width,
            height: HIT,
        }
    }
}

/// Everything that depends on the window and not on a single pair.
struct Sizes {
    scale: Scale,
    size: f64,
    lead: f64,
    title: f64,
    half: f64,
    clear: f64,
    cut: Line,
    big: bool,
    list: bool,
    /// How far the page rolls. The cut stands still, so words then come to where it is further left.
    rolls: f64,
}

impl Sizes {
    fn of<Act>(saying: &Saying<Act>, window: &Window) -> Self {
        let scale = Scale::of(window);
        let (big, list) = match saying.manner {
            Manner::Door => (true, false),
            Manner::Page { .. } => (false, false),
            Manner::List { .. } => (false, true),
        };
        let size = 0.8f64.mul_add(scale.large, scale.fact.size);
        let title = match (big, list) {
            (true, _) => scale.focus.size,
            (_, true) => size,
            _ => size + 2.0,
        };
        let height = scale.height - scale.top - scale.bottom - scale.foot;
        let mut sizes = Self {
            size,
            lead: size * 1.36,
            title,
            half: scale.cut / 2.0,
            clear: room(title) + 2.0,
            cut: Line {
                x: 0.0,
                y: height / 2.0,
                top: 0.0,
                end: height,
                light: None,
            },
            scale,
            big,
            list,
            rolls: if list { f64::INFINITY } else { 0.0 },
        };
        sizes.cut.x = sizes.where_the_cut_stands(&saying.pairs, height);
        sizes
    }

    /// It makes room for the widest thing that stands across it, where it leans farthest: beside the last pair that has
    /// something to do.
    fn where_the_cut_stands<Act>(&self, pairs: &[Pair<Act>], height: f64) -> f64 {
        let across = pairs.iter().fold(0.0f64, |most, pair| {
            let act = pair
                .act
                .as_ref()
                .map(|way| plate_width(way, &self.scale) + self.half);
            let word = pair
                .word
                .as_ref()
                .map(|way| self.word_width(way) + self.half + self.clear);
            let choices = pair
                .choices
                .as_ref()
                .map(|choices| cells(choices, self.size).last().map_or(0.0, |cell| cell.1));
            let choices = choices.map(|end| end + self.half + 6.0);
            [act, word, choices]
                .into_iter()
                .flatten()
                .fold(most, f64::max)
        });
        let last = pairs
            .iter()
            .rposition(|pair| pair.act.is_some() || pair.word.is_some() || pair.choices.is_some());
        let deepest = if self.list {
            height
        } else {
            last.map_or(-2.0, |last| 90.0 + 92.0 * last as f64)
        };
        let scale = &self.scale;
        let part = if scale.beside { 0.56 } else { 0.635 };
        (scale.width * part).min(scale.width - scale.pad - across - CUT * (deepest - height / 2.0))
    }

    fn word_width<Act>(&self, way: &Way<Act>) -> f64 {
        let mark = way.mark.map_or(0.0, |_| 1.3 * self.size + 8.0);
        measure(&way.text, self.size, Font::Text) + mark
    }

    /// How wide words may be that begin at this height.
    fn width_at(&self, y: f64) -> f64 {
        READ.min(self.nearest(y) - self.half - self.clear - self.scale.pad)
    }

    /// Where the cut comes nearest to words at this height, while the page rolls.
    fn nearest(&self, y: f64) -> f64 {
        self.cut.at((y - self.rolls).max(0.0))
    }

    /// Words from this height on, in as few lines as hold them, and the end of the last capitals.
    fn put(
        &self,
        text: &str,
        y: f64,
        most: f64,
        (size, lead): (f64, f64),
        font: Font,
        tone: Tone,
    ) -> (Words, f64) {
        let wide = |word: &str| measure(word, size, font);
        let fits = (1..=9)
            .map_while(|n| lines(text, n, wide))
            .find(|found| found.width <= most);
        let all = fits.map_or_else(|| broken(text, most, wide), |found| found.lines);
        let end = y + CAP * size + (all.len() - 1) as f64 * lead;
        let words = Words {
            lines: all,
            x: self.scale.pad,
            y,
            size,
            lead,
            font,
            tone,
        };
        (words, end)
    }
}

/// For a text with a word that is wider than the column, such as the path of a folder: each line as full as it goes, and
/// that word is broken, behind a stroke or a dash when there is one.
fn broken(text: &str, most: f64, wide: impl Fn(&str) -> f64) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut add = |piece: &str, apart: bool| {
        let last = lines.pop().unwrap_or_default();
        let next = if last.is_empty() || !apart {
            format!("{last}{piece}")
        } else {
            format!("{last} {piece}")
        };
        if last.is_empty() || wide(&next) <= most {
            lines.push(next);
        } else {
            lines.extend([last, piece.to_owned()]);
        }
    };
    for word in text.split(' ') {
        let mut apart = true;
        let mut rest = word;
        while wide(rest) > most {
            let ends = rest
                .char_indices()
                .map(|(at, letter)| (at + letter.len_utf8(), letter));
            let fits: Vec<(usize, char)> = ends
                .take_while(|(end, _)| wide(&rest[..*end]) <= most)
                .collect();
            let good = fits
                .iter()
                .rev()
                .find(|(_, letter)| ['/', '-', '_'].contains(letter));
            // At least one letter, or this never ends.
            let first = rest.chars().next().map_or(rest.len(), char::len_utf8);
            let end = good.or(fits.last()).map_or(first, |(end, _)| *end);
            add(&rest[..end], apart);
            (rest, apart) = (&rest[end..], false);
        }
        add(rest, apart);
    }
    lines
}

/// Where each choice begins and ends, from the first one.
fn cells<Act>(choices: &Choices<Act>, size: f64) -> Vec<(f64, f64)> {
    let side = chosen(size).side;
    let mut x = 0.0;
    let place = |(text, _): &(String, Act)| {
        let from = x;
        x += (measure(text, size, Font::Strong) + 2.0 * side).ceil();
        (from, x)
    };
    choices.all.iter().map(place).collect()
}

fn plate_width<Act>(way: &Way<Act>, scale: &Scale) -> f64 {
    let size = plate_size(scale);
    let mark = way.mark.map_or(0.0, |_| 1.15 * size + 8.0);
    (measure(&way.text, size, Font::Strong) + mark + 42.0).ceil()
}

/// Finds a place for every word of a page.
#[must_use]
pub fn say<Act: Clone>(saying: &Saying<Act>, window: &Window) -> Said<Act> {
    let mut sizes = Sizes::of(saying, window);
    // A page that rolls needs narrower words, and is longer with them. After a few turns that comes to rest.
    for _ in 0..5 {
        let said = place(saying, &sizes);
        let rolls = said.rolls();
        if rolls <= sizes.rolls {
            return said;
        }
        sizes.rolls = rolls + 1.0;
    }
    sizes.rolls = f64::INFINITY;
    place(saying, &sizes)
}

fn place<Act: Clone>(saying: &Saying<Act>, sizes: &Sizes) -> Said<Act> {
    let scale = sizes.scale;
    let height = sizes.cut.end;
    let focus = scale.focus.size;
    let mut said = Said {
        scale,
        height,
        length: 0.0,
        door: sizes.big,
        cut: sizes.cut,
        words: Vec::new(),
        field: None,
        presses: Vec::new(),
        cells: Vec::new(),
        plate: None,
    };
    let mut y = if scale.beside { 40.0 } else { 34.0 } - CAP * focus / 2.0;
    match &saying.manner {
        Manner::Door => y = height * if scale.beside { 0.30 } else { 0.24 },
        Manner::Page { name } | Manner::List { name, .. } => {
            // A long name breaks before it comes too near to the cut (D67).
            let edge = sizes.cut.at(0.0) - sizes.half - room(focus) - 2.0 - scale.pad;
            let (words, end) = sizes.put(
                name,
                y,
                edge,
                (focus, focus * 1.13),
                Font::Strong,
                Tone::Bone,
            );
            said.words.push(words);
            y = end + 3.6 * room(focus);
        }
    }
    if let Manner::List {
        find: Some(find), ..
    } = &saying.manner
    {
        y -= 1.2 * room(focus);
        let middle = y + CAP * sizes.size / 2.0;
        said.field = Some(Field {
            hint: find.hint.clone(),
            typed: find.typed.clone(),
            x: scale.pad,
            middle,
            size: sizes.size,
            mark: 1.2 * sizes.size,
            width: sizes.width_at(0.0),
        });
        y = middle + HIT / 2.0 + 1.4 * room(sizes.size);
    }
    for pair in &saying.pairs {
        y = pair_at(&mut said, sizes, pair, y);
    }
    said.length = y;
    if let Some(plate) = &said.plate {
        let more = if sizes.big { 60.0 } else { 0.0 };
        let (top, end) = (plate.rect.y, plate.rect.y + plate.rect.height);
        said.cut.light = Some((top - more, end + more));
    }
    said
}

/// One pair from this height on. Gives the height of the next one.
fn pair_at<Act: Clone>(said: &mut Said<Act>, sizes: &Sizes, pair: &Pair<Act>, from: f64) -> f64 {
    let &Sizes {
        size,
        lead,
        title,
        half,
        clear,
        big,
        list,
        ..
    } = sizes;
    let middle = from + CAP * title / 2.0;
    let (font, tone) = match (pair.done, list) {
        (true, _) => (if list { Font::Text } else { Font::Strong }, Tone::Third),
        (_, true) => (Font::Text, Tone::Second),
        _ => (Font::Strong, Tone::Bone),
    };
    let apart = title * if big { 1.16 } else { 1.25 };
    let (words, mut y) = sizes.put(
        &pair.what,
        from,
        sizes.width_at(from),
        (title, apart),
        font,
        tone,
    );
    said.words.push(words);
    if let Some(text) = &pair.text {
        let gap = if big {
            1.9
        } else if list {
            1.1
        } else {
            1.05
        };
        y += gap * room(size) + 1.0;
        let tone = if big { Tone::Second } else { Tone::Third };
        let (words, end) = sizes.put(text, y, sizes.width_at(y), (size, lead), Font::Text, tone);
        said.words.push(words);
        y = end;
    }
    if let Some(way) = &pair.act {
        said.plate = Some(plate(way, sizes, middle));
    }
    if let Some(way) = &pair.word {
        let middle = middle + if pair.act.is_some() { 52.0 } else { 0.0 };
        said.presses.push(Press {
            text: way.text.clone(),
            x: sizes.cut.at(middle) + half + clear,
            middle,
            size,
            font: Font::Text,
            tone: match (pair.done, list) {
                (true, _) => Tone::Bone,
                (_, true) => Tone::Third,
                _ => Tone::Second,
            },
            mark: way.mark.map(|mark| (mark, SMALL_MARK)),
            label: way.label.clone(),
            act: way.act.clone(),
        });
    }
    if let Some(choices) = &pair.choices {
        let high = chosen(size).high;
        let x = sizes.cut.at(middle) + half + 6.0;
        let places = cells(choices, size);
        for (i, ((text, act), (from, to))) in choices.all.iter().zip(places).enumerate() {
            said.cells.push(Cell {
                text: text.clone(),
                rect: Rect {
                    x: x + from,
                    y: middle - high / 2.0,
                    width: to - from,
                    height: high,
                },
                size,
                on: i == choices.on,
                label: format!("{}: {text}", pair.what),
                act: act.clone(),
            });
        }
    }
    y + DOWN * size + if list { 2.5 } else { 3.3 } * room(size) + if big { 10.0 } else { 0.0 }
}

/// The plate begins at the cut.
fn plate<Act: Clone>(way: &Way<Act>, sizes: &Sizes, middle: f64) -> Plate<Act> {
    let scale = &sizes.scale;
    let size = plate_size(scale);
    let height = plate_height(scale).max(HIT);
    let y = (middle - height / 2.0).round();
    let begins = |y: f64| sizes.cut.at(y) + sizes.half;
    let outer = scale.width.min(begins(middle) + plate_width(way, scale));
    let x = begins(y);
    Plate {
        text: way.text.clone(),
        mark: way.mark.map(|mark| (mark, 0.84 * size)),
        size,
        rect: Rect {
            x,
            y,
            width: outer - x,
            height,
        },
        leans: Lean::Left,
        label: way.label.clone(),
        act: way.act.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(name: &str) -> Saying<()> {
        Saying {
            manner: Manner::Page {
                name: name.to_owned(),
            },
            pairs: Vec::new(),
        }
    }

    #[test]
    fn d67_a_word_that_is_wider_than_the_column_is_broken_and_not_only_the_words_around_it() {
        let wide = |text: &str| text.chars().count() as f64;
        let path = "They are in /home/ada/.local/share/trochlea/damaged-2026-12-24. They still hold what you did.";
        let lines = broken(path, 24.0, wide);
        assert!(lines.iter().all(|line| wide(line) <= 24.0), "{lines:?}");
        assert_eq!(lines[1], "/home/ada/.local/share/");
        assert!(lines.len() < 7, "{lines:?}");
        assert_eq!(lines.join("").replace(' ', ""), path.replace(' ', ""));
        // Without any stroke, and with letters of several bytes.
        let word = broken("Übertragungsgesetzüberwachung", 10.0, wide);
        assert_eq!(word, ["Übertragun", "gsgesetzüb", "erwachung"]);
    }

    #[test]
    fn d67_words_stay_clear_of_the_cut_also_while_the_page_rolls() {
        let text = "Free software, and it reports nothing to anybody, as long as it runs.";
        let pair = |i: usize| Pair {
            what: format!("Setting number {i}"),
            text: Some(text.to_owned()),
            act: None,
            word: Some(Way {
                text: "Show".to_owned(),
                mark: None,
                label: None,
                act: (),
            }),
            choices: None,
            done: false,
        };
        let mut saying = page("Settings");
        saying.pairs = (0..7).map(pair).collect();
        for large in [1.0, 1.3, 1.6] {
            let window = Window {
                large,
                ..Window::new(360.0, 780.0)
            };
            let said = say(&saying, &window);
            assert!(said.rolls() > 0.0);
            for words in &said.words {
                let end = words
                    .lines
                    .iter()
                    .map(|line| measure(line, words.size, words.font))
                    .fold(0.0, f64::max);
                let cut = said.cut.at((words.y - said.rolls()).max(0.0));
                assert!(
                    words.x + end + room(words.size) <= cut,
                    "{large}: {:?}",
                    words.lines
                );
            }
        }
    }

    #[test]
    fn d67_a_long_name_breaks_before_it_reaches_the_cut() {
        let window = Window {
            top: 30.0,
            bottom: 17.0,
            ..Window::new(360.0, 780.0)
        };
        let short = say(&page("Settings"), &window);
        assert_eq!(short.words[0].lines, ["Settings"]);
        let long = say(&page("Your library is empty now"), &window);
        let name = &long.words[0];
        assert_eq!(name.lines.len(), 2, "{:?}", name.lines);
        for (i, line) in name.lines.iter().enumerate() {
            let y = (i as f64).mul_add(name.lead, name.y);
            let end = name.x + measure(line, name.size, Font::Strong);
            assert!(long.cut.at(y) - end >= room(name.size), "{line}");
        }
    }
}
