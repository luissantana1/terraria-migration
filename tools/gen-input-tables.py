#!/usr/bin/env python3
"""Generate rust/crates/trs_input/src/xna_gen.rs: the XNA input name tables and the SDL3 to XNA maps (plan 71, 9a2).

Source (reference only, FNA revision ee5f78df57d5f76fe48991ad99bff92b9eac2c91, MS-PL; read as plain text):
  src/Input/Keys.cs                       the `Keys` enum (names and values)
  src/Input/Buttons.cs                    the `Buttons` flags enum (names and values)
  src/Input/ButtonState.cs                the `ButtonState` enum
  src/FNAPlatform/SDL3_FNAPlatform.cs    INTERNAL_keyMap (SDL keycode to Keys), and the gamepad button to Buttons
                                          code in the GetGamepadState builder (the `if (...SDL_GetGamepadButton...)` blocks)
  SDL3 headers (default /usr/include/SDL3): SDL_keycode.h (`#define SDLK_*`), SDL_gamepad.h (`SDL_GamepadButton`)

The FNA files are fetched once into reports/fna-src/<revision>/ (gitignored) when missing; pass --fna-dir to use other copies.
The scancode table (INTERNAL_scanMap) is NOT generated: FNA only uses it with FNA_KEYBOARD_USE_SCANCODES=1, and the port
does not do that (plan 71 D2, answered 2026-12-17).

    tools/gen-input-tables.py                  write the file (byte-equal on rerun)
    tools/gen-input-tables.py --check          re-derive everything and exit 1 if the file on disk differs
    tools/gen-input-tables.py --dll-dump FILE  compare the names and values with a dump of the installed FNA.dll
                                               (written by csharp/spike/headless/InputTablesProbe.cs, run by
                                               tools/gen-input-tables.sh); exit 1 on any difference
"""
import os
import re
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
REVISION = "ee5f78df57d5f76fe48991ad99bff92b9eac2c91"
RAW = "https://raw.githubusercontent.com/FNA-XNA/FNA/" + REVISION + "/"
FNA_FILES = {
    "Keys.cs": "src/Input/Keys.cs",
    "Buttons.cs": "src/Input/Buttons.cs",
    "ButtonState.cs": "src/Input/ButtonState.cs",
    "SDL3_FNAPlatform.cs": "src/FNAPlatform/SDL3_FNAPlatform.cs",
}
SDL_HEADERS = ("SDL_keycode.h", "SDL_gamepad.h")
OUT = os.path.join(ROOT, "rust", "crates", "trs_input", "src", "xna_gen.rs")

# Expected sizes: a changed count means FNA changed and the table needs a look, not a silent regeneration.
# The installed FNA.dll (the one vanilla runs) differs from the source above in four INTERNAL_keyMap entries. Found by the
# reflection dump (tools/gen-input-tables.sh, 2026-12-17): the DLL is the truth, so these are applied on top of the source,
# and the --dll-dump check fails if the DLL changes again. SDLK_LESS and SDLK_MUTE are not in the DLL; SDLK_KP_PERIOD maps to
# OemPeriod (the source says Decimal); SDLK_KP_DECIMAL maps to Decimal (the source has no entry for it).
DLL_KEYMAP_REMOVE = (0x3C, 0x4000007F)
DLL_KEYMAP_SET = {0x40000063: "OemPeriod", 0x400000DC: "Decimal"}
EXPECT_KEY_MAP_ENTRIES = 129  # INTERNAL_keyMap entries of the installed DLL (source 130, less 2, plus 1)
EXPECT_GAMEPAD_BLOCKS = 21        # SDL_GetGamepadButton blocks that set a Buttons bit (Misc1 counted twice)


class GenError(Exception):
    pass


def fetch_fna(fna_dir):
    os.makedirs(fna_dir, exist_ok=True)
    out = {}
    for name, path in FNA_FILES.items():
        local = os.path.join(fna_dir, name)
        if not os.path.exists(local):
            with urllib.request.urlopen(RAW + path, timeout=60) as resp:
                data = resp.read()
            with open(local, "wb") as fh:
                fh.write(data)
        with open(local, encoding="utf-8-sig") as fh:
            out[name] = fh.read()
    return out


def read_header(sdl_dir, name):
    with open(os.path.join(sdl_dir, name), encoding="utf-8") as fh:
        return fh.read()


def parse_enum_body(text, enum_name):
    """(name, value) pairs of a C# enum with implicit and explicit values (C# rules)."""
    m = re.search(r"public enum " + enum_name + r"\s*\{", text)
    if not m:
        raise GenError("enum %s not found" % enum_name)
    end = text.index("\n\t}", m.end())
    pairs = []
    nxt = 0
    for line in text[m.end():end].splitlines():
        s = line.strip()
        if not s or s.startswith("//") or s.startswith("/*") or s.startswith("*") or s.startswith("#"):
            continue
        mm = re.match(r"^(\w+)\s*(?:=\s*(0x[0-9a-fA-F]+|\d+))?\s*,?\s*$", s)
        if not mm:
            raise GenError("unparsed line in enum %s: %r" % (enum_name, line))
        value = nxt if mm.group(2) is None else int(mm.group(2), 0)
        pairs.append((mm.group(1), value))
        nxt = value + 1
    return pairs


def parse_sdl_keycodes(header):
    codes = {}
    for m in re.finditer(r"#define SDLK_(\w+)\s+0x([0-9a-fA-F]+)u\b", header):
        codes[m.group(1)] = int(m.group(2), 16)
    return codes


def parse_sdl_gamepad_buttons(header):
    m = re.search(r"typedef enum SDL_GamepadButton\s*\{(.*?)\}\s*SDL_GamepadButton;", header, re.S)
    if not m:
        raise GenError("SDL_GamepadButton not found")
    pairs = []
    nxt = 0
    for line in m.group(1).splitlines():
        mm = re.match(r"^\s*SDL_GAMEPAD_BUTTON_(\w+)\s*(?:=\s*(-?\d+))?\s*,?", line)
        if not mm:
            continue
        value = nxt if mm.group(2) is None else int(mm.group(2))
        if mm.group(1) == "INVALID" and value != -1:
            raise GenError("SDL_GAMEPAD_BUTTON_INVALID is not -1 in this header")
        pairs.append((mm.group(1), value))
        nxt = value + 1
    return pairs


def parse_key_map(text, sdl_codes):
    m = re.search(r"INTERNAL_keyMap = new Dictionary<int, Keys>\(\)\s*\{(.*?)\n\s*\};", text, re.S)
    if not m:
        raise GenError("INTERNAL_keyMap not found")
    entries = []
    for line in m.group(1).splitlines():
        s = line.strip()
        if not s.startswith("{"):
            continue
        mm = re.match(r"^\{\s*(?:\(int\)\s*SDL\.SDL_Keycode\.SDLK_(\w+)|'(.)'\s*(?:/\*.*?\*/)?)\s*,\s*Keys\.(\w+)\s*\}", s)
        if not mm:
            raise GenError("unparsed key map line: %r" % line)
        if mm.group(1) is not None:
            if mm.group(1) not in sdl_codes:
                raise GenError("SDLK_%s missing from SDL_keycode.h" % mm.group(1))
            code = sdl_codes[mm.group(1)]
        else:
            code = ord(mm.group(2))
        entries.append((code, mm.group(3)))
    codes = [c for c, _ in entries]
    if len(set(codes)) != len(codes):
        raise GenError("duplicate SDL keycode in INTERNAL_keyMap (the C# Dictionary would throw)")
    table = {c: n for c, n in entries if c not in DLL_KEYMAP_REMOVE}
    table.update(DLL_KEYMAP_SET)
    entries = sorted(table.items())
    if len(entries) != EXPECT_KEY_MAP_ENTRIES:
        raise GenError("key map has %d entries, expected %d" % (len(entries), EXPECT_KEY_MAP_ENTRIES))
    return entries


def parse_gamepad_map(text, buttons, sdl_buttons):
    pat = re.compile(
        r"if \((?P<cap>INTERNAL_capabilities\[index\]\.HasBigButton && )?"
        r"SDL\.SDL_GetGamepadButton\(device, SDL\.SDL_GamepadButton\.SDL_GAMEPAD_BUTTON_(?P<btn>\w+)\)\)\s*"
        r"\{?\s*gc_buttonState \|= Buttons\.(?P<bit>\w+);")
    rows = []
    for m in pat.finditer(text):
        btn, bit = m.group("btn"), m.group("bit")
        if btn not in sdl_buttons:
            raise GenError("SDL_GAMEPAD_BUTTON_%s not in SDL_gamepad.h" % btn)
        if bit not in buttons:
            raise GenError("Buttons.%s not in Buttons.cs" % bit)
        rows.append((sdl_buttons[btn], buttons[bit], m.group("cap") is not None, btn, bit))
    if len(rows) != EXPECT_GAMEPAD_BLOCKS:
        raise GenError("gamepad map has %d blocks, expected %d" % (len(rows), EXPECT_GAMEPAD_BLOCKS))
    return rows


def rust_enum(name, pairs, doc):
    out = ["/// %s" % doc, "#[repr(i32)]", "#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]", "pub enum %s {" % name]
    for ident, value in pairs:
        out.append("    %s = %d," % (ident, value))
    out.append("}")
    out.append("")
    out.append("impl %s {" % name)
    out.append("    /// Every variant, in the C# declaration order.")
    out.append("    pub const ALL: &'static [%s] = &[" % name)
    for ident, _ in pairs:
        out.append("        %s::%s," % (name, ident))
    out.append("    ];")
    out.append("")
    out.append("    /// The C# name of the variant (the name saved profiles use).")
    out.append("    pub const fn name(self) -> &'static str {")
    out.append("        match self {")
    for ident, _ in pairs:
        out.append("            %s::%s => \"%s\"," % (name, ident, ident))
    out.append("        }")
    out.append("    }")
    out.append("")
    out.append("    /// The variant with this C# name, or `None`.")
    out.append("    pub fn from_name(name: &str) -> Option<%s> {" % name)
    out.append("        match name {")
    for ident, _ in pairs:
        out.append("            \"%s\" => Some(%s::%s)," % (ident, name, ident))
    out.append("            _ => None,")
    out.append("        }")
    out.append("    }")
    out.append("")
    out.append("    /// The C# value of the variant.")
    out.append("    pub const fn value(self) -> i32 {")
    out.append("        self as i32")
    out.append("    }")
    out.append("")
    out.append("    /// The variant with this C# value, or `None`.")
    out.append("    pub fn from_value(value: i32) -> Option<%s> {" % name)
    out.append("        Self::ALL.iter().copied().find(|k| *k as i32 == value)")
    out.append("    }")
    out.append("}")
    out.append("")
    return out


def render(keys, buttons, states, key_map, gamepad_rows, sdl_pad_names, rev_line):
    out = [
        "// GENERATED by tools/gen-input-tables.py (plan 71, sub-step 9a2). Do not edit by hand; run the script.",
        "// Source: FNA %s (MS-PL, reference only): src/Input/Keys.cs, Buttons.cs, ButtonState.cs and" % rev_line,
        "// src/FNAPlatform/SDL3_FNAPlatform.cs; SDL3 headers SDL_keycode.h and SDL_gamepad.h. The names and values are an",
        "// API and file-format fact (saved profiles store the names): a change here is a change of saved files.",
        "",
    ]
    out += rust_enum("Keys", keys, "XNA `Keys` (Microsoft.Xna.Framework.Input), names and values as FNA declares them.")
    out += rust_enum("ButtonState", states, "XNA `ButtonState`.")
    out.append("/// XNA `Buttons` (a `[Flags]` enum): every name with its bit, in the C# declaration order.")
    out.append("pub const BUTTON_NAMES: &[(&str, u32)] = &[")
    for name, value in buttons:
        out.append("    (\"%s\", 0x%08X)," % (name, value))
    out.append("];")
    out.append("")
    out.append("/// SDL3 keycode (SDL_Keycode, the `SDLK_*` values) to `Keys`, sorted by keycode, as FNA's `INTERNAL_keyMap`.")
    out.append("/// A keycode not listed here maps to `Keys::None` (no scancode fallback in FNA).")
    out.append("pub const SDL_KEYCODE_KEYS: &[(u32, Keys)] = &[")
    for code, ident in key_map:
        out.append("    (0x%08X, Keys::%s)," % (code, ident))
    out.append("];")
    out.append("")
    out.append("/// SDL3 gamepad button (`SDL_GamepadButton` values) names and values, as SDL_gamepad.h declares them.")
    out.append("pub const SDL_GAMEPAD_BUTTON_NAMES: &[(&str, u32)] = &[")
    for name, value in sdl_pad_names:
        out.append("    (\"%s\", %d)," % (name, value))
    out.append("];")
    out.append("")
    out.append("/// SDL3 gamepad button to `Buttons` bit, as FNA's GetGamepadState sets them: (SDL button, Buttons bit, needs the")
    out.append("/// controller's big-button capability). Misc1 appears twice: `BigButton` (capability) and `Misc1EXT` (always).")
    out.append("pub const SDL_GAMEPAD_BUTTON_BITS: &[(u32, u32, bool)] = &[")
    for sdl_value, bit, cap, btn, bname in gamepad_rows:
        out.append("    (%d, 0x%08X, %s), // SDL_GAMEPAD_BUTTON_%s -> Buttons.%s" % (sdl_value, bit, "true" if cap else "false", btn, bname))
    out.append("];")
    out.append("")
    return "\n".join(out)


def build(fna_dir, sdl_dir):
    fna = fetch_fna(fna_dir)
    keys = parse_enum_body(fna["Keys.cs"], "Keys")
    buttons = parse_enum_body(fna["Buttons.cs"], "Buttons")
    states = parse_enum_body(fna["ButtonState.cs"], "ButtonState")
    for label, pairs in (("Keys", keys), ("ButtonState", states)):
        names = [n for n, _ in pairs]
        values = [v for _, v in pairs]
        if len(set(names)) != len(names):
            raise GenError("duplicate name in %s" % label)
        if len(set(values)) != len(values):
            raise GenError("duplicate value in %s (a Rust enum cannot hold aliases)" % label)
    if len({n for n, _ in buttons}) != len(buttons):
        raise GenError("duplicate name in Buttons")
    button_bits = dict(buttons)
    kc_header = read_header(sdl_dir, "SDL_keycode.h")
    pad_header = read_header(sdl_dir, "SDL_gamepad.h")
    sdl_codes = parse_sdl_keycodes(kc_header)
    key_map = parse_key_map(fna["SDL3_FNAPlatform.cs"], sdl_codes)
    key_names = {n for n, _ in keys}
    for _, ident in key_map:
        if ident not in key_names:
            raise GenError("key map target Keys.%s is not a Keys name" % ident)
    sdl_pad = parse_sdl_gamepad_buttons(pad_header)
    sdl_pad_map = dict(sdl_pad)
    gamepad_rows = parse_gamepad_map(fna["SDL3_FNAPlatform.cs"], button_bits, sdl_pad_map)
    sdl_pad_names = [(n, v) for n, v in sdl_pad if n not in ("INVALID", "COUNT")]
    text = render(keys, buttons, states, key_map, gamepad_rows, sdl_pad_names, REVISION)
    return text, keys, buttons, states, key_map, gamepad_rows


def main(argv):
    check = "--check" in argv
    dll_dump = None
    fna_dir = os.path.join(ROOT, "reports", "fna-src", REVISION)
    sdl_dir = "/usr/include/SDL3"
    args = list(argv)
    for flag in ("--dll-dump", "--fna-dir", "--sdl-include"):
        if flag in args:
            i = args.index(flag)
            value = args[i + 1]
            if flag == "--dll-dump":
                dll_dump = value
            elif flag == "--fna-dir":
                fna_dir = value
            else:
                sdl_dir = value
            del args[i:i + 2]
    try:
        text, keys, buttons, states, key_map, gamepad_rows = build(fna_dir, sdl_dir)
    except GenError as exc:
        print("gen-input-tables: stop: %s" % exc, file=sys.stderr)
        return 1
    if dll_dump is not None:
        return compare_dump(dll_dump, keys, buttons, states, key_map)
    if check:
        try:
            with open(OUT, encoding="utf-8") as fh:
                on_disk = fh.read()
        except FileNotFoundError:
            on_disk = None
        if on_disk != text:
            print("gen-input-tables: %s differs from the source; run tools/gen-input-tables.py" % OUT, file=sys.stderr)
            return 1
        print("up to date: %d keys, %d buttons, %d keycode entries, %d gamepad blocks"
              % (len(keys), len(buttons), len(key_map), len(gamepad_rows)))
        return 0
    with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    print("wrote %s" % OUT)
    return 0


def compare_dump(path, keys, buttons, states, key_map):
    """A dump line is `KEY|BUTTON|STATE <name> <value>` (decimal), one per member, written by the reflection probe.
    `KEYMAP <sdl keycode> <Keys name>` is the SDL3 backend's keycode table (the private INTERNAL_keyMap of FNA's
    SDL3_FNAPlatform), compared with the generated SDL_KEYCODE_KEYS table."""
    seen = {"KEY": [], "BUTTON": [], "STATE": [], "KEYMAP": []}
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            parts = line.split()
            if len(parts) == 3 and parts[0] in ("KEY", "BUTTON", "STATE"):
                seen[parts[0]].append((parts[1], int(parts[2])))
            elif len(parts) == 3 and parts[0] == "KEYMAP":
                seen["KEYMAP"].append((int(parts[1]), parts[2]))
    expected = {"KEY": keys, "BUTTON": buttons, "STATE": states, "KEYMAP": key_map}
    bad = 0
    for tag, pairs in expected.items():
        if sorted(seen[tag]) != sorted(pairs):
            bad += 1
            print("gen-input-tables: %s differs from the installed FNA.dll (source %d, dll %d)"
                  % (tag, len(pairs), len(seen[tag])), file=sys.stderr)
            only_src = sorted(set(pairs) - set(seen[tag]))
            only_dll = sorted(set(seen[tag]) - set(pairs))
            for item in only_src[:20]:
                print("  only in source: %r" % (item,), file=sys.stderr)
            for item in only_dll[:20]:
                print("  only in dll:    %r" % (item,), file=sys.stderr)
    if bad:
        return 1
    print("dll dump agrees: %d keys, %d buttons, %d button states, %d keycode entries"
          % (len(keys), len(buttons), len(states), len(key_map)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
