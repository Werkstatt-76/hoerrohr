//! The real client, sink and stand-in arecord together, without a network, a microphone or a
//! Claude Code: a stand-in `ssh` runs the sink on this machine, and the sound is a tone.
#![cfg(unix)]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread::sleep;
use std::time::Duration;

const HOERROHR: &str = env!("CARGO_BIN_EXE_hoerrohr");
/// A minute of the tone, as fast as it is taken: no timing for a busy machine to upset.
const FROM_FILE: [&str; 2] = ["--from", "cat \"$HOME/tone\""];
/// Not the usual one, so that the tests leave a running Hoerrohr alone.
const PORT: u16 = 17676;
/// How Claude Code calls arecord.
const RECORD: [&str; 10] = ["-f", "S16_LE", "-r", "16000", "-c", "1", "-t", "raw", "-q", "-"];

/// Ends its process even when the test fails before it does.
struct Running(Option<Child>);

impl Running {
    fn end(mut self) -> Output {
        terminate(self.0.take().unwrap())
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(child) = self.0.take() {
            terminate(child);
        }
    }
}

/// A directory of its own for each test, which is also the home directory.
struct Home(PathBuf);

impl Home {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("hoerrohr-{}-{test}", std::process::id()));
        fs::create_dir_all(dir.join("bin")).unwrap();
        symlink(HOERROHR, dir.join("bin/arecord")).unwrap();
        let ssh = dir.join("bin/ssh");
        fs::write(&ssh, "#!/bin/sh\nfor last; do :; done\nexec sh -c \"$last\"\n").unwrap();
        fs::set_permissions(&ssh, fs::Permissions::from_mode(0o755)).unwrap();
        Self(dir)
    }

    fn command(&self, program: impl AsRef<Path>) -> Command {
        let mut command = Command::new(program.as_ref());
        command
            .env("HOME", &self.0)
            .env("PATH", format!("{}:{}", self.0.join("bin").display(), std::env::var("PATH").unwrap()))
            .env("HOERROHR_PORT", PORT.to_string())
            .env_remove("HOERROHR_SOCK")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn arecord(&self) -> Command {
        self.command(self.0.join("bin/arecord"))
    }

    fn client(&self, options: &[&str]) -> Running {
        let sink = format!("{HOERROHR} sink");
        self.command(HOERROHR).args(["testhost", "--sink", &sink]).args(options).spawn().map(Some).map(Running).unwrap()
    }

    fn wait_for_sink(&self) {
        for _ in 0..200 {
            if self.0.join(".cache/hoerrohr/mic.sock").exists() {
                return;
            }
            sleep(Duration::from_millis(25));
        }
        panic!("the sink never opened its socket");
    }

    /// Records the way Claude Code does, and ends with SIGTERM.
    fn record(&self, seconds: f32) -> Vec<u8> {
        let recorder = self.arecord().args(RECORD).spawn().unwrap();
        sleep(Duration::from_secs_f32(seconds));
        let output = terminate(recorder);
        assert_eq!(output.status.code(), Some(0));
        output.stdout
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn terminate(child: Child) -> Output {
    Command::new("kill").arg(child.id().to_string()).status().unwrap();
    child.wait_with_output().unwrap()
}

/// 50 ms of 440 Hz: a whole number of waves, so that it can be repeated.
fn tone() -> Vec<u8> {
    (0..800)
        .map(|i| (8000.0 * (std::f32::consts::TAU * 440.0 * i as f32 / 16000.0).sin()) as i16)
        .flat_map(i16::to_le_bytes)
        .collect()
}

/// The tone from its start, and not one byte lost, doubled or changed.
fn assert_tone(audio: &[u8]) {
    assert!(audio.len() > 16_000, "only {} bytes", audio.len());
    assert!(audio.iter().eq(tone().iter().cycle().take(audio.len())), "the audio changed on its way");
}

#[test]
fn arecord_answers_version_and_probe() {
    let home = Home::new("probe");
    assert!(home.arecord().arg("--version").status().unwrap().success());
    let mut probe = home.arecord().args(["-f", "S16_LE", "-t", "raw", "/dev/null"]).spawn().unwrap();
    sleep(Duration::from_millis(300));
    assert!(probe.try_wait().unwrap().is_none(), "the probe has to wait until it is ended");
    assert_eq!(terminate(probe).status.code(), Some(0));
}

#[test]
fn arecord_says_when_no_microphone_is_connected() {
    let output = Home::new("nobody").arecord().args(RECORD).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no microphone connected"));
}

#[test]
fn audio_travels_and_the_microphone_closes_in_between() {
    let home = Home::new("audio");
    fs::write(home.0.join("tone"), tone().repeat(1200)).unwrap();
    let client = home.client(&FROM_FILE);
    home.wait_for_sink();
    for _ in 0..2 {
        assert_tone(&home.record(1.5));
        sleep(Duration::from_millis(300));
    }
    let log = String::from_utf8(client.end().stdout).unwrap();
    assert_eq!(log.matches("microphone open").count(), 2, "{log}");
    assert_eq!(log.matches("microphone closed").count(), 2, "{log}");
}

#[test]
fn a_new_recording_ends_the_one_before() {
    let home = Home::new("again");
    fs::write(home.0.join("tone"), tone().repeat(1200)).unwrap();
    let client = home.client(&FROM_FILE);
    home.wait_for_sink();
    let mut first = home.arecord().args(RECORD).stdout(Stdio::null()).spawn().unwrap();
    sleep(Duration::from_millis(300));
    let second = home.arecord().args(RECORD).stdout(Stdio::null()).spawn().unwrap();
    sleep(Duration::from_millis(500));
    let ended = first.try_wait().unwrap().is_some();
    if !ended {
        terminate(first);
    }
    terminate(second);
    client.end();
    assert!(ended, "the first arecord hangs");
}

/// The far end asks for audio but never takes any, as when the network stalls.
#[test]
fn a_stalled_connection_does_not_keep_the_microphone_open() {
    let home = Home::new("stalled");
    let client = home
        .command(HOERROHR)
        .args(["testhost", "--from", "cat /dev/zero"])
        .args(["--sink", "echo READY; echo START; sleep 1; echo STOP; sleep 4"])
        .spawn()
        .map(Some)
        .map(Running)
        .unwrap();
    sleep(Duration::from_millis(2500));
    let log = String::from_utf8(client.end().stdout).unwrap();
    assert!(log.contains("microphone open"), "{log}");
    assert!(log.contains("microphone closed"), "still open after STOP: {log}");
}

#[test]
fn the_newest_client_takes_over() {
    let home = Home::new("newest");
    fs::write(home.0.join("tone"), tone().repeat(1200)).unwrap();
    let old = home.client(&["--from", "sleep 60"]);
    home.wait_for_sink();
    let new = home.client(&FROM_FILE);
    sleep(Duration::from_millis(500));
    old.end();
    sleep(Duration::from_millis(500));
    assert_tone(&home.record(1.5));
    new.end();
}

/// `ssh testhost` runs a script of that name here: it records, and leaves with an exit code.
#[test]
fn a_shell_takes_the_screen_and_hoerrohr_works_behind_it() {
    let home = Home::new("shell");
    fs::write(home.0.join("tone"), tone().repeat(1200)).unwrap();
    let shell = home.0.join("bin/testhost");
    let script = "echo hello from the shell\narecord -t raw - > \"$HOME/heard\" &\nsleep 1\nkill $!\nwait\nexit 7\n";
    fs::write(&shell, format!("#!/bin/sh\n{script}")).unwrap();
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
    let [from, command] = FROM_FILE;
    let mut client = home.client(&["--shell", from, command]);
    let output = client.0.take().unwrap().wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(7), "the exit code is the shell's");
    assert_tone(&fs::read(home.0.join("heard")).unwrap());
    let screen = String::from_utf8(output.stdout).unwrap();
    assert!(screen.contains("Connected to testhost"), "{screen}");
    assert!(screen.ends_with("hello from the shell\n"), "something wrote into the shell: {screen}");
}

#[test]
fn a_browser_can_be_the_microphone() {
    let home = Home::new("web");
    let mut client = home.client(&["--web"]);
    let mut log = BufReader::new(client.0.as_mut().unwrap().stdout.take().unwrap()).lines().map_while(Result::ok);
    let link = log.find(|line| line.contains("http://localhost:")).unwrap();
    let path = link.trim().strip_prefix(&format!("http://localhost:{PORT}")).unwrap().to_string();
    home.wait_for_sink();
    let connect = || TcpStream::connect(("127.0.0.1", PORT)).unwrap();
    let status = |path: &str| {
        let mut page = connect();
        write!(page, "GET {path} HTTP/1.1\r\n\r\n").unwrap();
        let mut line = String::new();
        BufReader::new(page).read_line(&mut line).unwrap();
        line
    };
    assert!(status(&path).contains("200"));
    assert!(status("/").contains("404"), "the page must need its key");

    // What page.html does: wait for `rec`, then post blocks of audio.
    let mut events = connect();
    write!(events, "GET {path}events HTTP/1.1\r\n\r\n").unwrap();
    let mut events = BufReader::new(events).lines().map_while(Result::ok);
    assert!(events.any(|line| line == "data: idle"));
    let page = std::thread::spawn(move || {
        assert!(events.any(|line| line == "data: rec"));
        let mut post = connect();
        for _ in 0..20 {
            let block = tone();
            write!(post, "POST {path}audio HTTP/1.1\r\nContent-Length: {}\r\n\r\n", block.len()).unwrap();
            post.write_all(&block).unwrap();
            assert!(post.read(&mut [0; 1024]).unwrap() > 0);
            sleep(Duration::from_millis(50));
        }
        assert!(events.any(|line| line == "data: idle"), "the page has to hear about the end");
    });
    assert_tone(&home.record(1.8));
    page.join().unwrap();
    client.end();
}

#[test]
fn install_and_uninstall() {
    let home = Home::new("install");
    let bin = home.0.join(".local/bin");
    for _ in 0..2 {
        assert!(home.command(HOERROHR).arg("install").status().unwrap().success());
    }
    assert!(home.command(bin.join("arecord")).arg("--version").status().unwrap().success());
    assert!(home.command(bin.join("hoerrohr")).arg("uninstall").status().unwrap().success());
    assert_eq!(fs::read_dir(&bin).unwrap().count(), 0);

    fs::write(bin.join("arecord"), "somebody else's").unwrap();
    assert!(!home.command(HOERROHR).arg("install").status().unwrap().success());
    assert!(home.command(HOERROHR).arg("uninstall").status().unwrap().success());
    assert!(bin.join("arecord").exists());
}
