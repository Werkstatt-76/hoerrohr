#!/bin/sh
# Runs dist/hoerrohr-linux-i686 inside iSH itself, which also runs on Linux, and compares the audio
# that comes out with the audio that went in. SYSTEM.md, "What iSH lacks", says why this is needed.
#
#   scripts/test-ish.sh <iSH source, built with meson and ninja in build/> <Alpine x86 minirootfs.tar.gz>
set -eu
ISH=$(cd "$1/build" && pwd)
ROOTFS=$(realpath "$2")
cd "$(dirname "$0")/.."
WORK=$(mktemp -d)
trap 'kill "$RUNNING" 2>/dev/null || true; rm -rf "$WORK"' EXIT
RUNNING=

"$ISH/tools/fakefsify" "$ROOTFS" "$WORK/alpine"
put() { "$ISH/ish" -f "$WORK/alpine" /bin/sh -c "cat > $1; chmod +x $1"; }
# iSH reads files from outside through stdin only, and as text.
base64 dist/hoerrohr-linux-i686 | "$ISH/ish" -f "$WORK/alpine" /bin/sh -c \
  'base64 -d > /usr/bin/hoerrohr; chmod +x /usr/bin/hoerrohr'
put /usr/bin/ssh <<'IN'
#!/bin/sh
for last; do :; done
exec sh -c "$last"
IN
# `ssh testhost` runs this: it stands in for the shell that --shell opens.
put /usr/bin/testhost <<'IN'
#!/bin/sh
arecord -t raw - > /audio &
sleep 8
ls -l /proc/*/fd 2>/dev/null | grep -q "/dev/location" && echo "location held open"
killall arecord
sleep 1
echo "CAME OUT $(sha256sum < /audio)"
IN
put /test.sh <<'IN'
export HOME=/root PATH=/root/.local/bin:$PATH
hoerrohr install
touch /dev/location
hoerrohr testhost --shell
sleep 1
IN
"$ISH/ish" -f "$WORK/alpine" /bin/sh /test.sh < /dev/null > "$WORK/log" 2>&1 &
RUNNING=$!
sleep 5

link=$(grep -o 'localhost:7676/[0-9a-f]*/' "$WORK/log")
# The page: it asks for the events once it has the microphone, and that opens the shell.
curl -sN -m 20 "http://${link}events" > /dev/null &
sleep 3
head -c 32000 /dev/urandom > "$WORK/block"
for _ in 1 2 3; do
  curl -sSf -m 5 -H Expect: --data-binary "@$WORK/block" "http://${link}audio"
done
wait "$RUNNING" || true
RUNNING=
cat "$WORK/log"
sum=$(cat "$WORK/block" "$WORK/block" "$WORK/block" | sha256sum)
grep -qF "CAME OUT $sum" "$WORK/log" && echo "iSH: the audio came through unchanged"
