//! The layout adds up the widths of letters. Slint also moves some pairs closer together. What fits in the layout must fit
//! on the screen.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{invented, paper::Hands};
use trochlea_screens::layout::{Font, measure};

slint::slint! {
    #[edition = "1.19"]
    import "../../layout/fonts/AsapPage-Text.ttf";
    import "../../layout/fonts/AsapPage-Strong.ttf";
    import "../../layout/fonts/AsapPageTight-Text.ttf";
    export component Ruler inherits Window {
        in property <string> words;
        in property <string> family;
        in property <int> weight;
        in property <length> size;
        out property <length> long: line.preferred-width;
        line := Text {
            text: root.words;
            font-family: root.family;
            font-weight: root.weight;
            font-size: root.size;
        }
    }
}

#[test]
fn no_title_is_wider_on_the_screen_than_in_the_layout() {
    const FONTS: [(Font, &str, i32); 3] = [
        (Font::Text, "Asap Page", 500),
        (Font::Strong, "Asap Page", 700),
        (Font::Tight, "Asap Page Tight", 500),
    ];
    let _hands = Hands::new();
    let ruler = Ruler::new().unwrap();
    let mut largest = (0.0f64, String::new());
    let mut wider = Vec::new();
    // The twelve titles of the invented day come first.
    for number in 0..24 {
        let title = invented::video(number).title;
        for (font, family, weight) in FONTS {
            for size in [13.5, 14.8, 18.0, 27.0] {
                ruler.set_words(title.as_str().into());
                ruler.set_family(family.into());
                ruler.set_weight(weight);
                ruler.set_size(size as f32);
                let (drawn, counted) = (f64::from(ruler.get_long()), measure(&title, size, font));
                let part = (counted - drawn) / counted;
                if number < 12 && part.abs() > largest.0 {
                    largest = (
                        part.abs(),
                        format!(
                            "{part:+.4} {font:?} {size}: “{title}”, {counted:.1} px counted, {drawn:.1} px drawn"
                        ),
                    );
                }
                // Slint gives whole pixels.
                if drawn > counted + 1.0 || part > 0.03 {
                    wider.push(format!(
                        "{font:?} {size}: “{title}”, {counted:.1} px counted, {drawn:.1} px drawn"
                    ));
                }
            }
        }
    }
    println!("the largest difference: {}", largest.1);
    assert!(wider.is_empty(), "{}", wider.join("\n"));
}
