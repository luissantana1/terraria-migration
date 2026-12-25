#!/usr/bin/env bash
# Plan 75, 15b-0: writes the state of the running game as Rust types into rust/crates/trs_game/src/state/, from state.txt, and the gameplay code of play.txt beside them. About 20 s.
#   run-state.sh [--check]     --check: only say whether the files there are what the translator writes
# Needs build-pristine/refs.rsp (tools/build-pristine.sh).
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
M="$(cd "$(dirname "$0")/../.." && pwd)"; H="$M/tools/worldgen-translate"; O="$M/reports/worldgen-translate"; OUT="$M/rust/crates/trs_game/src/state"
"$H/build.sh"
rm -rf "$O/state"; mkdir -p "$O/state"
dotnet "$O/translate.exe" "$M/build-pristine/refs.rsp" "$H/state.txt" "$O/state" state "$H/play.txt"
# The files side by side, the largest first; mod.rs by itself, or rustfmt would go through all of them again.
F=(rustfmt --edition 2021 --config max_width=160,use_small_heuristics=Max)
if [ -z "${NOFMT:-}" ]; then
  ls -S "$O"/state/*.rs | grep -v '/mod.rs$' | xargs -P 5 -n 4 "${F[@]}"
  mkdir -p "$O/alone"; (cd "$O/alone" && "${F[@]}" < "$O/state/mod.rs" > "$O/mod.rs") && mv "$O/mod.rs" "$O/state/mod.rs"
fi
# The third column of left_out.txt: the step that takes the field over (left_out_steps.txt). A field without one, or a rule no field fits, is an error.
awk -F'\t' -v OFS='\t' '
  FNR == NR { if ($0 !~ /^#/ && NF) { n++; p[n] = $1; s[n] = $2 } next }
  { for (i = 1; i <= n; i++) {
      if (p[i] ~ /^=/) ok = index($2, substr(p[i], 2)) == 1
      else if (p[i] ~ /\*$/) ok = index($1, substr(p[i], 1, length(p[i]) - 1)) == 1
      else ok = $1 == p[i]
      if (ok) { print $1, $2, s[i]; used[i] = 1; next } }
    print "no step for the field " $1 " (" $2 ")" > "/dev/stderr"; bad = 1 }
  END { for (i = 1; i <= n; i++) if (!used[i]) { print "no field fits the rule " p[i] > "/dev/stderr"; bad = 1 } exit bad }
' "$H/left_out_steps.txt" "$O/state/left_out.txt" > "$O/left_out.txt"
mv "$O/left_out.txt" "$O/state/left_out.txt"
if [ "${1:-}" = --check ]; then
  diff -r "$O/state" "$OUT" > /dev/null && echo "the state files are up to date" || { echo "the state files differ from the translator's output" >&2; exit 1; }
else
  mkdir -p "$OUT"; rsync -r --checksum --delete "$O/state/" "$OUT/"
fi
