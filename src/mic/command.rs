//! Audio from another program's stdout.

use super::{Microphone, relay};
use crate::wire::BLOCK;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// `--from`: a command line for the system's shell.
pub struct Shell(pub String);

impl Microphone for Shell {
    fn name(&self) -> String {
        format!("the command `{}`", self.0)
    }

    fn record(&self, wanted: &dyn Fn() -> bool, send: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String> {
        let (shell, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
        record(Command::new(shell).args([flag, &self.0]), wanted, send)
    }
}

pub fn record(
    command: &mut Command,
    wanted: &dyn Fn() -> bool,
    send: &mut dyn FnMut(&[u8]) -> bool,
) -> Result<(), String> {
    let mut child =
        command.stdin(Stdio::null()).stdout(Stdio::piped()).spawn().map_err(|e| format!("cannot start it: {e}"))?;
    let mut output = child.stdout.take().ok_or("it has no output")?;
    let (blocks, received) = mpsc::sync_channel(8);
    // Not joined: the thread ends by itself once the pipe or the channel closes.
    thread::spawn(move || {
        let mut block = [0; BLOCK];
        while output.read_exact(&mut block).is_ok() && blocks.send(block.to_vec()).is_ok() {}
    });
    let result = relay(&received, Duration::from_secs(5), wanted, send);
    let _ = child.kill();
    let _ = child.wait();
    result
}
