#!/usr/bin/env python3
"""Validates and writes rust/crates/trs_ui/src/bestiary_entries.tsv: vanilla's bestiary database as the server dumps it at
runtime (plan 72, 10a.9 item 2, option a). The dump is `csharp/common/PortDiag/BestiaryDump.cs` (BESTIARY_DUMP=<path>, written by
the hook `tools/rewriter --mode bestiary-dump`); `tools/gen-bestiary-entries.sh` runs it twice on a slot copy and checks the
two dumps are equal before this converter sees one of them.

The table is NOT committed: it is derived from the game, like the map legend and the culture tables (gitignored; the build
script of trs_ui copies it, or an empty file when it is absent, and the client then shows no entries; see bestiary_table.rs).

    tools/gen-bestiary-entries.py <dump.tsv>            validate the dump and write the table
    tools/gen-bestiary-entries.py <dump.tsv> --check    validate the dump and exit 1 if the table on disk differs

Validation (any failure exits 4, nothing written): the header counts; one E line per entry in order; five V lines per entry
(unlock states 0 to 4, in order); one F line per filter with a fit per entry; one S line per sort step with a rank per entry
where the ranks are dense (0, 1, ... with equal ranks for equal Compare); I and Q lines naming existing entries.
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "rust", "crates", "trs_ui", "src", "bestiary_entries.tsv")


NUMBER = re.compile(r"^-?[0-9]+(\.[0-9]+)?([Ee][-+]?[0-9]+)?$")


class Bad(Exception):
    pass


def validate(text):
    lines = text.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    if not lines or not lines[0].startswith("H\tbestiary-dump v1\t"):
        raise Bad("no bestiary-dump v1 header")
    h = lines[0].split("\t")
    if len(h) != 5:
        raise Bad("header has %d fields" % len(h))
    n, nf, ns = int(h[2]), int(h[3]), int(h[4])
    counts = {"E": 0, "V": 0, "I": 0, "Q": 0, "F": 0, "S": 0, "P": 0, "R": 0}
    v_states = {}
    dense = {}
    for line in lines[1:]:
        f = line.split("\t")
        k = f[0]
        if k not in counts:
            raise Bad("unknown record " + k)
        counts[k] += 1
        if k == "E":
            if int(f[1]) != counts["E"] - 1:
                raise Bad("E line out of order at %s" % f[1])
            if len(f) != 10:
                raise Bad("E line %d has %d fields" % (counts["E"] - 1, len(f)))
        elif k == "P":
            # The provider's rule (plan 72, 10a.9 follow-up item 6): one per entry, the rule text is read by the client.
            if not (0 <= int(f[1]) < n) or len(f) != 3 or not f[2]:
                raise Bad("P line names no entry or has no rule")
        elif k == "V":
            i, st = int(f[1]), int(f[2])
            if not (0 <= i < n) or not (0 <= st <= 4):
                raise Bad("V line out of range")
            v_states.setdefault(i, []).append(st)
        elif k == "I":
            if not (0 <= int(f[1]) < n):
                raise Bad("I line names no entry")
        elif k == "R":
            # An info payload (plan 72, round 3 item 3): the letter and its value count, as the dump writes them.
            if not (0 <= int(f[1]) < n) or not f[2].isdigit():
                raise Bad("R line names no entry or no element")
            kind = f[3] if len(f) > 3 else ""
            want = {"S": 11, "T": 5, "N": 8, "A": 5, "C": 5, "K": 5, "L": 6}.get(kind)
            if kind == "D":
                # D: item, stackMin, stackMax, rate, conditions, show, descriptions count, then the descriptions (round 4).
                if len(f) < 11 or not NUMBER.match(f[10]) or len(f) != 11 + int(f[10]):
                    raise Bad("R line of entry %s: a D payload has the wrong field count" % f[1])
                want = len(f)
            if want is None or len(f) != want:
                raise Bad("R line of entry %s has an unknown payload or a wrong field count" % f[1])
            numeric = {"S": (4, 5, 6, 7, 8, 9, 10), "D": (4, 5, 6, 7, 8, 9, 10), "A": (4,), "N": (5, 6, 7), "T": (), "C": (4,), "K": (4,), "L": (5,)}[kind]
            for idx in numeric:
                if not NUMBER.match(f[idx]):
                    raise Bad("R line of entry %s: field %d is not a number" % (f[1], idx))
        elif k == "Q":
            if not (0 <= int(f[1]) < n) or not (0 <= int(f[2]) <= 4):
                raise Bad("Q line names no entry or no unlock state")
        elif k == "F":
            if len(f) != 6:
                raise Bad("F line %s has %d fields (need the image field)" % (f[1], len(f)))
            img = f[5]
            if img != "-" and (img.count("|") != 1 or len(img.split("|")[1].split(",")) != 4):
                raise Bad("F line %s: bad image field" % f[1])
            fits = f[4]
            if len(fits) != n or set(fits) - set("01"):
                raise Bad("F line %s: fit string is not %d bits" % (f[1], n))
        elif k == "S":
            ranks = [int(x) for x in f[4].split(",")] if f[4] else []
            if len(ranks) != n:
                raise Bad("S line %s: %d ranks for %d entries" % (f[1], len(ranks), n))
            distinct = sorted(set(ranks))
            if distinct != list(range(len(distinct))):
                raise Bad("S line %s: ranks are not dense" % f[1])
            dense[f[1]] = True
    if counts["E"] != n:
        raise Bad("%d E lines for %d entries" % (counts["E"], n))
    if counts["F"] != nf or counts["S"] != ns:
        raise Bad("filter or sort step count differs from the header")
    if counts["P"] != n:
        raise Bad("%d P lines for %d entries" % (counts["P"], n))
    if counts["V"] != 5 * n:
        raise Bad("%d V lines for %d entries (need five each)" % (counts["V"], n))
    for i in range(n):
        if v_states.get(i) != [0, 1, 2, 3, 4]:
            raise Bad("entry %d: unlock states are not 0 to 4 in order" % i)
    return {"entries": n, "filters": nf, "steps": ns, "info": counts["I"], "search": counts["Q"], "payloads": counts["R"]}


def main(argv):
    check = "--check" in argv
    args = [a for a in argv if a != "--check"]
    if len(args) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    with open(args[0], encoding="utf-8") as fh:
        text = fh.read()
    try:
        summary = validate(text)
    except (Bad, ValueError, IndexError) as e:
        print("gen-bestiary-entries: invalid dump: %s" % e, file=sys.stderr)
        return 4
    summary_text = "entries %(entries)d, filters %(filters)d, sort steps %(steps)d, info elements %(info)d, payloads %(payloads)d, search strings %(search)d" % summary
    if check:
        try:
            with open(OUT, encoding="utf-8") as fh:
                same = fh.read() == text
        except FileNotFoundError:
            same = False
        if same:
            print("bestiary_entries.tsv matches the dump (" + summary_text + ")")
            return 0
        print("bestiary_entries.tsv differs from the dump", file=sys.stderr)
        return 1
    tmp = OUT + ".new"
    with open(tmp, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    os.replace(tmp, OUT)
    print("wrote " + OUT + " (" + summary_text + ")")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
