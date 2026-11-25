#!/usr/bin/env bash
# Dry-run lifecycle check for Terraria/Projectile.cs. Read-only: the rewriter is never run with --apply.
#
#   server tree (build-server):   must report zero edits and no pending manual decision. This is the fixed point.
#   pristine tree (build-pristine): is the stock decompiled reference, not a rewrite target. It must report exactly
#     one pending manual decision, the known ManualEdits entry, and no atomic stamp. Any other pending decision, or a
#     stamp, means the reference has been changed and the check fails.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
RW="$ROOT/reports/rewriter-bin/rewriter.exe"
DOTNET="$HOME/.dotnet/dotnet"
[ -f "$RW" ] || { echo "check-lifecycle: rewriter not built; run tools/rewriter/build.sh" >&2; exit 2; }

fail=0
expected_pristine_pending="  pending manual edit: Projectile.cs: velocity.X = (velocity.Y = 0f);"

server_out="$(DOTNET_ROOT="$HOME/.dotnet" "$DOTNET" "$RW" --rsp "$ROOT/build-server/refs.rsp" --mode projectile-lifecycle 2>&1)"
if [ "$server_out" = "projectile-lifecycle would apply: 0 edit(s) in 0 file(s)" ]; then
  echo "server: PASS (zero edits)"
else
  echo "server: FAIL"; echo "$server_out" | sed 's/^/    /'; fail=1
fi

pristine_out="$(DOTNET_ROOT="$HOME/.dotnet" "$DOTNET" "$RW" --rsp "$ROOT/build-pristine/refs.rsp" --mode projectile-lifecycle 2>&1)"
expected_pristine="$(printf '%s\n%s\n%s' \
  'projectile-lifecycle would apply: 1 edit(s) in 1 file(s)' \
  "$expected_pristine_pending" \
  '  atomic stamp: missing')"
if [ "$pristine_out" = "$expected_pristine" ]; then
  echo "pristine: PASS (exactly the known pending manual edit; no stamp)"
else
  echo "pristine: FAIL"; echo "$pristine_out" | sed 's/^/    /'; fail=1
fi

exit "$fail"
