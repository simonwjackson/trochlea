//! JSON puts words around every title: "Watched ..." or "... angesehen".
//!
//! There are too many languages for a list of them. The words are what nearly all titles share.

use std::collections::{HashMap, HashSet};

use super::entry::{Entry, What};

/// From this many titles on, shared letters without a space are words too, as in Japanese.
const MANY: usize = 20;

/// Cuts the words that nearly all titles of a file share.
///
/// Ads and songs have the same words around them, and the more titles are compared, the less
/// likely it is that all of them begin alike by chance.
pub(super) fn cut_words_around(entries: &mut [Entry]) {
    let titles: HashSet<&str> = entries
        .iter()
        .filter(|entry| matches!(entry.what, What::Video(_) | What::Ad | What::Music))
        .map(|entry| entry.title.as_str())
        .collect();
    if titles.len() < 2 {
        return;
    }
    let before = shared(titles.iter().map(|title| title.chars()), titles.len());
    let after = shared(titles.iter().map(|title| title.chars().rev()), titles.len());
    let after: String = after.chars().rev().collect();
    for entry in entries {
        let title = entry.title.strip_prefix(&before).unwrap_or(&entry.title);
        let title = title.strip_suffix(&after).unwrap_or(title).trim();
        if !title.is_empty() {
            entry.title = title.to_owned();
        }
    }
}

/// The letters with which at least nine of ten texts begin, up to the last space in them.
fn shared<Letters: Iterator<Item = char>>(
    texts: impl Iterator<Item = Letters>,
    count: usize,
) -> String {
    let mut alive: Vec<Letters> = texts.collect();
    let mut shared = String::new();
    loop {
        let next: Vec<Option<char>> = alive.iter_mut().map(Iterator::next).collect();
        let mut counts: HashMap<char, usize> = HashMap::new();
        for letter in next.iter().flatten() {
            *counts.entry(*letter).or_default() += 1;
        }
        let Some((letter, _)) = counts
            .into_iter()
            .find(|(_, found)| found * 10 >= count * 9)
        else {
            break;
        };
        shared.push(letter);
        let mut same = next.iter().map(|next| *next == Some(letter));
        alive.retain(|_| same.next().unwrap_or(false));
    }
    match shared.rfind(char::is_whitespace) {
        Some(space) => {
            let end = space + shared[space..].chars().next().map_or(0, char::len_utf8);
            shared.truncate(end);
            shared
        }
        None if count >= MANY => shared,
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use trochlea_core::VideoId;

    use super::*;

    fn cut(titles: &[&str]) -> Vec<String> {
        let mut entries: Vec<_> = titles
            .iter()
            .map(|title| Entry {
                what: VideoId::new("inv00000001").map_or(What::Other, What::Video),
                title: (*title).to_owned(),
                channel: None,
                at: None,
            })
            .collect();
        cut_words_around(&mut entries);
        entries.into_iter().map(|entry| entry.title).collect()
    }

    #[test]
    fn the_words_are_found_in_front_behind_and_around() {
        assert_eq!(
            cut(&["Watched Clocks", "Watched Kilns"]),
            ["Clocks", "Kilns"]
        );
        assert_eq!(
            cut(&["Clocks angesehen", "Kilns angesehen"]),
            ["Clocks", "Kilns"]
        );
        assert_eq!(
            cut(&["Vous avez regardé Lin", "Vous avez regardé Sel"]),
            ["Lin", "Sel"]
        );
        assert_eq!(
            cut(&["Saw « Lin » today", "Saw « Sel » today"]),
            ["Lin", "Sel"]
        );
    }

    #[test]
    fn titles_that_begin_alike_are_not_cut_inside_a_word() {
        assert_eq!(cut(&["Firing", "Fixing"]), ["Firing", "Fixing"]);
        assert_eq!(
            cut(&["Watched Firing", "Watched Fixing"]),
            ["Firing", "Fixing"]
        );
    }

    #[test]
    fn one_title_alone_and_equal_titles_stay_whole() {
        assert_eq!(cut(&["Watched Clocks"]), ["Watched Clocks"]);
        assert_eq!(
            cut(&["Watched Clocks", "Watched Clocks"]),
            ["Watched Clocks"; 2]
        );
    }

    #[test]
    fn a_language_without_spaces_needs_many_titles() {
        let letters: Vec<char> = "天地玄黄宇宙洪荒日月盈昃辰宿列張寒来暑往".chars().collect();
        let titles: Vec<_> = letters
            .iter()
            .map(|letter| format!("{letter}を視聴しました"))
            .collect();
        let titles: Vec<_> = titles.iter().map(String::as_str).collect();
        assert_eq!(cut(&titles)[0], "天");
        assert_eq!(cut(&titles[..3])[0], titles[0]);
    }

    #[test]
    fn a_few_lines_with_other_words_do_not_stop_it() {
        let mut titles: Vec<_> = ('a'..='z').map(|name| format!("Watched {name}")).collect();
        titles.push("Viewed something".to_owned());
        let titles: Vec<_> = titles.iter().map(String::as_str).collect();
        let cut = cut(&titles);
        assert_eq!(
            (cut[0].as_str(), cut[26].as_str()),
            ("a", "Viewed something")
        );
    }
}
