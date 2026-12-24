//! Lists as pictures against those of the design guide's JavaScript.

use serde_json::{Value, json};
use trochlea_layout::{Cut, List, Listed, Lit, Says, Shape, Shelf, Shown, Side, State};

use super::{
    Difference, compare, list, panel_of_the_guide, picture, text, window, words_of_the_guide,
};

/// The rows of a list, with the words that the guide gives them.
pub fn videos(given: &Value, pictures: &Value) -> Vec<Listed> {
    let video = |row: &Value| {
        let state = match row["state"].as_str() {
            Some("refused") => State::Refused,
            Some("browser") => State::Browser,
            _ => State::Plain,
        };
        let refused = state == State::Refused;
        let who = text(&row["channel"]);
        let out = row["out"]
            .as_str()
            .map_or_else(|| format!("Nothing more from {who}"), str::to_owned);
        Listed {
            shape: Shape {
                title: text(&row["title"]),
                who: if refused { out } else { who },
                why: match state {
                    State::Refused => String::new(),
                    State::Browser => "Opens in the browser".to_owned(),
                    State::Plain => text(&row["why"]),
                },
                act: if refused {
                    "Undo".to_owned()
                } else {
                    text(&row["length"])
                },
                refuse: (!refused).then(|| text(&row["no"])),
                state,
                picture: picture(&pictures[text(&row["id"])]),
            },
            says: Says {
                day: text(&row["day"]),
                who: text(&row["under"]),
                age: text(&row["age"]),
            },
        }
    };
    list(given).iter().map(video).collect()
}

/// A picture, `by` px lower than its sheet says and `row` rows farther down.
fn lowered(panel: &Shown, by: f64, row: usize) -> Value {
    let mut panel = panel.clone();
    panel.row += row;
    panel.y += by;
    panel.title.y += by;
    let mut shown = panel_of_the_guide(&panel);
    let under = panel.title.under.as_ref();
    shown["title"]["quiet"] = under.map_or(
        Value::Null,
        |under| json!({ "day": under.day, "text": under.text }),
    );
    shown
}

/// The whole list with the light on a video, in the words of the guide.
fn as_the_guide(shelf: &Shelf, lit: &Lit) -> Value {
    let tops = shelf.tops(Some(lit));
    let (mut panels, mut rows, mut parts, mut row) = (Vec::new(), Vec::new(), Vec::new(), 0);
    let mut light = Value::Null;
    let mut put = |cut: &Cut, by: f64| {
        parts.push(
            json!({ "top": cut.top + by, "end": cut.end + by, "x0": cut.x_top, "x1": cut.x_end }),
        );
    };
    for (n, (sheet, by)) in shelf.sheets().iter().zip(&tops).enumerate() {
        let (asleep, stand) = (sheet.asleep(), &lit.stand);
        let mine = lit.sheet == n;
        let (here, begins) = if mine {
            (&stand.panels, &stand.rows)
        } else {
            (&asleep.panels, &asleep.rows)
        };
        panels.extend(here.iter().map(|panel| lowered(panel, *by, row)));
        rows.extend(begins.iter().map(|y| y + by));
        if mine {
            light = stand
                .light
                .map_or(Value::Null, |(top, end)| json!([top + by, end + by]));
            stand.cut.iter().for_each(|cut| put(cut, *by));
        } else if shelf.is_tall() {
            // The guide gives every row its piece of the one line.
            let whole = asleep.cut[0];
            let at = |y: f64| {
                whole.x_top
                    + (whole.x_end - whole.x_top) * (y - whole.top) / (whole.end - whole.top)
            };
            let ends = begins.iter().skip(1).copied().chain([asleep.length]);
            for (top, end) in begins.iter().copied().zip(ends) {
                let piece = Cut {
                    top,
                    end,
                    x_top: at(top),
                    x_end: at(end),
                };
                put(&piece, *by);
            }
        } else {
            asleep.cut.iter().for_each(|cut| put(cut, *by));
        }
        row += begins.len();
    }
    let by = tops[lit.sheet];
    let mut state = json!({
        "length": shelf.length(Some(lit)),
        "words": words_of_the_guide(&lit.stand.words, by),
        "zone": { "y": lit.stand.zone.0 + by, "h": lit.stand.zone.1 - lit.stand.zone.0 },
        "cut": { "parts": parts, "light": light },
        "panels": panels,
    });
    if shelf.is_tall() {
        // On a wide window the guide's rows are those without light.
        state["rows"] = json!(rows);
    }
    state
}

/// Where a list is not the guide's.
pub fn differences(guides: &Value, pictures: &Value, near: f64) -> Vec<Difference> {
    let mut found = Vec::new();
    let mut all = List::default();
    let more = guides["more"].as_bool() == Some(true);
    // As they come: twenty at a time.
    let mut shelf: Option<Shelf> = None;
    let videos = videos(&guides["given"], pictures);
    for load in videos.chunks(20) {
        all.add(load.to_vec());
        shelf = Some(all.shelf(&window(&guides["view"]), more, shelf));
    }
    let Some(mut shelf) = shelf else {
        return found;
    };
    let sheets: Vec<usize> = shelf
        .sheets()
        .iter()
        .map(|sheet| sheet.videos().start)
        .collect();
    let ours = json!({ "tall": shelf.is_tall(), "shown": shelf.shown(), "sheets": sheets });
    compare("list", &ours, guides, near, &mut found);
    for light in list(&guides["lights"]) {
        let i = light["lit"].as_u64().unwrap_or(0) as usize;
        let side = if light["side"] == "above" {
            Side::Above
        } else {
            Side::Below
        };
        let lit = all.light(&mut shelf, i, side);
        let ours = lit.map_or(Value::Null, |lit| as_the_guide(&shelf, &lit));
        compare(&format!("{i}.{side:?}"), &ours, light, near, &mut found);
    }
    found
}
