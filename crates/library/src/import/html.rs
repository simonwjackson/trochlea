//! The history as HTML, which is what Google gives when nobody asks for JSON.
//!
//! Its times are written in the language and the time zone of the account, without saying which.
//! They are not read. The order of the entries is: the latest comes first.

use super::entry::{Entry, What, channel, names_ads};

/// The entries of a page. Another page has none.
pub(super) fn read(page: &str) -> Vec<Entry> {
    // The first piece is what stands before the first entry.
    page.split("\"outer-cell").skip(1).map(entry).collect()
}

fn entry(cell: &str) -> Entry {
    // The part under the entry names the product, and Google Ads when it was an ad.
    let (content, below) = cell
        .split_once("mdl-typography--caption")
        .unwrap_or((cell, ""));
    let mut links = links(content);
    let video = links.next();
    let by = links.find_map(|(address, name)| channel(&address, &name));
    let address = video.as_ref().map(|(address, _)| address.as_str());
    Entry {
        what: What::of(address, names_ads(below)),
        title: video
            .as_ref()
            .map_or_else(String::new, |(_, text)| text.clone()),
        channel: by,
        at: None,
    }
}

/// The address and the text of each link.
fn links(html: &str) -> impl Iterator<Item = (String, String)> + '_ {
    html.split("<a ").skip(1).filter_map(|link| {
        let (inside, rest) = link.split_once('>')?;
        let (_, address) = inside.split_once("href=")?;
        let quote = address.chars().next()?;
        let address = address[quote.len_utf8()..].split(quote).next()?;
        let text = rest.split("</a").next()?;
        Some((plain(address), plain(text).trim().to_owned()))
    })
}

/// Text without tags, and with its characters as they are meant.
fn plain(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find(['<', '&']) {
        text.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = if rest.starts_with('<') {
            rest.find('>')
        } else {
            // The longest name that Google writes is far shorter than this.
            rest.char_indices()
                .take(12)
                .find_map(|(at, letter)| (letter == ';').then_some(at))
        };
        let Some(end) = end else {
            text.push_str(&rest[..1]);
            rest = &rest[1..];
            continue;
        };
        if rest.starts_with('&') {
            match character(&rest[1..end]) {
                Some(letter) => text.push(letter),
                None => text.push_str(&rest[..=end]),
            }
        }
        rest = &rest[end + 1..];
    }
    text.push_str(rest);
    text
}

/// The character that stands between `&` and `;`.
fn character(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        return code.ok().and_then(char::from_u32);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" | "emsp" | "ensp" => ' ',
        _ => return None,
    })
}
