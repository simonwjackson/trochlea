//! The followed channels: a CSV with id, address and name, and headings in any language.

use trochlea_core::Channel;

use super::entry::channel;

/// The channels in a file, or none when it is another CSV.
///
/// The address must hold the same id. An export also has a list of his own channels, which
/// begins with an id too, and he does not follow himself.
pub(super) fn read(bytes: &[u8]) -> Vec<Channel> {
    csv::ReaderBuilder::new()
        .flexible(true)
        .has_headers(false)
        .from_reader(bytes)
        .into_byte_records()
        .filter_map(|line| {
            let line = line.ok()?;
            let text = |column| Some(String::from_utf8_lossy(line.get(column)?).into_owned());
            let found = channel(&text(1)?, &text(2).unwrap_or_default())?;
            (found.id.as_str() == text(0)?.trim()).then_some(found)
        })
        .collect()
}
