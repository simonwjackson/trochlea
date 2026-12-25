//! A list, and the picture of the video in the light.

use slint::{Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;

use super::{Acts, cut, plate, press, px, run, words};
use crate::{
    layout::{CAP, reach},
    list::{Content, HeadAt, Item, Listed, Name, RowAt, Runs, Shot, State},
    messages::Picture,
    pieces::{Rect, Tone},
    stage, ui,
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
    // What sinks into the dark ends at the cut, as everything does there. Light may lie on the other side.
    let veil = listed.head.bottom - listed.top + 8.0;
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
        veil: px(veil),
        veil_width: px(beside(listed.top + veil)),
        sink_width: px(beside(listed.bottom)),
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

/// What Slint draws around a picture. The picture itself lies on the ground: see [`ground`].
pub(crate) fn shot<Act: Clone>(shot: &Shot<Act>, acts: &mut Acts<Act>) -> ui::ShotView {
    let Rect {
        x,
        y,
        width,
        height,
    } = shot.panel;
    ui::ShotView {
        there: true,
        x: px(x),
        y: px(y),
        width: px(width),
        height: px(height),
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
    }
}

pub(crate) fn ground<Act>(
    shot: &Shot<Act>,
    listed: &Listed<Act>,
    picture: Option<&Picture>,
) -> Option<stage::Shot> {
    let (picture, crop) = picture.zip(shot.crop)?;
    Some(stage::Shot {
        files: stage::Files::of(&picture.folder),
        panel: shot.panel,
        leans: (shot.cut_left, shot.cut_right),
        crop,
        high: {
            let (width, height) = picture.known.size;
            f64::from(height) / f64::from(width.max(1))
        },
        dark: shot.dark,
        part: shot.part,
        reach: 0.7 * reach(&listed.scale),
        rolls: (!listed.beside).then_some((listed.top, listed.bottom)),
    })
}
