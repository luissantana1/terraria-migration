#!/usr/bin/env python3
"""Generate the vanilla input presets of the GameInput port (plan 71, step 9, sub-step 9a3b).

Writes rust/crates/trs_input/src/presets_gen.rs:
  PRESET_BINDINGS  every `c.KeyStatus["Trigger"].Add(value)` call of `PlayerInput.Reset`, as (style, mode, trigger,
                   bound name), in the order the C# calls them (the order is the order of each trigger's list)
  reset(c, style, mode)  the port of `PlayerInput.Reset(KeyConfiguration c, PresetProfiles style, InputMode mode)`

Source (read only, plain file reads):
  pristine/Terraria/GameInput/PlayerInput.cs   2069-2524: `Reset` (the four presets, every mode)
  pristine/Terraria/GameInput/PlayerInput.cs   229-237:   `KnownTriggers` (every trigger name must be one of them)
  reports/fna-src/<revision>/Keys.cs, Buttons.cs  the `Keys` and `Buttons` names (`Keys.Escape.ToString()` and
                                                  `string.Concat(Buttons.DPadUp)` give the name; the name must exist)

The statement shapes the generator accepts are the only ones in `Reset` today: a `switch (style)` with `case
PresetProfiles.X:` labels, a `switch (mode)` with `case InputMode.X:` labels, and `c.KeyStatus["T"].Add(V);` where V is
a string literal, `string.Concat(Buttons.X)` or `Keys.X.ToString()`. Anything else stops the script.

    tools/gen-input-presets.py           write the file (byte-equal on rerun)
    tools/gen-input-presets.py --check   re-derive everything and exit 1 if the file on disk differs
"""
import importlib.util
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
PRISTINE = os.path.join(ROOT, "pristine", "Terraria", "GameInput")
PLAYER_INPUT_CS = os.path.join(PRISTINE, "PlayerInput.cs")
FNA_DIR = os.path.join(ROOT, "reports", "fna-src", "ee5f78df57d5f76fe48991ad99bff92b9eac2c91")
OUT = os.path.join(ROOT, "rust", "crates", "trs_input", "src", "presets_gen.rs")

RESET_RANGE = (2069, 2524)
KNOWN_RANGE = (229, 237)
STYLES = {"Redigit", "Yoraiz0r", "ConsolePS", "ConsoleXBox"}  # PresetProfiles without None (None has no case)
MODES = {"Keyboard", "KeyboardUI", "XBoxGamepad", "XBoxGamepadUI", "Mouse"}

CASE_STYLE = re.compile(r"^\s*case PresetProfiles\.(\w+):\s*$")
CASE_MODE = re.compile(r"^\s*case InputMode\.(\w+):\s*$")
ADD = re.compile(r'^\s*c\.KeyStatus\["([^"]+)"\]\.Add\((.*)\);\s*$')
ADD_VALUE_LIT = re.compile(r'^"([^"]*)"$')
ADD_VALUE_CONCAT = re.compile(r"^string\.Concat\(Buttons\.(\w+)\)$")
ADD_VALUE_KEY = re.compile(r"^Keys\.(\w+)\.ToString\(\)$")


class GenError(Exception):
    pass


def read(path):
    with open(path, encoding="utf-8-sig") as fh:
        return fh.read()


def load_gen_tables():
    """`parse_enum_body` from tools/gen-input-tables.py (the same C# enum rules), loaded by path."""
    spec = importlib.util.spec_from_file_location("gen_input_tables", os.path.join(HERE, "gen-input-tables.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def known_triggers(lines):
    text = "\n".join(lines[KNOWN_RANGE[0] - 1:KNOWN_RANGE[1]])
    m = re.search(r"KnownTriggers\s*=\s*new List<string>\s*\{(.*?)\};", text, re.S)
    if not m:
        raise GenError("KnownTriggers not found in PlayerInput.cs 229-237")
    names = re.findall(r'"([^"]+)"', m.group(1))
    if len(names) != 60 or len(set(names)) != 60:
        raise GenError("KnownTriggers: %d names, %d distinct (expected 60 distinct)" % (len(names), len(set(names))))
    return set(names)


def parse_reset(lines, known, buttons, keys):
    start, end = RESET_RANGE
    body = lines[start - 1:end]
    if not body[0].lstrip().startswith("public static void Reset(KeyConfiguration c, PresetProfiles style, InputMode mode)"):
        raise GenError("line %d is not the Reset header" % start)
    style = None
    mode = None
    rows = []
    add_count = 0
    seen_styles = []
    seen_style_modes = set()
    for offset, raw in enumerate(body[1:], start=start + 1):
        line = raw.rstrip("\n")
        m = CASE_STYLE.match(line)
        if m:
            if m.group(1) not in STYLES:
                raise GenError("line %d: unknown preset %s" % (offset, m.group(1)))
            style = m.group(1)
            mode = None
            seen_styles.append(style)
            continue
        m = CASE_MODE.match(line)
        if m:
            if m.group(1) not in MODES:
                raise GenError("line %d: unknown mode %s" % (offset, m.group(1)))
            if style is None:
                raise GenError("line %d: mode case outside a preset" % offset)
            mode = m.group(1)
            seen_style_modes.add((style, mode))
            continue
        m = ADD.match(line)
        if m:
            add_count += 1
            if style is None or mode is None:
                raise GenError("line %d: Add outside a (preset, mode) case" % offset)
            trigger, value_src = m.group(1), m.group(2).strip()
            if trigger not in known:
                raise GenError("line %d: trigger %r is not in KnownTriggers" % (offset, trigger))
            v = ADD_VALUE_LIT.match(value_src)
            if v:
                value = v.group(1)
            else:
                v = ADD_VALUE_CONCAT.match(value_src)
                if v:
                    if v.group(1) not in buttons:
                        raise GenError("line %d: Buttons.%s is not a Buttons name" % (offset, v.group(1)))
                    value = v.group(1)
                else:
                    v = ADD_VALUE_KEY.match(value_src)
                    if not v or v.group(1) not in keys:
                        raise GenError("line %d: unsupported value %r" % (offset, value_src))
                    value = v.group(1)
            rows.append((style, mode, trigger, value))
            continue
        s = line.strip()
        if s in ("", "{", "}", "break;", "switch (mode)", "switch (style)") or s.startswith("//"):
            continue
        if s.startswith("case ") or s.startswith("default"):
            raise GenError("line %d: unexpected case label %r" % (offset, s))
        raise GenError("line %d: unsupported statement %r" % (offset, s))
    if sorted(set(seen_styles)) != sorted(STYLES):
        raise GenError("presets found %s, expected %s" % (sorted(set(seen_styles)), sorted(STYLES)))
    if len(seen_style_modes) != len(STYLES) * 5:
        raise GenError("(preset, mode) cases: %d, expected %d" % (len(seen_style_modes), len(STYLES) * 5))
    if add_count != len(rows):
        raise GenError("Add calls %d, rows %d" % (add_count, len(rows)))
    return rows, add_count


def rust_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def render(rows, add_count, rev_line):
    out = []
    out.append("//! Generated by tools/gen-input-presets.py from pristine/Terraria/GameInput/PlayerInput.cs 2069-2524")
    out.append("//! (`PlayerInput.Reset`, the four vanilla presets). Do not edit by hand: run the generator (plan 71, 9a3b).")
    out.append("//! The FNA names are checked against %s." % rev_line)
    out.append("")
    out.append("use crate::enums::{InputMode, PresetProfiles};")
    out.append("use crate::key_config::KeyConfiguration;")
    out.append("")
    out.append("/// Every `Add` of `PlayerInput.Reset`: (preset, mode, trigger, bound name), in the C# call order (%d rows)." % len(rows))
    out.append("pub const PRESET_BINDINGS: &[(PresetProfiles, InputMode, &str, &str)] = &[")
    for style, mode, trigger, value in rows:
        out.append("    (PresetProfiles::%s, InputMode::%s, %s, %s)," % (style, mode, rust_str(trigger), rust_str(value)))
    out.append("];")
    out.append("")
    out.append("/// `PlayerInput.Reset(c, style, mode)`: appends the preset's names to each trigger's list, in order. A")
    out.append("/// `PresetProfiles::None` or a mode with no entries (`Mouse`) changes nothing, as the C# switch does.")
    out.append("/// A trigger with no list panics (the C# indexer throws `KeyNotFoundException`).")
    out.append("pub fn reset(c: &mut KeyConfiguration, style: PresetProfiles, mode: InputMode) {")
    out.append("    for &(s, m, trigger, name) in PRESET_BINDINGS.iter() {")
    out.append("        if s == style && m == mode {")
    out.append('            c.key_status.get_mut(trigger).expect("KeyStatus has no such trigger").push(name.to_string());')
    out.append("        }")
    out.append("    }")
    out.append("}")
    out.append("")
    return "\n".join(out)


def build():
    gen = load_gen_tables()
    lines = read(PLAYER_INPUT_CS).splitlines()
    known = known_triggers(lines)
    buttons = {n for n, _ in gen.parse_enum_body(read(os.path.join(FNA_DIR, "Buttons.cs")), "Buttons")}
    keys = {n for n, _ in gen.parse_enum_body(read(os.path.join(FNA_DIR, "Keys.cs")), "Keys")}
    rows, add_count = parse_reset(lines, known, buttons, keys)
    rev_line = "FNA revision ee5f78df57d5f76fe48991ad99bff92b9eac2c91 (reference only)"
    return render(rows, add_count, rev_line), len(rows)


def main(argv):
    check = "--check" in argv
    text, n = build()
    if check:
        try:
            on_disk = read(OUT)
        except FileNotFoundError:
            print("missing: %s" % OUT, file=sys.stderr)
            return 1
        if on_disk != text:
            print("differs: %s (run tools/gen-input-presets.py)" % OUT, file=sys.stderr)
            return 1
        print("up to date: %d bindings in %d (preset, mode) cases" % (n, len(STYLES) * 5))
        return 0
    with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    print("wrote %s: %d bindings" % (OUT, n))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except GenError as e:
        print("gen-input-presets: %s" % e, file=sys.stderr)
        sys.exit(2)
