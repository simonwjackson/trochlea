//! The first page: what Slint draws of it. The pictures lie on the ground, and both share one clock.

use slint::{ModelRc, SharedString, VecModel};

use super::Sight;
use crate::{
    layout::{CAP, CUT, Focus, Font, Scale, Stand, measure},
    pages::{Act, Choice, Choices},
    pieces::{Lean, Mark, Plate, Press, Rect, Tone, Words},
    show::{self, Acts, face, plate, press, px},
    stage::{Look, Movement, Pane},
    ui,
};

/// The mark behind the title of a video that opens in the browser.
const AWAY: &str = "\u{a0}↗";
/// The closed eye on a picture that he refused.
const EYE: f64 = 26.0;

fn model<T: Clone + 'static>(all: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(all))
}

pub(super) fn day(
    sight: &Sight,
    choices: &Choices,
    movement: &Movement,
    (height, scale): (f64, &Scale),
) -> ui::DayView {
    ui::DayView {
        top: px(scale.top),
        height: px(height),
        length: px(sight.length),
        tall: sight.still.tall,
        slide: px(movement.from().slide),
        last: choices.last.as_deref().unwrap_or_default().into(),
        last_x: px(scale.pad),
        last_y: px(sight.last),
        last_size: px(scale.fact.size + 1.0),
        lead: px(scale.title.lead),
        size: px(scale.title.size),
    }
}

pub(super) fn names(
    sight: &Sight,
    choices: &Choices,
    movement: &Movement,
    scale: &Scale,
) -> ModelRc<ui::NameView> {
    let size = scale.title.size;
    let (from, to) = (&movement.from().names, &movement.to().names);
    let name = |(i, choice): (usize, &Choice)| {
        let title = &sight.titles[i].title.title;
        let (from, to) = (from[i], to[i]);
        let mut lines = title.lines.clone();
        let last = lines.last_mut();
        // The mark is an icon, because the letters have none that fits them.
        let away = last.and_then(|line| {
            let bare = line.strip_suffix(AWAY)?.to_owned();
            line.clone_from(&bare);
            Some(0.35f64.mul_add(size, measure(&bare, size, title.font)))
        });
        ui::NameView {
            away: away.is_some(),
            away_x: px(away.unwrap_or_default()),
            lines: model(lines.iter().map(SharedString::from).collect()),
            face: face(title.font),
            tone: if choice.watched {
                ui::Tone::Gone
            } else {
                ui::Tone::Wait
            },
            from_x: px(from.x),
            from_y: px(from.y),
            to_x: px(to.x),
            to_y: px(to.y),
            from_there: px(from.there),
            to_there: px(to.there),
            on: i == sight.still.lit,
            spoken: choice.spoken.as_str().into(),
        }
    };
    model(choices.all().enumerate().map(name).collect())
}

/// The closed eyes. They say who closed the picture. In the tall form the words of the one in the light stand in its place.
pub(super) fn eyes(sight: &Sight, panes: &[Pane], movement: &Movement) -> ModelRc<ui::EyeView> {
    let still = &sight.still;
    let eye = |(i, _): (usize, &Pane)| {
        let rect = still.panels[i].rect;
        let away = movement.from().away(i, still);
        let there = !(still.tall && i == still.lit);
        ui::EyeView {
            x: px(rect.x + (rect.width - EYE) / 2.0),
            y: px(rect.y + (rect.height - EYE) / 2.0),
            from: px(away),
            there,
        }
    };
    let refused = panes.iter().enumerate();
    let refused = refused.filter(|(_, pane)| pane.look == Look::Refused);
    model(refused.map(eye).collect())
}

/// Play stands on a piece of the cut: one of its sides leans.
fn play(focus: &Focus, choice: &Choice, by: f64) -> Plate<Act> {
    let layout = &focus.plate;
    let [top_left, top_right, end_right, end_left] = layout.outline;
    let xs = [top_left, top_right, end_right, end_left].map(|corner| corner.0);
    let left = xs.into_iter().fold(f64::INFINITY, f64::min);
    let right = xs.into_iter().fold(f64::NEG_INFINITY, f64::max);
    let leans =
        |top: (f64, f64), end: (f64, f64)| (end.0 - top.0).abs() > 0.5 * CUT * layout.height;
    Plate {
        text: layout.text.clone(),
        mark: choice.mark.map(|mark| (mark, layout.triangle)),
        size: layout.size,
        rect: Rect {
            x: left,
            y: layout.y + by,
            width: right - left,
            height: layout.height,
        },
        leans: match (leans(top_left, end_left), leans(top_right, end_right)) {
            (true, true) => Lean::Both,
            (true, false) => Lean::Left,
            _ => Lean::Right,
        },
        label: Some(choice.label.clone()),
        act: choice.act.clone(),
    }
}

/// The words of the video in the light.
pub(super) fn words(
    stand: &Stand,
    choice: &Choice,
    sight: &Sight,
    scale: &Scale,
    offline: bool,
    acts: &mut Acts<Act>,
) -> ui::WordsView {
    let (focus, by) = (&stand.words, sight.by);
    let (x, y) = (focus.facts_at.0, focus.facts_at.1 + by);
    let (size, lead) = (focus.facts_size, scale.fact.lead);
    let mut texts = vec![Words {
        lines: focus.title.clone(),
        x: focus.title_at.0,
        y: focus.title_at.1 + by,
        size: focus.title_size,
        lead: focus.title_lead,
        font: Font::Strong,
        tone: if focus.refused {
            Tone::Third
        } else {
            Tone::Bone
        },
    }];
    let mut presses: Vec<Press<Act>> = Vec::new();
    let further = Press {
        text: focus.who.join(" "),
        x,
        middle: CAP.mul_add(size / 2.0, y),
        size,
        font: focus.facts_font,
        tone: Tone::Second,
        mark: Some((
            if choice.whole_channel {
                Mark::Check
            } else {
                Mark::Shut
            },
            (1.3 * size).round(),
        )),
        label: None,
        act: choice
            .refuse
            .clone()
            .unwrap_or(Act::Go(crate::pages::Place::Refused)),
    };
    if focus.refused {
        presses.push(further);
    } else {
        let facts = |lines: &[String], x: f64, y: f64, tone: Tone| Words {
            lines: lines.to_vec(),
            x,
            y,
            size,
            lead,
            font: focus.facts_font,
            tone,
        };
        texts.push(facts(&focus.who, x, y, Tone::Second));
        let (left, top) = focus.why_beside.map_or_else(
            || (x, (focus.who.len() as f64).mul_add(lead, y)),
            |beside| (x + beside, y),
        );
        texts.push(facts(&focus.why, left, top, Tone::Third));
        if let Some((quiet, act)) = focus.refuse.as_ref().zip(choice.refuse.clone()) {
            presses.push(Press {
                text: quiet.text.clone(),
                x: quiet.x,
                middle: quiet.middle + by,
                size: quiet.size,
                font: Font::Text,
                tone: Tone::Third,
                mark: Some((Mark::Shut, quiet.eye)),
                label: Some(format!("Not for me: {}", choice.shape.title)),
                act,
            });
        }
    }
    let mut on = plate(&play(focus, choice, by), false, acts);
    on.dim = offline && choice.shape.state != crate::layout::State::Refused;
    ui::WordsView {
        there: true,
        lines: model(texts.iter().flat_map(show::words).collect()),
        presses: model(presses.iter().map(|one| press(one, acts)).collect()),
        plate: on,
        from: 0.0,
        to: 0.0,
    }
}
