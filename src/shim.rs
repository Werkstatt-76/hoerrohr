//! The stand-in `arecord`. Without a sound card, Claude Code records on Linux with
//! `arecord -f S16_LE -r 16000 -c 1 -t raw -q -`, after a probe that records to /dev/null.
//! Claude Code ends a recording with SIGTERM, and expects exit code 0.

use crate::wire;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::process::ExitCode;

const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;

unsafe extern "C" {
    fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
    fn _exit(code: i32) -> !;
}

extern "C" fn stop(_: i32) {
    // SAFETY: _exit is safe to call from a signal handler.
    unsafe { _exit(0) }
}

pub fn run(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "--version") {
        println!("arecord: version 1.2.11 (hoerrohr {})", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    // SAFETY: `stop` has the signature signal() wants and only calls _exit.
    unsafe {
        signal(SIGTERM, stop);
        signal(SIGINT, stop);
    }
    match args.last().map(String::as_str) {
        // The probe: wait to be ended, and leave the microphone alone.
        Some("/dev/null") => loop {
            std::thread::park();
        },
        Some("-") => {}
        _ => {
            eprintln!("hoerrohr: this arecord only records raw audio to stdout");
            return ExitCode::FAILURE;
        }
    }
    let Ok(sink) = UnixStream::connect(wire::socket_path()) else {
        eprintln!("hoerrohr: no microphone connected. Run `hoerrohr <this host>` on your PC.");
        return ExitCode::FAILURE;
    };
    copy(sink);
    ExitCode::SUCCESS
}

/// Copies until either side closes. Rust's own stdout buffers by line, so this writes past it.
fn copy(mut sink: UnixStream) {
    let Ok(stdout) = std::io::stdout().as_fd().try_clone_to_owned() else { return };
    let mut stdout = std::fs::File::from(stdout);
    let mut block = [0; 4096];
    while let Ok(n @ 1..) = sink.read(&mut block) {
        if stdout.write_all(&block[..n]).is_err() {
            return;
        }
    }
}
