#!/usr/bin/env bash
# Packs what the repositories may not hold but the work needs, for another computer of the owner: ../port-private.tar.zst (about 250 MB).
#   tools/pack-work.sh [OUT]
# PRIVATE: the original's decompiled code, its program and texts are inside. Carry it by USB stick or ssh; never upload it anywhere public.
# On the other computer: MACHINE_REPLICATION_GUIDE.md (tools/setup-machine.sh takes this file).
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; P="$(dirname "$M")"; OUT="$(realpath -m "${1:-$P/port-private.tar.zst}")"
case "$OUT" in "$M"/*) echo "not inside the repository: $OUT" >&2; exit 2 ;; esac
W="$(mktemp -d "$P/pack-work.XXXXXX")"; trap 'rm -rf "$W"' EXIT; D="$W/port-private"; mkdir -p "$D"/{outer,inner,home/cache}
put() { # FROM-FOLDER TO PATH...   (links stay links; what is not there is said)
  local from=$1 to=$2; shift 2
  for n in "$@"; do if [ -e "$from/$n" ]; then (cd "$from" && cp -a --parents "$n" "$to/"); else echo "not there, left out: $from/$n" >&2; fi; done; }
put "$P" "$D/outer" CLAUDE.md DECOMPILE_GUIDE.md PORT_PLAN.md PROFILING_GUIDE_LINUX.md RUST_MIGRATION_GUIDE.md terraria-reference
put "$M" "$D/inner" pristine runtime build-pristine oracle/mybase.txt reports/recorder/Recorder.exe scratch-repro/item-sizes.txt \
  scratch-repro/visual/{grid,pngcrop,pngdiff}.py rust/crates/trs_lang/src/map_legend.tsv rust/crates/trs_ui/src/{bestiary_entries.tsv,culture_collation.bin}
(cd "$M/scratch-repro/visual" 2>/dev/null && find . -maxdepth 1 -name '*.script' -print0) | while IFS= read -r -d '' f; do put "$M" "$D/inner" "scratch-repro/visual/${f#./}"; done
put "$HOME/.cache" "$D/home/cache" ref-sandbox-1 trs-appimage trs-windows
mkdir -p "$D/home/lang"; cp -a "${TRS_DATA:-$HOME/.local/share/terraria-rs}/lang/." "$D/home/lang/"
N="$HOME/.claude/projects/$(printf %s "$P" | tr -c 'A-Za-z0-9' -)/memory"; [ ! -d "$N" ] || cp -a "$N" "$D/home/memory"
git -C "$M" diff HEAD > "$D/uncommitted.patch"; git -C "$M" rev-parse HEAD > "$D/commit"
tar --zstd -C "$W" -cf "$OUT.new" port-private; mv "$OUT.new" "$OUT"; (cd "$(dirname "$OUT")" && sha256sum "$(basename "$OUT")" > "$(basename "$OUT").sha256"); chmod 600 "$OUT"; ls -l "$OUT"
