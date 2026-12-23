#!/bin/sh
# The gate: run it before every commit. Nothing runs on GitHub (CLAUDE.md).
set -eu
cd "$(dirname "$0")/.."
cargo fmt --check
cargo clippy --quiet --locked --all-targets
# The code for the other systems, which this machine can check but not run.
for target in i686-unknown-linux-musl x86_64-pc-windows-gnu aarch64-apple-darwin; do
  rustup target add "$target" >/dev/null 2>&1
  cargo clippy --quiet --locked --target "$target"
done
cargo test --quiet --locked
if grep -rnP '[\x{2013}\x{2014}]' ./*.md src tests scripts; then
  echo "use plain hyphens, colons or commas instead of these dashes" >&2
  exit 1
fi
echo "all checks passed"
