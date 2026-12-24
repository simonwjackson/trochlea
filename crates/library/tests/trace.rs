//! D31: what he deletes is gone, from every file and from the parts of a file that nobody uses.

#![allow(clippy::unwrap_used)]

mod common;

use std::{collections::HashSet, fs, path::Path};

use common::{at, channel, id, quiet, tempdir, video};
use trochlea_core::{Channel, ChannelId, Trouble, Video, VideoId};

/// Numbers that look like chance and are the same in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u32) -> u32 {
        // Numbers by Steele, Lea and Flood: "splitmix64".
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        u32::try_from((mixed ^ (mixed >> 31)) % u64::from(sides)).unwrap()
    }

    fn word(&mut self, length: usize) -> String {
        let letters: Vec<char> = ('a'..='z').chain('A'..='Z').chain('0'..='9').collect();
        let sides = u32::try_from(letters.len()).unwrap();
        (0..length)
            .map(|_| letters[self.roll(sides) as usize])
            .collect()
    }
}

/// A video whose every text appears nowhere else.
fn unlike_any_other(dice: &mut Dice) -> Video {
    let length = 8 + dice.roll(90) as usize;
    Video {
        id: VideoId::new(dice.word(11)).unwrap(),
        title: dice.word(length),
        channel: Channel {
            id: ChannelId::new(format!("UC{}", dice.word(22))).unwrap(),
            name: dice.word(14),
        },
        ..video(0)
    }
}

/// Every run of six letters of a video that is still in a file of the folder.
fn traces(folder: &Path, video: &Video) -> Vec<String> {
    let texts = [
        video.id.as_str(),
        &video.title,
        video.channel.id.as_str(),
        &video.channel.name,
    ];
    let parts: HashSet<&[u8]> = texts
        .iter()
        .flat_map(|text| text.as_bytes().windows(6))
        .collect();
    let mut found = Vec::new();
    for file in fs::read_dir(folder).unwrap() {
        let file = file.unwrap();
        for part in fs::read(file.path()).unwrap().windows(6) {
            if parts.contains(part) {
                found.push(format!(
                    "{:?}: {}",
                    file.file_name(),
                    String::from_utf8_lossy(part)
                ));
            }
        }
    }
    found
}

#[test]
fn d31_a_deleted_video_leaves_no_trace() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    let mut dice = Dice(31);
    let mut videos = Vec::new();
    for number in 0..600 {
        let video = unlike_any_other(&mut dice);
        library
            .played_to(&video, 100 + dice.roll(900), at(number))
            .unwrap();
        match dice.roll(4) {
            0 => drop(library.refuse_video(&video, at(number)).unwrap()),
            1 => drop(library.swipe_away(&video.id).unwrap()),
            2 => library
                .do_not_skip(&video.id, 1, dice.roll(9000) + 2)
                .unwrap(),
            _ => {}
        }
        videos.push(video);
    }
    assert!(
        !traces(folder.path(), &videos[0]).is_empty(),
        "the search finds nothing at all"
    );
    for _ in 0..60 {
        let gone = videos.swap_remove(dice.roll(u32::try_from(videos.len()).unwrap()) as usize);
        library.forget(&gone.id).unwrap();
        assert_eq!(traces(folder.path(), &gone), [""; 0]);
        assert!(!library.is_watched(&gone.id).unwrap());
        assert_eq!(library.place(&gone.id).unwrap(), None);
        assert!(!library.is_swiped(&gone.id).unwrap());
        assert!(!library.is_refused(&gone.id, &gone.channel.id).unwrap());
        assert_eq!(library.kept_parts(&gone.id).unwrap(), []);
    }
    // The copies were not given up for it.
    drop(library);
    for name in ["library.db", "library-copy.db", "library-day.db"] {
        assert!(folder.path().join(name).exists(), "{name}");
    }
}

#[test]
fn d31_an_unfollowed_channel_and_an_undone_press_leave_no_trace() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    let mut dice = Dice(4);
    for number in 0..200 {
        library
            .follow(&unlike_any_other(&mut dice).channel, at(number))
            .unwrap();
    }
    let gone = unlike_any_other(&mut dice);
    let undo = library.follow(&gone.channel, at(1)).unwrap();
    library.undo(undo).unwrap();
    assert_eq!(traces(folder.path(), &gone), [""; 0]);

    library.follow(&gone.channel, at(1)).unwrap();
    library.unfollow(&gone.channel.id).unwrap();
    assert_eq!(traces(folder.path(), &gone), [""; 0]);

    let undo = library.refuse_video(&gone, at(2)).unwrap();
    library.undo(undo).unwrap();
    assert_eq!(traces(folder.path(), &gone), [""; 0]);
}

#[test]
fn d31_a_refusal_that_he_took_back_leaves_no_trace() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    let mut dice = Dice(32);
    for number in 0..200 {
        let other = unlike_any_other(&mut dice);
        library.refuse_video(&other, at(number)).unwrap();
        library.refuse_channel(&other.channel, at(number)).unwrap();
    }
    let gone = unlike_any_other(&mut dice);
    library.refuse_channel(&gone.channel, at(300)).unwrap();
    library.refuse_video(&gone, at(301)).unwrap();
    for _ in 0..2 {
        let newest = library.refused(0).unwrap().items.remove(0);
        library.take_back(&newest.refusal).unwrap();
    }
    assert_eq!(traces(folder.path(), &gone), [""; 0]);
}

#[test]
fn d31_a_deleted_video_can_be_picked_and_watched_again() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.played_to(&video(1), 900, at(1)).unwrap();
    library.forget(&id(1)).unwrap();
    library.forget(&id(1)).unwrap();
    assert!(!library.is_watched(&id(1)).unwrap());
    library.played_to(&video(1), 500, at(2)).unwrap();
    assert_eq!(library.place(&id(1)).unwrap(), Some(500));
}

/// The bytes of a file that belong to nothing: gaps in pages, and pages that are free.
///
/// The search above depends on what a test happened to delete. This looks at the whole file.
struct Unused<'a> {
    file: &'a [u8],
    size: usize,
    /// Which pages something points to.
    known: HashSet<usize>,
    /// Page and place of every leftover of a row.
    dirty: Vec<(usize, usize)>,
}

impl<'a> Unused<'a> {
    fn of(file: &'a [u8], roots: &[usize]) -> Self {
        let size = usize::from(u16::from_be_bytes([file[16], file[17]]));
        let mut unused = Self {
            file,
            size,
            known: HashSet::new(),
            dirty: Vec::new(),
        };
        unused.free_pages();
        for root in roots {
            unused.tree(*root);
        }
        unused
    }

    fn page(&self, number: usize) -> &'a [u8] {
        &self.file[(number - 1) * self.size..number * self.size]
    }

    /// Nothing of a row may be left between two places of a page.
    ///
    /// SQLite wipes rows and leaves numbers of its own: where a row stood, how large a gap was,
    /// which page was free. Their upper byte is 16 at most, because a page has 4096 bytes and
    /// these files have fewer than 4096 pages. So two bytes above 16 side by side come from a
    /// row, and every text is made of such pairs.
    fn must_be_empty(&mut self, number: usize, from: usize, to: usize) {
        let page = self.page(number);
        let left = (from + 1..to).filter(|at| page[at - 1] > 16 && page[*at] > 16);
        self.dirty.extend(left.map(|at| (number, at)));
    }

    fn free_pages(&mut self) {
        let long = |bytes: &[u8], at: usize| {
            u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
        };
        let mut trunk = long(self.file, 32);
        while trunk != 0 {
            let page = self.page(trunk);
            let leaves = long(page, 4);
            self.known.insert(trunk);
            self.must_be_empty(trunk, 8 + leaves * 4, self.size);
            for leaf in 0..leaves {
                let leaf = long(page, 8 + leaf * 4);
                self.known.insert(leaf);
                self.must_be_empty(leaf, 0, self.size);
            }
            trunk = long(page, 0);
        }
    }

    fn tree(&mut self, number: usize) {
        self.known.insert(number);
        let page = self.page(number);
        let short = |at: usize| usize::from(u16::from_be_bytes([page[at], page[at + 1]]));
        let long = |at: usize| u32::from_be_bytes(page[at..at + 4].try_into().unwrap()) as usize;
        let head = if number == 1 { 100 } else { 0 };
        let has_children = matches!(page[head], 2 | 5);
        let cells = short(head + 3);
        let list = head + if has_children { 12 } else { 8 };
        self.must_be_empty(number, list + cells * 2, short(head + 5));
        let mut gap = short(head + 1);
        while gap != 0 {
            self.must_be_empty(number, gap + 4, gap + short(gap + 2));
            gap = short(gap);
        }
        if has_children {
            for cell in 0..cells {
                self.tree(long(short(list + cell * 2)));
            }
            self.tree(long(head + 8));
        }
    }
}

fn dirty_bytes(folder: &Path, name: &str) -> Vec<(usize, usize)> {
    let path = folder.join(name);
    let file = rusqlite::Connection::open(&path).unwrap();
    let mut roots: Vec<usize> = file
        .prepare("SELECT rootpage FROM sqlite_schema WHERE rootpage > 0")
        .unwrap()
        .query_map([], |row| row.get::<_, u32>(0))
        .unwrap()
        .map(|root| root.unwrap() as usize)
        .collect();
    roots.push(1);
    drop(file);
    let bytes = fs::read(&path).unwrap();
    let unused = Unused::of(&bytes, &roots);
    assert!(
        unused.file.len() / unused.size < 4096,
        "the rule for leftovers ends here"
    );
    // Long texts get pages of their own, and this test has none.
    assert_eq!(
        unused.known.len(),
        bytes.len() / unused.size,
        "a page was not looked at"
    );
    unused.dirty
}

/// Rows move from page to page while a file grows and shrinks. An old place that was not wiped
/// would keep a row that is deleted later.
#[test]
fn d31_no_unused_byte_of_the_file_holds_anything() {
    let rounds = std::env::var("TROCHLEA_ROUNDS").map_or(1500, |rounds| rounds.parse().unwrap());
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    let mut dice = Dice(5);
    let mut videos: Vec<Video> = Vec::new();
    for round in 0..rounds {
        let known = u32::try_from(videos.len()).unwrap();
        // It grows for a while, then shrinks for a while.
        let shrinks = (round / 500) % 3 == 2;
        if known > 0 && dice.roll(10) < if shrinks { 9 } else { 2 } {
            let gone = videos.swap_remove(dice.roll(known) as usize);
            library.forget(&gone.id).unwrap();
        } else if known > 0 && dice.roll(3) == 0 {
            let again = &mut videos[dice.roll(known) as usize];
            let length = 4 + dice.roll(150) as usize;
            again.title = dice.word(length);
            library
                .played_to(again, 100 + dice.roll(900), at(round))
                .unwrap();
        } else {
            let new = unlike_any_other(&mut dice);
            library
                .played_to(&new, 100 + dice.roll(900), at(round))
                .unwrap();
            library.swipe_away(&new.id).unwrap();
            library.follow(&new.channel, at(round)).unwrap();
            videos.push(new);
        }
        if round % 100 == 99 {
            for name in ["library.db", "library-copy.db"] {
                assert_eq!(
                    dirty_bytes(folder.path(), name),
                    [],
                    "{name} after round {round}"
                );
            }
        }
    }
}

#[test]
fn d31_the_error_of_a_broken_file_names_no_video() {
    // A `why` is shown and logged. It may say which file and what is wrong, not what he watched.
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.follow(&channel(1), at(1)).unwrap();
    library.played_to(&video(1), 900, at(1)).unwrap();
    drop(library);
    let file = rusqlite::Connection::open(folder.path().join("library.db")).unwrap();
    file.execute("UPDATE seen SET video = 'nonsense'", [])
        .unwrap();
    for name in ["library-copy.db", "library-day.db"] {
        fs::write(folder.path().join(name), "nothing").unwrap();
    }
    let opened = trochlea_library::Library::open(folder.path(), at(2)).map(drop);
    assert!(matches!(opened, Err(Trouble::Disk { .. })));
}
