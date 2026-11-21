#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
mode="${1:---verify}"
world="${2:-Kingdom_of_Hoodlums}"
artifact="$root/rust/crates/terraria_rs/src/projectile_defaults.bin"
temporary="$(mktemp)"
generation_log="$(mktemp)"
trap 'rm -f "$temporary" "$generation_log"' EXIT

case "$mode" in
	--verify|--write) ;;
	*) echo "usage: $0 [--verify|--write] [world]" >&2; exit 2 ;;
esac

cd "$root"
./tools/build-server.sh >/dev/null
if ! PROJECTILE_DUMP_DEFAULTS="$temporary" ./tools/run-oracle-server.sh "$world" reports/projectile-defaults-generation.txt 1 >"$generation_log" 2>&1; then
	cat "$generation_log" >&2
	exit 1
fi

if [[ "$mode" == "--write" ]]; then
	cp "$temporary" "$artifact"
	echo "updated $artifact"
elif cmp -s "$temporary" "$artifact"; then
	echo "projectile defaults are reproducible and current"
else
	echo "projectile defaults differ; run $0 --write $world and review the artifact" >&2
	exit 1
fi
