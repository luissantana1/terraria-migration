#!/usr/bin/env python3
"""Plan 69 (7f1a): the vanilla background sweep, run against itself.

usage: bg-sweep-compare.py <run 1 log> <run 2 log> [--json OUT]

The probe's `BG_SWEEP_ALL=1` output: `[bg-state] ...` (one line per state and tick), `[bg-throw] ...` and the `[sweep]`
summary. The two vanilla runs must agree line for line (byte-identical), or the probe has a nondeterminism to find. This
compares the `[bg-`, `[sweep]` and `[tex-size]` lines of both logs (the setup lines included), and writes the status:
states, ticks, throws, and whether the two runs are identical (with the first differing line when they are not).

Not a port check: the port's background state (7f1b) is compared by the state checker when it exists.
"""
import json
import sys


def record_lines(path):
    keep = ("[bg-", "[sweep]", "[tex-size]")
    with open(path, encoding="utf-8", errors="replace") as f:
        return [line.rstrip("\n") for line in f if line.startswith(keep)]


def main(argv):
    if len(argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    first, second = argv[1], argv[2]
    out = argv[argv.index("--json") + 1] if "--json" in argv else None
    a, b = record_lines(first), record_lines(second)
    states = sum(1 for line in a if line.startswith("[bg-state] ") and " t=0 " in line)
    ticks = sum(1 for line in a if line.startswith("[bg-state] "))
    throws = sum(1 for line in a if line.startswith("[bg-throw]"))
    first_diff = None
    for i, (x, y) in enumerate(zip(a, b)):
        if x != y:
            first_diff = {"line": i, "run1": x[:300], "run2": y[:300]}
            break
    if first_diff is None and len(a) != len(b):
        first_diff = {"line": min(len(a), len(b)), "run1_lines": len(a), "run2_lines": len(b)}
    identical = first_diff is None
    status = {
        "states": states,
        "ticks": ticks,
        "throws": throws,
        "run1_lines": len(a),
        "run2_lines": len(b),
        "identical": identical,
        "first_diff": first_diff,
    }
    print(f"states {states} ticks {ticks} throws {throws} identical {'yes' if identical else 'no'}")
    if first_diff is not None:
        print(f"first difference: {first_diff}")
    if out:
        with open(out, "w", encoding="utf-8") as f:
            json.dump(status, f, indent=1)
            f.write("\n")
    return 0 if identical else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
