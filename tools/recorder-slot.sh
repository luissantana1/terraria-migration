# Sourced by the recording scripts. recorder_slot DIR: a run folder with the original server program and the recorder (tools/build-recorder.sh).
recorder_slot() {
  local M; M="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
  [ -e "$M/reports/recorder/Recorder.exe" ] || "$M/tools/build-recorder.sh" >&2
  mkdir -p "$1"
  rsync -a --delete --exclude '*.exe' --exclude '*.exe.config' --exclude libterraria_rs.so --exclude trs_worldgen --exclude client-crashlog.txt "$M/runtime/" "$1/"
  cp "$M/../terraria-reference/work/TerrariaServer.exe" "$M/reports/recorder/Recorder.exe" "$1/"
  cp "$1/TerrariaServer.bin.x86_64" "$1/Recorder.bin.x86_64"
}
