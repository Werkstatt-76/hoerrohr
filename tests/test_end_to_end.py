"""End to end without a microphone or a network: a stand-in `ssh` runs the sink locally and a
stand-in `sounddevice` produces a 440 Hz tone. The real shim, sink and client do the rest."""
import math
import os
import signal
import struct
import subprocess
import sys
import textwrap
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SHIM = ROOT / "server" / "arecord"
SINK = ROOT / "server" / "hoerrohr-sink"
RECORD = ["-f", "S16_LE", "-r", "16000", "-c", "1", "-t", "raw", "-q", "-"]


def rms(raw: bytes) -> float:
    n = len(raw) // 2
    samples = struct.unpack(f"<{n}h", raw[: n * 2])
    return math.sqrt(sum(s * s for s in samples) / max(n, 1))


def record(env: dict, seconds: float) -> bytes:
    p = subprocess.Popen([sys.executable, str(SHIM), *RECORD], stdout=subprocess.PIPE, env=env)
    time.sleep(seconds)
    p.send_signal(signal.SIGTERM)
    out, _ = p.communicate(timeout=5)
    assert p.returncode == 0
    return out


def test_version_and_probe(tmp_path):
    env = {**os.environ, "HOERROHR_SOCK": str(tmp_path / "mic.sock")}
    v = subprocess.run([sys.executable, str(SHIM), "--version"], env=env, capture_output=True)
    assert v.returncode == 0
    probe = subprocess.Popen([sys.executable, str(SHIM), "-f", "S16_LE", "-t", "raw", "/dev/null"],
                             env=env)
    time.sleep(0.3)
    assert probe.poll() is None  # still waiting, as Claude Code's 150 ms probe expects
    probe.send_signal(signal.SIGTERM)
    assert probe.wait(timeout=5) == 0


def test_no_microphone_connected(tmp_path):
    env = {**os.environ, "HOERROHR_SOCK": str(tmp_path / "mic.sock")}
    r = subprocess.run([sys.executable, str(SHIM), *RECORD], env=env, capture_output=True)
    assert r.returncode == 1 and b"no microphone connected" in r.stderr


def test_client_sink_shim(tmp_path):
    sock = tmp_path / "mic.sock"
    bin_dir, fake_py = tmp_path / "bin", tmp_path / "py"
    bin_dir.mkdir()
    fake_py.mkdir()
    ssh = bin_dir / "ssh"
    ssh.write_text('#!/bin/sh\nfor last; do :; done\nexec sh -c "$last"\n')
    ssh.chmod(0o755)
    (fake_py / "sounddevice.py").write_text(textwrap.dedent("""
        import math, struct, time
        def query_devices(device=None, kind=None):
            return {"name": "test tone"}
        class RawInputStream:
            def __init__(self, **kw): self.i = 0
            def start(self): pass
            def stop(self): pass
            def close(self): pass
            def read(self, n):
                time.sleep(n / 16000)
                b = b"".join(struct.pack("<h", int(8000 * math.sin(2 * math.pi * 440 * (self.i + k) / 16000))) for k in range(n))
                self.i += n
                return b, False
    """))
    env = {**os.environ, "HOERROHR_SOCK": str(sock),
           "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
           "PYTHONPATH": f"{fake_py}{os.pathsep}{ROOT / 'src'}"}
    client = subprocess.Popen(
        [sys.executable, "-u", "-m", "hoerrohr", "testhost", "--sink",
         f"{sys.executable} {SINK}"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    try:
        for _ in range(100):
            if sock.exists():
                break
            time.sleep(0.05)
        assert sock.exists(), "the sink never opened its socket"
        for _ in range(2):  # two recordings in a row: the mic must reopen
            audio = record(env, 1.5)
            assert len(audio) > 16000  # more than half a second of 16-bit audio
            assert 5000 < rms(audio) < 6500  # the tone, not silence or noise
            time.sleep(0.3)
    finally:
        client.terminate()
        log = client.communicate(timeout=5)[0].decode()
    assert log.count("[REC] microphone open") == 2
    assert log.count("microphone closed") >= 2
