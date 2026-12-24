//! The real way out, against a small server on this machine.
#![allow(clippy::unwrap_used)]

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
};

use trochlea_youtube::{Http, Method, Net, NetTrouble, Request};

/// Answers one request with these bytes, and gives back what was asked.
fn once(answer: &'static [u8]) -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/page", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let (mut asked, mut length) = (String::new(), 0);
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if let Some(size) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = size.trim().parse().unwrap();
            }
            if line == "\r\n" {
                break;
            }
            asked.push_str(&line);
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        stream.write_all(answer).unwrap();
        asked + &String::from_utf8(body).unwrap()
    });
    (address, server)
}

#[test]
fn a_bad_status_and_a_redirect_are_answers_that_nobody_follows() {
    let (address, server) =
        once(b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 4\r\n\r\nslow");
    let answer = Http::new().send(Request::get(address)).unwrap();
    assert_eq!((answer.status, answer.body.as_slice()), (429, &b"slow"[..]));
    server.join().unwrap();

    let (address, server) = once(b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/sorry/index\r\nContent-Length: 0\r\n\r\n");
    let answer = Http::new().send(Request::get(address)).unwrap();
    assert_eq!(
        (answer.status, answer.header("location")),
        (302, Some("http://127.0.0.1:1/sorry/index"))
    );
    server.join().unwrap();
}

#[test]
fn a_question_carries_its_body_and_headers() {
    let (address, server) = once(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
    let request = Request {
        method: Method::Post,
        url: address,
        headers: vec![("X-Goog-Visitor-Id", "invented".to_owned())],
        body: Some("{\"query\":\"clocks\"}".to_owned()),
    };
    Http::new().send(request).unwrap();
    let asked = server.join().unwrap();
    assert!(asked.starts_with("POST /page"), "{asked}");
    assert!(
        asked
            .to_ascii_lowercase()
            .contains("x-goog-visitor-id: invented"),
        "{asked}"
    );
    assert!(asked.ends_with("{\"query\":\"clocks\"}"), "{asked}");
}

#[test]
fn a_name_that_nobody_finds_is_no_network_and_a_closed_door_is_no_answer() {
    // This name never exists, with or without a network (RFC 6761).
    let nowhere = Http::new().send(Request::get("http://nobody.invalid/"));
    assert_eq!(nowhere.unwrap_err(), NetTrouble::Offline);
    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let refused = Http::new().send(Request::get(format!("http://{closed}/")));
    assert_eq!(refused.unwrap_err(), NetTrouble::NoAnswer);
}
