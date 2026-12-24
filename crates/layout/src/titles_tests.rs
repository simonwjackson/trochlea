#![allow(clippy::unwrap_used)]

use super::*;

#[test]
fn d64_the_name_of_the_show_goes_and_the_name_of_a_guest_stays() {
    assert_eq!(
        shorten("How a harbor clock keeps time | Harbor Clockworks"),
        "How a harbor clock keeps time"
    );
    assert_eq!(
        shorten("Ada Reed - What a cracked pot tells you (part 2)"),
        "Ada Reed - What a cracked pot tells you"
    );
    assert_eq!(shorten("One | Two"), "One | Two");
    assert_eq!(shorten("Firing 200 bowls"), "Firing 200 bowls");
}

#[test]
fn lines_are_balanced() {
    let letters = |text: &str| text.chars().count() as f64;
    let two = lines("a clock that keeps its time in salt air", 2, letters).unwrap();
    assert_eq!(two.lines, ["a clock that keeps", "its time in salt air"]);
    assert!((two.width - 20.0).abs() < 1e-9);
    assert_eq!(lines("one", 2, letters), None);
}

#[test]
fn a_title_loses_words_only_when_nothing_else_helps() {
    let title = |text: &str, width: f64, most| set(text, 14.0, width, most);
    let text = "Why did the clock stop? Nobody in the harbor knows";
    let whole = title(text, 400.0, 2);
    assert_eq!((whole.step, whole.lines.join(" ").as_str()), (0, text));
    let sentence = title(text, 90.0, 2);
    assert_eq!(
        (sentence.step, sentence.lines.join(" ").as_str()),
        (2, "Why did the clock stop?")
    );
    let cut = title("Unbelievably complicated clockworks", 60.0, 1);
    assert_eq!((cut.step, cut.lines.len()), (4, 1));
    assert!(cut.lines[0].ends_with('…') && measure(&cut.lines[0], 14.0, Font::Tight) <= 60.0);
}

#[test]
fn a_break_at_a_dash_says_the_same_as_the_dash() {
    let text = "Ada Reed - What a cracked pot tells you";
    assert_eq!(
        set(text, 14.0, 200.0, 2).lines,
        ["Ada Reed", "What a cracked pot tells you"]
    );
    assert_eq!(set(text, 14.0, 230.0, 2).lines, [text]);
}

#[test]
fn needs_and_the_drawn_title_agree() {
    let text = "How a harbor clock keeps time in salt air";
    let needs = needs(text, 14.0);
    for width in 60..300 {
        let width = f64::from(width);
        for lines in [1, 2] {
            let drawn = set(text, 14.0, width, lines);
            let expected = [0.0, 0.8, 3.5, 4.0, 14.0][usize::from(drawn.step)];
            assert!(
                (price(&needs, width, lines) - expected).abs() < 1e-9,
                "{width} {lines}"
            );
        }
    }
}
