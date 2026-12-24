//! The history as JSON.

use std::fmt;

use serde::{
    Deserializer as _,
    de::{SeqAccess, Visitor},
};
use serde_json::Value;

use super::{
    entry::{Entry, What, channel, names_ads},
    titles,
};

/// The entries of a file, and whether it broke off. Another JSON has none.
pub(super) fn read(bytes: &[u8]) -> (Vec<Entry>, bool) {
    let mut entries = Vec::new();
    let ended = serde_json::Deserializer::from_slice(bytes).deserialize_seq(Lines(&mut entries));
    let broken = ended.is_err() && !entries.is_empty();
    titles::cut_words_around(&mut entries);
    (entries, broken)
}

/// Reads one entry after the other, so that a file that breaks off still gives what it had.
struct Lines<'a>(&'a mut Vec<Entry>);

impl<'de> Visitor<'de> for Lines<'_> {
    type Value = ();

    fn expecting(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str("a list of activities")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<(), A::Error> {
        while let Some(line) = list.next_element::<Value>()? {
            self.0.extend(entry(&line));
        }
        Ok(())
    }
}

/// Reads a field as it comes. A missing, new or odd one is no reason to lose the entry.
fn entry(line: &Value) -> Option<Entry> {
    let text = |name: &str| line.get(name).and_then(Value::as_str);
    let address = text("titleUrl");
    // Google itself writes the address where a title is missing.
    let title = text("title").or(address)?;
    // Other lists of an export have titles too, but only activities have a time and products.
    if address.is_none() && line.get("products").or(line.get("header")).is_none() {
        return None;
    }
    let is_ad = (line.get("details").and_then(Value::as_array))
        .is_some_and(|details| details.iter().any(|detail| names_ads(&detail.to_string())));
    let by = line.get("subtitles").and_then(|by| by.get(0));
    let of_channel = |name: &str| by.and_then(|by| by.get(name)).and_then(Value::as_str);
    Some(Entry {
        what: What::of(address, is_ad),
        title: title.to_owned(),
        channel: of_channel("url")
            .and_then(|url| channel(url, of_channel("name").unwrap_or_default())),
        at: text("time").and_then(|time| time.parse().ok()),
    })
}
