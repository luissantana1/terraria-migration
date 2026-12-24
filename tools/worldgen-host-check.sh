#!/usr/bin/env bash
# Plan 74, 15-9: the real way a world is made on the C# server (`-autocreate`), once with the native generator and once with the managed one. The two world
# files must be the same byte for byte, except the file's number (a new Guid each time), its two times and the time each pass took. Both are loaded by the server.
#   tools/worldgen-host-check.sh [NAME]...    exit 0: everything same. About 1 minute. Needs tools/build-server.sh and the release build of trs_worldgen.
# Real saves are never touched: own HOME and save folders, removed at the end.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; T="$(mktemp -d "$HOME/.cache/worldgen-host.XXXXXX")"
trap 'for p in "$T"/*/pid; do [ -e "$p" ] && kill "$(cat "$p")" 2>/dev/null; done; [ -n "${KEEP:-}" ] && cp "$T"/*/log.txt "$KEEP"; rm -rf "${T:?}"' EXIT
# Name, language, seed. Seeds as the game's own "copy seed" writes them: size.mode.evil.special seeds.secret seeds|text.
CASES=('plain en-US 1234567' 'copied es-ES 1.2.2.20.pumpkinseason|777' 'text en-US Some words')
[ $# -eq 0 ] || { W=(); for c in "${CASES[@]}"; do for a in "$@"; do [ "${c%% *}" != "$a" ] || W+=("$c"); done; done; CASES=("${W[@]}"); }
one() {
  read -r n lang seed <<<"$1"; native="$2"; d="$T/$n-$native"; mkdir -p "$d/rt" "$d/home" "$d/save"; mkfifo "$d/in"
  rsync -a --exclude TerrariaServer.exe --exclude libterraria_rs.so --exclude client-crashlog.txt "$M/runtime/" "$d/rt/"
  cp "$M/build-server/TerrariaServer.exe" "$M/rust/target/release/libterraria_rs.so" "$M/rust/target/release/trs_worldgen" "$d/rt/"
  sed -i "s#target=\"[^\"]*libterraria_rs.so\"#target=\"$d/rt/libterraria_rs.so\"#" "$d/rt/TerrariaServer.exe.config"
  cd "$d/rt"
  env -u DISPLAY -u WAYLAND_DISPLAY HOME="$d/home" XDG_DATA_HOME="$d/home/data" NATIVE_WORLDGEN="$native" ${GENERATOR:+TRS_WORLDGEN="$GENERATOR"} MONO_IOMAP=all timeout 300 ./TerrariaServer.bin.x86_64 \
    -savedirectory "$d/save" -world "$d/save/w.wld" -autocreate 1 -worldname "Check $n" -seed "$seed" -lang "$lang" -noupnp -players 1 -port "$3" < "$d/in" > "$d/log.txt" 2>&1 &
  p=$!; echo $p > "$d/pid"; exec 9> "$d/in"
  # The server listens once the world is loaded.
  for _ in $(seq 1200); do ss -ltn "sport = :$3" | grep -q LISTEN && break; kill -0 $p 2>/dev/null || break; sleep 0.2; done
  cp "$d/save/w.wld" "$d/made.wld" 2>/dev/null || true
  echo "exit-nosave" >&9 || true; exec 9>&-; wait $p || true; rm -f "$d/pid"
}
port=27310; for c in "${CASES[@]}"; do for k in ${KINDS:-1 0}; do port=$((port + 1)); one "$c" $k $port & done; done; wait
bad=0
for c in "${CASES[@]}"; do
  n="${c%% *}"; python3 -I - "$T/$n-1" "$T/$n-0" "$n" <<'P' || bad=1
import re, struct, sys
def read(d):
    b = bytearray(open(d + '/made.wld', 'rb').read()); e = struct.unpack_from('<11i', b, 26); i = e[0]
    for _ in range(2): i += 1 + b[i]
    b[i + 8:i + 24] = bytes(16); t = i + 24 + 4 + 16 + 8 + 4 + 9; b[t:t + 16] = bytes(16)
    j = b.index(b'{"', e[0], e[1]); json = re.sub(rb'"DurationMs":\d+', b'', bytes(b[j:e[1]]))
    # The places at the start and the length of the last text of section 1 move with the digits of the times.
    k = j - 1
    while b[k - 1] & 128: k -= 1
    return bytes(b[:26]) + bytes(b[e[0]:k]) + json + bytes(b[e[1]:]), open(d + '/log.txt', errors='replace').read()
try: (a, la), (b, lb) = read(sys.argv[1]), read(sys.argv[2])
except Exception as x: print(sys.argv[3] + ': no world:', x); print(open(sys.argv[1] + '/log.txt', errors='replace').read()[-1500:]); sys.exit(1)
native = re.search(r'\[WORLDGEN\] native world.*', la)
progress = len(re.findall(r'%', la))
ok = a == b and native and '[WORLDGEN]' not in lb
print(f"{sys.argv[3]}: {'same' if ok else 'DIFFERENT'}, {len(a)} bytes, {native.group(0) if native else 'NOT NATIVE'}, {progress} progress texts")
if a != b: i = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b))); print('  at', i, a[i - 20:i + 30], b[i - 20:i + 30])
if not ok: print('\n'.join(l for l in la.split('\n') if 'WORLDGEN' in l or 'rror' in l)[:1500])
sys.exit(not ok)
P
done
exit $bad
