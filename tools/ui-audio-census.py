#!/usr/bin/env python3
"""UI and audio call-site census (plan 70, 8a part 3): the draw and text calls of the UI scope and the sound calls of
the whole vanilla tree, per file and per method, read from the pristine decompile (read only).

    tools/ui-audio-census.py            write reports/ui-audio-census/census.json and census.tsv, print the summary
    tools/ui-audio-census.py --check    regenerate in memory and compare with the stored census; exit 1 on a difference
                                        (or when the stored census is missing)

Counts are grep-style and approximate, as plan 70 says: a call is a line match of a pattern below (several on one line
count once per pattern hit); a method is the last method header seen above the call (headers are recognised by
indentation and a `Name(` on a declaration line, so local functions and lambdas fold into their outer method).

Scopes (plan 70, 8a):
- `ui`: the UI directories (`UI/`, `GameContent/UI/`, `Chat/`, `Map/`, `Minimap` and `MapRenderer.cs` are inside `Map/`
  or top level) and the `Main.cs` line ranges named in plan 70 (interface 41888-49088, menu 49311-53375, map
  56433-57932). Other `Main.cs` lines are not in scope.
- `audio`: every `.cs` file of the pristine tree (the sound call sites are all of it). The music decisions of `Main.cs`
  (`UpdateAudio`, `_Decide*`, `UpdateWindyDayState`) show up as method rows of this scope.

The stored census is a tool output (reports/, gitignored: its method names come from the decompile and are not committed).
Only the summary counts go into plans/70-ui-and-audio.md.
"""
import json
import os
import re
import sys

MIG_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SRC = os.path.join(MIG_ROOT, "pristine", "Terraria")
OUT_DIR = os.path.join(MIG_ROOT, "reports", "ui-audio-census")
OUT_JSON = os.path.join(OUT_DIR, "census.json")
OUT_TSV = os.path.join(OUT_DIR, "census.tsv")

UI_DIRS = ("UI/", "GameContent/UI/", "Chat/", "Map/", "Minimap/")
MAIN_UI_RANGES = ((41888, 49088), (49311, 53375), (56433, 57932))

# Draw kinds (plan 70, 8a): sprite draws, text draws, nine-slice and panel helpers.
DRAW_KINDS = {
    "sprite": re.compile(r"\.Draw\("),
    "text": re.compile(r"\b(DrawString|DrawStringWithShadow|DrawBorderString\w*|DrawText\w*|MeasureString)\("),
    "nine": re.compile(r"\b(DrawSplicedPanel|DrawInvBG|DrawNine\w*|DrawSliced\w*|DrawSpliced\w*|DrawPanel\w*)\("),
}
SOUND = re.compile(r"\bSoundEngine\.PlaySound\(")
SOUND_ANY = re.compile(r"\bPlaySound\(")
HEADER = re.compile(
    r"^\t*(?:(?:public|private|protected|internal|static|override|virtual|abstract|sealed|new|async|unsafe|extern)\s+)*"
    r"[\w<>\[\],\.\?]+\s+(\w+)\s*(?:<[^>]*>)?\s*\(")
NOT_HEADER = re.compile(r"^\s*(if|for|foreach|while|switch|return|else|using|new|catch|lock|case|throw|await|yield|get|set)\b")


def scan_files():
    for root, _, files in os.walk(SRC):
        for name in files:
            if name.endswith(".cs"):
                path = os.path.join(root, name)
                yield os.path.relpath(path, SRC).replace(os.sep, "/"), path


def census():
    rows = []  # one row per (scope, file, method, kind)
    totals = {}

    def add(scope, file, method, kind, n):
        if n:
            rows.append({"scope": scope, "file": file, "method": method, "kind": kind, "count": n})
            key = (scope, kind)
            totals[key] = totals.get(key, 0) + n

    for rel, path in sorted(scan_files()):
        in_ui_dir = rel.startswith(UI_DIRS)
        is_main = rel == "Main.cs"
        with open(path, encoding="utf-8", errors="replace") as fh:
            lines = fh.read().split("\n")
        method = "(top)"
        counts = {}  # (scope, method, kind) -> n
        for lineno, line in enumerate(lines, 1):
            m = HEADER.match(line)
            if m and not NOT_HEADER.match(line) and not line.rstrip().endswith(";"):
                method = m.group(1)
            ui_scope = in_ui_dir or (is_main and any(a <= lineno <= b for a, b in MAIN_UI_RANGES))
            if ui_scope:
                for kind, pat in DRAW_KINDS.items():
                    n = len(pat.findall(line))
                    if n:
                        counts[("ui", method, kind)] = counts.get(("ui", method, kind), 0) + n
            n = len(SOUND.findall(line))
            if n:
                counts[("sound", method, "SoundEngine.PlaySound")] = counts.get(("sound", method, "SoundEngine.PlaySound"), 0) + n
            n = len(SOUND_ANY.findall(line)) - n
            if n > 0:
                counts[("sound", method, "other PlaySound")] = counts.get(("sound", method, "other PlaySound"), 0) + n
        for (scope, meth, kind), n in counts.items():
            add(scope, rel, meth, kind, n)
    rows.sort(key=lambda r: (r["scope"], r["file"], r["method"], r["kind"]))
    summary = {f"{s}/{k}": v for (s, k), v in sorted(totals.items())}
    return {"rows": rows, "summary": summary}


def write_tsv(data, path):
    with open(path, "w", encoding="utf-8") as fh:
        fh.write("scope\tfile\tmethod\tkind\tcount\n")
        for r in data["rows"]:
            fh.write(f"{r['scope']}\t{r['file']}\t{r['method']}\t{r['kind']}\t{r['count']}\n")


def main(argv):
    if not os.path.isdir(SRC):
        print(f"missing {SRC} (the pristine decompile)", file=sys.stderr)
        return 2
    data = census()
    if "--check" in argv:
        if not os.path.exists(OUT_JSON):
            print("no stored census: run without --check first", file=sys.stderr)
            return 1
        with open(OUT_JSON, encoding="utf-8") as fh:
            stored = json.load(fh)
        if stored != data:
            print("census differs from the stored one", file=sys.stderr)
            return 1
        print("census ok:", json.dumps(data["summary"], sort_keys=True))
        return 0
    os.makedirs(OUT_DIR, exist_ok=True)
    with open(OUT_JSON, "w", encoding="utf-8") as fh:
        json.dump(data, fh, indent=1, sort_keys=True)
        fh.write("\n")
    write_tsv(data, OUT_TSV)
    print("written:", OUT_JSON, OUT_TSV)
    for k, v in data["summary"].items():
        print(f"  {k}: {v}")
    print(f"  rows: {len(data['rows'])}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
