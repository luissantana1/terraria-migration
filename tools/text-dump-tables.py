#!/usr/bin/env python3
"""Plan 71, probe pass E1: the English texts for the Rust text dump tests (rust/crates/trs_input, ignored tests
`write_*_text_dump`), as a TSV: `key<TAB>value`, one line per key of the en-US localisation files.

The source is terraria-reference/decompiled/Terraria.Localization.Content.en-US*.json (the files the game loads for en-US).
Each file is read with a comma-tolerant parse (the decompiled JSON has trailing commas). Nested objects are flattened with
'.' (`LegacyMisc.58`), and `{$Key}` references are resolved recursively, as Language.GetTextValue returns them. Values with
a `{...}` argument (not a `{$...}` reference) are kept as written; none of the keys the dump tests read has one.

Usage: text-dump-tables.py <out.tsv>
Tab, newline and backslash are escaped as \\t, \\n and \\\\ in the value. No other output.
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.normpath(os.path.join(HERE, "..", "..", "terraria-reference", "decompiled"))


def load(path):
    text = open(path, encoding="utf-8").read()
    text = re.sub(r",(\s*[}\]])", r"\1", text)
    return json.loads(text)


def flatten(obj, prefix, out):
    for key, value in obj.items():
        if isinstance(value, dict):
            flatten(value, prefix + key + ".", out)
        else:
            out[prefix + key] = str(value)


REF_PATTERN = re.compile(r"\{\$([^}]+)\}")


def resolve(value, table, depth=0):
    def repl(match):
        name = match.group(1)
        if name not in table or depth > 20:
            return match.group(0)
        return resolve(table[name], table, depth + 1)

    return REF_PATTERN.sub(repl, value)


def escape(text):
    return text.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n")


def main():
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    files = sorted(f for f in os.listdir(REF) if f.startswith("Terraria.Localization.Content.en-US") and f.endswith(".json"))
    table = {}
    for name in files:
        flatten(load(os.path.join(REF, name)), "", table)
    with open(sys.argv[1], "w", encoding="utf-8") as out:
        for key, value in table.items():
            out.write(escape(key) + "\t" + escape(resolve(value, table)) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
