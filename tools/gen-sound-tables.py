#!/usr/bin/env python3
"""Generate rust/crates/trs_audio/src/ids_gen.rs: the sound and music id tables (plan 70, 8h0a).

Source (read only, plain file reads, no game run):
  pristine/Terraria/ID/SoundID.cs   1-1253: the `public const int` ids, the 506 `LegacySoundStyle` fields, `CreateTrackable`
                                    (and with it the trackable path list), the three counts and the pitch constant
  pristine/Terraria/ID/MusicID.cs   1-223: the `public const int` music ids, `Count`, `Sets.CanBeRecorded`
  pristine/Terraria/Audio/LegacySoundStyle.cs  `WithVolumePerceived` (volume ^ 1.6609, `Math.Pow` in double, cast to float)

The style fields are straight-line static initialisers, in textual order (C# runs them in that order, so `CreateTrackable`
fills the path list in that order). The script reads each `public static readonly LegacySoundStyle X = <expr>;` and evaluates
the expression chain with C# semantics: `float` is single precision (every operation rounded to f32), `Math.Pow` is double.
Anything outside the forms the file uses stops the script with the line that failed.

    tools/gen-sound-tables.py           write the file (byte-equal on rerun)
    tools/gen-sound-tables.py --check   re-derive everything from the C# and exit 1 if the file on disk differs
"""
import hashlib
import math
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
PRISTINE = os.path.join(ROOT, "pristine", "Terraria")
SOUNDID = os.path.join(PRISTINE, "ID", "SoundID.cs")
MUSICID = os.path.join(PRISTINE, "ID", "MusicID.cs")
OUT = os.path.join(ROOT, "rust", "crates", "trs_audio", "src", "ids_gen.rs")

SOUND_TYPES = {"Sound": 0, "Ambient": 1, "Music": 2}
PERCEIVED_EXPONENT = 1.6609  # `float num = 1.6609f;` in LegacySoundStyle.WithVolumePerceived


ITEM_DEFAULTS = (1.0, struct.unpack("<f", struct.pack("<f", 0.06))[0], 0)  # SoundID.ItemDefaults: volume, pitch variance, type


class CsError(Exception):
    pass


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


def read(path):
    with open(path, encoding="utf-8-sig") as fh:
        return fh.read()


def sha(path):
    with open(path, "rb") as fh:
        return hashlib.sha256(fh.read()).hexdigest()


def f32_lit(x):
    """Shortest decimal that parses back to the same f32 (as a Rust literal)."""
    for p in range(1, 10):
        s = "%.*g" % (p, x)
        if f32(float(s)) == x:
            if "e" in s:
                s = repr(float(s))
            if "." not in s and "e" not in s:
                s += ".0"
            return s
    raise CsError(f"no f32 literal for {x}")


# ---------------------------------------------------------------- expression chain

def split_args(s):
    out, depth, cur = [], 0, ""
    for ch in s:
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        if ch == "," and depth == 0:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur.strip())
    return out


def parse_chain(expr):
    """`a(b).c(d)` -> [("a", "b"), ("c", "d")]; a bare identifier has args None; `new ` is dropped."""
    expr = expr.strip()
    if expr.startswith("new "):
        expr = expr[4:]
    parts, i = [], 0
    while i < len(expr):
        m = re.match(r"[A-Za-z_]\w*", expr[i:])
        if not m:
            raise CsError(f"cannot parse {expr!r} at {i}")
        name = m.group(0)
        i += m.end()
        args = None
        if i < len(expr) and expr[i] == "(":
            depth, j = 0, i
            while True:
                if expr[j] == "(":
                    depth += 1
                elif expr[j] == ")":
                    depth -= 1
                    if depth == 0:
                        break
                j += 1
            args = expr[i + 1:j]
            i = j + 1
        parts.append((name, args))
        if i < len(expr):
            if expr[i] != ".":
                raise CsError(f"expected '.' in {expr!r} at {i}")
            i += 1
    return parts


def eval_float(s):
    s = s.strip()
    m = re.fullmatch(r"(\d+(?:\.\d+)?)f", s)
    if m:
        return f32(float(m.group(1)))
    m = re.fullmatch(r"(\d+(?:\.\d+)?)f\s*/\s*(\d+(?:\.\d+)?)f", s)
    if m:
        return f32(f32(float(m.group(1))) / f32(float(m.group(2))))
    raise CsError(f"unsupported float expression {s!r}")


class Style:
    def __init__(self, sound_id, style, variations=1, stype=0, volume=1.0, pitch=0.0, max_inst=0):
        self.sound_id, self.style, self.variations = sound_id, style, variations
        self.stype, self.volume, self.pitch, self.max_inst = stype, volume, pitch, max_inst

    def copy(self, **kw):
        d = dict(self.__dict__)
        d.update(kw)
        s = Style(0, 0)
        s.__dict__.update(d)
        return s


def eval_create_trackable(args, paths):
    a = split_args(args)
    name = re.fullmatch(r'"([^"]*)"', a[0])
    if not name:
        raise CsError(f"CreateTrackable name {a[0]!r}")
    name = name.group(1)
    rest = a[1:]
    variations, stype, max_inst, defaults = 1, 0, 0, None
    k = 0
    if k < len(rest) and re.fullmatch(r"\d+", rest[k]):
        variations = int(rest[k])
        k += 1
    if k < len(rest) and rest[k] == "ItemDefaults":
        defaults = ITEM_DEFAULTS
        k += 1
    elif k < len(rest) and rest[k].startswith("SoundType."):
        stype = SOUND_TYPES[rest[k][10:]]
        k += 1
        if k < len(rest):
            max_inst = int(rest[k])
            k += 1
    if k != len(rest):
        raise CsError(f"unsupported CreateTrackable arguments {args!r}")
    if variations <= 0:
        raise CsError("variations must be positive")
    count = len(paths)
    if variations == 1:
        paths.append(name)
    else:
        for i in range(variations):
            paths.append(f"{name}_{i}")
    s = Style(42, count, variations, stype, 1.0, 0.0, max_inst)
    if defaults:
        # CreateTrackable(name, variations, defaults): type from the defaults, pitch then volume applied
        s = s.copy(stype=defaults[2], pitch=defaults[1], volume=defaults[0])
    return s


def eval_style(expr, known, paths):
    chain = parse_chain(expr)
    head, hargs = chain[0]
    if head == "LegacySoundStyle":
        a = split_args(hargs)
        if len(a) != 2:
            raise CsError(f"LegacySoundStyle arguments {hargs!r}")
        s = Style(int(a[0]), int(a[1]))
    elif head == "CreateTrackable":
        s = eval_create_trackable(hargs, paths)
    elif hargs is None and head in known:
        s = known[head]
    else:
        raise CsError(f"unknown style head {head!r}")
    for name, args in chain[1:]:
        if name == "WithVolume":
            s = s.copy(volume=eval_float(args))
        elif name == "WithPitchVariance":
            s = s.copy(pitch=eval_float(args))
        elif name == "WithVolumePerceived":
            v = eval_float(args)
            # (float)Math.Pow(volume, num): both float operands widen to double, the result narrows to float
            s = s.copy(volume=f32(math.pow(v, f32(PERCEIVED_EXPONENT))))
        else:
            raise CsError(f"unsupported chain call {name}")
    return s


# ---------------------------------------------------------------- naming

def upper_snake(name):
    s = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", name)
    s = re.sub(r"(?<=[A-Z])(?=[A-Z][a-z])", "_", s)
    return s.upper()


def unique_idents(names, what):
    out, seen = [], {}
    for n in names:
        u = upper_snake(n)
        if u in seen:
            raise CsError(f"{what}: {n} and {seen[u]} both become {u}")
        seen[u] = n
        out.append(u)
    return out


# ---------------------------------------------------------------- generation

def generate():
    sid = read(SOUNDID)
    mid = read(MUSICID)

    consts = [(m.group(1), int(m.group(2))) for m in re.finditer(r"public const int (\w+) = (-?\d+);", sid)]
    pitch_const = re.search(r"public const float playerVoicePitchVariance = ([\d.]+)f;", sid)
    npc_death = int(re.search(r"public static short NPCDeathCount = (\d+);", sid).group(1))
    item_count = int(re.search(r"public static short ItemSoundCount = (\d+);", sid).group(1))

    styles, paths, known = [], [], {}
    decl = re.compile(r"^\tpublic static readonly LegacySoundStyle (\w+) = (.*);$")
    n_decl_lines = 0
    for lineno, line in enumerate(sid.split("\n"), 1):
        if line.startswith("\tpublic static readonly LegacySoundStyle"):
            n_decl_lines += 1
            m = decl.match(line.rstrip("\r"))
            if not m:
                raise CsError(f"SoundID.cs:{lineno}: unparsed style declaration")
            name = m.group(1)
            if name in known:
                raise CsError(f"SoundID.cs:{lineno}: duplicate style {name}")
            try:
                s = eval_style(m.group(2), known, paths)
            except CsError as e:
                raise CsError(f"SoundID.cs:{lineno}: {e}")
            known[name] = s
            styles.append((name, s))
    if n_decl_lines != len(styles):
        raise CsError("style line count mismatch")

    music = [(m.group(1), int(m.group(2))) for m in re.finditer(r"public const int (\w+) = (-?\d+);", mid)]
    music_count = dict(music)["Count"]
    rec = re.search(r"CanBeRecorded = Factory\.CreateBoolSet\((true|false), ([\d, ]+)\);", mid)
    rec_default = rec.group(1) == "true"
    rec_flips = [int(x) for x in rec.group(2).split(",")]
    sets_factory = int(re.search(r"new SetFactory\((\d+)\)", mid).group(1))
    can_record = [rec_default] * sets_factory
    for t in rec_flips:
        can_record[t] = not rec_default

    music_ids = [(n, v) for n, v in music if n != "Count"]
    checks = []
    checks.append((len(styles) == 506, f"506 LegacySoundStyle entries (found {len(styles)})"))
    calls = len(re.findall(r"= CreateTrackable\(", sid))
    checks.append((calls == 161, f"161 CreateTrackable field initialisers (the word occurs 168 times in the file, 7 in the helper bodies; found {calls}); the path list has {len(paths)} paths with the variations"))
    checks.append((len(music_ids) == 105 and music_count == 105 == sets_factory, f"105 music ids, Count 105, SetFactory 105 (found {len(music_ids)}, {music_count}, {sets_factory})"))
    checks.append(([v for _, v in music_ids] == list(range(105)), "music ids are 0..104 in order"))
    sound_vals = [v for _, v in consts]
    checks.append((sound_vals == list(range(len(sound_vals))), f"SoundID ints are 0..{len(sound_vals) - 1} in order"))
    tr = [s for _, s in styles if s.sound_id == 42]
    checks.append((all(s.style + s.variations <= len(paths) for s in tr), "every trackable style indexes inside the path list"))
    # each CreateTrackable call owns a fresh range (derived styles repeat one): the ranges tile the list exactly
    ranges = sorted({(s.style, s.variations) for s in tr})
    pos, tiled = 0, True
    for a, n in ranges:
        tiled = tiled and a == pos
        pos = a + n
    checks.append((tiled and pos == len(paths), "the trackable ranges tile the path list with no gap"))
    checks.append((all(0 <= s.stype <= 2 for _, s in styles), "sound types 0..2"))
    for ok, what in checks:
        if not ok:
            raise CsError("check failed: " + what)
    return dict(
        consts=consts, styles=styles, paths=paths, music=music_ids, music_count=music_count, can_record=can_record,
        pitch_const=pitch_const.group(1), npc_death=npc_death, item_count=item_count, checks=checks,
        sid_sha=sha(SOUNDID), mid_sha=sha(MUSICID),
    )


def rust_text(d):
    style_names = [n for n, _ in d["styles"]]
    style_idents = unique_idents(style_names, "styles")
    sound_idents = unique_idents([n for n, _ in d["consts"]], "SoundID ints")
    music_idents = unique_idents([n for n, _ in d["music"]], "MusicID ints")
    o = []
    w = o.append
    w(f"""//! GENERATED by `tools/gen-sound-tables.py` from `pristine/Terraria/ID/SoundID.cs` (1-1253; source sha256
//! {d["sid_sha"]}) and `pristine/Terraria/ID/MusicID.cs` (1-223; source sha256 {d["mid_sha"]}), plan 70 part 8h0a.
//! Do not edit by hand: re-run the generator (`--check` re-derives everything from the C# and compares).
//!
//! The vanilla sound and music id tables, in declaration order (the order C# runs the static initialisers, so the order
//! of `CreateTrackable` calls and the trackable path list are the vanilla ones). The counts below are the only place
//! a vanilla count is written down; everything else reads the registry's lengths (`ids.rs`, mod-ready rule 1).

use crate::ids::StyleDef;

/// Number of `LegacySoundStyle` fields in `SoundID`.
pub const VANILLA_STYLE_COUNT: usize = {len(d["styles"])};
/// Length of vanilla's trackable path list (`SoundID.TrackableLegacySoundCount`).
pub const VANILLA_TRACKABLE_COUNT: usize = {len(d["paths"])};
/// `MusicID.Count`.
pub const VANILLA_MUSIC_COUNT: usize = {d["music_count"]};
/// `SoundID.NPCDeathCount`.
pub const NPC_DEATH_COUNT: i16 = {d["npc_death"]};
/// `SoundID.ItemSoundCount`.
pub const ITEM_SOUND_COUNT: i16 = {d["item_count"]};
/// `SoundID.playerVoicePitchVariance`.
pub const PLAYER_VOICE_PITCH_VARIANCE: f32 = {d["pitch_const"]};

/// `public const int` legacy sound ids of `SoundID` (the first argument of `LegacySoundStyle`).
pub mod sound_id {{""")
    for (n, v), ident in zip(d["consts"], sound_idents):
        w(f"    /// `SoundID.{n}`\n    pub const {ident}: i32 = {v};")
    w("}\n\n/// `public const int` ids of `MusicID` (`Count` excluded; it is `VANILLA_MUSIC_COUNT`).\npub mod music_id {")
    for (n, v), ident in zip(d["music"], music_idents):
        w(f"    /// `MusicID.{n}`\n    pub const {ident}: i32 = {v};")
    w("}\n\n/// Index of each `SoundID` style field in `LEGACY_STYLES` (declaration order).\npub mod style {")
    for i, ident in enumerate(style_idents):
        w(f"    pub const {ident}: usize = {i};")
    w("}\n")
    w("/// The `LegacySoundStyle` fields in declaration order: name, sound id, style, variations, sound type (0 sound, 1 ambient,\n/// 2 music), volume, pitch variance, max tracked instances.\n#[rustfmt::skip]\npub static LEGACY_STYLES: &[StyleDef] = &[")
    for n, s in d["styles"]:
        w(f'    StyleDef::new("{n}", {s.sound_id}, {s.style}, {s.variations}, {s.stype}, {f32_lit(s.volume)}, {f32_lit(s.pitch)}, {s.max_inst}),')
    w("];\n")
    w("/// `SoundID._trackableLegacySoundPathList`, in order (a style with variations owns `name_0`, `name_1`, ...).\n#[rustfmt::skip]\npub static TRACKABLE_PATHS: &[&str] = &[")
    for p in d["paths"]:
        w(f'    "{p}",')
    w("];\n")
    w("/// `MusicID` names by id (`MUSIC_NAMES[MusicID.X]` is `\"X\"`).\n#[rustfmt::skip]\npub static MUSIC_NAMES: &[&str] = &[")
    for n, v in d["music"]:
        w(f'    "{n}",')
    w("];\n")
    w("/// `MusicID.Sets.CanBeRecorded` (`Factory.CreateBoolSet(true, 0, 28, 45, 102)`), indexed by music id.\n#[rustfmt::skip]\npub static MUSIC_CAN_BE_RECORDED: &[bool] = &[")
    row = []
    for b in d["can_record"]:
        row.append("true" if b else "false")
    for i in range(0, len(row), 12):
        w("    " + ", ".join(row[i:i + 12]) + ",")
    w("];")
    return "\n".join(o) + "\n"


def main(argv):
    check_only = "--check" in argv
    try:
        d = generate()
    except CsError as err:
        print(f"gen-sound-tables: {err}", file=sys.stderr)
        return 2
    text = rust_text(d)
    for ok, what in d["checks"]:
        print(("ok   " if ok else "FAIL ") + what)
    if check_only:
        on_disk = read(OUT) if os.path.exists(OUT) else ""
        if on_disk != text:
            print(f"gen-sound-tables: {os.path.relpath(OUT, ROOT)} differs from the generator", file=sys.stderr)
            return 1
        print("up to date")
        return 0
    with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    print(f"wrote {os.path.relpath(OUT, ROOT)} ({len(text)} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
