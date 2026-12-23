//! The browser of this device as the microphone, for iSH on iOS: a page on localhost records and
//! posts the audio back. Only this device can reach it, and only with the link's random key.
//!
//! In iSH, waiting must not use condition variables or channels (SYSTEM.md, "What iSH lacks"):
//! the audio crosses threads through a socket pair, and events are written where they arise.

use super::Microphone;
use std::fs::File;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, BufRead, BufReader, ErrorKind, PipeReader, PipeWriter, Read, Write, pipe};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

/// Always the same port, so that the browser remembers its microphone permission. HOERROHR_PORT
/// changes it.
const PORT: u16 = 7676;
const PAGE: &str = include_str!("page.html");
const LONGEST_POST: usize = 1 << 20;

struct Shared {
    key: String,
    state: Mutex<State>,
}

struct State {
    recording: bool,
    /// The open pages, each waiting for its events.
    pages: Vec<TcpStream>,
    audio: UnixStream,
    /// Closed when the first page has the microphone, which it asks for before the events.
    waiting: Option<PipeWriter>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, recording: bool) {
        let mut state = self.state();
        state.recording = recording;
        state.pages.retain_mut(|page| tell(page, recording).is_ok()); // forgets the closed ones
    }
}

/// A server-sent event: `rec` or `idle`.
fn tell(page: &mut TcpStream, recording: bool) -> io::Result<()> {
    page.write_all(if recording { b"data: rec\n\n" } else { b"data: idle\n\n" })
}

pub struct Web {
    shared: Arc<Shared>,
    audio: UnixStream,
    allowed: PipeReader,
    /// Never used, only kept open.
    _awake: Option<File>,
}

impl Web {
    pub fn serve() -> Result<Self, String> {
        let port = std::env::var("HOERROHR_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .map_err(|e| format!("cannot use port {port}; is Hoerrohr running already? ({e})"))?;
        // RandomState takes its keys from the system's random numbers.
        let key = format!("{:016x}{:016x}", RandomState::new().hash_one(1), RandomState::new().hash_one(2));
        let (audio, incoming) = UnixStream::pair()
            .and_then(|(a, b)| {
                a.set_nonblocking(true)?;
                b.set_nonblocking(true)?;
                Ok((a, b))
            })
            .map_err(|e| format!("no socket pair: {e}"))?;
        let (allowed, waiting) = pipe().map_err(|e| format!("no pipe: {e}"))?;
        let state = State { recording: false, pages: Vec::new(), audio: incoming, waiting: Some(waiting) };
        let shared = Arc::new(Shared { key, state: Mutex::new(state) });
        let link = format!("http://localhost:{port}/{}/", shared.key);
        println!("Open this link in the browser on this device, and allow the microphone:\n\n  {link}\n");
        // iSH offers the iOS clipboard as a file.
        let clipboard = Path::new("/dev/clipboard");
        if clipboard.exists() && std::fs::write(clipboard, &link).is_ok() {
            println!("It is on your clipboard already.\n");
        }
        let awake = stay_awake();
        let serving = Arc::clone(&shared);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = Arc::clone(&serving);
                thread::spawn(move || answer(&stream, &shared));
            }
        });
        Ok(Self { shared, audio, allowed, _awake: awake })
    }
}

impl Microphone for Web {
    fn name(&self) -> String {
        "your browser's".into()
    }

    fn wait_until_ready(&self) {
        println!("Waiting for the microphone in the browser.");
        let _ = (&self.allowed).read(&mut [0]);
    }

    fn record(&self, wanted: &dyn Fn() -> bool, send: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String> {
        let mut audio = &self.audio;
        let mut block = [0; 4096];
        while audio.read(&mut block).is_ok() {} // the end of the recording before
        self.shared.set(true);
        let mut heard = false;
        while wanted() {
            wait(audio, 20);
            match audio.read(&mut block) {
                Ok(n) => {
                    heard = true;
                    if !send(&block[..n]) {
                        break;
                    }
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        self.shared.set(false);
        if heard { Ok(()) } else { Err("the page sent no audio. Is it open, with the microphone allowed?".into()) }
    }
}

/// iOS freezes iSH as soon as another app is in front, and then the page cannot load. It does not
/// while iSH follows the location, which it does for as long as somebody has this file open. The
/// location itself would come from reading the file; nothing here ever does.
fn stay_awake() -> Option<File> {
    let location = Path::new("/dev/location");
    if !location.exists() {
        return None;
    }
    println!(
        "iOS may ask for your location. Allow it: only that keeps iSH running while you are in the\n\
         browser. Hoerrohr never reads the location.\n"
    );
    File::open(location).ok()
}

/// Until there is something to read, for so many milliseconds at most. (iSH refuses read timeouts.)
fn wait(socket: &UnixStream, milliseconds: i32) {
    #[repr(C)]
    struct PollFd {
        fd: i32,
        events: i16,
        happened: i16,
    }
    unsafe extern "C" {
        fn poll(fds: *mut PollFd, count: Count, timeout: i32) -> i32;
    }
    #[cfg(target_os = "macos")]
    type Count = u32;
    #[cfg(not(target_os = "macos"))]
    type Count = usize;
    const POLLIN: i16 = 1;
    let mut fd = PollFd { fd: socket.as_raw_fd(), events: POLLIN, happened: 0 };
    // SAFETY: one valid entry, and a count of one. The read that follows tells what happened.
    unsafe { poll(&mut fd, 1, milliseconds) };
}

/// Serves one connection until the browser closes it.
fn answer(stream: &TcpStream, shared: &Shared) -> io::Result<()> {
    let mut input = BufReader::new(stream);
    while let Some(request) = Request::read(&mut input)? {
        let path = request.path.strip_prefix('/').and_then(|p| p.strip_prefix(shared.key.as_str()));
        match (request.method.as_str(), path) {
            ("GET", Some("/")) => respond(stream, "200 OK", PAGE)?,
            ("GET", Some("/events")) => return open_events(stream, shared),
            ("POST", Some("/audio")) => {
                let mut state = shared.state();
                if state.recording {
                    // An error means that ssh cannot keep up; then a gap is better than a delay.
                    let _ = state.audio.write_all(&request.body);
                }
                drop(state);
                respond(stream, "204 No Content", "")?;
            }
            _ => respond(stream, "404 Not Found", "")?,
        }
    }
    Ok(())
}

fn respond(mut stream: &TcpStream, status: &str, body: &str) -> io::Result<()> {
    let length = if status.starts_with("204") { String::new() } else { format!("Content-Length: {}\r\n", body.len()) };
    let head = format!(
        "HTTP/1.1 {status}\r\n{length}Content-Type: text/html; charset=utf-8\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\n\r\n"
    );
    stream.write_all((head + body).as_bytes())
}

/// Keeps the connection for later events and tells the page how things stand.
fn open_events(stream: &TcpStream, shared: &Shared) -> io::Result<()> {
    let mut page = stream.try_clone()?;
    page.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\n\r\n")?;
    let mut state = shared.state();
    tell(&mut page, state.recording)?;
    state.pages.push(page);
    state.waiting = None;
    Ok(())
}

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
}

impl Request {
    /// `None` at the end of the connection. Reads only as much HTTP as our own page speaks.
    fn read(input: &mut impl BufRead) -> io::Result<Option<Self>> {
        let mut lines = input.by_ref().take(16 * 1024);
        let mut line = String::new();
        if lines.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let mut words = line.split_whitespace().map(String::from);
        let (method, path) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        let mut length = 0;
        loop {
            line.clear();
            if lines.read_line(&mut line)? == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
            let Some((name, value)) = line.split_once(':') else { break };
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().map_err(|_| ErrorKind::InvalidData)?;
            }
        }
        if length > LONGEST_POST {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut body = vec![0; length];
        input.read_exact(&mut body)?;
        Ok(Some(Self { method, path, body }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_requests_one_after_the_other() {
        let mut input =
            &b"POST /k/audio HTTP/1.1\r\nHost: x\r\ncontent-length: 4\r\n\r\nabcdGET / HTTP/1.1\r\n\r\n"[..];
        let post = Request::read(&mut input).unwrap().unwrap();
        assert_eq!((post.method.as_str(), post.path.as_str(), &post.body[..]), ("POST", "/k/audio", &b"abcd"[..]));
        assert_eq!(Request::read(&mut input).unwrap().unwrap().method, "GET");
        assert!(Request::read(&mut input).unwrap().is_none());
    }

    #[test]
    fn refuses_huge_and_cut_off_requests() {
        for text in ["POST / HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n", "GET / HTTP/1.1\r\nHost: x"] {
            assert!(Request::read(&mut text.as_bytes()).is_err());
        }
    }
}
