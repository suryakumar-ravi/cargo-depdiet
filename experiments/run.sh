#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
case "${1:-}" in
  filetime) name=filetime-0.2.25 ;;
  unicode-segmentation) name=unicode-segmentation-1.12.0 ;;
  *) echo 'usage: sh experiments/run.sh filetime|unicode-segmentation [--bench]' >&2; exit 2 ;;
esac
cargo build --locked
tmp=$(mktemp -d)
echo "Working directory: $tmp"
curl -fsSL "https://static.crates.io/crates/$1/$name.crate" -o "$tmp/archive.crate"
tar -xf "$tmp/archive.crate" -C "$tmp"
cp "experiments/$name.lock" "$tmp/$name/Cargo.lock"
cargo fetch --locked --manifest-path "$tmp/$name/Cargo.toml" --target "$(rustc -vV | sed -n 's/^host: //p')"
target/debug/cargo-depdiet "${2:---verify}" "$tmp/$name"
