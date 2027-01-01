#!/usr/bin/env bash
# Build the fontman command and put it where the installers pick it up.
# Then: npm run tauri build -- --config src-tauri/tauri.release.conf.json
set -euo pipefail
cd "$(dirname "$0")/.."
target=$(rustc -vV | sed -n 's/^host: //p')
ext=""; case "$target" in *windows*) ext=".exe" ;; esac
cargo build --release -p fontman
mkdir -p src-tauri/binaries
cp "target/release/fontman$ext" "src-tauri/binaries/fontman-$target$ext"
