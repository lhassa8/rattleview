//! What the shell does with servers, against one on this Mac: `CHECK=net cargo run --release -p gate`.
//!
//! An app's own checks answer for the server, so they never get to the code that asks a real one. This does:
//! an app whose every question goes to a small server in this process, which misbehaves in the ways that servers do.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use rattleview::{App, Event, Fetch, View, Window, column, fetch, post, text};
use rattleview_mac::checks;

const PLAIN: u32 = 1;
const MISSING: u32 = 2;
const BROKEN: u32 = 3;
const EMPTY: u32 = 4;
const BYTES: u32 = 5;
const MARK: u32 = 6;
const LARGE: u32 = 7;
const PIECES: u32 = 8;
const HANGUP: u32 = 9;
const SLOW: u32 = 10;
const ECHO: u32 = 11;
const HERE: u32 = 12;
const HERE_WITH_KEY: u32 = 13;
const AWAY: u32 = 14;
const AWAY_WITH_KEY: u32 = 15;
const AWAY_WITH_BODY: u32 = 16;
const OUT: u32 = 17;
const NOBODY: u32 = 18;
const NO_ADDRESS: u32 = 19;
const OTHER_SCHEME: u32 = 20;
const NOT_THIS_MAC: u32 = 21;
const BAD_NAME: u32 = 22;
const BAD_VALUE: u32 = 23;
const ALMOST_LARGE: u32 = 24;
/// How many of those get an answer: all but `SLOW`, which the app gives up.
const ANSWERS: usize = 23;

/// The most that the shell takes, in bytes.
const MOST: usize = 10_000_000;
const KEY: &str = "sesame";

/// The server's port, and one where nobody listens.
static PORTS: OnceLock<(u16, u16)> = OnceLock::new();
static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
static SEEN: Mutex<Vec<Seen>> = Mutex::new(Vec::new());

/// What the server was asked.
#[derive(Clone, Debug)]
struct Seen {
    path: String,
    key: String,
    body: String,
}

struct Net {
    answers: usize,
    /// Once the first answer is there, it no longer wants the slow one.
    gave_up: bool,
}

impl App for Net {
    fn window() -> Window {
        Window { title: "Net".to_string(), width: 300, height: 100 }
    }

    fn new() -> Net {
        Net { answers: 0, gave_up: false }
    }

    fn update(&mut self, event: Event) {
        if let Event::Fetched { id, .. } | Event::Failed { id, .. } = &event {
            self.gave_up |= *id == PLAIN;
            self.answers += 1;
            EVENTS.lock().unwrap().push(event);
        }
    }

    fn view(&self) -> View {
        column(vec![text(format!("{} of {ANSWERS} answers", self.answers))])
    }

    fn fetches(&self) -> Vec<Fetch> {
        let (port, closed) = *PORTS.get().expect("the server runs");
        let at = |path: &str| format!("http://127.0.0.1:{port}/{path}");
        let mut all = vec![
            fetch(PLAIN, &at("plain")),
            fetch(MISSING, &at("missing")),
            fetch(BROKEN, &at("broken")),
            fetch(EMPTY, &at("empty")),
            fetch(BYTES, &at("bytes")),
            fetch(MARK, &at("mark")),
            fetch(LARGE, &at("large")),
            fetch(ALMOST_LARGE, &at("almost-large")),
            fetch(PIECES, &at("pieces")),
            fetch(HANGUP, &at("hangup")),
            post(ECHO, &at("echo"), "naïve 漢字").with("X-Key", KEY).with("Content-Type", "text/plain"),
            fetch(HERE, &at("here")),
            fetch(HERE_WITH_KEY, &at("here-with-key")).with("X-Key", KEY),
            fetch(AWAY, &at("away")),
            fetch(AWAY_WITH_KEY, &at("away-with-key")).with("X-Key", KEY),
            post(AWAY_WITH_BODY, &at("away-with-body"), KEY),
            fetch(OUT, &at("out")),
            fetch(NOBODY, &format!("http://127.0.0.1:{closed}/")),
            fetch(NO_ADDRESS, ""),
            fetch(OTHER_SCHEME, "ftp://127.0.0.1/file"),
            fetch(NOT_THIS_MAC, "http://example.com/"),
            fetch(BAD_NAME, &at("never")).with("X Key", KEY),
            fetch(BAD_VALUE, &at("never")).with("X-Key", "a\r\nX-Other: b"),
        ];
        if !self.gave_up {
            all.push(fetch(SLOW, &at("slow")));
        }
        all
    }
}

/// An answer with these headers besides its length.
fn answer(stream: &mut TcpStream, status: u32, headers: &str, body: &[u8]) {
    let head = format!("HTTP/1.1 {status} It\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n", body.len());
    // The shell hangs up on some of these, which is what they are for.
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body)).and_then(|()| stream.flush());
}

fn serve(mut stream: TcpStream, port: u16) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.split_whitespace().nth(1)?.to_string();
    let (mut key, mut length) = (String::new(), 0usize);
    loop {
        line.clear();
        reader.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim_end().split_once(':') else { break };
        match name.to_lowercase().as_str() {
            "x-key" => key = value.trim().to_string(),
            "content-length" => length = value.trim().parse().ok()?,
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let body = String::from_utf8_lossy(&body).to_string();
    SEEN.lock().unwrap().push(Seen { path: path.clone(), key: key.clone(), body: body.clone() });

    // Another name for this Mac is another server, as far as a key goes.
    let elsewhere = |path: &str| format!("Location: http://localhost:{port}/{path}\r\n");
    match path.as_str() {
        "/plain" => answer(&mut stream, 200, "", b"hello"),
        "/missing" => answer(&mut stream, 404, "", b"no such page"),
        "/broken" => answer(&mut stream, 500, "", b"oops"),
        "/empty" => answer(&mut stream, 204, "", b""),
        "/bytes" => answer(&mut stream, 200, "", &[0xFF, 0xFE, 0x00, 0x41]),
        "/mark" => answer(&mut stream, 200, "", b"\xEF\xBB\xBF{\"a\":1}"),
        "/large" => answer(&mut stream, 200, "", &vec![b'a'; MOST + 1]),
        "/almost-large" => answer(&mut stream, 200, "", &vec![b'a'; MOST]),
        "/pieces" => {
            let _ = stream.write_all(b"HTTP/1.1 200 It\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n");
            // The second piece ends in the middle of a character.
            for piece in [&b"one "[..], b"two \xE6", b"\xBC\xA2 three"] {
                let _ = stream.write_all(format!("{:x}\r\n", piece.len()).as_bytes()).and_then(|()| stream.write_all(piece)).and_then(|()| stream.write_all(b"\r\n"));
                let _ = stream.flush();
                thread::sleep(Duration::from_millis(60));
            }
            let _ = stream.write_all(b"0\r\n\r\n");
        }
        "/hangup" => {}
        "/slow" => {
            thread::sleep(Duration::from_secs(2));
            answer(&mut stream, 200, "", b"late");
        }
        "/echo" => answer(&mut stream, 200, "", format!("{body}|{key}").as_bytes()),
        "/here" => answer(&mut stream, 302, "Location: /plain\r\n", b"moved"),
        "/here-with-key" => answer(&mut stream, 302, "Location: /key\r\n", b"moved"),
        "/key" => answer(&mut stream, 200, "", format!("the key is {key}").as_bytes()),
        "/away" => answer(&mut stream, 302, &elsewhere("open"), b"moved"),
        "/open" => answer(&mut stream, 200, "", b"open"),
        "/away-with-key" | "/away-with-body" => answer(&mut stream, 307, &elsewhere("secret"), b"moved"),
        "/out" => answer(&mut stream, 302, "Location: http://example.com/\r\n", b"moved"),
        _ => answer(&mut stream, 400, "", b"what?"),
    }
    Some(())
}

/// Starts the server, and gives its port.
fn listen() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port on this Mac");
    let port = listener.local_addr().expect("the port").port();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || serve(stream, port));
        }
    });
    port
}

fn event(id: u32) -> Option<Event> {
    EVENTS.lock().unwrap().iter().find(|event| matches!(event, Event::Fetched { id: its, .. } | Event::Failed { id: its, .. } if *its == id)).cloned()
}

pub fn run() -> ! {
    // A port that was free a moment ago, and that nobody listens on.
    let closed = TcpListener::bind("127.0.0.1:0").and_then(|listener| listener.local_addr()).expect("a port on this Mac").port();
    PORTS.set((listen(), closed)).expect("set once");
    checks::run::<Net>(|d| {
        let start = Instant::now();
        while EVENTS.lock().unwrap().len() < ANSWERS && start.elapsed() < Duration::from_secs(20) {
            d.settle(20);
        }
        // Long enough for the slow answer, had the shell still waited for it.
        d.settle(2500u64.saturating_sub(start.elapsed().as_millis() as u64));

        let fetched = |id: u32, status: u32, text: &str| event(id) == Some(Event::Fetched { id, status, text: text.to_string() });
        let failed = |id: u32, message: &str| event(id) == Some(Event::Failed { id, message: message.to_string() });
        let seen = |id: u32| {
            let short = |text: String| if text.len() > 80 { format!("{}… ({} bytes)", &text[..40], text.len()) } else { text };
            match event(id) {
                Some(Event::Fetched { status, text, .. }) => format!("{status} {:?}", short(text)),
                Some(Event::Failed { message, .. }) => format!("failed: {message}"),
                _ => "no answer".to_string(),
            }
        };
        let mut check = |name: &str, id: u32, pass: bool| d.check(name, pass, seen(id));
        check("an answer", PLAIN, fetched(PLAIN, 200, "hello"));
        check("a page that isn't there", MISSING, fetched(MISSING, 404, "no such page"));
        check("a server's own trouble", BROKEN, fetched(BROKEN, 500, "oops"));
        check("an answer with nothing in it", EMPTY, fetched(EMPTY, 204, ""));
        check("data that isn't text", BYTES, failed(BYTES, "The answer isn\u{2019}t text."));
        check("a byte order mark is no part of the text", MARK, fetched(MARK, 200, "{\"a\":1}"));
        check("an answer that is too large", LARGE, failed(LARGE, "The answer is too large."));
        check("the largest answer there can be", ALMOST_LARGE, matches!(event(ALMOST_LARGE), Some(Event::Fetched { status: 200, text, .. }) if text.len() == MOST));
        check("an answer in pieces", PIECES, fetched(PIECES, 200, "one two 漢 three"));
        check("a server that hangs up", HANGUP, matches!(event(HANGUP), Some(Event::Failed { message, .. }) if !message.is_empty()));
        check("an answer that the app no longer waits for", SLOW, event(SLOW).is_none());
        check("a text and headers are sent", ECHO, fetched(ECHO, 200, &format!("naïve 漢字|{KEY}")));
        check("a redirect on the same server", HERE, fetched(HERE, 200, "hello"));
        check("the same server still gets the key", HERE_WITH_KEY, fetched(HERE_WITH_KEY, 200, &format!("the key is {KEY}")));
        check("a redirect to another server, with no key", AWAY, fetched(AWAY, 200, "open"));
        check("a key doesn't follow to another server", AWAY_WITH_KEY, fetched(AWAY_WITH_KEY, 307, "moved"));
        check("a text doesn't follow to another server", AWAY_WITH_BODY, fetched(AWAY_WITH_BODY, 307, "moved"));
        check("a redirect to an address that isn't allowed", OUT, fetched(OUT, 302, "moved"));
        check("nobody listens", NOBODY, matches!(event(NOBODY), Some(Event::Failed { message, .. }) if !message.is_empty()));
        check("no address", NO_ADDRESS, failed(NO_ADDRESS, "The address is empty."));
        check("not the web", OTHER_SCHEME, failed(OTHER_SCHEME, "An address has to start with https://, and this doesn\u{2019}t: ftp://127.0.0.1/file"));
        check("another computer without https", NOT_THIS_MAC, failed(NOT_THIS_MAC, "An address has to start with https://, and this doesn\u{2019}t: http://example.com/"));
        check("a header's name with a space", BAD_NAME, failed(BAD_NAME, "This can\u{2019}t be a header: X Key"));
        check("a header's value with a line's end", BAD_VALUE, failed(BAD_VALUE, "This can\u{2019}t be a header: X-Key"));

        let all = SEEN.lock().unwrap().clone();
        let times = |path: &str| all.iter().filter(|it| it.path == path).count();
        let told: Vec<&Seen> = all.iter().filter(|it| it.path == "/secret" || (it.path != "/echo" && it.path != "/key" && !it.path.starts_with("/away-with") && !it.path.starts_with("/here-with") && (it.key == KEY || it.body.contains(KEY)))).collect();
        d.check("nobody else was told the key", told.is_empty(), format!("{told:?}"));
        d.check("a header that can't be one isn't sent", times("/never") == 0, times("/never"));
        let twice: Vec<&str> = ["/plain", "/missing", "/echo", "/mark", "/open", "/key"].into_iter().filter(|path| times(path) != if *path == "/plain" { 2 } else { 1 }).collect();
        d.check("each is asked once, though the app goes on listing it", twice.is_empty(), format!("{twice:?}"));
        let came = EVENTS.lock().unwrap().len();
        d.check("every answer came once", came == ANSWERS, came);
        d.check("the window follows", d.shows(&format!("{ANSWERS} of {ANSWERS} answers")), format!("{:?}", d.texts()));
    })
}
