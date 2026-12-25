//! While a video is open: where the picture, the strip of moments, the keys and the words stand in any window. Pure. A port
//! of `docs/design/layout/watch.mjs`.
//!
//! The picture is always as large as the window allows. Before a tap there is nothing else. After a tap the controls stand
//! in the dark that the window leaves beside the picture, and only what finds no place there takes a band at the foot of
//! the picture.

mod menu;
mod strip;
mod stuck;
mod title;

use crate::{
    layout::{CAP, DOWN, Font, SLOPE, Scale, Window, measure, room},
    pieces::Rect,
};

pub use menu::{Choice, Menu, menu};
pub use strip::{Cell, Known, Shown, Strip, moments};
pub use stuck::{Stuck, Way, stuck};
pub use title::Title;
use title::{titled, whole_or_shortened};

/// The keys for back, for the menu and for the full window.
pub const SMALL: f64 = 48.0;
/// The keys for ten seconds, and the one in the middle.
pub const KEY: f64 = 64.0;
pub const PLAY: f64 = 88.0;

/// Where the dark is that holds the controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Left and right. In very wide windows the words stand there too.
    Beside,
    /// Above and below: the words stand above the picture, strip and keys below it, near the thumb.
    Around,
    /// There is none: one band at the foot holds strip, words and keys.
    Foot,
}

/// What the places depend on.
#[derive(Clone, Copy, Debug)]
pub struct Film<'a> {
    /// Its width by its height.
    pub shape: f64,
    pub title: &'a str,
    pub channel: &'a str,
    pub follows: bool,
    /// In seconds.
    pub length: f64,
    pub now: f64,
    /// The parts that are skipped by themselves, from where to where.
    pub cuts: &'a [(f64, f64)],
    /// The same as words: `16:32` and `9:52`.
    pub clock: &'a str,
    pub now_text: &'a str,
    /// What was skipped a moment ago: `Sponsor skipped`.
    pub note: Option<&'a str>,
    /// Whether the note can be taken back.
    pub back: bool,
}

/// The time on a piece of bone, over the strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tab {
    pub width: f64,
    pub height: f64,
    /// How far it stands over the strip.
    pub lift: f64,
}

/// What was skipped, in words, and the way back as a plate.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub text: String,
    pub x: f64,
    /// Half the height of its capitals.
    pub middle: f64,
    pub width: f64,
    pub plate: Option<Rect>,
    /// It stands on the picture, and needs some dark behind it.
    pub over: bool,
}

type Place = (f64, f64);

/// A line of quiet words, by the top of its capitals.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quiet {
    pub x: f64,
    pub y: f64,
    /// It gets no wider than this.
    pub width: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Watch {
    pub kind: Kind,
    pub scale: Scale,
    pub picture: Rect,
    /// Of all quiet words.
    pub size: f64,
    pub pad: f64,
    pub tab: Tab,
    pub strip: Strip,
    /// The middles of the keys.
    pub back: Place,
    pub tune: Place,
    pub full: Place,
    pub less: Place,
    pub play: Place,
    pub more: Place,
    pub title: Title,
    pub channel: Quiet,
    pub follow: Quiet,
    pub like: Quiet,
    pub length: Quiet,
    pub note: Option<Note>,
}

/// All that every kind of window needs.
struct Base<'a> {
    film: Film<'a>,
    scale: Scale,
    picture: Rect,
    size: f64,
    need: f64,
    pad: f64,
    tab: Tab,
    /// How high the strip may be.
    high: f64,
    channel: f64,
    follow: f64,
    like: f64,
    clock: f64,
}

/// What one kind of window decides.
struct Stands {
    strip: (f64, f64),
    back: Place,
    tune: Place,
    full: Place,
    less: Place,
    play: Place,
    more: Place,
    title: Title,
    channel: Quiet,
    follow: Quiet,
    like: Quiet,
    length: Quiet,
    /// Where the note begins, and its middle.
    note: Option<Place>,
}

/// Where everything stands.
#[must_use]
pub fn watch(window: &Window, film: &Film) -> Watch {
    let scale = Scale::of(window);
    let (w, h) = (scale.width, scale.height);
    let width = w.min(h * film.shape);
    let height = width / film.shape;
    let wide = (w - width) / 2.0;
    let picture = Rect {
        x: wide,
        y: (h - height) / 2.0,
        width,
        height,
    };
    let size = 2.0f64.mul_add(scale.step, 15.0).clamp(15.0, 17.5) * scale.large;
    let need = room(size);
    let tab = Tab {
        height: ((2.0 * need + CAP * size).ceil() + 1.0).max(32.0),
        width: 60.0 * (size / 15.0).max(1.0),
        lift: 18.0,
    };
    let base = Base {
        film: *film,
        scale,
        picture,
        size,
        need,
        pad: scale.pad.max(16.0),
        tab,
        high: (0.165 * h).min(w / 9.0).clamp(70.0, 118.0),
        channel: measure(film.channel, size, Font::Text),
        follow: 21.0
            + measure(
                if film.follows { "Following" } else { "Follow" },
                size,
                Font::Text,
            ),
        like: measure("More like this", size, Font::Text),
        clock: measure(film.clock, size, Font::Text),
    };
    let (above, below) = (picture.y - scale.top, h - scale.bottom - picture.y - height);
    let kind = if wide >= 88.0 {
        Kind::Beside
    } else if above.min(below) >= tab.height + tab.lift + 14.0 + 70.0 + 14.0 + KEY {
        Kind::Around
    } else {
        Kind::Foot
    };
    let stands = match kind {
        Kind::Beside if wide >= 200.0 => far_beside(&base),
        Kind::Beside => beside(&base),
        Kind::Around => around(&base),
        Kind::Foot => at_the_foot(&base),
    };
    finish(kind, &base, stands)
}

fn finish(kind: Kind, base: &Base, stands: Stands) -> Watch {
    let Base {
        film,
        scale,
        picture,
        size,
        pad,
        tab,
        ..
    } = *base;
    let (high, y) = stands.strip;
    let rect = Rect {
        x: 0.0,
        y,
        width: scale.width,
        height: high,
    };
    let time = measure(film.now_text, size, Font::Strong);
    let tab = Tab {
        width: tab
            .width
            .max(2.0f64.mul_add(room(size), time) + tab.height * SLOPE),
        ..tab
    };
    let note = film
        .note
        .map(|text| note(kind, base, &stands, (text, film.back)));
    Watch {
        kind,
        scale,
        picture,
        size,
        pad,
        tab,
        strip: strip::strip(rect, film.length, film.cuts, film.now),
        back: stands.back,
        tune: stands.tune,
        full: stands.full,
        less: stands.less,
        play: stands.play,
        more: stands.more,
        title: stands.title,
        channel: stands.channel,
        follow: stands.follow,
        like: stands.like,
        length: stands.length,
        note,
    }
}

/// What was skipped stands where the title is.
fn note(kind: Kind, base: &Base, stands: &Stands, (text, back): (&str, bool)) -> Note {
    let (size, need) = (base.size, base.need);
    let far = kind == Kind::Beside && base.picture.x >= 200.0;
    let (x, middle) = stands.note.unwrap_or_else(|| {
        let title = &stands.title;
        let middle = match kind {
            Kind::Foot => stands.play.1,
            _ if far => stands.like.y + CAP * size / 2.0,
            _ => title.y + CAP * title.size / 2.0,
        };
        (title.x, middle)
    });
    let high = if kind == Kind::Beside {
        31.0
    } else {
        (3.05 * need).ceil() + 3.0
    };
    let width = measure(text, size, Font::Text);
    let plate = measure("Go back", size, Font::Strong) + 2.0 * need + 8.0 + high * SLOPE;
    Note {
        text: text.to_owned(),
        x,
        middle,
        width,
        plate: back.then_some(Rect {
            x: x + width + 1.3 * need,
            y: middle - high / 2.0,
            width: plate,
            height: high,
        }),
        over: kind == Kind::Foot || kind == Kind::Beside && !far,
    }
}

/// A very wide window: the words stand beside the picture, and the strip at the very foot.
fn far_beside(base: &Base) -> Stands {
    let Base {
        film,
        scale,
        size,
        need,
        pad,
        ..
    } = *base;
    let (w, h, wide) = (scale.width, scale.height, base.picture.x);
    let high = base.high.min(84.0);
    let y = (h - 14.0 - high).round();
    let inner = 2.0f64.mul_add(-pad, wide);
    let text = crate::layout::shorten(film.title);
    let mut title = titled(text, inner, 4, size + 3.0, 1.2);
    (title.x, title.y) = (pad, 36.0 + 24.0 + need + 4.0);
    let mut at = title.end() + need * 1.6;
    let channel = Quiet {
        x: pad,
        y: at,
        width: base.channel.min(inner),
    };
    at += CAP * size + need * 1.6;
    let (c, middle) = (w - wide / 2.0, y / 2.0 + 8.0);
    let foot = y - need * 1.8 - CAP * size;
    Stands {
        strip: (high, y),
        back: (pad + 11.0, 36.0),
        tune: (w - pad - 11.0 - SMALL, 36.0),
        full: (w - pad - 11.0, 36.0),
        less: (c - 72.0, middle),
        play: (c, middle),
        more: (c + 72.0, middle),
        title,
        channel,
        follow: Quiet {
            x: pad,
            y: at,
            width: base.follow,
        },
        like: Quiet {
            x: pad,
            y: foot,
            width: base.like,
        },
        length: Quiet {
            x: w - pad - base.clock,
            y: foot,
            width: base.clock,
        },
        note: None,
    }
}

/// The keys stand in the dark beside the picture, and one line of words runs under the strip.
fn beside(base: &Base) -> Stands {
    let Base {
        film,
        scale,
        size,
        need,
        tab,
        ..
    } = *base;
    let (w, h) = (scale.width, scale.height);
    let high = base.high.min(96.0);
    let foot = scale.bottom.max(need);
    let row = 20.0 + CAP * size;
    let top = (h - (foot + DOWN * size + row + need * 0.6) - high).round();
    let bar = base.picture.x / 2.0;
    let y = top + high + 20.0;
    let gap = 18.0;
    let right = w - 16.0;
    let like = right - base.clock - 34.0 - base.like;
    let left = like - 34.0 - 16.0 - gap - base.channel - 14.0 - base.follow;
    let mut title = titled(crate::layout::shorten(film.title), left, 1, size, 1.2);
    (title.x, title.y) = (16.0, y);
    let after = 16.0 + title.width + gap;
    let lows = top - tab.lift - 36.0;
    Stands {
        strip: (high, top),
        back: (bar, 36.0),
        tune: (w - bar, 36.0),
        // In the corner above ten seconds back, where the thumb of the other hand is.
        full: (bar, (36.0 + 24.0 + lows - 16.0 - 32.0) / 2.0 + 8.0),
        less: (bar, lows - 16.0),
        play: (w - bar, (36.0 + 24.0 + lows - 16.0 - 32.0) / 2.0 + 8.0),
        more: (w - bar, lows - 16.0),
        title,
        channel: Quiet {
            x: after,
            y,
            width: base.channel,
        },
        follow: Quiet {
            x: after + base.channel + 14.0,
            y,
            width: base.follow,
        },
        like: Quiet {
            x: like,
            y,
            width: base.like,
        },
        length: Quiet {
            x: right - base.clock,
            y,
            width: base.clock,
        },
        note: None,
    }
}

/// The words stand above the picture, and the hands below it.
fn around(base: &Base) -> Stands {
    let Base {
        film,
        scale,
        picture,
        size,
        need,
        pad,
        tab,
        ..
    } = *base;
    let (w, h, bottom) = (scale.width, scale.height, scale.bottom);
    let inner = 2.0f64.mul_add(-pad, w);
    let big = 3.0f64.mul_add(scale.step, size + 3.0);
    let mut title = titled(whole_or_shortened(film.title), inner, 3, big, 1.2);
    let facts = picture.y - need * 2.0 - CAP * size - DOWN * size;
    let rows = title.end() - title.y;
    (title.x, title.y) = (pad, facts - need * 1.6 - rows);
    let channel = Quiet {
        x: pad,
        y: facts,
        width: base
            .channel
            .min(inner - base.follow - 14.0 - base.like - 20.0),
    };
    let start = picture.y + picture.height;
    let free = h - bottom - start;
    let least = 70.0;
    let most = (free - tab.height - tab.lift - KEY - 110.0).max(least);
    let high = base.high.max(78.0).clamp(least, most);
    let air = (free - tab.height - tab.lift - high - KEY - need - CAP * size) / 4.0;
    let top = (start + air.clamp(16.0, 54.0) + tab.height + tab.lift).round();
    let y = top + high;
    let length = y + need + 18.0 - CAP * size / 2.0;
    let highest = y + need + 36.0 + 10.0 + KEY / 2.0;
    let keys = (y + need + CAP * size + KEY / 2.0 + air.clamp(12.0, 60.0))
        .max(highest)
        .min(h - bottom - KEY / 2.0 - 4.0);
    let (c, apart) = (w / 2.0, 104.0f64.min(w * 0.2));
    // Within reach of the thumb, and clear of the length.
    let clear = if keys - length < 52.0 {
        base.clock + 2.0 * need
    } else {
        0.0
    };
    Stands {
        strip: (high, top),
        back: (pad + 11.0, scale.top + 32.0),
        // On the other side of the way back. It turns the picture across the window.
        full: (w - pad - 11.0, scale.top + 32.0),
        tune: (w - pad - 11.0 - clear, keys),
        less: (c - apart, keys),
        play: (c, keys),
        more: (c + apart, keys),
        title,
        channel,
        follow: Quiet {
            x: pad + channel.width + 14.0,
            y: facts,
            width: base.follow,
        },
        like: Quiet {
            x: w - pad - base.like,
            y: facts,
            width: base.like,
        },
        length: Quiet {
            x: w - pad - base.clock,
            y: length,
            width: base.clock,
        },
        note: Some((pad, y + need + 18.0)),
    }
}

/// One band at the foot of the picture holds everything.
fn at_the_foot(base: &Base) -> Stands {
    let Base {
        film,
        scale,
        size,
        need,
        pad,
        ..
    } = *base;
    let (w, h, bottom) = (scale.width, scale.height, scale.bottom);
    let row = KEY.max(2.0f64.mul_add(CAP * size, need * 1.5));
    let high = (0.13 * h).min(w / 9.0).clamp(70.0, 118.0);
    let one_line = w >= 760.0;
    let foot = if one_line {
        14.0 + row + 14.0
    } else {
        14.0 + row + 12.0 + need + CAP * size + need * 1.5
    };
    let top = (h - bottom - foot - high).round();
    let y = top + high;
    let (middle, c, apart) = (y + 14.0 + row / 2.0, w / 2.0, 76.0);
    // The length stands at the right end of the strip, at every size.
    let end = w - pad - base.clock;
    let full = end - need * 2.2 - 12.0;
    let left = pad + 11.0 + 24.0 + 10.0;
    let half = c - apart - KEY / 2.0 - 22.0 - left;
    let (x, width) = if one_line {
        (left, half)
    } else {
        (pad, 2.0f64.mul_add(-pad, w) - base.like - 24.0)
    };
    let mut title = titled(
        crate::layout::shorten(film.title),
        width,
        1,
        size + 2.0,
        1.2,
    );
    let gap = need * 1.35;
    let block = CAP * title.size + gap + CAP * size;
    let begins = if one_line {
        middle - block / 2.0
    } else {
        y + 14.0 + row + 12.0
    };
    (title.x, title.y) = (x, begins);
    let facts = begins + CAP * title.size + gap;
    let channel = Quiet {
        x,
        y: facts,
        width: base.channel.min(width - 14.0 - base.follow),
    };
    let length = middle - CAP * size / 2.0;
    Stands {
        strip: (high, top),
        back: (pad + 11.0, middle),
        full: (full, middle),
        tune: (full - SMALL, middle),
        less: (c - apart, middle),
        play: (c, middle),
        more: (c + apart, middle),
        title,
        channel,
        follow: Quiet {
            x: x + channel.width + 14.0,
            y: facts,
            width: base.follow,
        },
        like: if one_line {
            Quiet {
                x: full - SMALL - 12.0 - need * 1.8 - base.like,
                y: length,
                width: base.like,
            }
        } else {
            Quiet {
                x: w - pad - base.like,
                y: begins,
                width: base.like,
            }
        },
        length: Quiet {
            x: end,
            y: length,
            width: base.clock,
        },
        note: None,
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
