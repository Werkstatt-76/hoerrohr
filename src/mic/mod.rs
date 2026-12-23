//! Where the audio comes from. Every source gives S16LE, 16 kHz, mono.

mod command;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;
#[cfg(unix)]
mod web;

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
pub enum Source {
    /// The system's microphone; in iSH, the browser's.
    Default,
    Device(String),
    Command(String),
    Web,
}

pub trait Microphone: Sync {
    fn name(&self) -> String;

    /// Returns once a recording could begin. Only the browser needs somebody to allow it first.
    fn wait_until_ready(&self) {}

    /// Opens the microphone, hands every block to `send` and closes it again as soon as `wanted`
    /// or `send` says no.
    fn record(&self, wanted: &dyn Fn() -> bool, send: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String>;
}

pub fn open(source: &Source) -> Result<Box<dyn Microphone>, String> {
    Ok(match source {
        #[cfg(unix)]
        Source::Default if in_ish() => Box::new(web::Web::serve()?),
        Source::Default => Box::new(system::System::open(None)?),
        Source::Device(device) => Box::new(system::System::open(Some(device))?),
        Source::Command(line) => Box::new(command::Shell(line.clone())),
        #[cfg(unix)]
        Source::Web => Box::new(web::Web::serve()?),
        #[cfg(not(unix))]
        Source::Web => return Err("--web is for iSH; this PC's own microphone works without it".into()),
    })
}

pub fn list() -> Result<(), String> {
    if in_ish() {
        println!("iSH has no microphone. Hoerrohr uses the one in your browser.");
        return Ok(());
    }
    system::list()
}

/// iSH, the Linux shell for iOS, gives programs no way to the microphone.
fn in_ish() -> bool {
    cfg!(target_os = "linux") && std::path::Path::new("/proc/ish").exists()
}

/// Passes on what another thread records. Gives up when nothing arrives for `patience`.
fn relay(
    blocks: &Receiver<Vec<u8>>,
    patience: Duration,
    wanted: &dyn Fn() -> bool,
    send: &mut dyn FnMut(&[u8]) -> bool,
) -> Result<(), String> {
    let mut heard = Instant::now();
    while wanted() {
        match blocks.recv_timeout(Duration::from_millis(20)) {
            Ok(block) => {
                heard = Instant::now();
                if !send(&block) {
                    break;
                }
            }
            Err(RecvTimeoutError::Timeout) if heard.elapsed() < patience => {}
            Err(RecvTimeoutError::Timeout) => return Err("it sends no audio".into()),
            Err(RecvTimeoutError::Disconnected) => return Err("it stopped by itself".into()),
        }
    }
    Ok(())
}
