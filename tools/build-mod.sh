#!/bin/bash
# Builds the code of a mod (FOLDER/code, a library that uses rust/mods/api) and puts it into the mod's folder as mod.wasm.
#   tools/build-mod.sh FOLDER…          needs rustup's target wasm32-unknown-unknown
set -euo pipefail
R="$(cd "$(dirname "$0")/.." && pwd)/rust"
# The game puts the stack of the mod back after what it throws.
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-Clink-arg=--export=__stack_pointer"
for f in "$@"; do
  name=$(sed -n '/^\[package\]/,/^\[/s/^name *= *"\(.*\)".*/\1/p' "$f/code/Cargo.toml")
  cargo build --release --offline --quiet --target wasm32-unknown-unknown --target-dir "$R/target/mods" --manifest-path "$f/code/Cargo.toml"
  cp "$R/target/mods/wasm32-unknown-unknown/release/${name//-/_}.wasm" "$f/mod.wasm"
  echo "$f/mod.wasm: $(stat -c %s "$f/mod.wasm") bytes"
done
