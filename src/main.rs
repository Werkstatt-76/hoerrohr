//! Hoerrohr lends your microphone to Claude Code's `/voice` on a server you reach over SSH.
//!
//! One binary plays every part (SYSTEM.md): the client on your PC, `hoerrohr sink` and the
//! stand-in `arecord` on the server. It is the stand-in when it is started under that name.

mod client;
#[cfg(unix)]
mod install;
mod mic;
#[cfg(unix)]
mod shim;
#[cfg(unix)]
mod sink;
mod wire;

use std::process::ExitCode;

const HELP: &str = "\
Dictate to Claude Code on a remote server over SSH, with your own microphone.

On the server:
  hoerrohr install          put hoerrohr and its stand-in arecord into ~/.local/bin
  hoerrohr uninstall        remove them again

On your PC, tablet or phone:
  hoerrohr <host>           connect, and stay connected (a host from your ssh config, or user@host)
  hoerrohr --list           list the microphones

Options for hoerrohr <host>:
  --shell                   also open your usual SSH session here, and end together with it
  --device <number|name>    use this microphone
  --web                     use the microphone of this device's browser (the default in iSH)
  --from <command>          take the audio from a command: raw, signed 16 bit, 16 kHz, mono
  --sink <command>          what to run on the server (default: ~/.local/bin/hoerrohr sink)
";

fn main() -> ExitCode {
    let mut args = std::env::args();
    let name = args.next().unwrap_or_default();
    let args: Vec<String> = args.collect();
    if name.rsplit(['/', '\\']).next() == Some("arecord") {
        #[cfg(unix)]
        return shim::run(&args);
    }
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("hoerrohr: {why}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        [] | ["-h" | "--help"] => {
            print!("{HELP}");
            Ok(())
        }
        ["-V" | "--version"] => {
            // scripts/build.sh adds the commit, to tell builds of the same version apart.
            let build = option_env!("HOERROHR_BUILD").unwrap_or("own build");
            println!("hoerrohr {} ({build})", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["--list"] => mic::list(),
        #[cfg(unix)]
        ["sink"] => sink::run().map_err(|e| format!("the sink stopped: {e}")),
        #[cfg(unix)]
        ["install"] => install::install(),
        #[cfg(unix)]
        ["uninstall"] => install::uninstall(),
        #[cfg(windows)]
        ["sink" | "install" | "uninstall"] => Err("this part runs on the server".into()),
        _ => client::run(&client::Options::parse(args)?),
    }
}
