//! The same pages for the drawing code of the design guide, so that both can be laid beside each other.

use serde_json::{Value, json};
use trochlea_screens::{
    list::{Content, Name, State},
    pages::{Act, Choices, Place, Shown, View},
    pieces::Mark,
    say::{Manner, Pair, Saying, Way},
};

use super::invented::still_of;

const fn mark(mark: Option<Mark>) -> Option<&'static str> {
    match mark {
        Some(Mark::Search) => Some("search"),
        Some(Mark::Away) => Some("away"),
        _ => None,
    }
}

const fn here(place: &Place) -> Option<&'static str> {
    match place {
        Place::New => Some("fresh"),
        Place::History => Some("history"),
        Place::Search => Some("search"),
        Place::Settings | Place::Followed | Place::Refused | Place::Import => Some("settings"),
        _ => None,
    }
}

fn without_nothing(value: Value) -> Value {
    match value {
        Value::Object(all) => Value::Object(
            all.into_iter()
                .filter(|(_, value)| !value.is_null())
                .map(|(name, value)| (name, without_nothing(value)))
                .collect(),
        ),
        Value::Array(all) => Value::Array(all.into_iter().map(without_nothing).collect()),
        other => other,
    }
}

fn saying(saying: &Saying<Act>, shown: &Shown) -> Value {
    let (name, door, list, find) = match &saying.manner {
        Manner::Door => (None, true, false, None),
        Manner::Page { name } => (Some(name), false, false, None),
        Manner::List { name, find } => (Some(name), false, true, find.as_ref()),
    };
    let way = |way: &Way<Act>| json!({ "text": way.text, "mark": mark(way.mark) });
    let pair = |pair: &Pair<Act>| {
        json!({
            "what": pair.what,
            "text": pair.text,
            "act": pair.act.as_ref().map(way),
            "word": pair.word.as_ref().map(way),
            "choices": pair.choices.as_ref().map(|all| all.all.iter().map(|(text, _)| text).collect::<Vec<_>>()),
            "on": pair.choices.as_ref().map(|all| all.on),
            "done": pair.done.then_some(true),
        })
    };
    json!({
        "name": name,
        "door": door,
        "big": door,
        "list": list.then_some(true),
        "find": find.map(|find| json!({ "hint": find.hint, "text": find.typed })),
        "rows": saying.pairs.iter().map(pair).collect::<Vec<_>>(),
        "here": here(&shown.place),
        "back": shown.back,
        "bare": shown.bare,
    })
}

fn list(content: &Content<Act>, lit: Option<usize>, shown: &Shown) -> Value {
    let rows: Vec<Value> = content
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let left = match item.state {
                State::Halfway(part) => Some(part),
                _ => None,
            };
            let after_half =
                i > 0 && left.is_none() && matches!(content.items[i - 1].state, State::Halfway(_));
            json!({
                "id": still_of(&item.title),
                "title": item.title,
                "by": item.by,
                "when": item.when,
                "length": item.play.text,
                "plate": left.map(|_| item.play.text.clone()),
                "left": left,
                "state": (item.state == State::Watched).then_some("watched"),
                "follows": item.follow.as_ref().map(|follow| follow.on),
                "act": item.away.as_ref().map(|away| away.text.clone()),
                "sure": item.away.as_ref().and_then(|away| away.sure.then_some(true)),
                "apart": after_half.then_some(true),
            })
        })
        .collect();
    let (name, field) = match &content.head.name {
        Name::Page(name) => (Some(name), None),
        Name::Field { typed, .. } => (None, Some(typed)),
    };
    let filters: Vec<Value> = content
        .head
        .filters
        .iter()
        .map(|filter| {
            json!({
                "choices": filter.choices.iter().map(|(text, _)| text).collect::<Vec<_>>(),
                "on": filter.on,
                "open": filter.is_open.then_some(true),
            })
        })
        .collect();
    json!({
        "head": {
            "name": name,
            "field": field,
            "follow": content.head.follow.as_ref().map(|follow| json!({ "on": follow.on })),
            "filters": (!filters.is_empty()).then_some(filters),
        },
        "rows": rows,
        "grouped": content.grouped,
        "more": content.more.is_some(),
        "lit": lit,
        "here": here(&shown.place),
        "none": content.nothing.as_ref().map(|none| json!({
            "what": none.what,
            "text": none.text,
            "act": none.act.as_ref().map(|(text, _)| text),
        })),
    })
}

/// Which part of `chosen.json` a page belongs to, and what it says there.
pub fn page(shown: &Shown) -> Option<(&'static str, Value)> {
    let (part, value) = match &shown.view {
        View::Saying(words) => ("words", saying(words, shown)),
        View::List { content, lit } => ("lists", list(content, *lit, shown)),
        View::Videos(choices) => ("first", first(choices, shown)),
        View::Watching(_) | View::Nothing => return None,
    };
    Some((part, without_nothing(value)))
}

/// The first page of endless mode is the only one here: the drawing code knows the others by their day.
fn first(choices: &Choices, shown: &Shown) -> Value {
    let page = &choices.pages[0];
    let video = |choice: &trochlea_screens::pages::Choice| {
        let refused = choice.shape.refuse.is_none();
        json!({
            "id": still_of(&choice.shape.title),
            "title": choice.shape.title,
            "channel": choice.shape.who,
            "out": refused.then_some(&choice.shape.who),
            "away": choice.whole_channel.then_some(true),
            "length": choice.shape.act,
            "why": choice.shape.why,
        })
    };
    let state = |choice: &trochlea_screens::pages::Choice| {
        if choice.shape.refuse.is_none() {
            Some("refused")
        } else if choice.mark == Some(Mark::Away) {
            Some("browser")
        } else {
            choice.watched.then_some("watched")
        }
    };
    let states: serde_json::Map<String, Value> = (page.iter().enumerate())
        .filter_map(|(i, choice)| Some(((i + 1).to_string(), json!(state(choice)?))))
        .collect();
    let notice = shown.notice.as_ref().map(|notice| {
        json!({
            "text": notice.text,
            "more": notice.more,
            "act": notice.act.as_ref().map(|(text, _)| text),
        })
    });
    json!({
        "videos": page.iter().map(video).collect::<Vec<_>>(),
        "count": page.len(),
        "states": states,
        "light": (choices.lit > 0).then_some(choices.lit + 1),
        "notice": notice,
        "back": shown.back.then_some(true),
        "offline": choices.offline.then_some(true),
    })
}
