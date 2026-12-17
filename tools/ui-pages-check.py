#!/usr/bin/env python3
"""Compares the T3 page dumps of plan 71 (sub-steps 9c4a-9c8b): the vanilla probe (csharp/spike/headless/UiLinkProbe.cs,
UI_LINK_PAGES_SCRIPT) against the Rust dump (rust/crates/trs_input/src/pages_inventory.rs, write_pages_dump).

Usage:
  python3 tools/ui-pages-check.py <vanilla.raw> <rust.dump> [--script csharp/spike/headless/ui_link_pages_script.tsv]

<vanilla.raw> is the probe's stdout. Its "[ui-pages] " lines are the dump (the prefix is removed); its
"[ui-pages-readback] state=<name> key=value ..." lines are the values vanilla holds for the state keys. The Rust dump has
no prefix and no read-back lines. Rows are split at each "init" or "state <name>" line.

Output: per row, the number of dump lines compared and the first differing line (row, page, point, field, both values).
With --script, the read-back values are checked against the row's expected values (the base values of the fixture, from
BASE below, overridden by the row's keys). A read-back value that differs is reported under "readback", separately: a key
the probe cannot set counts only when its read-back equals the Rust fixture's value.

Exit 0 when every row matches (dump lines, and read-backs when --script is given), 1 otherwise, 2 on bad input.
"""
import argparse
import re
import sys

# The base values of a row: the same as the probe's ResetBase (UiLinkProbe.cs) and the Rust reset_base. Keys absent from
# the table are not compared. Values are strings as the probe prints them ("1"/"0" for booleans).
BASE = {
    "chest": "-1",
    "npc_shop": "0",
    "reforge": "0",
    "new_crafting": "0",
    "journey": "0",
    "creative_blocked": "0",
    "creative_enabled": "0",
    "in_pip": "0",
    "tile": "none",
    "settings_side": "0",
    "pvp": "0",
    "team": "0",
    "extra": "0",
    "advisor": "0",
    "equip_page": "0",
    "player_inventory": "1",
    "builder": "0",
    "info": "0",
    "buffs_drawn": "0",
    "buffs_per_column": "0",
    "npcs_total": "0",
    "npcs_per_column": "100",
}

FIELDS_PAGE = ["default", "current", "left", "right", "valid"]
FIELDS_POINT = ["enabled", "left", "right", "up", "down", "pos"]


def read_vanilla(path):
    """Returns (dump lines without prefix, {row name: {key: value}} read-backs, in row order)."""
    dump, readbacks = [], []
    with open(path, encoding="utf-8", errors="replace") as f:
        for raw in f:
            line = raw.rstrip("\n")
            if line.startswith("[ui-pages-readback] "):
                body = line[len("[ui-pages-readback] "):]
                m = re.match(r"state=(\S+)(.*)$", body)
                if not m:
                    raise SystemExit("bad read-back line: " + line[:120])
                values = dict(kv.split("=", 1) for kv in m.group(2).split() if "=" in kv)
                readbacks.append((m.group(1), values))
            elif line.startswith("[ui-pages] "):
                dump.append(line[len("[ui-pages] "):])
    return dump, readbacks


def read_rust(path):
    with open(path, encoding="utf-8") as f:
        return [line.rstrip("\n") for line in f]


def split_rows(lines):
    """[(row name, [lines])]; a row starts at an 'init' or 'state <name>' line."""
    rows = []
    for line in lines:
        if line == "init":
            rows.append(("init", [line]))
        elif line.startswith("state "):
            rows.append((line[len("state "):], [line]))
        elif rows:
            rows[-1][1].append(line)
        else:
            raise SystemExit("dump line before the first row: " + line[:120])
    return rows


def parse_fields(line):
    """'key a=b c=d' -> (key, {a: b, c: d}); the head word of a page or point line is its key."""
    parts = line.split(" ")
    head = parts[0]
    fields = {}
    for p in parts[1:]:
        if "=" in p:
            k, v = p.split("=", 1)
            fields[k] = v
    return head, fields


def describe(line):
    """(page, point, field-name lookup) for a dump line, for the report."""
    if line.startswith("page="):
        return line.split(" ")[0], None
    if line.startswith("point="):
        return None, line.split(" ")[0]
    return None, None


def first_difference(vrows, rrows):
    """Compares two dump line lists line by line; returns a message for the first difference, or None."""
    page = None
    for i, (v, r) in enumerate(zip(vrows, rrows)):
        if v != r:
            if v.startswith("page="):
                page = v.split(" ")[0]
            # The field of the first differing token.
            vh, vf = parse_fields(v)
            rh, rf = parse_fields(r)
            if vh != rh:
                return "line %d: vanilla %r, rust %r" % (i + 1, v, r)
            fields = [k for k in list(vf.keys()) + list(rf.keys()) if vf.get(k) != rf.get(k)]
            seen = []
            for k in fields:
                if k not in seen:
                    seen.append(k)
            where = "%s %s" % (page or "", vh) if vh.startswith("point=") else "%s" % (page or vh)
            return "line %d (%s): fields %s; vanilla %r, rust %r" % (
                i + 1, where.strip(), ",".join(seen) or "(none)", v, r)
    if len(vrows) != len(rrows):
        return "length: vanilla %d lines, rust %d lines (first extra: %r)" % (
            len(vrows), len(rrows), (vrows[len(rrows)] if len(vrows) > len(rrows) else rrows[len(vrows)]))
    return None


def read_script_rows(path):
    """[(row name, {key: value})] in TSV order, the state rows only (the row's own keys; the base is added by the caller).
    The order matters: a row name can repeat (the 'rack' rows, run C3), so the read-backs are matched by position."""
    rows = []
    with open(path, encoding="utf-8") as f:
        for raw in f:
            line = raw.strip()
            if not line or line.startswith("#") or line.startswith("header"):
                continue
            fields = line.split()
            if fields[0] == "state":
                rows.append((fields[1], dict(kv.split("=", 1) for kv in fields[2:])))
    return rows


def derived_values(expected):
    """The read-back values vanilla computes from the row's keys (run C3): the extra slot count (Player.cs 4281-4293 with
    the master slot in the menu, 12930-12939), CreativeUI.Blocked (CreativeUI.cs 47-64) and the advisor's space rule
    (Main.cs 3019-3031: a card, and not the side with no extra slot and nine info accessories)."""
    arm = max(0, min(2, int(expected["extra"])))
    shown = arm + 1 if expected.get("game_menu") == "1" and arm < 2 else arm
    expected["extra"] = str(shown)
    talk = int(expected.get("talk", "-1"))
    chest = int(expected["chest"])
    if talk != -1:
        blocked = 1
    elif expected["new_crafting"] == "1":
        blocked = 0
    elif chest == -1:
        blocked = 0 if expected["tile"] == "none" else 1
    else:
        blocked = 1
    expected["creative_blocked"] = str(blocked)
    side = expected["settings_side"] == "1"
    space = expected["advisor"] == "1" and not (side and shown == 0 and int(expected["info"]) >= 9)
    expected["advisor"] = "1" if space else "0"
    return expected


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("vanilla")
    ap.add_argument("rust")
    ap.add_argument("--script", help="the TSV, to check the read-backs against the fixture values")
    args = ap.parse_args()

    vdump, readbacks = read_vanilla(args.vanilla)
    rdump = read_rust(args.rust)
    vrows = split_rows(vdump)
    rrows = split_rows(rdump)
    if [n for n, _ in vrows] != [n for n, _ in rrows]:
        print("row names differ: vanilla %d rows, rust %d rows" % (len(vrows), len(rrows)))
        for i, ((vn, _), (rn, _)) in enumerate(zip(vrows, rrows)):
            if vn != rn:
                print("first differing row index %d: vanilla %r, rust %r" % (i, vn, rn))
                break
        return 1

    bad_rows = 0
    matched_rows = 0
    total_lines = 0
    for (name, vl), (_, rl) in zip(vrows, rrows):
        total_lines += len(vl)
        msg = first_difference(vl, rl)
        if msg is None:
            matched_rows += 1
        else:
            bad_rows += 1
            print("row %s: %s" % (name, msg))
            if bad_rows >= 20:
                print("(stopping after 20 differing rows)")
                break
    print("dump: %d rows, %d matched, %d differ; %d lines compared" % (len(vrows), matched_rows, bad_rows, total_lines))

    readback_bad = 0
    if args.script:
        script = read_script_rows(args.script)
        checked = 0
        if len(script) != len(readbacks):
            raise SystemExit("the read-back rows (%d) and the TSV state rows (%d) differ" % (len(readbacks), len(script)))
        for (name, values), (script_name, row_keys) in zip(readbacks, script):
            if name != script_name:
                raise SystemExit("read-back row %s is not TSV row %s" % (name, script_name))
            expected = dict(BASE)
            expected.update(row_keys)
            derived_values(expected)
            for key, got in values.items():
                if key not in expected:
                    continue
                checked += 1
                if got != expected[key]:
                    readback_bad += 1
                    print("readback state=%s key=%s: vanilla %s, fixture %s" % (name, key, got, expected[key]))
        print("readback: %d keys checked, %d differ" % (checked, readback_bad))

    return 0 if bad_rows == 0 and readback_bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
