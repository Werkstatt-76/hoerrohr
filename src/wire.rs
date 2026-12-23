//! What the parts agree on. SYSTEM.md describes the protocol.

/// Claude Code asks `arecord` for exactly this format, so it is the only one: S16LE, mono.
pub const RATE: u32 = 16_000;

/// 20 ms of audio: the size of every read from a microphone.
pub const BLOCK: usize = (RATE as usize / 50) * 2;

/// The sink's words to the client, one per line.
pub const READY: &str = "READY";
pub const START: &str = "START";
pub const STOP: &str = "STOP";

/// The socket between the stand-in arecord and the sink.
#[cfg(unix)]
pub fn socket_path() -> std::path::PathBuf {
    match std::env::var_os("HOERROHR_SOCK") {
        Some(path) => path.into(),
        None => {
            let home = std::env::var_os("HOME").unwrap_or_else(|| "/".into());
            std::path::Path::new(&home).join(".cache/hoerrohr/mic.sock")
        }
    }
}
