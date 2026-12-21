#!/bin/sh
# Install the Hoerrohr server side for the current user: the arecord stand-in and the sink,
# both in ~/.local/bin. Claude Code must find this arecord first, so ~/.local/bin has to come
# before /usr/bin in the PATH of the shell that starts `claude`.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
BIN="$HOME/.local/bin"
mkdir -p "$BIN"
chmod 755 "$HERE/server/arecord" "$HERE/server/hoerrohr-sink"
ln -sf "$HERE/server/arecord" "$BIN/arecord"
ln -sf "$HERE/server/hoerrohr-sink" "$BIN/hoerrohr-sink"
echo "installed: $BIN/arecord, $BIN/hoerrohr-sink"
case ":$PATH:" in
  *":$BIN:"*) ;;
  *) echo "warning: $BIN is not in PATH; add it before starting claude" >&2 ;;
esac
found=$(command -v arecord || true)
if [ "$found" != "$BIN/arecord" ]; then
  echo "warning: 'arecord' resolves to $found, not the Hoerrohr shim; put $BIN first in PATH" >&2
fi
