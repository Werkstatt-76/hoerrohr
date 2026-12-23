#!/bin/sh
# Builds the release binaries into dist/: static ones for Linux, named after `uname -m` (iSH says
# i686), and one for Windows.
# Windows needs mingw-w64. A Mac has to build its own (README.md).
set -eu
cd "$(dirname "$0")/.."
rm -rf dist && mkdir dist
HOERROHR_BUILD=$(git describe --always --dirty --exclude="*")
export HOERROHR_BUILD

# rust-lld and Rust's own musl are enough to link for every Linux processor from any other.
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
export CARGO_TARGET_I686_UNKNOWN_LINUX_MUSL_LINKER=rust-lld

build() {
  rustup target add "$1" >/dev/null 2>&1
  cargo build --quiet --release --locked --target "$1"
  cp "target/$1/release/$2" "dist/$3"
}
build x86_64-unknown-linux-musl hoerrohr hoerrohr-linux-x86_64
build aarch64-unknown-linux-musl hoerrohr hoerrohr-linux-aarch64
build i686-unknown-linux-musl hoerrohr hoerrohr-linux-i686
if command -v x86_64-w64-mingw32-gcc >/dev/null; then
  build x86_64-pc-windows-gnu hoerrohr.exe hoerrohr-windows-x86_64.exe
else
  echo "skipped Windows: no mingw-w64" >&2
fi
(cd dist && sha256sum -- * | tee SHA256SUMS)
