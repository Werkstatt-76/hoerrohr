//! Linux: whichever recorder the system has. Linking a sound library instead would end the one
//! static binary that runs on every distribution.

use super::{Microphone, command};
use std::path::PathBuf;
use std::process::Command;
use std::{env, fs};

type Arguments = &'static [&'static str];

/// Program, arguments, and the option that picks a device.
const RECORDERS: [(&str, Arguments, &str); 3] = [
    ("arecord", &["-q", "-f", "S16_LE", "-r", "16000", "-c", "1", "-t", "raw"], "--device="),
    ("parec", &["--raw", "--format=s16le", "--rate=16000", "--channels=1", "--latency-msec=20"], "--device="),
    ("pw-record", &["--format=s16", "--rate=16000", "--channels=1", "-"], "--target="),
];

pub struct System {
    program: PathBuf,
    arguments: Vec<String>,
}

/// The first such program in PATH that is not Hoerrohr's own stand-in.
fn find(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?).map(|dir| dir.join(name)).find(|file| {
        fs::canonicalize(file).is_ok_and(|real| real.is_file() && real.file_name() != Some("hoerrohr".as_ref()))
    })
}

impl System {
    pub fn open(device: Option<&str>) -> Result<Self, String> {
        let (program, arguments, pick) = RECORDERS
            .iter()
            .find_map(|(name, arguments, pick)| Some((find(name)?, arguments, pick)))
            .ok_or("no recorder found: install alsa-utils, pulseaudio-utils or pipewire")?;
        let mut arguments: Vec<String> = arguments.iter().map(ToString::to_string).collect();
        if let Some(device) = device {
            arguments.insert(0, format!("{pick}{device}"));
        }
        Ok(Self { program, arguments })
    }
}

impl Microphone for System {
    fn name(&self) -> String {
        format!("through {}", self.program.display())
    }

    fn record(&self, wanted: &dyn Fn() -> bool, send: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String> {
        command::record(Command::new(&self.program).args(&self.arguments), wanted, send)
    }
}

pub fn list() -> Result<(), String> {
    let (program, arguments): (_, Arguments) = if let Some(arecord) = find("arecord") {
        (arecord, &["-L"])
    } else if let Some(pactl) = find("pactl") {
        (pactl, &["list", "short", "sources"])
    } else {
        return Err("cannot list microphones without arecord or pactl".into());
    };
    Command::new(program).args(arguments).status().map(drop).map_err(|e| e.to_string())
}
