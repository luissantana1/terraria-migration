#!/usr/bin/env python3
"""Compare a raw-input dump from the Rust replay harness with the vanilla probe's dump (plan 71, T1; sub-step 9a0a).

usage: input-check.py <rust_dump> <vanilla_dump>

Both files hold one line per tick in the key=value form that rust/crates/trs_input/src/replay.rs documents. A vanilla line
may carry a prefix such as "[input] "; the parser starts at the first "tick=" token. The Rust dump is the reference for
which fields must match: every field the Rust side prints must be present and equal on the vanilla side. A field only the
vanilla side prints (the trigger sets, the mode, before the port has them) is counted as skipped, not compared.

Reports the first difference (tick, field, the two values) and exits 1; exits 0 when every compared field matches; exits 2
on a usage or parse error. Writes nothing.
"""
import sys


def parse_line(line):
    """Return (tick, {field: value}) for a dump line, or None when the line holds no 'tick=' token."""
    start = line.find("tick=")
    if start < 0:
        return None
    fields = {}
    for token in line[start:].split():
        if "=" not in token:
            raise ValueError(f"token without '=': {token!r}")
        key, value = token.split("=", 1)
        if key in fields:
            raise ValueError(f"field {key!r} repeated")
        fields[key] = value
    if "tick" not in fields:
        raise ValueError("no tick field")
    return int(fields["tick"]), fields


def read_dump(path):
    ticks = []
    with open(path, encoding="utf-8") as f:
        for number, line in enumerate(f, 1):
            line = line.rstrip("\r\n")
            if not line.strip():
                continue
            try:
                parsed = parse_line(line)
            except ValueError as err:
                raise DumpError(f"{path} line {number}: {err}")
            if parsed is None:
                continue
            ticks.append(parsed)
    return ticks


class DumpError(Exception):
    pass


def compare(rust, vanilla):
    """Return (None, compared, skipped) when equal, else (difference, compared, skipped)."""
    if len(rust) != len(vanilla):
        return (f"tick count: rust {len(rust)}, vanilla {len(vanilla)}", 0, 0)
    compared = 0
    skipped = 0
    for (rust_tick, rust_fields), (van_tick, van_fields) in zip(rust, vanilla):
        if rust_tick != van_tick:
            return (f"tick numbers differ: rust {rust_tick}, vanilla {van_tick}", compared, skipped)
        skipped += len(set(van_fields) - set(rust_fields))
        for field, rust_value in rust_fields.items():
            if field == "tick":
                continue
            if field not in van_fields:
                return (f"tick {rust_tick} field {field}: rust {rust_value!r}, vanilla has no such field", compared, skipped)
            compared += 1
            if van_fields[field] != rust_value:
                return (f"tick {rust_tick} field {field}: rust {rust_value!r}, vanilla {van_fields[field]!r}", compared, skipped)
    return (None, compared, skipped)


def main(argv):
    if len(argv) != 3:
        print("usage: input-check.py <rust_dump> <vanilla_dump>", file=sys.stderr)
        return 2
    try:
        rust = read_dump(argv[1])
        vanilla = read_dump(argv[2])
    except (OSError, DumpError, ValueError) as err:
        print(f"input-check: {err}", file=sys.stderr)
        return 2
    if not rust:
        print("input-check: the rust dump has no tick lines", file=sys.stderr)
        return 2
    difference, compared, skipped = compare(rust, vanilla)
    if difference is None:
        print(f"input-check: equal over {len(rust)} tick(s), {compared} field value(s) compared, {skipped} vanilla-only field(s) skipped")
        return 0
    print(f"input-check: FIRST DIFFERENCE: {difference} ({compared} compared before it)")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
