#!/usr/bin/env python3
"""Plan 71, probe pass E1: compares the vanilla text dump (csharp/spike/headless/TextProbe.cs, one raw file with the
`[ins-compose]`, `[ins-slot*]` and `[ins-page]` lines) with the Rust dumps of the ignored tests `write_compose_text_dump`,
`write_slot_text_dump` and `write_page_text_dump` (the same line format, in TRS_TEXT_DUMP_DIR).

Usage: text-dump-check.py <vanilla.raw> <rust-dump-dir> [--show N]

Rules (the only ones; anything else is a difference):
- compose: states 08 and 09 are the navigator's text (the Rust dump does not write them): reported as not compared.
- slots: the lines `[ins-slot]`, `[ins-slot-locks]`, `[ins-slot-state]` of each fixture must be equal. The cursor mode is
  "Mouse" in both (the probe starts in mouse mode; the revert is not observed).
- caller-owned segments: the alternate-click entry ("Trash" on the Trash key, [g:4] or SmartSelect) is the caller's table
  (ItemSlot.GetAlternateClickAction, outside cs 3983-4505; the Rust view holds it as `alternate`, unset in the fixtures),
  and the QuickMount build and attack entries of the slot fixtures are the caller's building and fast-use rules. Both are
  removed from the VANILLA side only, and counted; a Rust-side entry is never removed.
- pages: a vanilla line with ` error=` is a probe-state gap (a text that throws in the probe, see the status): reported as
  not compared, with the count. The vanilla ` shown=` part (the navigator's whole text) is not compared (the Rust dump has
  the page parts only); it is removed from the vanilla line before the comparison.

Exit 0 when every compared line is equal; 1 otherwise, after printing the first differing lines of each group.
"""
import os
import sys


def read(path):
    with open(path, encoding="utf-8") as f:
        return [line.rstrip("\n") for line in f]


def key_of(line):
    """The comparison key of a dump line: the group prefix and the state or fixture name."""
    if line.startswith("[ins-compose] "):
        return ("compose", line.split(" ")[1])
    for prefix in ("[ins-slot-locks] ", "[ins-slot-state] ", "[ins-slot] "):
        if line.startswith(prefix):
            return (prefix.strip(), line[len(prefix):].split(" ", 1)[0])
    if line.startswith("[ins-page] "):
        parts = line.split(" ")
        state = next((p for p in parts if p.startswith("state=")), None)
        page = next((p for p in parts if p.startswith("page=")), None)
        if state and page:
            return ("page", state + " " + page)
    return None


import re

CALLER_TRASH = re.compile(r"(\[g:4\]|SmartSelect|\[SmartSelect\]): (Trash|Transfer|Sell)$")
CALLER_QUICKMOUNT = re.compile(r"QuickMount: (Attack|Build|Quick Use)$")


def strip_caller(line, key, counts):
    """Removes the caller-owned segments of a vanilla line (see the docstring); counts them."""
    if not (line.startswith("[ins-slot] ") or line.startswith("[ins-page] ")):
        return line
    segments = line.split("   ")
    kept = []
    for seg in segments:
        if CALLER_TRASH.search(seg.strip()):
            counts["caller_trash"] += 1
            continue
        if line.startswith("[ins-slot] ") and CALLER_QUICKMOUNT.search(seg.strip()):
            counts["caller_quickmount"] += 1
            continue
        kept.append(seg)
    return "   ".join(kept)


def main():
    if len(sys.argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    show = 5
    if "--show" in sys.argv:
        show = int(sys.argv[sys.argv.index("--show") + 1])
    vanilla_path, rust_dir = sys.argv[1], sys.argv[2]

    vanilla = {}
    skipped = set()
    counts = {"compose_skipped": 0, "page_error_skipped": 0, "caller_trash": 0, "caller_quickmount": 0}
    for line in read(vanilla_path):
        key = key_of(line)
        if key is None:
            continue
        if key[0] == "compose" and key[1] in ("state_08", "state_09"):
            counts["compose_skipped"] += 1
            continue
        if key[0] == "page":
            if " error=" in line:
                counts["page_error_skipped"] += 1
                skipped.add(key)
                continue
            line = line.split(" shown=", 1)[0]
        line = strip_caller(line, key, counts)
        vanilla.setdefault(key, []).append(line)

    rust = {}
    for name in ("compose.rust.dump", "slots.rust.dump", "pages.rust.dump"):
        path = os.path.join(rust_dir, name)
        if not os.path.exists(path):
            print("missing " + path, file=sys.stderr)
            return 2
        for line in read(path):
            key = key_of(line)
            if key is not None:
                rust.setdefault(key, []).append(line)

    groups = {}
    failures = []
    for key in sorted(set(vanilla) | set(rust)):
        group = key[0]
        groups.setdefault(group, {"compared": 0, "equal": 0})
        v = vanilla.get(key)
        r = rust.get(key)
        if key in skipped and v is None:
            counts["page_error_not_compared"] = counts.get("page_error_not_compared", 0) + 1
            continue
        if v is None or r is None:
            failures.append((key, v, r))
            groups[group]["compared"] += 1
            continue
        groups[group]["compared"] += 1
        if v == r:
            groups[group]["equal"] += 1
        else:
            failures.append((key, v, r))

    for group, c in sorted(groups.items()):
        print(f"{group}: compared={c['compared']} equal={c['equal']}")
    print(f"not compared: compose states 08 and 09 (navigator text): {counts['compose_skipped']} lines; "
          f"vanilla page texts that throw (probe state gap): {counts['page_error_skipped']} lines")
    print(f"caller-owned vanilla segments removed: alternate Trash {counts['caller_trash']}, QuickMount {counts['caller_quickmount']}")
    print(f"rust lines whose vanilla text throws (not compared): {counts.get('page_error_not_compared', 0)}")
    print(f"differences: {len(failures)}")
    for key, v, r in failures[:show]:
        print("--- " + " ".join(key))
        print("  vanilla: " + repr(v))
        print("  rust:    " + repr(r))
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
