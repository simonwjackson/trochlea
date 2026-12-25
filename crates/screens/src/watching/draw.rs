//! What Slint draws over a video: words, keys, the time on its piece of bone, and the menu.

use slint::{ModelRc, VecModel};

use crate::{
    layout::{CAP, Font, room},
    messages::Deed,
    pages::{Act, Phase, Place, Watched},
    pieces::{Lean, Mark, Plate, Press, Rect, Tone, Words},
    show::{self, Acts, plate, press, px},
    ui,
    watch::{self, Quiet, Watch},
};

fn model<T: Clone + 'static>(all: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(all))
}

/// The dark behind the words of a note, when that stands on the picture without the controls. The guide gives it the room
/// around letters, and 4 px.
pub(super) fn dark(watched: &Watched, place: &Watch) -> Vec<Rect> {
    let Some(note) = &place.note else {
        return Vec::new();
    };
    if !note.over || watched.controls || watched.stuck.is_some() {
        return Vec::new();
    }
    let pad = room(place.size) + 4.0;
    let high = note
        .plate
        .map_or(3.05 * room(place.size), |plate| plate.height);
    let end = note
        .plate
        .map_or(note.x + note.width, |plate| plate.x + plate.width);
    vec![Rect {
        x: note.x - pad,
        y: note.middle - high / 2.0,
        width: end - note.x + 2.0 * pad,
        height: high,
    }]
}

fn quiet(text: &str, at: Quiet, size: f64, mark: Option<Mark>, act: Act) -> Press<Act> {
    Press {
        text: text.to_owned(),
        x: at.x,
        middle: CAP.mul_add(size / 2.0, at.y),
        size,
        font: Font::Text,
        tone: Tone::Second,
        mark: mark.map(|mark| (mark, 16.0)),
        label: None,
        act,
    }
}

/// The words around the picture.
fn words(watched: &Watched, place: &Watch) -> (Vec<Words>, Vec<Press<Act>>) {
    let size = place.size;
    let title = Words {
        lines: place.title.lines.clone(),
        x: place.title.x,
        y: place.title.y,
        size: place.title.size,
        lead: place.title.lead,
        font: Font::Strong,
        tone: Tone::Bone,
    };
    let length = Words {
        lines: vec![watched.length_text()],
        x: place.length.x,
        y: place.length.y,
        size,
        lead: size,
        font: Font::Text,
        tone: Tone::Third,
    };
    let channel = &watched.video.channel;
    let (follow, mark, deed) = if watched.follows {
        ("Following", Mark::Check, Deed::Unfollow(channel.clone()))
    } else {
        ("Follow", Mark::Plus, Deed::Follow(channel.clone()))
    };
    let mut presses = vec![
        quiet(
            &channel.name,
            place.channel,
            size,
            None,
            Act::Go(Place::Channel(channel.id.clone())),
        ),
        quiet(follow, place.follow, size, Some(mark), Act::Do(deed)),
        quiet("More like this", place.like, size, None, watched.like()),
    ];
    if channel.name.trim().is_empty() {
        // A video from an export may have no channel.
        presses.drain(..2);
    }
    if watched.menu.is_some() {
        // The words of the menu need the eye. On a phone they stand where the length is.
        let over = place.kind != watch::Kind::Around;
        let lines = if over {
            vec![title, length]
        } else {
            vec![title]
        };
        return (lines, Vec::new());
    }
    if place.note.is_none() || place.kind == watch::Kind::Around {
        return (vec![title, length], presses);
    }
    // What was skipped stands in the place of some of them.
    if place.picture.x >= 200.0 {
        presses.pop();
        (vec![title, length], presses)
    } else {
        let like = presses.split_off(presses.len() - 1);
        (vec![length], like)
    }
}

fn keys(watched: &Watched, place: &Watch, acts: &mut Acts<Act>) -> ModelRc<ui::KeyView> {
    let mut all = Vec::new();
    let mut key = |mark: ui::Mark, at: (f64, f64), hit: f64, size: f64, label: &str, act: Act| {
        all.push(ui::KeyView {
            id: acts.number(&act),
            mark,
            x: px(at.0),
            y: px(at.1),
            hit: px(hit),
            size: px(size),
            line: match mark {
                ui::Mark::Again => 2.0,
                _ if hit > watch::SMALL => 1.6,
                _ => 1.7,
            },
            label: label.into(),
            ten: matches!(act, Act::TenSeconds(_)),
        });
    };
    let ended = watched.phase == Phase::Ended;
    let (full, screen) = if watched.full {
        (ui::Mark::Small, "Leave the full screen")
    } else {
        (ui::Mark::Full, "Full screen")
    };
    key(
        ui::Mark::Back,
        place.back,
        watch::SMALL,
        26.0,
        "Back",
        Act::Back,
    );
    let chooses = watched.menu.is_some();
    if chooses && place.kind == watch::Kind::Around {
        // The words stand where the other keys are, with one of their own to shut them.
        return model(all);
    }
    key(
        ui::Mark::Tune,
        place.tune,
        watch::SMALL,
        24.0,
        "Speed, sharpness and captions",
        Act::Menu,
    );
    key(full, place.full, watch::SMALL, 22.0, screen, Act::Full);
    if chooses {
        return model(all);
    }
    let (mark, size, label) = match watched.phase {
        Phase::Ended => (ui::Mark::Again, 46.0, "Play it again"),
        Phase::Paused => (ui::Mark::Play, 46.0, "Play"),
        _ => (ui::Mark::Pause, 50.0, "Pause"),
    };
    if !ended {
        let ten = Act::TenSeconds;
        key(
            ui::Mark::Less,
            place.less,
            watch::KEY,
            50.0,
            "Ten seconds back",
            ten(false),
        );
        key(
            ui::Mark::More,
            place.more,
            watch::KEY,
            50.0,
            "Ten seconds on",
            ten(true),
        );
    }
    key(mark, place.play, watch::PLAY, size, label, Act::PlayOrPause);
    model(all)
}

fn tab(watched: &Watched, place: &Watch) -> ui::TabView {
    let strip = place.strip.rect;
    let half = place.tab.width / 2.0;
    let lean = crate::layout::CUT * (strip.height / 2.0 + place.tab.lift + place.tab.height / 2.0);
    let middle = (place.strip.now - lean).clamp(half + 8.0, strip.width - half - 8.0);
    ui::TabView {
        there: watched.phase != Phase::Ended && watched.stuck.is_none(),
        x: px(middle - half),
        y: px(strip.y - place.tab.lift - place.tab.height),
        width: px(place.tab.width),
        height: px(place.tab.height),
        text: watched.now_text().into(),
        now: px(place.strip.now),
    }
}

fn note(place: &Watch, acts: &mut Acts<Act>) -> ui::SkippedView {
    let Some(note) = &place.note else {
        return ui::SkippedView::default();
    };
    let words = Words {
        lines: vec![note.text.clone()],
        x: note.x,
        y: note.middle - CAP * place.size / 2.0,
        size: place.size,
        lead: place.size,
        font: Font::Text,
        tone: Tone::Bone,
    };
    let back = note.plate.map(|rect| {
        let back = Plate {
            text: "Go back".to_owned(),
            mark: None,
            size: place.size,
            rect,
            leans: Lean::Left,
            label: Some(format!("{}. Go back", note.text)),
            act: Act::GoBack,
        };
        plate(&back, false, acts)
    });
    ui::SkippedView {
        there: true,
        lines: model(show::words(&words).collect()),
        back: back.unwrap_or_default(),
    }
}

fn stuck(watched: &Watched, place: &Watch, acts: &mut Acts<Act>) -> ui::StuckView {
    let Some(stuck) = &watched.stuck else {
        return ui::StuckView::default();
    };
    let at = watch::stuck(place, &stuck.what, &stuck.next, &stuck.ways);
    let mut plates = Vec::new();
    let mut presses = Vec::new();
    for (i, (way, rect)) in at.ways.iter().enumerate() {
        if i == 0 {
            let first = Plate {
                text: way.text.clone(),
                mark: way.mark.map(|mark| (mark, 1.15 * at.size)),
                size: at.size,
                rect: *rect,
                leans: Lean::Both,
                label: None,
                act: way.act.clone(),
            };
            plates.push(plate(&first, false, acts));
        } else {
            let other = Press {
                text: way.text.clone(),
                x: rect.x,
                middle: rect.y + rect.height / 2.0,
                size: at.size,
                font: Font::Text,
                tone: Tone::Second,
                mark: way.mark.map(|mark| (mark, 16.0)),
                label: None,
                act: way.act.clone(),
            };
            presses.push(press(&other, acts));
        }
    }
    let mut words = at.words.clone();
    if place.kind == watch::Kind::Around {
        // Which video it is. On the other windows the words themselves stand where the title was.
        words.push(Words {
            lines: place.title.lines.clone(),
            x: place.title.x,
            y: place.title.y + 26.0,
            size: place.title.size,
            lead: place.title.lead,
            font: Font::Strong,
            tone: Tone::Third,
        });
    }
    ui::StuckView {
        there: true,
        band: px(at.band.unwrap_or(-1.0)),
        lines: model(words.iter().flat_map(show::words).collect()),
        plates: model(plates),
        presses: model(presses),
        back_x: px(at.back.0),
        back_y: px(at.back.1),
        back: acts.number(&Act::Back),
    }
}

fn menu(watched: &Watched, place: &Watch, acts: &mut Acts<Act>) -> ui::MenuView {
    let Some(rows) = &watched.menu else {
        return ui::MenuView::default();
    };
    let menu = watch::menu(place, rows);
    let over = menu.over.unwrap_or(Rect {
        x: 0.0,
        y: menu.top,
        width: place.scale.width,
        height: menu.height,
    });
    let choice = |choice: &watch::Choice<Act>| ui::ChoiceView {
        id: acts.number(&choice.act),
        text: choice.text.as_str().into(),
        on: choice.on,
        x: px(choice.x),
        middle: px(choice.middle),
        width: px(choice.width),
        hit_x: px(choice.hit.0),
        hit_width: px(choice.hit.1),
    };
    ui::MenuView {
        there: true,
        over: menu.over.is_some(),
        x: px(over.x),
        y: px(over.y),
        width: px(over.width),
        height: px(over.height),
        side: px(menu.side),
        high: px(menu.high),
        rolls: px(menu.rolls),
        shut_x: px(menu.shut.0),
        shut_y: px(menu.shut.1),
        choices: model(menu.choices.iter().map(choice).collect()),
    }
}

pub(super) fn view(
    watched: &Watched,
    place: &Watch,
    turned: bool,
    acts: &mut Acts<Act>,
) -> ui::FilmView {
    let (lines, presses) = words(watched, place);
    let strip = place.strip.rect;
    ui::FilmView {
        turned,
        width: px(place.scale.width),
        height: px(place.scale.height),
        size: px(place.size),
        controls: watched.controls && watched.stuck.is_none(),
        held: watched.held_from.is_some(),
        plays: matches!(watched.phase, Phase::Playing | Phase::Waiting),
        lines: model(lines.iter().flat_map(show::words).collect()),
        presses: model(presses.iter().map(|one| press(one, acts)).collect()),
        keys: keys(watched, place, acts),
        shut: acts.number(&Act::Menu),
        tab: tab(watched, place),
        strip_y: px(strip.y),
        strip_height: px(strip.height),
        note: note(place, acts),
        stuck: stuck(watched, place, acts),
        menu: menu(watched, place, acts),
        caption: watched.caption.as_deref().unwrap_or_default().into(),
        picture_x: px(place.picture.x),
        picture_width: px(place.picture.width),
        picture_end: px(place.picture.y + place.picture.height),
    }
}
