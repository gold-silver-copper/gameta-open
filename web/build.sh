#!/usr/bin/env bash
# Compiles packages of the workspace for the browser into dist/PACKAGE/:
#   web/build.sh PACKAGE...
# Each becomes a page of its own (web/play.html) that web/programs.json's
# entries open. Needs the wasm32-unknown-unknown target.
set -euo pipefail
cd "$(dirname "$0")/.."

# The tool that writes a module's JavaScript must be the very version of the
# wasm-bindgen the module was compiled with.
version=$(cargo metadata --format-version 1 --locked --filter-platform wasm32-unknown-unknown |
  jq -r '[.packages[] | select(.name == "wasm-bindgen") | .version] | first')
tools="$PWD/target/web-tools"
fetch() { # URL: unpacked into tools/
  curl --fail --silent --show-error --location --retry 3 "$1" | tar -xz -C "$tools"
}
bindgen="$tools/wasm-bindgen-$version-x86_64-unknown-linux-musl/wasm-bindgen"
binaryen=version_125
opt="$tools/binaryen-$binaryen/bin/wasm-opt"
mkdir -p "$tools"
[ -x "$bindgen" ] ||
  fetch "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$version/wasm-bindgen-$version-x86_64-unknown-linux-musl.tar.gz"
[ -x "$opt" ] ||
  fetch "https://github.com/WebAssembly/binaryen/releases/download/$binaryen/binaryen-$binaryen-x86_64-linux.tar.gz"

# Four numbers at a time, as natively (every browser since Safari 16.4, 2023).
export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+simd128"
for package in "$@"; do
  bin=$(jq -r --arg p "$package" 'map(select(.package == $p))[0].bin // $p' web/programs.json)
  cargo build --locked --profile web --target wasm32-unknown-unknown -p "$package" --bin "$bin"
  out="dist/$package"
  mkdir -p "$out"
  "$bindgen" --target web --no-typescript --out-name game --out-dir "$out" \
    "target/wasm32-unknown-unknown/web/$bin.wasm"
  "$opt" --no-inline="*cello*body*" --no-inline="*cello*string*" -O3 -g --all-features -o "$out/game.opt" "$out/game_bg.wasm"
  mv "$out/game.opt" "$out/game_bg.wasm"
  hash=$(sha256sum "$out/game.js" "$out/game_bg.wasm" | sha256sum | cut -c1-12)
  sed "s/__BUILD_HASH__/$hash/g" web/play.html > "$out/index.html"
  ls -l "$out"
done
