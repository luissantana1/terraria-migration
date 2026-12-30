#!/usr/bin/env bash
# Turns a mod of tModLoader into a mod of the port.
#   ./translate.sh FILE.tmod [OUT]      OUT (default work/mods) gets the mod's folder, ready for Saves/Mods; report.md in it says what was not taken over
#   ./translate.sh --look FILE.tmod     only says what is in the file
# With tModLoader's own folder (TRS_TML=folder, or linked as refs/) all of its names are known, without it only those of shape/tModLoader.cs.
# PORT=folder: the port's repository, when it is not the folder above. TRS_IDS=file: its lang/en-US/idfields.tsv. TRS_HOST=program: its trs_host.
# The mods it needs are looked for in TRS_TMODS (folders, one in a line; without it Steam's and tModLoader's own) and beside the file, and translated first.
# Ends with 3 when nothing in the mod can be translated yet, with 4 when a mod it needs is not there. The port's launcher runs this and shows the lines
# that begin with "step: ", and "progress: WHOLE STEP" (0 to 1) as a bar, "doing: " under it; what stands between "needed: NAME TITLE" and "ended: CODE" is about a mod that is needed.
set -euo pipefail
H="$(cd "$(dirname "$0")" && pwd)"
# From the packed one (pack.sh): .NET and Rust lie in its own folder, and it is built already.
if [ -x "$H/tools/dotnet/dotnet" ]; then export DOTNET_ROOT="$H/tools/dotnet" PATH="$H/tools/dotnet:$H/tools/rust/bin:$PATH" CARGO_HOME="$H/work/cargo"; unset RUSTUP_TOOLCHAIN RUSTC RUSTC_WRAPPER
else export DOTNET_ROOT="${DOTNET_ROOT:-$HOME/.dotnet}" PATH="$HOME/.dotnet:$HOME/.cargo/bin:$PATH"; fi
PORT="$(realpath "${PORT:-$H/..}")"
[ $# -ge 1 ] || { sed -n 2,10p "$0"; exit 2; }
for p in dotnet cargo python3; do command -v $p > /dev/null || { echo "$p is missing on this computer"; exit 2; }; done
[ -d "$H/tools" ] || "$H/build.sh" > /dev/null
[ "$1" != --look ] || exec dotnet "$H/bin/tmod.dll" look "$2"
F="$(realpath "$1")"; OUT="$(realpath -m "${2:-$H/work/mods}")"; B="$(basename "$F" .tmod)"; W="$H/work/$B"; REFS="${TRS_TML:-$H/refs}"
IDS="${TRS_IDS:-$HOME/.local/share/terraria-rs/lang/en-US/idfields.tsv}"; [ -f "$IDS" ] || IDS="$PORT/dist/Terraria-port-data/lang/en-US/idfields.tsv"
[ -f "$IDS" ] || { echo "idfields.tsv is missing: start the port once, or TRS_IDS=file"; exit 2; }
HOST="${TRS_HOST:-$PORT/rust/target/release/trs_host}"
# One at a time: they share the folder of what is built.
mkdir -p "$H/work" "$W" "$OUT"; [ -n "${TRS_LOCKED-}" ] || { exec 7> "$H/work/lock"; flock 7; }
export TRS_LOCKED=1 TRS_OUT="$OUT"
# The game puts the stack of the mod back after what it throws.
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-Clink-arg=--export=__stack_pointer"
# How far it is, once a second: `step FROM TO SECONDS WORDS`, the part of the whole that the step is, and how long it takes about. The reading says itself
# how much is done (TRS_PART); of the rest only the time is known, so that bar slows down when it takes longer. A mod that is needed has a part of the whole.
# What it is at within the step is in that file too; else it is SAYS and for how long.
export TRS_PART="$W/part"; read -r LO HI <<< "${TRS_SPAN:-0 1}"; BAR=
still() { [ -z "$BAR" ] || { kill "$BAR" 2> /dev/null; wait "$BAR" 2> /dev/null; } || true; BAR=; }
trap still EXIT
step() {
  still; rm -f "$TRS_PART"; echo "step: ${*:4}"
  ( t=0; while :; do
      p=; at=; [ ! -s "$TRS_PART" ] || read -r p at < "$TRS_PART" || true
      echo "doing: ${at:-${SAYS:+$SAYS, }$t s so far}"
      awk -v p="$p" -v t=$t -v e="$3" -v a="$1" -v b="$2" -v lo="$LO" -v hi="$HI" 'BEGIN { x = t / e; if (p == "") p = x < 0.8 ? x : 1 - 0.2 * exp((0.8 - x) * 5); printf "progress: %.4f %.4f\n", lo + (hi - lo) * (a + (b - a) * p), p }'
      t=$((t + 1)); sleep 1
    done ) 7>&- & BAR=$!
}
if [ -z "${TRS_NEEDS+x}" ]; then
  echo "step: looking for the mods it needs"
  code=0; dotnet "$H/bin/tmod.dll" needs "$F" "$H/work" "$OUT" "${TRS_TMODS-$HOME/.local/share/Steam/steamapps/workshop/content/1281930
${XDG_DATA_HOME:-$HOME/.local/share}/Terraria/tModLoader/Mods}" > "$W/needs.tsv" || code=$?
  [ $code = 0 ] || { cat "$W/needs.tsv"; exit $code; }
  all=""; n=$(grep -c "^todo" "$W/needs.tsv") || true; k=0
  # Each that is needed has a tenth, all of them at most half.
  each=$(awk -v n="$n" 'BEGIN { print (n > 5 ? 0.5 / n : 0.1) }')
  while IFS=$'\t' read -r state file name title; do
    if [ "$state" = todo ]; then
      echo "needed: $name $title"; code=0
      TRS_SPAN="$(awk -v k=$k -v e="$each" 'BEGIN { print k * e, (k + 1) * e }')" TRS_NEEDS="$all" "$H/translate.sh" "$file" "$OUT" < /dev/null || code=$?
      echo "ended: $code"; k=$((k + 1))
    fi
    all+="$file"$'\n'
  done < "$W/needs.tsv"
  export TRS_NEEDS="$all"; LO=$(awk -v k=$k -v e="$each" 'BEGIN { print k * e }')
fi
# The new folder is made beside and put in place whole; only one that was made by the translator is replaced.
S="$W/try"; T="$S/mod"; rm -rf "${S:?}"; mkdir -p "$T"; rm -f "$W/refused.tsv" "$W/unwanted.tsv" "$W/strange.tsv"
read_mod() {
  # Pictures and sounds of an earlier try stay.
  find "$T" -mindepth 1 -maxdepth 1 ! -name Images ! -name Sounds -exec rm -rf {} +
  dotnet "$H/bin/tmod.dll" translate "$F" "$W" "$T" "$IDS" "$H/bin/shape" "$REFS" > "$W/last.log" 2>&1 || { tail -5 "$W/last.log"; exit 1; }
}
# The game's look at it, with the mods it names beside it; what is wrong with those is not its fault.
look() {
  local bad=0 n d todo; find "$S" -maxdepth 1 -type l -delete
  todo=$(sed -n 's/^needs = \[\(.*\)\]$/\1/p' "$T/mod.toml" | tr -d '",')
  while [ -n "$todo" ]; do
    d=$todo; todo=
    for n in $d; do [ -e "$S/$n" ] || { ln -s "$OUT/$n" "$S/$n"; todo+=" $(sed -n 's/^needs = \[\(.*\)\]$/\1/p' "$OUT/$n/mod.toml" | tr -d '",')"; }; done; todo="${todo# }"; todo="${todo% }"
  done
  "$HOST" --check-mods "$S" > "$W/check.all" 2>&1 || bad=1
  cp "$W/check.all" "$W/check.log"
  for d in $(find "$S" -maxdepth 1 -type l); do n="$(basename "$d")"; sed -i -E "/^(folder )?$n( [^ ]*)?: NOT LOADED/d;/MISTAKE.*the mod $n failed/Id" "$W/check.log"; done
  [ $bad = 0 ] || ! grep -q "NOT LOADED\|MISTAKE" "$W/check.log"
}
step 0 0.45 60 "reading its code and pictures"
read_mod; rm -f "$W/nothing"
size() { du -cb "$T"/code/src/*.rs 2> /dev/null | awk 'END { if ($1 < 1e5) printf "a little code"; else printf "%.1f MB of code", $1 / 1e6 }'; }
# About the seconds the compiler takes, by the size of the code.
long() { du -cb "$T"/code/src/*.rs 2> /dev/null | awk 'END { print 4 + int($1 / 330000) }'; }
[ -d "$T/code" ] || [ -n "$(find "$T" -maxdepth 1 -name '*.toml' ! -name mod.toml -print -quit)" ] || {
  # The kinds of classes it is made of, for the game's page.
  kinds=$(sed -n 's/^- \*\*.*\*\*: \([A-Za-z<>]*\): this kind of class is not translated yet.*/\1/p' "$W/report.md" 2>/dev/null | grep -vx Mod | sort -u | paste -sd, | sed 's/,/, /g') || true
  # Or, where the classes are known, the methods the port does not call.
  [ -n "$kinds" ] || kinds=$(sed -nE 's/^- \*\*[A-Za-z0-9_]+\.([A-Za-z]+)\*\*: the port has no place.*/\1/p' "$W/report.md" 2>/dev/null | sort -u | head -5 | paste -sd, | sed 's/,/, /g') || true
  on=$(sed -nE 's/^- \*\*.*: it is built on .* of the mod ([A-Za-z0-9_]+), whose.*/\1/p' "$W/report.md" 2>/dev/null | sort -u | paste -sd, | sed 's/,/ and /g') || true
  [ -z "$on" ] || kinds="classes built on the code of $on${kinds:+, $kinds}"
  [ -z "$kinds" ] || echo "made of: $kinds"
  # So that it is not tried again for each mod that needs it.
  echo "$(sed -n 's/^version = "\(.*\)"/\1/p' "$T/mod.toml") $(cat "$H/made")" > "$W/nothing"
  echo "nothing in this mod can be translated yet"; exit 3; }
# What the game's loader or the Rust compiler does not take is left out, reported, and tried again: one thing must not cost the whole mod.
if [ -x "$HOST" ]; then
  SAYS="its items, creatures and tiles" step 0.45 0.55 20 "looking at it as the game does"
  for round in $(seq 6); do
    found=
    for try in $(seq 200); do
      # Only reading: its code is not built yet.
      look && break
      python3 "$H/settle.py" content "$T" "$W/check.log" "$W/unwanted.tsv" || break
      found=1
    done
    # Its code must not name what is left out.
    [ -n "$found" ] || break; step 0.47 0.55 40 "reading it again, without what the game refuses"; read_mod
  done
fi
N="$(sed -n 's/^name = "\(.*\)"/\1/p' "$T/mod.toml")"; D="$OUT/$N"
build_code() {
  [ -d "$T/code" ] || return 0
  for try in $(seq 12); do
    if [ $try = 1 ]; then SAYS="$(size)" step ${1:-0.55 0.80} $(long) "building its code"; else SAYS="$(size)" step ${1:-0.55 0.80} $(long) "building its code again, without what the compiler refuses"; fi
    if cargo build --release --offline --quiet --message-format short --target wasm32-unknown-unknown --target-dir "$H/work/target" --manifest-path "$T/code/Cargo.toml" 2> "$W/cargo.log"; then
      cp "$H/work/target/wasm32-unknown-unknown/release/$N.wasm" "$T/mod.wasm"; return 0
    fi
    python3 "$H/settle.py" code "$T/code/src" "$W/cargo.log" "$W/refused.tsv" || { tail -3 "$W/cargo.log"; exit 1; }
    read_mod; [ -d "$T/code" ] || return 0
  done
  echo "the Rust compiler still refuses something: $W/cargo.log"; exit 1
}
build_code
if [ -x "$HOST" ]; then
  for try in $(seq 10); do
    SAYS="all its functions run once" step 0.80 0.90 15 "trying it without a window"
    found=
    for once in $(seq 200); do
      look && break
      python3 "$H/settle.py" content "$T" "$W/check.log" "$W/unwanted.tsv" || break
      found=1
    done
    if python3 "$H/settle.py" names - "$W/check.log" "$W/strange.tsv"; then found=1; fi
    [ -n "$found" ] || break
    step 0.90 0.93 60 "reading it again, without what the game does not know"; read_mod; build_code "0.93 1"
  done
  if grep -q "NOT LOADED" "$W/check.log"; then grep -m1 -o "NOT LOADED: .*" "$W/check.log" | sed 's/NOT LOADED/the game does not take it/'; exit 1; fi
fi
cp "$W/report.md" "$T/report.md"
if [ -e "$D" ]; then grep -qs "by the mod translator" "$D/mod.toml" || { echo "$D is there and not from the translator: nothing replaced"; exit 1; }; rm -rf "${D:?}"; fi
mv "$T" "$D"
# Its code can depend on a part that is left out: the game then leaves that function out, and the one who marked the mod should know.
stops=""; bad=$(grep -i "MISTAKE.* the mod .* failed" "$W/check.log" | sort -u) || true
if grep -qi "is switched off until" <<< "$bad"; then
  stops="; BUT its code stops with a mistake and the game switches it off"; printf '\n## It does not work yet\n\nIts code stops with mistakes as soon as it runs, because of what is left out above. The game switches it off then.\n' >> "$D/report.md"
elif [ -n "$bad" ]; then
  stops="; $(wc -l <<< "$bad") of its functions stop with a mistake and are left out by the game"; printf '\n## Functions that stop with a mistake\n\nThe game leaves these out as soon as they fail; the rest of the mod goes on.\n\n%s\n' "$(sed 's/^/- /' <<< "$bad")" >> "$D/report.md"
fi
sed -n "/^taken over/s/\$/$stops/p;/^not taken/p" "$W/last.log"; grep "MISTAKE" "$W/check.log" | head -3 || true
echo "$D"
