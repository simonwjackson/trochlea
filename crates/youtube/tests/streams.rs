//! What `stream` and `player` get from here: a turn in the queue, the visitor id, moments and captions.
#![allow(clippy::unwrap_used)]

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use jiff::Timestamp;
use trochlea_core::{Trouble, VideoId};
use trochlea_youtube::{
    Answer, CaptionTrack, Clock, HandClock, Moments, Net, NetTrouble, Recorded, Request, YouTube,
};

fn material() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/material")
}

fn start() -> Timestamp {
    "2026-12-24T11:00:00Z".parse().unwrap()
}

/// Gives every address the same page, and writes down when it was asked.
#[derive(Clone)]
struct OnePage {
    page: &'static str,
    clock: Arc<HandClock>,
    asked: Arc<Mutex<Vec<i64>>>,
}

impl Net for OnePage {
    fn send(&self, _: Request) -> Result<Answer, NetTrouble> {
        let at = self.clock.now().duration_since(start()).as_secs();
        self.asked.lock().unwrap().push(at);
        Ok(Answer {
            status: 200,
            headers: Vec::new(),
            body: self.page.as_bytes().to_vec(),
        })
    }
}

fn one_page(page: &'static str, folder: &Path) -> (OnePage, YouTube) {
    let net = OnePage {
        page,
        clock: Arc::new(HandClock::at(start())),
        asked: Arc::default(),
    };
    let youtube = YouTube::new(net.clone(), net.clock.clone(), &folder.join("visitor.json"));
    (net, youtube)
}

#[test]
fn a_lookup_of_another_program_takes_its_turn_in_the_one_queue() {
    let folder = tempfile::tempdir().unwrap();
    let (net, youtube) = one_page("[]", folder.path());
    let video = VideoId::new("inv0001cloc").unwrap();
    thread::scope(|scope| {
        let asking = youtube.turn_for_streams(&mut || {
            scope.spawn(|| youtube.parts_to_skip(&video));
            // Real time for the other thread to do wrong, and time of the clock for the lookup.
            thread::sleep(Duration::from_millis(200));
            assert!(
                net.asked.lock().unwrap().is_empty(),
                "nobody asks beside it"
            );
            net.clock.wait(Duration::from_secs(5));
        });
        asking.unwrap();
    });
    assert_eq!(*net.asked.lock().unwrap(), [7], "two seconds after it");
}

#[test]
fn a_page_gives_a_visitor_id_once_and_it_stays() {
    let folder = tempfile::tempdir().unwrap();
    let video = VideoId::new("inv0001cloc").unwrap();
    let (_, youtube) = one_page("{\"VISITOR_DATA\":\"first%3D%3D\"}", folder.path());
    assert_eq!(youtube.visitor(), None);
    let _ = youtube.video(&video);
    assert_eq!(youtube.visitor().as_deref(), Some("first%3D%3D"));
    let (_, youtube) = one_page("{\"VISITOR_DATA\":\"second\"}", folder.path());
    let _ = youtube.video(&video);
    assert_eq!(
        youtube.visitor().as_deref(),
        Some("first%3D%3D"),
        "also after a new start"
    );
}

fn recorded(folder: &Path) -> YouTube {
    YouTube::new(
        Recorded::open(&material()).unwrap(),
        Arc::new(HandClock::at(start())),
        &folder.join("visitor.json"),
    )
}

/// The number that is drawn at the foot of each picture of the material: seven squares, the largest bit first.
fn number_on(sheet: &image::GrayImage, (left, top, width, height): (u32, u32, u32, u32)) -> u32 {
    let square = width / 10;
    (0..7).fold(0, |number, bit| {
        let (x, y) = (
            left + square * (bit + 1) + square / 2,
            top + height - square / 2,
        );
        number * 2 + u32::from(sheet.get_pixel(x, y).0[0] > 128)
    })
}

#[test]
fn a_moment_shows_the_second_it_says() {
    let folder = tempfile::tempdir().unwrap();
    let youtube = recorded(folder.path());
    let description = "https://i.ytimg.com/sb/inv0001cloc/storyboard3_L$L/$N.jpg?sqp=invented|48#27#100#10#10#0#default#rs$invented0|79#45#121#10#10#5000#M$M#rs$invented1|159#90#121#5#5#5000#M$M#rs$invented2";
    let moments = Moments::read(description, 597).unwrap();
    for moment in moments.strip(10, 90) {
        let sheet = youtube.picture(&moment.sheet).unwrap();
        let sheet = image::load_from_memory(&sheet).unwrap().to_luma8();
        let area = moment.area(sheet.dimensions());
        assert_eq!((area.2, area.3), (160, 90));
        assert_eq!(number_on(&sheet, area), moment.at_ms / 5000);
    }
}

fn track(address: &str, by_machine: bool) -> CaptionTrack {
    CaptionTrack {
        language: "en".to_owned(),
        name: "English".to_owned(),
        by_machine,
        address: format!("https://www.youtube.com/api/timedtext?v=inv0001cloc&{address}"),
    }
}

#[test]
fn captions_by_hand_and_by_machine_become_lines() {
    let folder = tempfile::tempdir().unwrap();
    let youtube = recorded(folder.path());
    let by_hand = youtube.captions(&track("lang=en", false)).unwrap();
    assert_eq!(by_hand.len(), 3);
    assert_eq!((by_hand[1].from_ms, by_hand[1].to_ms), (3400, 6000));
    assert_eq!(
        by_hand[1].text,
        "Salt gets into everything.\nEven the spring."
    );
    let by_machine = youtube.captions(&track("lang=en&kind=asr", true)).unwrap();
    let lines: Vec<_> = by_machine
        .iter()
        .map(|line| (line.from_ms, line.to_ms, line.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (3400, 6400, "salt gets into everything"),
            (6400, 10600, "even the spring so we start")
        ],
        "one line at a time"
    );
}

#[test]
fn refused_captions_stop_only_captions() {
    let folder = tempfile::tempdir().unwrap();
    let youtube = recorded(folder.path());
    let refused = youtube.captions(&track("lang=de", false));
    assert!(matches!(refused, Err(Trouble::Refused { .. })));
    let video = VideoId::new("inv0001cloc").unwrap();
    assert!(youtube.parts_to_skip(&video).is_ok(), "the rest goes on");
}

#[test]
fn an_empty_answer_is_a_change_and_not_a_silent_video() {
    let folder = tempfile::tempdir().unwrap();
    let (_, youtube) = one_page("", folder.path());
    let empty = youtube.captions(&track("lang=en", false));
    assert!(matches!(empty, Err(Trouble::Changed { .. })), "{empty:?}");
}
