//! Our pages of the invented day against those of the design guide's JavaScript, which `guide/day.json` keeps.

#[path = "guide/mod.rs"]
mod guide;

use guide::{Difference, differences, shapes, window};
use trochlea_layout::{Day, Window};

#[test]
fn every_page_of_the_invented_day_is_the_guides() {
    let known: serde_json::Value =
        serde_json::from_str(include_str!("guide/day.json")).expect("the file is JSON");
    let day = Day::new(shapes(&known["day"], &known["pictures"]));
    let sizes = known["sizes"].as_object().expect("a list of sizes");
    assert_eq!(sizes.len(), 9);
    for (size, guides) in sizes {
        let page = day.page(&window(&guides["view"])).expect("a page");
        // The file has two decimals.
        let found = differences(&page, guides, 0.02);
        let said = |one: &Difference| {
            format!(
                "{}: {} for {}, by {:?}",
                one.place, one.ours, one.guides, one.by
            )
        };
        assert_eq!(
            found.iter().map(said).collect::<Vec<_>>(),
            [""; 0],
            "{size}"
        );
    }
}

#[test]
fn a_page_of_another_window_is_not_the_guides() {
    let known: serde_json::Value =
        serde_json::from_str(include_str!("guide/day.json")).expect("the file is JSON");
    let guides = &known["sizes"]["1280x800"];
    let page = Day::new(shapes(&known["day"], &known["pictures"]))
        .page(&Window::new(1284.0, 800.0))
        .expect("a page");
    let found = differences(&page, guides, 0.5);
    assert!(found.iter().any(|one| one.place.starts_with("rest")));
    assert!(
        found
            .iter()
            .any(|one| one.place.starts_with("11.above.panels"))
    );
}
