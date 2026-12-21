<div align="center">

<img src="assets/logo.svg" alt="Hoerrohr logo" width="128">

# Hoerrohr

**Dictate to Claude Code on a remote server, with the microphone of the PC in front of you.**

English · [Deutsch](README.de.md)

[Install](#install) · [Use](#use) · [Troubleshooting](#troubleshooting) · [How it works](#how-it-works)

</div>

Claude Code can take dictation with `/voice`, but it listens to the machine it runs on. A server
you reach over SSH has no microphone. Hoerrohr (German for "ear trumpet") lends it yours.

<img src="assets/how-it-works.en.svg" alt="Your PC sends microphone audio over SSH to hoerrohr-sink on the server, which passes it to the stand-in arecord and on to Claude Code /voice. The server sends START and STOP back." width="100%">

- **Private:** the microphone is open only while you dictate. Hoerrohr never writes audio to disk.
- **Nothing to expose:** no ports, tokens or extra services. SSH does the authentication.
- **Same dictation:** Claude Code does the transcription, just as it does with a local microphone.

## Install

| | You need |
| --- | --- |
| **Server** | Linux without a sound card, Python 3, Claude Code |
| **PC** | Windows, macOS or Linux, Python 3.10 or newer, a microphone |
| **SSH** | `ssh myserver` logs in with a key, without asking for a password |

### 1. On the server

```sh
git clone https://github.com/Werkstatt-76/hoerrohr
hoerrohr/install-server.sh
```

Keep the cloned folder: the installer links `arecord` and `hoerrohr-sink` from it into
`~/.local/bin`. It warns you if your `PATH` would find another `arecord` first.

### 2. On your PC

```sh
pip install git+https://github.com/Werkstatt-76/hoerrohr
```

### 3. Choose a voice key

Over SSH, the default voice key (Space) also types spaces into your prompt. To use
<kbd>Alt</kbd>+<kbd>K</kbd> instead, add this to `~/.claude/keybindings.json` on the server:

```json
{
  "bindings": [
    {
      "context": "Chat",
      "bindings": { "space": null, "meta+k": "voice:pushToTalk" }
    }
  ]
}
```

## Use

1. **On your PC,** start Hoerrohr and leave it running:

   ```sh
   hoerrohr myserver
   ```

2. **In your usual SSH session,** start `claude` and turn dictation on:

   ```
   /voice tap
   ```

3. **Press <kbd>Alt</kbd>+<kbd>K</kbd>, speak, and press it again** to stop.

> [!IMPORTANT]
> Use `tap`, not hold. Over SSH, the terminal can't tell when you release a key.

To change the dictation language, open `/config` in Claude Code.

### Options

| Command | What it does |
| --- | --- |
| `hoerrohr myserver` | Connects, and reconnects if the connection drops |
| `hoerrohr --list` | Lists your microphones |
| `hoerrohr myserver --device 3` | Uses microphone 3 from that list |

## Troubleshooting

| What you see | What to do |
| --- | --- |
| `no microphone connected` | Start `hoerrohr myserver` on your PC and wait for `Connected to myserver`. |
| `ssh ended`, again and again | Run `ssh myserver` by itself. It must log in without a question. |
| Claude Code finds no microphone | On the server, `command -v arecord` must print a path in `~/.local/bin`. If not, put that folder first in your `PATH` and restart `claude`. |
| Spaces appear while you dictate | Space is still the voice key. See [step 3](#3-choose-a-voice-key). |
| The wrong microphone is used | Pick another one with `--list` and `--device`. |

## How it works

On Linux without a sound card, Claude Code records by running the program `arecord`. Hoerrohr
puts its own `arecord` in that place:

1. You press the voice key, and Claude Code runs `arecord`.
2. The stand-in connects to `hoerrohr-sink`, which sends `START` to your PC.
3. Your PC opens the microphone and streams the audio through its own SSH connection.
4. You press the key again. `STOP` goes back, and your PC closes the microphone.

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
rm ~/.local/bin/arecord ~/.local/bin/hoerrohr-sink
```

On your PC:

```sh
pip uninstall hoerrohr
```

</details>

## Development

```sh
pip install -e ".[test]"
python -m pytest
```

The tests replace `ssh` and the microphone with stand-ins (a 440 Hz tone), so they need neither a
network nor a sound card.

## Licence

[MIT](LICENSE). Made by [Werkstatt 76](https://werkstatt-76.de) in Karlsruhe. Not affiliated with
Anthropic.
