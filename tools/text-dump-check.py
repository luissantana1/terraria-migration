#!/usr/bin/env python3
"""Plan 71, probe pass E1: compares the vanilla text dump (csharp/spike/headless/TextProbe.cs, one raw file with the
`[ins-compose]`, `[ins-slot*]` and `[ins-page]` lines) with the Rust dumps of the ignored tests `write_compose_text_dump`,
`write_slot_text_dump` and `write_page_text_dump` (the same line format, in TRS_TEXT_DUMP_DIR).

Usage: text-dump-check.py <vanilla.raw> <rust-dump-dir> [--show N]

Rules (the only ones; anything else is a difference):
- compose: states 08 and 09 are the navigator's text (`UILinkPointNavigator.GetInstructions`, PlayerInput.cs 1818-1820); the
  Rust dump writes them from the navigator on page 0 (probe pass E1b), so they are compared like the other states.
- slots: the lines `[ins-slot]`, `[ins-slot-locks]`, `[ins-slot-state]` of each fixture must be equal. The cursor mode is
  "Mouse" in both (the probe starts in mouse mode; the revert is not observed).
- caller-owned segments: the alternate-click entry ("Trash", "Transfer" or "Sell" on the Trash key, [g:4] or SmartSelect)
  is the caller's table (ItemSlot.GetAlternateClickAction, cs 4476-4495: the default arm of the MOUSE-AIR switch; the Rust
  view holds it as `alternate`, unset in the fixtures). It is removed from the VANILLA side only, and only for a fixture
  whose vanilla mouse is air (probe pass E1c: the same "SmartSelect: Transfer" text is the producer's own bottom part,
  cs 4401-4404, when the mouse is not air, and it must not be removed there). The QuickMount build and attack entries are
  the item-fact rules (cs 4547-4590); they are compared as the rest (probe pass E1c set the facts in fixtures 19 and 29).
  Counted; a Rust-side entry is never removed.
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


def strip_caller(line, key, counts, mouse_air):
    """Removes the caller-owned alternate-click segments of a vanilla line (see the docstring); counts them. The
    QuickMount entries are not removed (probe pass E1c)."""
    if not (line.startswith("[ins-slot] ") or line.startswith("[ins-page] ")):
        return line
    segments = line.split("   ")
    kept = []
    for seg in segments:
        # Page lines (no mouse state in the line) keep the removal of the earlier passes: the page rows of E1 were compared with it.
        if CALLER_TRASH.search(seg.strip()) and (line.startswith("[ins-page] ") or key in mouse_air):
            counts["caller_trash"] += 1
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
    counts = {"page_error_skipped": 0, "caller_trash": 0}
    lines = read(vanilla_path)
    # The alternate-click table is the mouse-air arm only: the fixtures whose vanilla mouse is air.
    mouse_air = set()
    for line in lines:
        if line.startswith("[ins-slot-state] ") and " mouse=air:" in line:
            mouse_air.add(("[ins-slot]", line.split(" ")[1]))
    for line in lines:
        key = key_of(line)
        if key is None:
            continue
        if key[0] == "page":
            if " error=" in line:
                counts["page_error_skipped"] += 1
                skipped.add(key)
                continue
            line = line.split(" shown=", 1)[0]
        line = strip_caller(line, key, counts, mouse_air)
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
    print(f"not compared: vanilla page texts that throw (probe state gap): {counts['page_error_skipped']} lines")
    print(f"caller-owned vanilla segments removed: alternate Trash/Transfer/Sell (mouse-air fixtures) {counts['caller_trash']}")
    print(f"rust lines whose vanilla text throws (not compared): {counts.get('page_error_not_compared', 0)}")
    print(f"differences: {len(failures)}")
    for key, v, r in failures[:show]:
        print("--- " + " ".join(key))
        print("  vanilla: " + repr(v))
        print("  rust:    " + repr(r))
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
