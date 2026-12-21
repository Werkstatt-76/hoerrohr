"""Hoerrohr client: lend this PC's microphone to Claude Code's /voice on a server you reach by SSH.

    hoerrohr myserver          # any host from your ssh config, or user@host

It keeps its own background ssh connection to the server and runs hoerrohr-sink there. The
microphone opens only while Claude Code records and closes when it stops. Audio travels only
inside that ssh connection. If the connection drops, it reconnects.
"""
import argparse
import subprocess
import sys
import threading
import time

import sounddevice as sd

RATE, CHANNELS, BLOCK = 16000, 1, 1024  # 1024 samples = 2048 bytes, the sink's block size
SINK = "python3 ~/.local/bin/hoerrohr-sink"  # placed there by install-server.sh


def run(host: str, device, sink: str) -> int:
    ssh = subprocess.Popen(
        ["ssh", "-T", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=3",
         "-o", "ClearAllForwardings=yes", host, sink],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0)
    recording = threading.Event()
    stream = None

    def pump():
        nonlocal stream
        while ssh.poll() is None:
            if not recording.is_set():
                close()  # only this thread touches the stream
                time.sleep(0.01)
                continue
            if stream is None:
                stream = sd.RawInputStream(samplerate=RATE, channels=CHANNELS, dtype="int16",
                                           blocksize=BLOCK, device=device)
                stream.start()
                print("\n[REC] microphone open", flush=True)
            data, _ = stream.read(BLOCK)
            try:
                ssh.stdin.write(bytes(data))
            except OSError:
                break
        close()

    def close():
        nonlocal stream
        if stream is not None:
            stream.stop()
            stream.close()
            stream = None
            print("[ - ] microphone closed", flush=True)

    worker = threading.Thread(target=pump, daemon=True)
    worker.start()
    for line in ssh.stdout:
        word = line.decode(errors="replace").strip()
        if word == "READY":
            print(f"Connected to {host}. Waiting for /voice in Claude Code.", flush=True)
        elif word == "START":
            recording.set()
        elif word == "STOP":
            recording.clear()
    recording.clear()
    code = ssh.wait()
    worker.join(timeout=2)
    return code


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("host", nargs="?", help="ssh host, for example myserver or user@203.0.113.7")
    ap.add_argument("--device", default=None, help="input device name or index (see --list)")
    ap.add_argument("--list", action="store_true", help="list input devices and exit")
    ap.add_argument("--sink", default=SINK, help="remote command that runs the sink")
    a = ap.parse_args()
    if a.list:
        print(sd.query_devices())
        return 0
    if not a.host:
        ap.error("give the ssh host, for example: hoerrohr myserver")
    device = int(a.device) if a.device and a.device.isdigit() else a.device
    print(f"Mic: {sd.query_devices(device, 'input')['name']}. Ctrl+C to quit.")
    try:
        while True:
            code = run(a.host, device, a.sink)
            print(f"ssh ended (code {code}); reconnecting in 5 s", flush=True)
            time.sleep(5)
    except KeyboardInterrupt:
        return 0


if __name__ == "__main__":
    sys.exit(main())
