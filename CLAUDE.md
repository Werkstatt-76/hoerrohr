# Hoerrohr: project index

Standing rules, and a pointer to the document that owns each subject. Start with README.md.

## Rules

1. **The microphone is open only while Claude Code records.** Everything else is negotiable.
2. **No dependencies.** The binary has to stay small, static and quick to audit. Reach for a crate
   only when the alternative is worse than owning its code, and say why here.
3. **Audio is never written to disk or to a log.**
4. **No listening port that another machine can reach.** SSH is the only way in or out; the page
   for iSH listens on localhost, behind a random key.
5. **Run the gate before every commit:** `scripts/check.sh`. No GitHub Actions or other hosted CI.
   After a change to the client, also run `scripts/test-ish.sh`.
6. **In code that runs in iSH, never wait on a channel, a condition variable or `thread::sleep`**
   (SYSTEM.md, "What iSH lacks").
7. **README.md and README.de.md change together**, and so do the two diagrams in `assets/`.
8. **One owner per subject** (below). A fact goes into the document that owns it; no stray Markdown.
9. **Clean as you go:** a change deletes what it makes obsolete.
10. **This repository is public:** no host names, addresses, paths or names from real machines.
11. No emojis and no long dashes. No AI attribution in commit messages.

## Where everything is

| Subject | Owner |
| --- | --- |
| What it is, installing, using, troubleshooting | README.md, README.de.md |
| How the parts talk, each system's microphone, iSH's limits | SYSTEM.md |
| Why a line of code is the way it is | the comment beside it |
| Rules for working here | this file |

```
src/main.rs      picks the part: client, sink, install, or the stand-in arecord
src/client.rs    the PC: one SSH connection, audio on request
src/sink.rs      the server end of that connection
src/shim.rs      the stand-in arecord
src/install.rs   puts the server side into ~/.local/bin
src/wire.rs      the audio format and words the parts share
src/mic/         where audio comes from: one file per source, and the page for the browser
tests/           the whole path, without a network or a microphone
scripts/         check.sh (the gate), build.sh (release binaries), test-ish.sh
assets/          the logo and the README diagrams
```
