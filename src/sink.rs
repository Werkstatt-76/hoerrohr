//! `hoerrohr sink`: the server end of the client's SSH connection. Audio comes in on stdin and
//! goes to the stand-in arecord; START and STOP go out on stdout. It ends when the client leaves.

use crate::wire;
use std::fs;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

/// The recording in progress, if any. The number tells one recording from the next.
#[derive(Default)]
struct Recording {
    number: u64,
    shim: Option<UnixStream>,
}

type Shared = Arc<Mutex<Recording>>;

fn lock(shared: &Shared) -> MutexGuard<'_, Recording> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn say(word: &str) {
    let mut out = io::stdout().lock();
    // A failed write means the client has gone; stdin then ends too, and with it the sink.
    let _ = writeln!(out, "{word}").and_then(|()| out.flush());
}

pub fn run() -> io::Result<()> {
    let path = wire::socket_path();
    let listener = listen(&path)?;
    let inode = fs::metadata(&path)?.ino();
    let shared = Shared::default();
    say(wire::READY);
    let accepting = Arc::clone(&shared);
    thread::spawn(move || {
        for shim in listener.incoming().flatten() {
            start(&accepting, shim);
        }
    });
    let result = forward(&shared);
    // A newer sink may have taken the path over; its socket has to stay.
    if fs::metadata(&path).is_ok_and(|m| m.ino() == inode) {
        let _ = fs::remove_file(&path);
    }
    result
}

/// Only this user may reach the socket. The newest client takes the path over.
fn listen(path: &Path) -> io::Result<UnixListener> {
    if let Some(dir) = path.parent() {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    }
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

fn start(shared: &Shared, shim: UnixStream) {
    let Ok(mut watched) = shim.try_clone() else { return };
    // A stuck reader must not hold up the audio of the next recording for long.
    let _ = shim.set_write_timeout(Some(Duration::from_secs(2)));
    let mut now = lock(shared);
    finish(&mut now);
    now.number += 1;
    now.shim = Some(shim);
    let number = now.number;
    say(wire::START);
    drop(now);
    let shared = Arc::clone(shared);
    thread::spawn(move || {
        // The shim never writes, so this returns when it closes.
        let _ = watched.read(&mut [0]);
        let mut now = lock(&shared);
        if now.number == number {
            finish(&mut now);
        }
    });
}

fn finish(now: &mut Recording) {
    if let Some(shim) = now.shim.take() {
        // Dropping it is not enough: the thread that watches it holds a second handle.
        let _ = shim.shutdown(Shutdown::Both);
        say(wire::STOP);
    }
}

/// Audio that arrives between recordings is dropped. A sample is two bytes, so an odd byte at
/// the end of a read waits for its other half: otherwise the next recording would be noise.
fn forward(shared: &Shared) -> io::Result<()> {
    let mut stdin = io::stdin().lock();
    let mut buffer = [0; 8192];
    let mut held = 0;
    loop {
        let read = stdin.read(&mut buffer[held..])?;
        if read == 0 {
            return Ok(());
        }
        let filled = held + read;
        let whole = filled & !1;
        let mut now = lock(shared);
        if let Some(shim) = &mut now.shim
            && shim.write_all(&buffer[..whole]).is_err()
        {
            finish(&mut now);
        }
        drop(now);
        held = filled - whole;
        buffer[0] = buffer[filled - 1];
    }
}
