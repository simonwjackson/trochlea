//! The reader against a server that does on purpose what YouTube's servers do now and then.
#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

use crate::server::Server;

use super::*;

const PIECE: u64 = 16 << 10;

const SMALL: Reading = Reading {
    piece: PIECE,
    lead: 60,
    ahead: 4,
    behind: 2,
    patience: Duration::from_millis(1500),
};

/// Half a megabyte in which every place looks different.
fn film() -> Vec<u8> {
    (0..131_072_u32)
        .flat_map(|n| n.wrapping_mul(2_654_435_761).to_le_bytes())
        .collect()
}

fn web(server: &Server, path: &str) -> Address {
    Address::Web {
        url: server.address(path),
        agent: Some("invented".to_owned()),
    }
}

fn never() -> Renew {
    Arc::new(|| panic!("nobody needs a fresh address here"))
}

fn open(address: &Address, renew: Renew) -> Arc<Reader> {
    Reader::open(address, None, SMALL, renew).unwrap()
}

/// Reads like a demuxer: from a place, in small steps, up to another place.
fn read(reader: &Reader, from: u64, to: u64) -> Vec<u8> {
    let mut all = Vec::new();
    while from + (all.len() as u64) < to {
        let at = from + all.len() as u64;
        let step = usize::try_from((to - at).min(5000)).unwrap();
        let Got::Bytes(bytes) = reader.read(at, step) else {
            panic!("interrupted at {at}")
        };
        assert!(!bytes.is_empty(), "nothing at {at}");
        all.extend(bytes);
    }
    all
}

fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let started = Instant::now();
    while !is_so() {
        assert!(started.elapsed() < Duration::from_secs(30), "never: {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn every_byte_comes_in_its_place_and_a_redirect_is_paid_once() {
    let film = film();
    let server = Server::new([("film", film.clone())]);
    let reader = open(&web(&server, "moved/film"), never());
    assert_eq!(read(&reader, 0, reader.length()), film);
    let moved = server
        .asked()
        .iter()
        .filter(|asked| asked.status == 302)
        .count();
    assert_eq!(moved, 1);
    assert!(
        server
            .asked()
            .iter()
            .all(|asked| asked.agent.as_deref() == Some("invented"))
    );
    assert_eq!(
        reader.read(reader.length(), 10),
        Got::Bytes(Vec::new()),
        "the end"
    );
}

#[test]
fn only_what_lies_ahead_is_fetched() {
    let film = film();
    let server = Server::new([("film", film.clone())]);
    let reader = open(&web(&server, "film"), never());
    read(&reader, 0, 10);
    until("four pieces ahead", || server.asked().len() == 1 + 5);
    thread::sleep(Duration::from_millis(100));
    assert_eq!(server.asked().len(), 6, "and no more");
    // A jump fetches the place it goes to, and nothing between.
    let place = 20 * PIECE + 77;
    assert_eq!(
        read(&reader, place, place + 100),
        film[usize::try_from(place).unwrap()..][..100]
    );
    assert!(
        server
            .asked()
            .iter()
            .all(|asked| asked.from <= 4 * PIECE || asked.from >= 20 * PIECE)
    );
}

#[test]
fn the_lead_is_counted_in_seconds_of_the_video() {
    let server = Server::new([("film", film())]);
    let open =
        |seconds| Reader::open(&web(&server, "film"), Some(seconds), SMALL, never()).unwrap();
    // 512 KiB in 600 s: a minute has 51 KiB, which are four pieces. In 3000 s it has less than one.
    assert_eq!((open(600).ahead, open(3000).ahead), (4, 2));
    assert_eq!(open(10).ahead, 4, "never more than the most");
}

#[test]
fn whatever_goes_wrong_on_the_way_the_bytes_are_right() {
    let film = film();
    let server = Server::new([("film", film.clone())]);
    let reader = open(&web(&server, "film"), never());
    server.change(|rules| {
        rules.breaks = 3;
        rules.fails = Some((503, 2));
        rules.wrong_place = 2;
        rules.whole_file = 1;
        rules.page = 1;
    });
    assert_eq!(read(&reader, 0, film.len() as u64), film);
    server.change(|rules| assert_eq!((rules.breaks, rules.wrong_place, rules.page), (0, 0, 0)));
}

#[test]
fn a_lost_connection_is_bridged_and_comes_back_by_itself() {
    let film = film();
    let server = Server::new([("film", film.clone())]);
    let reader = open(&web(&server, "film"), never());
    until("the lead", || server.asked().len() == 6);
    until("the lead is here", || reader.is_ready());
    server.change(|rules| rules.silent = true);
    let lead = 4 * PIECE;
    let ahead = read(&reader, 0, lead);
    assert_eq!(ahead, film[..ahead.len()], "what is in hand still plays");
    assert_eq!(reader.starved(), Duration::ZERO);
    thread::scope(|scope| {
        let waiting = scope.spawn(|| read(&reader, lead, lead + 3 * PIECE));
        until("it waits", || reader.starved() > Duration::from_millis(300));
        assert!(!reader.is_ready());
        // Longer than the patience, so that requests are given up and sent again.
        thread::sleep(Duration::from_secs(2));
        server.change(|rules| rules.silent = false);
        let came = waiting.join().unwrap();
        assert_eq!(came, film[usize::try_from(lead).unwrap()..][..came.len()]);
    });
    assert_eq!(reader.starved(), Duration::ZERO);
    assert_eq!(reader.trouble(), None);
}

#[test]
fn a_jump_wakes_a_read_that_waits() {
    let server = Server::new([("film", film())]);
    let reader = open(&web(&server, "film"), never());
    server.change(|rules| rules.silent = true);
    thread::scope(|scope| {
        let waiting = scope.spawn(|| reader.read(20 * PIECE, 100));
        until("it waits", || reader.starved() > Duration::ZERO);
        reader.interrupt();
        assert_eq!(waiting.join().unwrap(), Got::Interrupted);
    });
    assert_eq!(
        reader.read(0, 10),
        Got::Interrupted,
        "until the jump has landed"
    );
    assert_eq!(reader.starved(), Duration::ZERO);
    reader.go_on();
    server.change(|rules| rules.silent = false);
    assert!(matches!(reader.read(0, 10), Got::Bytes(_)));
}

/// A server that takes only `old` first and only `new` later, and counts the lookups.
fn with_signatures(film: &[u8]) -> (Server, Arc<AtomicU32>) {
    let server = Server::new([("film", film.to_vec())]);
    server.change(|rules| {
        rules.refuses_with = Some(403);
        rules.good.insert("old".to_owned());
    });
    (server, Arc::default())
}

fn only_new(server: &Server) {
    server.change(|rules| {
        rules.good.clear();
        rules.good.insert("new".to_owned());
    });
}

fn counted(count: &Arc<AtomicU32>, answer: Result<Address, Trouble>, takes: Duration) -> Renew {
    let count = count.clone();
    Arc::new(move || {
        count.fetch_add(1, SeqCst);
        thread::sleep(takes);
        answer.clone()
    })
}

#[test]
fn a_refused_address_is_replaced_once_and_the_film_goes_on_at_the_same_byte() {
    let film = film();
    let (server, lookups) = with_signatures(&film);
    let takes = Duration::from_millis(400);
    let renew = counted(&lookups, Ok(web(&server, "moved/film?sig=new")), takes);
    let reader = open(&web(&server, "film?sig=old"), renew);
    let half = film.len() as u64 / 2;
    let mut seen = read(&reader, 0, half);
    until("the lead is here", || reader.is_ready());
    only_new(&server);
    seen.extend(read(&reader, half, film.len() as u64));
    assert!(seen == film, "a byte is wrong");
    assert_eq!(lookups.load(SeqCst), 1, "one lookup for both threads");
    assert_eq!(reader.trouble(), None);
}

#[test]
fn what_is_in_hand_plays_while_a_fresh_address_is_on_its_way() {
    let film = film();
    let (server, lookups) = with_signatures(&film);
    let renew = counted(
        &lookups,
        Ok(web(&server, "film?sig=new")),
        Duration::from_secs(2),
    );
    let reader = open(&web(&server, "film?sig=old"), renew);
    until("the lead", || {
        server.asked().len() == 6 && reader.is_ready()
    });
    only_new(&server);
    read(&reader, 0, PIECE + 10); // now a further piece is asked for, and refused
    until("the lookup runs", || lookups.load(SeqCst) == 1);
    let started = Instant::now();
    assert_eq!(read(&reader, PIECE, 4 * PIECE), film[16 << 10..64 << 10]);
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "it did not wait for the lookup"
    );
}

#[test]
fn an_address_that_ended_before_the_start_is_replaced() {
    let film = film();
    let (server, lookups) = with_signatures(&film);
    let renew = counted(&lookups, Ok(web(&server, "film?sig=new")), Duration::ZERO);
    only_new(&server);
    let reader = open(&web(&server, "film?sig=old"), renew);
    assert_eq!(read(&reader, 0, 1000), film[..1000]);
    assert_eq!(lookups.load(SeqCst), 1);
}

#[test]
fn a_fresh_address_of_another_film_is_not_taken() {
    let film = film();
    let (server, lookups) = with_signatures(&film);
    let mut other = film.clone();
    other[100] ^= 1;
    server.replace("other", other);
    let renew = counted(&lookups, Ok(web(&server, "other?sig=new")), Duration::ZERO);
    let reader = open(&web(&server, "film?sig=old"), renew);
    until("the lead", || {
        server.asked().len() == 6 && reader.is_ready()
    });
    only_new(&server);
    read(&reader, 0, PIECE + 10);
    until("trouble", || reader.trouble().is_some());
    assert!(matches!(reader.trouble(), Some(Trouble::Changed { .. })));
    assert_eq!(
        read(&reader, PIECE, 2 * PIECE),
        film[16 << 10..32 << 10],
        "the old one plays on"
    );
}

#[test]
fn addresses_that_break_off_cost_one_lookup_and_not_one_after_another() {
    let film = film();
    let server = Server::new([("film", film)]);
    server.change(|rules| rules.ends_after = Some(("film", 6 * PIECE)));
    let lookups = Arc::default();
    let renew = counted(&lookups, Ok(web(&server, "film?again")), Duration::ZERO);
    let reader = open(&web(&server, "film"), renew);
    read(&reader, 0, 6 * PIECE);
    until("trouble", || reader.trouble().is_some());
    assert!(matches!(reader.trouble(), Some(Trouble::Changed { .. })));
    assert_eq!(lookups.load(SeqCst), 1);
}

#[test]
fn when_youtube_refuses_the_lookup_nobody_asks_again() {
    let film = film();
    let (server, lookups) = with_signatures(&film);
    let refused = Trouble::Refused {
        until: "2026-12-24T03:15:00Z".parse().unwrap(),
    };
    let renew = counted(&lookups, Err(refused.clone()), Duration::ZERO);
    let reader = open(&web(&server, "film?sig=old"), renew);
    until("the lead", || {
        server.asked().len() == 6 && reader.is_ready()
    });
    only_new(&server);
    read(&reader, 0, PIECE + 10);
    until("trouble", || reader.trouble().is_some());
    assert_eq!(reader.trouble(), Some(refused));
    let asked = server.asked().len();
    thread::sleep(Duration::from_millis(700));
    assert_eq!((lookups.load(SeqCst), server.asked().len()), (1, asked));
}

#[test]
fn a_server_that_never_answers_is_named_and_not_waited_for_for_ever() {
    let server = Server::new([("film", film())]);
    server.change(|rules| rules.fails = Some((503, 100)));
    let answer = Reader::open(&web(&server, "film"), None, SMALL, never());
    assert_eq!(answer.unwrap_err(), Trouble::NotAnswering);
}

#[test]
fn a_closed_reader_leaves_no_thread_behind() {
    let server = Server::new([("film", film())]);
    let reader = open(&web(&server, "film"), never());
    read(&reader, 0, 1000);
    reader.close();
    assert_eq!(reader.read(0, 10), Got::Interrupted);
    until("the threads are gone", || Arc::strong_count(&reader) == 1);
}

#[test]
fn a_file_on_the_disk_is_read_the_same_way() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("film");
    std::fs::write(&path, film()).unwrap();
    let reader = open(&Address::File(path), never());
    assert_eq!(read(&reader, 0, reader.length()), film());
    let missing = Reader::open(
        &Address::File("/nowhere".into()),
        None,
        SMALL,
        Arc::new(|| Err(Trouble::NotFound)),
    );
    assert_eq!(missing.unwrap_err(), Trouble::NotFound);
}
