<div align="center">

<img src="assets/logo.svg" alt="Hoerrohr logo" width="128">

# Hoerrohr

**Dictate to Claude Code on a remote server, with the microphone of the device in front of you.**

English · [Deutsch](README.de.md)

[Install](#install) · [Use](#use) · [Troubleshooting](#troubleshooting) · [How it works](#how-it-works)

</div>

Claude Code can take dictation with `/voice`, but it listens to the machine it runs on. A server
you reach over SSH has no microphone. Hoerrohr (German for "ear trumpet") lends it yours.

<img src="assets/how-it-works.en.svg" alt="Your PC sends microphone audio over SSH to hoerrohr sink on the server, which passes it to the stand-in arecord and on to Claude Code /voice. The server sends START and STOP back." width="100%">

- **Small and fast:** one file of about half a megabyte, written in Rust.
- **Private:** the microphone is open only while you dictate. Hoerrohr never writes audio to disk.
- **Nothing to expose:** no ports, tokens or extra services. SSH does the authentication.
- **Same dictation:** Claude Code does the transcription, just as it does with a local microphone.

## Install

| | You need |
| --- | --- |
| **Server** | Linux without a sound card, Claude Code |
| **Your device** | Windows, macOS, Linux, or an iPhone or iPad with [iSH](https://ish.app) |
| **SSH** | `ssh myserver` logs in with a key, without asking for a password |

### 1. On the server

```sh
curl -fLo hoerrohr https://github.com/Werkstatt-76/hoerrohr/releases/latest/download/hoerrohr-linux-$(uname -m)
chmod +x hoerrohr
./hoerrohr install
```

This puts `hoerrohr` and its stand-in `arecord` into `~/.local/bin`. It tells you if that folder
has to come first in your `PATH`.

### 2. On your device

**Windows** (PowerShell):

```powershell
curl.exe -fLo hoerrohr.exe https://github.com/Werkstatt-76/hoerrohr/releases/latest/download/hoerrohr-windows-x86_64.exe
```

**Linux, and iSH on iPhone and iPad:**

```sh
wget -O /usr/local/bin/hoerrohr https://github.com/Werkstatt-76/hoerrohr/releases/latest/download/hoerrohr-linux-$(uname -m)
chmod +x /usr/local/bin/hoerrohr
```

In iSH, also run `apk add openssh-client`. On Linux, put `sudo` in front of both lines.

**macOS** (needs [Rust](https://rustup.rs)):

```sh
cargo install --git https://github.com/Werkstatt-76/hoerrohr
```

### 3. Choose a voice key

Over SSH, the default voice key (Space) also types spaces into your prompt. To use
<kbd>Ctrl</kbd>+<kbd>Q</kbd> instead, add this to `~/.claude/keybindings.json` on the server:

```json
{
  "bindings": [
    {
      "context": "Chat",
      "bindings": { "space": null, "ctrl+q": "voice:pushToTalk" }
    }
  ]
}
```

## Use

1. **On your device,** start Hoerrohr and leave it running (on Windows: `.\hoerrohr.exe myserver`):

   ```sh
   hoerrohr myserver
   ```

2. **In your usual SSH session,** start `claude` and turn dictation on:

   ```
   /voice tap
   ```

3. **Press <kbd>Ctrl</kbd>+<kbd>Q</kbd>, speak, and press it again** to stop.

> [!IMPORTANT]
> Use `tap`, not hold. Over SSH, the terminal can't tell when you release a key.

To change the dictation language, open `/config` in Claude Code.

### In a single window

With `--shell`, Hoerrohr opens your usual SSH session itself and works silently behind it. When you
log out, both end:

```sh
hoerrohr myserver --shell
```

### On an iPhone or iPad

iSH can't use the microphone, but Safari can:

1. In iSH, run `hoerrohr myserver --shell`. It shows a link and copies it.
2. Open the link in Safari, tap **Allow microphone** and leave the page open.
3. Go back to iSH. Your SSH session is open: start `claude` and dictate. For the voice key, tap the
   Ctrl key above the keyboard, then <kbd>Q</kbd>.

The page sends audio only while you dictate, and only to Hoerrohr on the same device.

> [!NOTE]
> The first time, iOS asks whether iSH may use your location. Allow it: without that, iOS freezes iSH
> while you are in Safari, and the page never loads. Hoerrohr never reads your location. iOS shows
> its location symbol for as long as Hoerrohr runs.

### Options

| Command | What it does |
| --- | --- |
| `hoerrohr myserver` | Connects, and reconnects if the connection drops |
| `hoerrohr myserver --shell` | Also opens your SSH session in the same window |
| `hoerrohr --list` | Lists your microphones |
| `hoerrohr myserver --device 3` | Uses microphone 3 from that list (not on macOS) |
| `hoerrohr myserver --web` | Uses the browser's microphone, as in iSH (not on Windows) |
| `hoerrohr myserver --from "<command>"` | Takes the audio from a program: raw, signed 16 bit, 16 kHz, mono |

## Troubleshooting

| What you see | What to do |
| --- | --- |
| `no microphone connected` | Start `hoerrohr myserver` on your device and wait for `Connected to myserver`. |
| `ssh could not connect`, again and again | Run `ssh myserver` by itself. It must log in without a question. |
| Claude Code finds no microphone | On the server, `command -v arecord` must print a path in `~/.local/bin`. If not, put that folder first in your `PATH` and restart `claude`. |
| `--shell`, but nothing is recorded | Run Hoerrohr without `--shell`: then it shows its messages. |
| Spaces appear while you dictate | Space is still the voice key. See [step 3](#3-choose-a-voice-key). |
| `the page sent no audio` | Open the newest link again and tap **Allow microphone**. |
| On an iPhone, the page never loads | In the iOS settings, allow iSH to use your location. Then start Hoerrohr again and open the new link. |
| The wrong microphone is used | Pick another one with `--list` and `--device`. |

## How it works

On Linux without a sound card, Claude Code records by running the program `arecord`. Hoerrohr
puts its own `arecord` in that place:

1. You press the voice key, and Claude Code runs `arecord`.
2. The stand-in connects to `hoerrohr sink`, which sends `START` to your device.
3. Your device opens the microphone and streams the audio through its own SSH connection.
4. You press the key again. `STOP` goes back, and your device closes the microphone.

[SYSTEM.md](SYSTEM.md) has the details.

> [!NOTE]
> Claude Code's use of `arecord` is undocumented, so an update can break Hoerrohr. Last checked
> with Claude Code 2.1.319.

<details>
<summary><b>Why not <code>ssh -R</code>?</b></summary>

<br>

A reverse port forward looks like the obvious way. In our tests, though, the OpenSSH built into
Windows (9.9) opened the forwarded connection inside an interactive session and moved no data
through it. A separate SSH connection that carries only the audio avoids the problem.

</details>

<details>
<summary><b>Uninstall</b></summary>

<br>

On the server:

```sh
~/.local/bin/hoerrohr uninstall
```

On your device, delete the file. On a Mac, run `cargo uninstall hoerrohr`.

</details>

## Development

```sh
cargo run -- myserver    # try it
scripts/check.sh         # every check and test
scripts/build.sh         # the binaries, into dist/
```

The tests replace `ssh` and the microphone with stand-ins, so they need neither a network nor a
sound card. [CLAUDE.md](CLAUDE.md) has the rules and a map of the code.

## Licence

[MIT](LICENSE). Made by [Werkstatt 76](https://werkstatt-76.de) in Karlsruhe. Not affiliated with
Anthropic.
