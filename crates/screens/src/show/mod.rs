//! From a finished page to what Slint draws. Nothing is decided here.

mod list;
mod say;

use crate::{
    layout::{Font, Scale, measure},
    list::Run,
    pages::Notice,
    pieces::{Lean, Line as CutLine, Mark, Plate, Press, Tone, Words, after_mark, foot},
    ui,
};
use slint::SharedString;

pub(crate) use list::{ListShow, Slot, list, shot};
pub(crate) use say::say;

/// What every press on the page means. The place in it is the number that Slint knows.
#[derive(Debug)]
pub(crate) struct Acts<Act>(Vec<Act>);

impl<Act: Clone> Acts<Act> {
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    pub fn number(&mut self, act: &Act) -> i32 {
        self.0.push(act.clone());
        i32::try_from(self.0.len() - 1).unwrap_or(-1)
    }

    pub fn get(&self, number: i32) -> Option<Act> {
        self.0.get(usize::try_from(number).ok()?).cloned()
    }
}

/// Slint counts in single precision.
#[allow(clippy::cast_possible_truncation)]
pub(crate) const fn px(value: f64) -> f32 {
    value as f32
}

const fn face(font: Font) -> ui::Face {
    match font {
        Font::Text => ui::Face::Text,
        Font::Strong => ui::Face::Strong,
        Font::Tight => ui::Face::Tight,
    }
}

const fn tone(tone: Tone) -> ui::Tone {
    match tone {
        Tone::Bone => ui::Tone::Bone,
        Tone::Second => ui::Tone::Second,
        Tone::Third => ui::Tone::Third,
        Tone::Gone => ui::Tone::Gone,
        Tone::Night => ui::Tone::Night,
    }
}

const fn mark(mark: Mark) -> ui::Mark {
    match mark {
        Mark::Play => ui::Mark::Play,
        Mark::Search => ui::Mark::Search,
        Mark::New => ui::Mark::Fresh,
        Mark::History => ui::Mark::History,
        Mark::Settings => ui::Mark::Settings,
        Mark::Shut => ui::Mark::Shut,
        Mark::Back => ui::Mark::Back,
        Mark::Plus => ui::Mark::Plus,
        Mark::Check => ui::Mark::Check,
        Mark::Away => ui::Mark::Away,
    }
}

fn words(words: &Words) -> impl Iterator<Item = ui::Line> + '_ {
    words.lines.iter().enumerate().map(|(i, text)| ui::Line {
        text: text.into(),
        x: px(words.x),
        y: px((i as f64).mul_add(words.lead, words.y)),
        size: px(words.size),
        face: face(words.font),
        tone: tone(words.tone),
    })
}

/// A piece of a row, from the top left corner of the row.
fn run(run: &Run, x: f64, size: f64, lead: f64, shade: Tone) -> ui::Line {
    ui::Line {
        text: run.text.as_str().into(),
        x: px(x + run.x),
        y: px(run.line as f64 * lead),
        size: px(size),
        face: face(run.font),
        tone: tone(shade),
    }
}

fn label(label: Option<&String>) -> SharedString {
    label.map(Into::into).unwrap_or_default()
}

fn press<Act: Clone>(press: &Press<Act>, acts: &mut Acts<Act>) -> ui::PressView {
    let size = press.mark.map_or(0.0, |(_, size)| size);
    ui::PressView {
        id: acts.number(&press.act),
        text: press.text.as_str().into(),
        label: label(press.label.as_ref()),
        x: px(press.x),
        middle: px(press.middle),
        beside: px(press.x - press.hit().x),
        width: px(press.width()),
        size: px(press.size),
        face: face(press.font),
        tone: tone(press.tone),
        mark: press.mark.map_or(ui::Mark::None, |(shape, _)| mark(shape)),
        mark_size: px(size),
        after_mark: px(after_mark(size)),
        line: if after_mark(size) > 5.0 { 1.6 } else { 1.8 },
    }
}

/// `centred`: the words stand in the middle of the whole piece, and not of what the cut leaves.
fn plate<Act: Clone>(plate: &Plate<Act>, centred: bool, acts: &mut Acts<Act>) -> ui::PlateView {
    let aside = if centred {
        0.0
    } else {
        foot(plate.rect.height) / 4.0
    };
    ui::PlateView {
        id: acts.number(&plate.act),
        there: true,
        text: plate.text.as_str().into(),
        label: label(plate.label.as_ref()),
        x: px(plate.rect.x),
        y: px(plate.rect.y),
        width: px(plate.rect.width),
        height: px(plate.rect.height),
        left: matches!(plate.leans, Lean::Left | Lean::Both),
        right: matches!(plate.leans, Lean::Right | Lean::Both),
        size: px(plate.size),
        mark: plate.mark.map_or(ui::Mark::None, |(shape, _)| mark(shape)),
        mark_size: px(plate.mark.map_or(0.0, |(_, size)| size)),
        aside: px(match plate.leans {
            Lean::Left => aside,
            Lean::Right => -aside,
            Lean::Both => 0.0,
        }),
    }
}

fn cut(line: &CutLine, bright: bool) -> ui::CutView {
    let (from, to) = line.light.unwrap_or((line.top, line.top));
    ui::CutView {
        there: true,
        x: px(line.at(line.top)),
        top: px(line.top),
        end: px(line.end),
        lit: line.light.is_some(),
        light_from: px(from),
        light_to: px(to),
        bright,
    }
}

/// One small line above the page. `scale` already has the room for it.
pub(crate) fn notice<Act: Clone>(
    notice: Option<&Notice>,
    scale: &Scale,
    clock: bool,
    acts: &mut Acts<Act>,
    into: impl Fn(&crate::pages::Act) -> Act,
) -> ui::NoticeView {
    let Some(notice) = notice else {
        return ui::NoticeView::default();
    };
    let alone = notice.more.is_none() && notice.act.is_none();
    let size = scale.fact.size + if alone { 1.0 } else { 0.0 };
    let middle = scale.top - if clock { 17.0 } else { 22.0 };
    let wide = measure(&notice.text, size, Font::Text);
    let act = notice.act.as_ref().map(|(text, act)| Press {
        text: text.clone(),
        x: scale.pad + wide + 1.4 * size,
        middle,
        size,
        font: Font::Strong,
        tone: Tone::Bone,
        mark: None,
        label: None,
        act: into(act),
    });
    ui::NoticeView {
        there: true,
        text: notice.text.as_str().into(),
        more: label(notice.more.as_ref()),
        x: px(scale.pad),
        middle: px(middle),
        size: px(size),
        more_x: px(scale.pad + wide + 0.8 * size),
        has_act: act.is_some(),
        act: act.map(|act| press(&act, acts)).unwrap_or_default(),
    }
}
