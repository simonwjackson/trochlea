//! A page of words.

use slint::{Image, ModelRc, VecModel};

use super::{Acts, cut, plate, press, px, words};
use crate::{
    layout::reach,
    paint::{Door, door},
    say::{Pair, Said, Saying},
    ui,
};

pub(crate) fn say<Act: Clone>(
    saying: &Saying<Act>,
    said: &Said<Act>,
    acts: &mut Acts<Act>,
) -> ui::SayView {
    let spoken = |pair: &Pair<Act>| {
        let text = pair.text.as_deref().unwrap_or_default();
        format!("{}. {text}", pair.what).into()
    };
    let light = said.plate.as_ref().filter(|_| said.door).map(|plate| {
        door(Door {
            cut: said.cut,
            width: said.scale.width,
            reach: 1.1 * reach(&said.scale),
            middle: plate.rect.y + plate.rect.height / 2.0,
        })
    });
    ui::SayView {
        top: px(said.scale.top),
        height: px(said.height),
        length: px(said.length),
        door: light.is_some(),
        light: light.map_or_else(Image::default, |light| {
            Image::from_rgba8_premultiplied(light.pixels)
        }),
        cut: cut(&said.cut, false),
        lines: model_of(said.words.iter().flat_map(words).collect()),
        across: model_of(across(said, acts)),
        field: said
            .field
            .as_ref()
            .map_or_else(ui::FieldView::default, |field| ui::FieldView {
                there: true,
                hint: field.hint.as_str().into(),
                typed: field.typed.as_str().into(),
                x: px(field.x),
                middle: px(field.middle),
                width: px(field.width),
                size: px(field.size),
                mark_size: px(field.mark),
            }),
        spoken: model_of(saying.pairs.iter().map(spoken).collect()),
    }
}

fn model_of<View: Clone + 'static>(views: Vec<View>) -> ModelRc<View> {
    ModelRc::new(VecModel::from(views))
}

/// Everything that stands across the cut, in reading order.
fn across<Act: Clone>(said: &Said<Act>, acts: &mut Acts<Act>) -> Vec<ui::AcrossView> {
    let mut all: Vec<(f64, f64, ui::AcrossView)> = Vec::new();
    for word in &said.presses {
        all.push((
            word.middle,
            word.x,
            ui::AcrossView {
                kind: ui::Across::Word,
                word: press(word, acts),
                ..ui::AcrossView::default()
            },
        ));
    }
    for cell in &said.cells {
        let choice = ui::CellView {
            id: acts.number(&cell.act),
            text: cell.text.as_str().into(),
            label: cell.label.as_str().into(),
            x: px(cell.rect.x),
            y: px(cell.rect.y),
            width: px(cell.rect.width),
            height: px(cell.rect.height),
            size: px(cell.size),
            on: cell.on,
        };
        all.push((
            cell.rect.y + cell.rect.height / 2.0,
            cell.rect.x,
            ui::AcrossView {
                kind: ui::Across::Choice,
                choice,
                ..ui::AcrossView::default()
            },
        ));
    }
    if let Some(one) = &said.plate {
        all.push((
            one.rect.y + one.rect.height / 2.0,
            one.rect.x,
            ui::AcrossView {
                kind: ui::Across::Plate,
                plate: plate(one, true, acts),
                ..ui::AcrossView::default()
            },
        ));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    all.into_iter().map(|(.., view)| view).collect()
}
