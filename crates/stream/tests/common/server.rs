//! A stream server on this computer that does on purpose what YouTube's servers do now and then.
#![allow(dead_code, clippy::unwrap_used)] // Not every test needs all of it.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    thread,
    time::Duration,
};

/// What the server does to those who ask. Everything can change while somebody reads.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    /// Answers with this status when the address holds none of the `good` signatures (`sig=...`).
    pub refuses_with: Option<u16>,
    pub good: BTreeSet<String>,
    /// Refuses everything of this file from this byte on with 403, as some addresses of YouTube do.
    pub ends_after: Option<(&'static str, u64)>,
    /// Breaks the connection in the middle of an answer, this many times.
    pub breaks: u32,
    /// Answers with this status, this many times.
    pub fails: Option<(u16, u32)>,
    /// Takes the connection and says nothing: what a phone in a tunnel sees.
    pub silent: bool,
    /// Says nothing to those who ask for this file from this byte on.
    pub silent_after: Option<(&'static str, u64)>,
    /// Bytes in a second.
    pub speed: Option<u64>,
    /// Gives another place of the file than the one that was asked for, this many times.
    pub wrong_place: u32,
    /// Sends the whole file and not the piece, this many times.
    pub whole_file: u32,
    /// Sends a page in place of the piece, this many times.
    pub page: u32,
}

/// One request, as the server saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub path: String,
    pub from: u64,
    pub to: Option<u64>,
    pub agent: Option<String>,
    pub status: u16,
}

#[derive(Default)]
struct State {
    files: BTreeMap<String, Arc<Vec<u8>>>,
    rules: Rules,
    asked: Vec<Asked>,
}

/// `http://127.0.0.1:PORT/NAME?sig=good` gives a file, and `/moved/NAME?...` leads there.
pub struct Server {
    port: u16,
    state: Arc<Mutex<State>>,
    over: Arc<AtomicBool>,
}

impl Server {
    pub fn new(files: impl IntoIterator<Item = (&'static str, Vec<u8>)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let files = files
            .into_iter()
            .map(|(name, bytes)| (name.to_owned(), Arc::new(bytes)))
            .collect();
        let state = Arc::new(Mutex::new(State {
            files,
            ..State::default()
        }));
        let over = Arc::new(AtomicBool::new(false));
        let (shared, ended) = (state.clone(), over.clone());
        thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                if ended.load(SeqCst) {
                    return;
                }
                let (shared, ended) = (shared.clone(), ended.clone());
                thread::spawn(move || serve(connection, &shared, &ended));
            }
        });
        Self { port, state, over }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    pub fn address(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}/{path}", self.port)
    }

    pub fn change(&self, change: impl FnOnce(&mut Rules)) {
        change(&mut self.state().rules);
    }

    pub fn replace(&self, name: &str, bytes: Vec<u8>) {
        self.state().files.insert(name.to_owned(), Arc::new(bytes));
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.state().asked.clone()
    }

    pub fn forget_asked(&self) {
        self.state().asked.clear();
    }

    /// Bytes that were asked for with success.
    pub fn given(&self) -> u64 {
        let state = self.state();
        let good = state.asked.iter().filter(|asked| asked.status == 206);
        good.filter_map(|asked| Some(asked.to? + 1 - asked.from))
            .sum()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
        // Wakes the thread that waits for the next connection.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

/// The path and the headers of one request. `None` when the other side is gone.
fn request(connection: &mut TcpStream) -> Option<(String, BTreeMap<String, String>)> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if connection.read(&mut byte).ok()? == 0 {
            return None;
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).ok()?;
    let mut lines = head.lines();
    let path = lines.next()?.split(' ').nth(1)?.trim_start_matches('/');
    let headers = lines
        .filter_map(|line| line.split_once(": "))
        .map(|(name, value)| (name.to_lowercase(), value.to_owned()))
        .collect();
    Some((path.to_owned(), headers))
}

/// Takes one from a counter, if there is one.
fn once(counter: &mut u32) -> bool {
    let any = *counter > 0;
    *counter = counter.saturating_sub(1);
    any
}

fn serve(mut connection: TcpStream, state: &Mutex<State>, over: &AtomicBool) {
    let _ = connection.set_nodelay(true);
    while let Some((path, headers)) = request(&mut connection) {
        let range = headers
            .get("range")
            .and_then(|range| range.strip_prefix("bytes=")?.split_once('-'))
            .map(|(from, to)| (from.parse().unwrap_or(0), to.parse().ok()));
        let (from, to) = range.unwrap_or((0, None));
        let is_silent = || {
            let rules = &state.lock().unwrap().rules;
            let after = rules.silent_after;
            rules.silent || after.is_some_and(|(file, end)| path.starts_with(file) && from >= end)
        };
        while is_silent() {
            if over.load(SeqCst) {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        let mut held = state.lock().unwrap();
        let reply = decide(&mut held, &path, from, to);
        let (breaks, speed) = (
            reply.status == 206 && once(&mut held.rules.breaks),
            held.rules.speed,
        );
        held.asked.push(Asked {
            path,
            from,
            to,
            agent: headers.get("user-agent").cloned(),
            status: reply.status,
        });
        drop(held);
        if send(&mut connection, &reply, breaks, speed).is_none() {
            let _ = connection.shutdown(Shutdown::Both);
            return;
        }
    }
}

struct Reply {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
}

fn decide(state: &mut State, path: &str, from: u64, to: Option<u64>) -> Reply {
    let empty = |status, headers| Reply {
        status,
        headers,
        body: Vec::new(),
    };
    if let Some(rest) = path.strip_prefix("moved/") {
        return empty(302, vec![("Location", format!("/{rest}"))]);
    }
    let (name, questions) = path.split_once('?').unwrap_or((path, ""));
    let signature = questions
        .split('&')
        .find_map(|part| part.strip_prefix("sig="));
    let good = signature.is_some_and(|signature| state.rules.good.contains(signature));
    if let Some(status) = state.rules.refuses_with
        && !good
    {
        return empty(status, Vec::new());
    }
    if let Some((status, times)) = &mut state.rules.fails
        && once(times)
    {
        return empty(*status, Vec::new());
    }
    let Some(file) = state.files.get(name).cloned() else {
        return empty(404, Vec::new());
    };
    let ends = state.rules.ends_after;
    if ends.is_some_and(|(file, end)| file == name && from >= end) {
        return empty(403, Vec::new());
    }
    if once(&mut state.rules.page) {
        return Reply {
            status: 200,
            headers: vec![("Content-Type", "text/html".to_owned())],
            body: b"<html>Welcome to this hotel. Please accept our terms.</html>".to_vec(),
        };
    }
    if once(&mut state.rules.whole_file) {
        return Reply {
            status: 200,
            headers: Vec::new(),
            body: file.to_vec(),
        };
    }
    let size = file.len() as u64;
    let shift = if once(&mut state.rules.wrong_place) {
        1
    } else {
        0
    };
    let from = (from + shift).min(size - 1);
    let to = to.unwrap_or(size - 1).min(size - 1);
    Reply {
        status: 206,
        headers: vec![("Content-Range", format!("bytes {from}-{to}/{size}"))],
        body: file[usize::try_from(from).unwrap()..=usize::try_from(to).unwrap()].to_vec(),
    }
}

/// `None` when the connection ends here.
fn send(connection: &mut TcpStream, reply: &Reply, breaks: bool, speed: Option<u64>) -> Option<()> {
    let mut head = format!("HTTP/1.1 {} X\r\n", reply.status);
    for (name, value) in &reply.headers {
        head += &format!("{name}: {value}\r\n");
    }
    head += &format!("Content-Length: {}\r\n\r\n", reply.body.len());
    connection.write_all(head.as_bytes()).ok()?;
    if breaks {
        let half = &reply.body[..reply.body.len() / 2];
        let _ = connection.write_all(half);
        return None;
    }
    for piece in reply.body.chunks(16 << 10) {
        connection.write_all(piece).ok()?;
        if let Some(speed) = speed {
            let micros = piece.len() as u64 * 1_000_000 / speed;
            thread::sleep(Duration::from_micros(micros));
        }
    }
    Some(())
}
