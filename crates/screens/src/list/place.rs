//! Where the rows and the picture of a list stand, in its two forms.

use super::{
    Content, Item, Listed, RowAt, Shot,
    head::{LEVEL, follow_width, following},
    row::{self, Runs},
};
use crate::{
    layout::{CAP, CUT, DOWN, Font, Leans, Scale, crop, measure, room},
    pieces::{Lean, Line, Mark, Plate, Press, Rect, Tone, Words, plate_size},
};

/// How much of a narrow window the picture takes, at half its height. The rest is for Play.
const PIECE: f64 = 0.70;
/// How much of the height it takes at most, in a low window.
const SHARE: f64 = 0.46;
/// Play is a word on a plate, and not a wall.
const WIDEST: f64 = 210.0;
/// Pictures of YouTube.
const RATIO: f64 = 16.0 / 9.0;
/// The last row that can still be seen well stands this far above the lower end.
const LAST: f64 = 30.0;

/// Wide: the words, the cut, and the picture.
pub(super) fn beside<Act: Clone>(mut listed: Listed<Act>, content: &Content<Act>) -> Listed<Act> {
    let (scale, size) = (listed.scale, listed.size);
    let half = scale.cut / 2.0;
    let mut cut = Line {
        x: scale.width * LEVEL,
        y: scale.height / 2.0,
        top: 0.0,
        end: listed.bottom,
        light: None,
    };
    let edge = cut
        .at(listed.head.y + CAP * listed.head.size / 2.0)
        .min(cut.at(listed.bottom));
    let width = edge - half - 1.6 * room(size) - listed.head.x;
    let mut y = listed.head.bottom;
    let mut before = None;
    for (i, item) in content.items.iter().enumerate() {
        if apart(&content.items, i) {
            y += 1.6 * listed.gap;
        }
        let when =
            Some(item.when.as_str()).filter(|when| !when.is_empty() && before != Some(*when));
        before = Some(item.when.as_str());
        let row = RowAt {
            x: listed.head.x,
            y,
            height: 0.0,
            on: listed.lit == Some(i),
            waiting: row::waiting(item, width, size, 2, false),
            shining: row::shining(item, width, size + 0.5),
            when: when.map(str::to_owned),
        };
        y = push(&mut listed, row, y);
    }
    let x = listed.head.x;
    end(&mut listed, content, x, y);
    if let Some((lit, item)) = listed
        .lit
        .and_then(|lit| Some((lit, content.items.get(lit)?)))
    {
        let shot = picture_beside(&listed, item, lit, &cut);
        cut.light = Some((shot.panel.y, shot.panel.y + shot.panel.height));
        listed.shot = Some(shot);
        listed.cut = Some(cut);
    }
    listed
}

/// The picture stands level with its row, as far as the window lets it.
fn picture_beside<Act: Clone>(
    listed: &Listed<Act>,
    item: &Item<Act>,
    lit: usize,
    cut: &Line,
) -> Shot<Act> {
    let scale = &listed.scale;
    let (half, fact) = (scale.cut / 2.0, scale.fact.size);
    let beyond = scale.width - cut.at(scale.height * 0.3);
    let height = (beyond / RATIO).min(scale.height * 0.58).max(180.0);
    let under = 1.5 * room(fact);
    let plate = plate_of(item, scale);
    let block = height + under + plate.height + under;
    let (first, last) = (
        listed.rows[0].y,
        listed.rows[listed.rows.len() - 1]
            .y
            .min(listed.bottom - LAST),
    );
    let part = if last > first {
        ((listed.rows[lit].y - first) / (last - first)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let y = (part * (listed.bottom - block)).max(0.0).round();
    let x = cut.at(y + height / 2.0) + half;
    let panel = Rect {
        x,
        y,
        width: scale.width - x,
        height,
    };
    let middle = y + height + under + plate.height / 2.0;
    let begins = cut.at(y + height + under) + half + room(fact) + 4.0;
    let rect = Rect {
        x: begins,
        y: middle - plate.height / 2.0,
        ..plate
    };
    let leans = Leans {
        left: true,
        right: false,
    };
    Shot {
        crop: item
            .picture
            .as_ref()
            .map(|picture| crop(picture, (panel.width, height), leans, true)),
        panel,
        cut_left: true,
        cut_right: false,
        part: part_of(item),
        dark: item.state.is_dark(),
        blade: None,
        presses: acts(
            item,
            scale,
            begins + plate.width + 26.0,
            scale.width - scale.pad,
            middle,
        ),
        plate: made(item, scale, rect, Lean::Right),
    }
}

/// Narrow: the row in the light opens. Its picture ends at the cut, and Play is the piece beyond it.
pub(super) fn inline<Act: Clone>(mut listed: Listed<Act>, content: &Content<Act>) -> Listed<Act> {
    let (scale, size, gap) = (listed.scale, listed.size, listed.gap);
    let (x, width) = (scale.pad, scale.width - 2.0 * scale.pad);
    let big = scale.focus.size;
    let mut y = listed.head.bottom;
    let mut before = None;
    for (i, item) in content.items.iter().enumerate() {
        let left = matches!(item.state, super::State::Halfway(_));
        let when = item.when.as_str();
        let day = content.grouped && !left && before != Some(when);
        if day {
            if i > 0 {
                y += 0.5 * gap;
            }
            listed.days.push(Words {
                lines: vec![item.when.clone()],
                x,
                y,
                size,
                lead: size,
                font: Font::Text,
                tone: Tone::Third,
            });
            y += CAP * size + 0.8 * gap;
        } else if apart(&content.items, i) {
            y += 0.8 * gap;
        }
        before = (!left).then_some(when);
        let row = RowAt {
            x,
            y,
            height: 0.0,
            on: listed.lit == Some(i),
            waiting: row::waiting(item, width, size, 2, !content.grouped || left),
            shining: row::shining(item, width, big),
            when: None,
        };
        if row.on {
            y += height(&row.shining) + 1.25 * room(big) + DOWN * big;
            listed.rows.push(RowAt {
                height: height(&row.shining),
                ..row
            });
            let seen = listed.bottom - listed.top;
            let (shot, end) = picture_inline(item, &scale, y, seen);
            listed.shot = Some(shot);
            y = end + 1.55 * gap;
        } else {
            y = push(&mut listed, row, y);
        }
    }
    end(&mut listed, content, x, y);
    listed
}

/// The picture of an open row, and where the words under it end.
fn picture_inline<Act: Clone>(
    item: &Item<Act>,
    scale: &Scale,
    y: f64,
    seen: f64,
) -> (Shot<Act>, f64) {
    let fact = scale.fact.size;
    let width = (scale.width * PIECE).min(SHARE * seen * RATIO);
    let height = (width / RATIO).round();
    let edge = |y: f64| width + CUT * (y - height / 2.0);
    let high = plate_of(item, scale).height.max(48.0);
    let begins = edge(height) + scale.cut;
    let rect = Rect {
        x: begins,
        y: y + height - high,
        width: (scale.width - begins).min(WIDEST),
        height: high,
    };
    let line = y + height + 1.35 * room(fact) + CAP * fact / 2.0;
    let leans = Leans {
        left: false,
        right: true,
    };
    let shot = Shot {
        panel: Rect {
            x: 0.0,
            y,
            width,
            height,
        },
        cut_left: false,
        cut_right: true,
        crop: item
            .picture
            .as_ref()
            .map(|picture| crop(picture, (width, height), leans, true)),
        part: part_of(item),
        dark: item.state.is_dark(),
        blade: Some(Line {
            x: width + scale.cut / 2.0,
            y: y + height / 2.0,
            top: y,
            end: y + height,
            light: Some((y, y + height)),
        }),
        plate: made(item, scale, rect, Lean::Left),
        presses: acts(item, scale, scale.pad, scale.width - scale.pad, line),
    };
    (shot, line + CAP * fact / 2.0 + DOWN * fact)
}

/// Half-watched videos stand on top (D56), clearly apart from the rest.
fn apart<Act>(items: &[Item<Act>], i: usize) -> bool {
    let half = |item: &Item<Act>| matches!(item.state, super::State::Halfway(_));
    i > 0 && half(&items[i - 1]) && !half(&items[i])
}

fn height(words: &Runs) -> f64 {
    CAP * words.size + (words.lines - 1) as f64 * words.lead
}

/// A row that keeps its height, and where the next one begins.
fn push<Act>(listed: &mut Listed<Act>, row: RowAt, y: f64) -> f64 {
    let words = if row.on { &row.shining } else { &row.waiting };
    let high = CAP * listed.size + (words.lines - 1) as f64 * listed.lead;
    listed.rows.push(RowAt {
        height: high,
        ..row
    });
    y + high + listed.lead - CAP * listed.size + listed.gap
}

/// What stands behind the last row, or in the place of the first one.
fn end<Act: Clone>(listed: &mut Listed<Act>, content: &Content<Act>, x: f64, y: f64) {
    let size = listed.size;
    let words = |text: &str, y: f64, size: f64, font: Font, tone: Tone| Words {
        lines: vec![text.to_owned()],
        x: listed.head.x,
        y,
        size,
        lead: size * 1.25,
        font,
        tone,
    };
    let press = |text: &str, x: f64, middle: f64, size: f64, font: Font, act: &Act| Press {
        text: text.to_owned(),
        x,
        middle,
        size,
        font,
        tone: Tone::Bone,
        mark: None,
        label: None,
        act: act.clone(),
    };
    if content.items.is_empty() {
        let Some(nothing) = &content.nothing else {
            listed.length = listed.head.bottom;
            return;
        };
        let y = listed.head.bottom + 8.0;
        let said = vec![
            words(&nothing.what, y, size + 2.0, Font::Strong, Tone::Bone),
            words(
                &nothing.text,
                y + 2.1 * size,
                size,
                Font::Text,
                Tone::Second,
            ),
        ];
        let act = nothing
            .act
            .as_ref()
            .map(|(text, act)| press(text, listed.head.x, y + 4.9 * size, size, Font::Text, act));
        listed.nothing = said;
        listed.nothing_act = act;
        listed.length = listed.head.bottom + 100.0;
        return;
    }
    let more = content.more.as_ref().map(|more| {
        press(
            &more.text,
            x,
            y + CAP * size / 2.0,
            size + 1.0,
            Font::Strong,
            &more.act,
        )
    });
    let after = if more.is_some() {
        CAP * size
    } else {
        -listed.gap
    };
    listed.more = more;
    listed.length = y + after + 2.0 * room(size);
}

fn part_of<Act>(item: &Item<Act>) -> Option<f64> {
    match item.state {
        super::State::Halfway(part) => Some(part),
        _ => None,
    }
}

/// How large Play is. Its place comes later.
fn plate_of<Act>(item: &Item<Act>, scale: &Scale) -> Rect {
    let size = plate_size(scale);
    let mark = 0.75 * size + 8.0;
    Rect {
        x: 0.0,
        y: 0.0,
        width: (measure(&item.play.text, size, Font::Strong) + mark + 40.0).ceil(),
        height: scale.plate(),
    }
}

fn made<Act: Clone>(item: &Item<Act>, scale: &Scale, rect: Rect, leans: Lean) -> Plate<Act> {
    let size = plate_size(scale);
    let mark = item.play.mark.map(|mark| {
        let part = if mark == Mark::Play { 0.75 } else { 1.15 };
        (mark, part * size)
    });
    Plate {
        text: item.play.text.clone(),
        mark,
        size,
        rect,
        leans,
        label: Some(item.play.label.clone()),
        act: item.play.act.clone(),
    }
}

/// Whose it is, and what he can do. First the channel, and at the end the one way to be rid of it.
fn acts<Act: Clone>(
    item: &Item<Act>,
    scale: &Scale,
    x: f64,
    end: f64,
    middle: f64,
) -> Vec<Press<Act>> {
    let size = scale.fact.size;
    let mut presses = Vec::new();
    let away = item.away.as_ref().map(|away| {
        let font = if away.sure { Font::Strong } else { Font::Text };
        let width = measure(&away.text, size, font);
        Press {
            text: away.text.clone(),
            x: end - width,
            middle,
            size,
            font,
            tone: if away.sure { Tone::Bone } else { Tone::Third },
            mark: None,
            label: Some(format!("{}: {}", away.text, item.title)),
            act: away.act.clone(),
        }
    });
    let free = away.as_ref().map_or(end, |away| away.x - 24.0) - x;
    let mut at = x;
    let follow = item.follow.as_ref();
    if let (Some(channel), false) = (&item.channel, item.by.is_empty()) {
        let room = free - follow.map_or(0.0, |follow| follow_width(follow, size) + 16.0);
        let wide = |text: &str| measure(text, size, Font::Text);
        let text = if wide(&item.by) > room {
            row::shortened(&item.by, room, wide)
        } else {
            item.by.clone()
        };
        let width = wide(&text);
        presses.push(Press {
            text,
            x: at,
            middle,
            size,
            font: Font::Text,
            tone: Tone::Second,
            mark: None,
            label: Some(item.by.clone()),
            act: channel.clone(),
        });
        at += width + 16.0;
    }
    if let Some(follow) = follow {
        presses.push(following(follow, at, middle, size));
    }
    // Tab goes from left to right too.
    presses.extend(away);
    presses
}
