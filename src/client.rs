//! `hoerrohr <host>`: keeps one SSH connection to the sink and sends audio while it is asked to.
//! With `--shell`, an ordinary SSH session takes the screen, and this works silently behind it.

use crate::mic::{self, Microphone};
use crate::wire;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Read, Write, pipe};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

const SINK: &str = "~/.local/bin/hoerrohr sink";
const RETRY: u32 = 5; // seconds
/// Audio waiting for a slow connection: 10 s, in blocks of 20 ms.
const QUEUE: usize = 500;

/// Set once a shell has the screen: a stray line would land in the middle of it.
static SILENT: AtomicBool = AtomicBool::new(false);

fn say(line: &str) {
    if !SILENT.load(Ordering::Acquire) {
        println!("{line}");
    }
}

#[derive(Debug, PartialEq)]
pub struct Options {
    pub host: String,
    pub sink: String,
    pub source: mic::Source,
    pub shell: bool,
}

impl Options {
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let (mut host, mut sink, mut source, mut shell) = (None, SINK.to_string(), None, false);
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().cloned().ok_or(format!("{arg} needs a value"));
            let mut pick = |new| match source.replace(new) {
                None => Ok(()),
                Some(_) => Err("use only one of --device, --web and --from".to_string()),
            };
            match arg.as_str() {
                "--sink" => sink = value()?,
                "--device" => pick(mic::Source::Device(value()?))?,
                "--from" => pick(mic::Source::Command(value()?))?,
                "--shell" => shell = true,
                "--web" => pick(mic::Source::Web)?,
                a if a.starts_with('-') => {
                    return Err(format!("unknown option {a}; see hoerrohr --help"));
                }
                a if host.is_none() => host = Some(a.to_string()),
                a => return Err(format!("one host at a time, please: {a}")),
            }
        }
        let host = host.ok_or("which server? For example: hoerrohr myserver")?;
        Ok(Self { host, sink, source: source.unwrap_or(mic::Source::Default), shell })
    }
}

/// The number of the recording the sink wants now, or 0 for none. Every START gets a new number,
/// so that a quick STOP and START still ends one recording and begins another.
#[derive(Default)]
struct Wanted(AtomicU32);

impl Wanted {
    fn now(&self) -> u32 {
        self.0.load(Ordering::Acquire)
    }

    fn set(&self, number: u32) {
        self.0.store(number, Ordering::Release);
    }
}

pub fn run(options: &Options) -> Result<(), String> {
    let mic = mic::open(&options.source)?;
    println!("Microphone: {}. Ctrl+C to quit.", mic.name());
    if options.shell { shell(options, mic.as_ref()) } else { stay_connected(options, mic.as_ref(), None) }
}

/// Waits until everything works, then hands the screen to `ssh <host>` and ends together with it.
fn shell(options: &Options, mic: &dyn Microphone) -> Result<(), String> {
    mic.wait_until_ready();
    let (mut connected, connect) = pipe().map_err(|e| format!("no pipe: {e}"))?;
    thread::scope(|scope| {
        let behind = scope.spawn(|| stay_connected(options, mic, Some(connect)));
        if connected.read_exact(&mut [0]).is_err() {
            return behind.join().unwrap_or(Err("the connection failed".into()));
        }
        SILENT.store(true, Ordering::Release);
        let status = Command::new("ssh").args(["--", &options.host]).status();
        // Leaving closes the pipe to the other ssh, which ends the sink and that ssh too.
        std::process::exit(status.ok().and_then(|s| s.code()).unwrap_or(1))
    })
}

/// Connects again whenever the connection ends. `connected` gets one byte the first time it stands.
fn stay_connected(options: &Options, mic: &dyn Microphone, mut connected: Option<PipeWriter>) -> Result<(), String> {
    loop {
        match connect(options, mic, &mut connected)? {
            Some(127) => say(&format!("Hoerrohr is not on {0} yet: run `hoerrohr install` there.", options.host)),
            Some(255) => say("ssh could not connect, or lost the connection."),
            _ => say("The connection ended."),
        }
        say(&format!("Trying again in {RETRY} s."));
        pause(RETRY * 1000);
    }
}

/// Not thread::sleep on Unix: in iSH it panics (SYSTEM.md, "What iSH lacks").
fn pause(milliseconds: u32) {
    #[cfg(unix)]
    {
        unsafe extern "C" {
            safe fn usleep(microseconds: u32) -> i32;
        }
        usleep(milliseconds * 1000);
    }
    #[cfg(not(unix))]
    thread::sleep(std::time::Duration::from_millis(milliseconds.into()));
}

/// Between the microphone and ssh. Writing to ssh blocks while the network stalls, and that must
/// not keep the microphone open. Every block has one byte in a pipe, which wakes the writer: a
/// channel would do the same, but not in iSH.
#[derive(Default)]
struct Queue(Mutex<VecDeque<Vec<u8>>>);

impl Queue {
    fn lock(&self) -> MutexGuard<'_, VecDeque<Vec<u8>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for room as long as the audio is wanted. False when it is not, or ssh has ended.
    fn push(&self, block: &[u8], wake: &mut PipeWriter, wanted: &dyn Fn() -> bool) -> bool {
        while self.lock().len() >= QUEUE {
            if !wanted() {
                return false;
            }
            pause(10);
        }
        self.lock().push_back(block.to_vec());
        wake.write_all(&[1]).is_ok()
    }

    /// Empties the blocks but keeps their places, so that the bytes in the pipe still match.
    fn forget(&self) {
        self.lock().iter_mut().for_each(Vec::clear);
    }

    fn write_to(&self, mut audio: ChildStdin, mut woken: PipeReader) {
        while woken.read_exact(&mut [0]).is_ok() {
            let block = self.lock().pop_front().unwrap_or_default();
            if audio.write_all(&block).is_err() {
                return;
            }
        }
    }
}

/// One connection, from start to end. Returns ssh's exit code.
fn connect(options: &Options, mic: &dyn Microphone, connected: &mut Option<PipeWriter>) -> Result<Option<i32>, String> {
    // Behind a shell, ssh may neither ask nor complain on the screen.
    let batch: &[&str] = if SILENT.load(Ordering::Acquire) { &["-o", "BatchMode=yes"] } else { &[] };
    let mut ssh = Command::new("ssh")
        .args(["-T", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=3"])
        .args(["-o", "ClearAllForwardings=yes"])
        .args(batch)
        .args(["--", &options.host, &options.sink])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if options.shell { Stdio::piped() } else { Stdio::inherit() })
        .spawn()
        .map_err(|e| format!("cannot start ssh: {e}"))?;
    if let Some(complaints) = ssh.stderr.take() {
        thread::spawn(move || BufReader::new(complaints).lines().map_while(Result::ok).for_each(|line| say(&line)));
    }
    let (Some(audio), Some(words)) = (ssh.stdin.take(), ssh.stdout.take()) else {
        return Err("ssh has no pipes".into());
    };
    // A byte in this pipe wakes the audio thread; a closed pipe ends it.
    let (starts, mut start) = pipe().map_err(|e| format!("no pipe: {e}"))?;
    let (woken, wake) = pipe().map_err(|e| format!("no pipe: {e}"))?;
    let (wanted, queue) = (Wanted::default(), Queue::default());
    thread::scope(|scope| {
        scope.spawn(|| queue.write_to(audio, woken));
        scope.spawn(|| send(mic, &queue, wake, starts, &wanted));
        let mut number = 0;
        for word in BufReader::new(words).lines().map_while(Result::ok) {
            match word.trim() {
                wire::READY => {
                    say(&format!("Connected to {}. Waiting for /voice in Claude Code.", options.host));
                    if let Some(mut connected) = connected.take() {
                        let _ = connected.write_all(&[1]);
                    }
                }
                wire::START => {
                    number += 1;
                    wanted.set(number);
                    let _ = start.write_all(&[1]);
                }
                wire::STOP => wanted.set(0),
                _ => {}
            }
        }
        wanted.set(0);
        drop(start);
    });
    Ok(ssh.wait().map_err(|e| format!("ssh: {e}"))?.code())
}

fn send(mic: &dyn Microphone, queue: &Queue, mut wake: PipeWriter, mut starts: PipeReader, wanted: &Wanted) {
    while starts.read_exact(&mut [0]).is_ok() {
        let number = wanted.now();
        if number == 0 {
            continue; // over before it began
        }
        say("[REC] microphone open");
        queue.forget(); // what the recording before could not send
        let wanted = || wanted.now() == number;
        let result = mic.record(&wanted, &mut |block| queue.push(block, &mut wake, &wanted));
        say("[ - ] microphone closed");
        if let Err(why) = result {
            say(&format!("The microphone did not work: {why}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Options, String> {
        Options::parse(&line.split_whitespace().map(String::from).collect::<Vec<_>>())
    }

    #[test]
    fn options() {
        let plain = parse("myserver").unwrap();
        assert_eq!((plain.host.as_str(), plain.sink.as_str()), ("myserver", SINK));
        assert_eq!(plain.source, mic::Source::Default);
        assert_eq!(parse("--device 3 a@b").unwrap().source, mic::Source::Device("3".into()));
        assert_eq!(parse("a --web").unwrap().source, mic::Source::Web);
        assert!(parse("a --shell").unwrap().shell && !plain.shell);
    }

    #[test]
    fn wrong_options() {
        for line in ["", "a b", "a --device", "a --web --device 1", "-oProxyCommand=x"] {
            assert!(parse(line).is_err(), "{line:?} was accepted");
        }
    }
}
