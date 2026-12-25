//! What the JavaScript of the design guide says about a page, and how far our page is from it.

pub mod lists;

use serde_json::{Value, json};
use trochlea_layout::{
    Area, Cut, Face, Focus, Half, Page, Picture, Shape, Shown, Side, Stand, State, Window,
};

/// One number or text that is not the same.
#[derive(Debug)]
pub struct Difference {
    pub place: String,
    /// How far two numbers are apart. Nothing for texts, and for what is only in one of the two.
    pub by: Option<f64>,
    pub ours: String,
    pub guides: String,
}

pub fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// The videos of a day, with the words that the guide gives them.
pub fn shapes(day: &Value, pictures: &Value) -> Vec<Shape> {
    let shape = |video: &Value| {
        let state = match video["state"].as_str() {
            Some("refused") => State::Refused,
            Some("browser") => State::Browser,
            _ => State::Plain,
        };
        let refused = state == State::Refused;
        let who = text(&video["channel"]);
        let why = match state {
            State::Refused => String::new(),
            State::Browser => "Opens in the browser".to_owned(),
            State::Plain if video["fresh"].as_bool() == Some(true) => {
                "Because you follow it".to_owned()
            }
            State::Plain => text(&video["why"]),
        };
        Shape {
            title: text(&video["title"]),
            who: if refused {
                format!("Nothing more from {who}")
            } else {
                who
            },
            why,
            act: if refused {
                "Undo".to_owned()
            } else {
                text(&video["length"])
            },
            refuse: (!refused).then(|| "Not for me".to_owned()),
            state,
            picture: picture(&pictures[text(&video["id"])]),
        }
    };
    list(day).iter().map(shape).collect()
}

pub fn picture(known: &Value) -> Picture {
    let area = |edges: &Value| Area {
        left: number(&edges[0]),
        top: number(&edges[1]),
        right: number(&edges[2]),
        bottom: number(&edges[3]),
    };
    let face = |face: &Value| {
        let [x, y, w, h] = [0, 1, 2, 3].map(|n| number(&face["box"][n]));
        Face {
            area: Area {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            eyes: number(&face["eye"]),
        }
    };
    Picture {
        size: (
            number(&known["size"][0]) as u32,
            number(&known["size"][1]) as u32,
        ),
        faces: list(&known["faces"]).iter().map(face).collect(),
        words: list(&known["words"]).iter().map(area).collect(),
        middle: (number(&known["detail"][0]), number(&known["detail"][1])),
        own: area(&known["own"]),
        matters: list(&known["matters"])
            .iter()
            .map(|value| number(value) as u8)
            .collect(),
    }
}

pub fn window(view: &Value) -> Window {
    let or_nothing = |value: &Value| value.as_f64().unwrap_or(0.0);
    Window {
        top: or_nothing(&view["top"]),
        bottom: or_nothing(&view["bottom"]),
        large: view["large"].as_f64().unwrap_or(1.0),
        notice: view["notice"].as_bool() == Some(true),
        ..Window::new(number(&view["w"]), number(&view["h"]))
    }
}

/// A picture in the words of the guide.
fn panel_of_the_guide(panel: &Shown) -> Value {
    let mut shown = json!({
        "row": panel.row, "x": panel.x, "y": panel.y, "w": panel.width, "h": panel.height,
        "sl": u8::from(panel.cut_left), "sr": u8::from(panel.cut_right), "on": panel.lit,
        "crop": { "W": panel.picture.width, "left": panel.picture.left, "top": panel.picture.top },
        "title": {
            "x": panel.title.x, "y": panel.title.y, "lines": panel.title.title.lines,
            "font": panel.title.title.font, "step": panel.title.title.step,
        },
    });
    if panel.picture.inside {
        shown["inside"] = Value::Bool(true);
    }
    shown
}

fn piece(cut: &Cut) -> Value {
    json!({ "top": cut.top, "end": cut.end, "x0": cut.x_top, "x1": cut.x_end })
}

/// Nothing says of a sleeping picture that it is not lit.
fn strip(mut asleep: Value) -> Value {
    for panel in asleep["panels"].as_array_mut().into_iter().flatten() {
        if let Some(panel) = panel.as_object_mut() {
            panel.remove("on");
        }
    }
    asleep
}

/// The words in the light, `by` px lower than they say.
pub fn words_of_the_guide(words: &Focus, by: f64) -> Value {
    let plate = &words.plate;
    let refuse = words.refuse.as_ref().map(|refuse| {
        json!({
            "x": refuse.x, "y": refuse.middle + by, "w": refuse.width, "size": refuse.size, "eye": refuse.eye,
        })
    });
    json!({
        "refused": words.refused,
        "title": {
            "lines": words.title, "size": words.title_size, "lead": words.title_lead,
            "x": words.title_at.0, "y": words.title_at.1 + by,
        },
        "facts": {
            "x": words.facts_at.0, "y": words.facts_at.1 + by, "size": words.facts_size, "font": words.facts_font,
            "who": words.who, "why": words.why, "beside": words.why_beside,
        },
        "plate": {
            "text": plate.text, "x": plate.x, "y": plate.y + by, "w": plate.width, "h": plate.height,
            "size": plate.size, "tri": plate.triangle,
            "poly": plate.outline.map(|(x, y)| (x, y + by)),
        },
        "no": refuse,
    })
}

/// A state in the words of the guide.
fn as_the_guide(stand: &Stand, tall: bool) -> Value {
    let mut state = json!({
        "lit": stand.lit, "side": stand.side, "row": stand.row, "length": stand.length,
        "dir": match stand.half { Half::Left => 1, Half::Right => -1, Half::Alone => 0 },
        "panels": stand.panels.iter().map(panel_of_the_guide).collect::<Vec<_>>(),
        "words": words_of_the_guide(&stand.words, 0.0),
        "zone": { "y": stand.zone.0, "h": stand.zone.1 - stand.zone.0 },
    });
    if tall {
        state["rows"] = json!(stand.rows);
        state["place"] = stand.place.as_ref().map_or(Value::Null, panel_of_the_guide);
        state["cut"] = json!({ "parts": stand.cut.iter().map(piece).collect::<Vec<_>>(), "light": stand.light });
    } else {
        state["wait"] = json!(stand.rows[stand.row]);
        state["cut"] = piece(&stand.cut[0]);
        state["cut"]["light"] = json!(stand.light);
    }
    state
}

/// Everything in `ours` that the guide has otherwise by `near` or more.
fn compare(place: &str, ours: &Value, guides: &Value, near: f64, found: &mut Vec<Difference>) {
    let mut differ = |by: Option<f64>| {
        found.push(Difference {
            place: place.to_owned(),
            by,
            ours: ours.to_string(),
            guides: guides.to_string(),
        });
    };
    match (ours, guides) {
        (Value::Number(_), Value::Number(_)) => {
            let by = (number(ours) - number(guides)).abs();
            if by >= near {
                differ(Some(by));
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (n, (a, b)) in a.iter().zip(b).enumerate() {
                compare(&format!("{place}.{n}"), a, b, near, found);
            }
        }
        (Value::Object(all), Value::Object(guides)) => {
            for (key, ours) in all {
                let theirs = guides.get(key).unwrap_or(&Value::Null);
                compare(&format!("{place}.{key}"), ours, theirs, near, found);
            }
        }
        _ if ours == guides => {}
        _ => differ(None),
    }
}

/// Where a page is not the guide's: at rest, and in every light.
pub fn differences(page: &Page, guides: &Value, near: f64) -> Vec<Difference> {
    let mut found = Vec::new();
    let tall = page.is_tall();
    compare(
        "rest",
        &as_the_guide(page.rest(), tall),
        &guides["rest"],
        near,
        &mut found,
    );
    let asleep = page.asleep();
    let ours = json!({
        "length": asleep.length,
        "panels": asleep.panels.iter().map(panel_of_the_guide).collect::<Vec<_>>(),
        "cut": { "parts": asleep.cut.iter().map(piece).collect::<Vec<_>>() },
    });
    compare("asleep", &strip(ours), &guides["asleep"], near, &mut found);
    for (i, both) in list(&guides["states"]).iter().enumerate() {
        for (side, name) in [(Side::Below, "below"), (Side::Above, "above")] {
            if tall && side == Side::Above {
                continue;
            }
            let ours = page
                .lit(i, side)
                .map_or(Value::Null, |stand| as_the_guide(stand, tall));
            compare(&format!("{i}.{name}"), &ours, &both[name], near, &mut found);
        }
    }
    found
}
