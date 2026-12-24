//! A list, and the picture of the video in the light.

use slint::{Image, Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;

use super::{Acts, cut, plate, press, px, run, words};
use crate::{
    layout::{CAP, reach},
    list::{Content, HeadAt, Item, Listed, Name, RowAt, Runs, Shot, State},
    messages::Picture,
    paint::{Copies, Glow, Panel, Shelf, glow, panel},
    pieces::Tone,
    ui,
};

/// Which of the two pictures is in sight. The other one goes out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Slot {
    #[default]
    A,
    B,
}

impl Slot {
    pub const fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }
}

/// The rows stay the same elements while the light moves, so that they can move too.
pub(crate) struct ListShow {
    pub rows: Rc<VecModel<ui::RowView>>,
}

impl ListShow {
    pub fn new() -> Self {
        Self {
            rows: Rc::new(VecModel::default()),
        }
    }

    pub fn show_rows<Act>(&self, content: &Content<Act>, listed: &Listed<Act>) {
        let rows: Vec<_> = listed
            .rows
            .iter()
            .zip(&content.items)
            .map(|(at, item)| row(at, item, listed))
            .collect();
        if rows.len() != self.rows.row_count() {
            self.rows.set_vec(rows);
            return;
        }
        for (i, row) in rows.into_iter().enumerate() {
            self.rows.set_row_data(i, row);
        }
    }
}

fn row<Act>(at: &RowAt, item: &Item<Act>, listed: &Listed<Act>) -> ui::RowView {
    let gone = item.state.is_dark();
    let half = matches!(item.state, State::Halfway(_));
    let waits = |kind: crate::list::Kind| match kind {
        crate::list::Kind::Title if gone => Tone::Third,
        crate::list::Kind::Title => Tone::Second,
        crate::list::Kind::When if half => Tone::Second,
        _ if gone => Tone::Gone,
        _ => Tone::Third,
    };
    let lines = |runs: &Runs, tone: &dyn Fn(crate::list::Kind) -> Tone| -> Vec<ui::Line> {
        let each = |one: &crate::list::Run| run(one, at.x, runs.size, runs.lead, tone(one.kind));
        runs.runs.iter().map(each).collect()
    };
    let mut waiting = lines(&at.waiting, &waits);
    let mut shining = lines(&at.shining, &|_| Tone::Bone);
    if let Some(when) = &at.when {
        // In its own column, beside both of them.
        let line = ui::Line {
            text: when.as_str().into(),
            x: px(listed.scale.pad),
            y: 0.0,
            size: px(listed.size),
            face: ui::Face::Text,
            tone: if half {
                ui::Tone::Second
            } else {
                ui::Tone::Third
            },
        };
        waiting.push(line.clone());
        shining.push(line);
    }
    let spoken: Vec<&str> = [item.title.as_str(), &item.by, &item.when]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect();
    ui::RowView {
        y: px(at.y),
        height: px(at.height),
        on: at.on,
        waiting: ModelRc::new(VecModel::from(waiting)),
        shining: ModelRc::new(VecModel::from(shining)),
        spoken: spoken.join(", ").into(),
    }
}

fn head<Act: Clone>(head: &HeadAt<Act>, acts: &mut Acts<Act>) -> ui::HeadView {
    let (name, hint, field) = match &head.name {
        Name::Page(name) => (SharedString::from(name), SharedString::new(), false),
        Name::Field { hint, .. } => (SharedString::new(), hint.into(), true),
    };
    let filters: Vec<_> = head
        .filters
        .iter()
        .map(|filter| {
            let plate = filter.plate.map_or([0.0; 4], |rect| {
                [rect.x, rect.y, rect.width, rect.height].map(px)
            });
            let [x, y, width, height] = plate;
            ui::FilterView {
                press: press(&filter.press, acts),
                there: filter.plate.is_some(),
                x,
                y,
                width,
                height,
            }
        })
        .collect();
    ui::HeadView {
        x: px(head.x),
        y: px(head.y),
        size: px(head.size),
        name,
        field,
        hint,
        width: px(head.width),
        has_follow: head.follow.is_some(),
        follow: head
            .follow
            .as_ref()
            .map(|follow| press(follow, acts))
            .unwrap_or_default(),
        filters: ModelRc::new(VecModel::from(filters)),
    }
}

pub(crate) fn list<Act: Clone>(
    listed: &Listed<Act>,
    can_go: bool,
    acts: &mut Acts<Act>,
) -> ui::ListView {
    let width = listed.scale.width;
    let beside = |x: f64| {
        listed
            .cut
            .filter(|_| listed.beside)
            .map_or(width, |cut| cut.at(x))
    };
    let shorter = |x: f64| if listed.cut.is_some() { x - 14.0 } else { x };
    let model = |lines: &[crate::pieces::Words]| {
        ModelRc::new(VecModel::from(
            lines.iter().flat_map(words).collect::<Vec<_>>(),
        ))
    };
    ui::ListView {
        top: px(listed.top),
        bottom: px(listed.bottom),
        length: px(listed.length),
        beside: listed.beside,
        can_go,
        roll_width: px(beside(0.0)),
        reach: px((listed.lead + listed.gap - CAP * listed.size) / 2.0),
        veil: px(listed.head.bottom - listed.top + 8.0),
        veil_width: px(shorter(beside(0.0))),
        sink_width: px(shorter(beside(listed.scale.height))),
        head: head(&listed.head, acts),
        days: model(&listed.days),
        has_more: listed.more.is_some(),
        more: listed
            .more
            .as_ref()
            .map(|more| press(more, acts))
            .unwrap_or_default(),
        nothing: model(&listed.nothing),
        has_nothing_act: listed.nothing_act.is_some(),
        nothing_act: listed
            .nothing_act
            .as_ref()
            .map(|act| press(act, acts))
            .unwrap_or_default(),
        cut: listed
            .cut
            .as_ref()
            .map(|line| cut(line, false))
            .unwrap_or_default(),
    }
}

/// The light around a picture, and what is left of it around one that has none.
const LIGHT: f32 = 0.42;
const NO_LIGHT: f32 = 0.1;

pub(crate) fn shot<Act: Clone>(
    shot: &Shot<Act>,
    listed: &Listed<Act>,
    picture: Option<&Picture>,
    shelf: &mut Shelf,
    pixels: f64,
    acts: &mut Acts<Act>,
) -> ui::ShotView {
    let mut view = ui::ShotView {
        there: true,
        blade: shot
            .blade
            .as_ref()
            .map(|blade| cut(blade, true))
            .unwrap_or_default(),
        plate: plate(&shot.plate, false, acts),
        presses: ModelRc::new(VecModel::from(
            shot.presses
                .iter()
                .map(|one| press(one, acts))
                .collect::<Vec<_>>(),
        )),
        glow_strength: if shot.dark { NO_LIGHT } else { LIGHT },
        ..ui::ShotView::default()
    };
    let Some((picture, crop)) = picture.zip(shot.crop) else {
        return view;
    };
    let mut read = |name: &str| shelf.get(&picture.folder.join(name));
    if let Some(colours) = read("glow.jpg") {
        let painted = glow(
            &colours,
            Glow {
                around: shot.panel,
                reach: 0.7 * reach(&listed.scale),
            },
        );
        view.glow_x = px(painted.rect.x);
        view.glow_y = px(painted.rect.y);
        view.glow_width = px(painted.rect.width);
        view.glow_height = px(painted.rect.height);
        view.glow = Image::from_rgba8_premultiplied(painted.pixels);
    }
    let lit = if shot.dark { None } else { read("lit.jpg") };
    let night = if shot.dark || shot.part.is_some() {
        read("night.jpg")
    } else {
        lit.clone()
    };
    if let Some(night) = night {
        let painted = panel(
            Copies {
                night: &night,
                lit: lit.as_deref(),
            },
            &Panel {
                rect: shot.panel,
                cut_left: shot.cut_left,
                cut_right: shot.cut_right,
                crop,
                part: shot.part,
                strength: if shot.dark { 0.8 } else { 1.0 },
            },
            pixels,
        );
        view.has_picture = true;
        view.x = px(painted.rect.x);
        view.y = px(painted.rect.y);
        view.width = px(painted.rect.width);
        view.height = px(painted.rect.height);
        view.picture = Image::from_rgba8(painted.pixels);
    }
    view
}
