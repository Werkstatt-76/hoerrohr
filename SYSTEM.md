# How Hoerrohr works

## The parts

One binary plays all of them:

| Part | Runs on | Started by |
| --- | --- | --- |
| client: `hoerrohr <host>` | your PC, tablet or phone | you |
| sink: `hoerrohr sink` | the server | the client, over SSH |
| stand-in: `arecord`, a link to `hoerrohr` | the server | Claude Code |

## The protocol

- **Client to sink,** on the SSH connection's stdin: raw audio, signed 16 bit little endian, 16 kHz,
  mono. This is the format Claude Code asks `arecord` for. There is no framing. The sink holds back
  a single odd byte, so a recording always starts on a whole sample.
- **Sink to client,** on its stdout: the lines `READY`, `START` and `STOP`.
- **Stand-in to sink:** the Unix socket `~/.cache/hoerrohr/mic.sock` (`HOERROHR_SOCK` changes it),
  which only its owner can open. Connecting is `START`, closing is `STOP`.

When a second client connects, it takes the socket over. The first one stays connected, but hears
nothing. When a client leaves, its sink reads the end of stdin and removes the socket, unless a
newer sink owns it by then.

## When the network stalls

The client queues up to 10 s of audio and keeps listening for `STOP`, so the microphone closes as
soon as the word arrives. If the connection is dead, no word arrives: ssh notices after about 45 s
(`ServerAliveInterval`), and then the microphone closes too.

## With --shell

The client first waits for its microphone (in the browser, for the page to have it) and for
`READY`. Only then does it start `ssh <host>` on the same screen. From there on it prints nothing,
and when it has to reconnect, its own SSH connection may not ask for anything either
(`BatchMode=yes`). It ends with the shell, and with the shell's exit code.

## How Claude Code calls arecord

Observed on Linux without a sound card, and undocumented:

| Call | The stand-in's answer |
| --- | --- |
| `arecord --version` | exit code 0 |
| `arecord ... /dev/null`, ended after 150 ms | waits, and leaves the microphone alone |
| `arecord -f S16_LE -r 16000 -c 1 -t raw -q -` | audio until SIGTERM, then exit code 0 |

## The microphones

| System | Source | Notes |
| --- | --- | --- |
| Windows | waveIn (winmm) | converts to our format itself |
| macOS | AudioQueue | converts itself; uses the input chosen in System Settings |
| Linux | `arecord`, `parec` or `pw-record` | whichever is installed; no sound library to link |
| iSH on iOS | the browser on the same device | see below |
| any | `--from <command>` | any program that writes our format to stdout |

## iSH

iSH gives programs no access to the microphone
([ish-app/ish#1578](https://github.com/ish-app/ish/issues/1578)). So the client serves a page on
`http://localhost:7676/<random key>/`. Browsers allow the microphone on localhost. The page mixes
its input down to our format and posts it back in blocks of 100 ms, but only between the events
`rec` and `idle`. In between, its audio track is switched off and nothing leaves the page.

Safari keeps recording while iSH is in front (tried on an iPhone on 2026-12-23). The other way
round, iOS freezes iSH soon after another app comes to the front, and then the page cannot load.
iSH keeps running only while it follows the location, and it does that for as long as
`/dev/location` is open. So the client holds that file open and never reads it.

### What iSH lacks

iSH implements part of the Linux system calls. What matters here (checked on 2026-12-23 with its
source at 35bf43d):

| Missing | What Rust's standard library then does | Used instead |
| --- | --- | --- |
| `clock_nanosleep` | `thread::sleep` panics | `sleep` from the C library |
| `FUTEX_WAIT_BITSET` | channels, condition variables and `park` return at once, so waiting burns the battery | pipes and sockets |
| `SO_RCVTIMEO` | `set_read_timeout` fails | `poll` |

A mutex works as long as nobody holds it for long.
