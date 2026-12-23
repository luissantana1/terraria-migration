#!/usr/bin/env python3
"""Generate the Player record (plans/58-player-module-roadmap.md, N32-001).

`Player` has about 1,000 plain instance fields (602 bools alone). Writing the record, its C# mirror and Pack/Apply by
hand would be a transcription job with one silent typo per hundred lines, so they are generated from the pristine
declarations instead:

  rust/crates/terraria_rs/src/player/record.rs     PlayerRecord (repr(C, packed)), PLAYER_RECORD_SIZE, PLAYER_RECORD_FIELDS
  csharp/common/PortDiag/PlayerRecord.g.cs         NativePlayerRecord, PlayerBridge.Pack / Apply, PlayerBridge.RecordLayout

Field order is pristine declaration order (Entity's fields first, then Player's), so the layout only changes if this
script's include rules change. Re-running on unchanged input is a fixed point (byte-identical output).

What goes in:
  * every public/internal instance field of Entity and Player whose type is a plain scalar (bool, byte, sbyte, short,
    ushort, int, uint, long, ulong, float, double) or Vector2 / Point (two components);
  * the fixed arrays in ARRAYS below (simulation state the Update/ItemCheck/buff code indexes); bool arrays become bit
    sets of u32 words.
What stays out (and is reached through facts or services instead): reference-typed fields (Item, Mount, the helper
objects), strings, DateTime, Color, Rectangle (frames), nullable vectors, and presentation/UI arrays (shadows, item
flames, speedometer, hide flags, spawn points, adjTile).

Player's private instance fields (decision 5 of plan 58) are included by the same type rules: the rewriter mode
`player-private-fields` makes them internal in server/ and host/ (all but `_channelShotCache`, whose type is a private
nested struct), so Pack / Apply can reach them. Pristine still declares them private, which is why this script reads
`private` declarations of Player too.

Usage: tools/gen-player-record.py [--check]   (--check: exit 1 if the outputs would change)
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(os.path.dirname(ROOT), "terraria-reference", "decompiled-pristine", "Terraria")
RUST_OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "player", "record.rs")
CS_OUT = os.path.join(ROOT, "csharp", "common", "PortDiag", "PlayerRecord.g.cs")

SCALARS = {
    # C# type: (rust type, C# storage type, size, pack expression format, apply expression format)
    "bool": ("u8", "byte", 1),
    "byte": ("u8", "byte", 1),
    "sbyte": ("i8", "sbyte", 1),
    "short": ("i16", "short", 2),
    "ushort": ("u16", "ushort", 2),
    "int": ("i32", "int", 4),
    "uint": ("u32", "uint", 4),
    "long": ("i64", "long", 8),
    "ulong": ("u64", "ulong", 8),
    "float": ("f32", "float", 4),
    "double": ("f64", "double", 8),
}
PAIRS = {"Vector2": ("f32", "float", 4, "X", "Y", "new Vector2({x}, {y})"), "Point": ("i32", "int", 4, "X", "Y", "new Point({x}, {y})")}

# Fixed arrays: C# name -> (element kind, length, length expression for the guard). "bits" = bool[] as u32 words.
ARRAYS = {
    "buffType": ("int", 44, "Player.maxBuffs"),
    "buffTime": ("int", 44, "Player.maxBuffs"),
    "buffImmune": ("bits", 401, "BuffID.Count"),
    # Plan 70 8d2e part F (decision 42): the chest-stack flags of the inventory (Player.cs 1561, bool[59]), an 8-byte sim field.
    "inventoryChestStack": ("bits", 59, None),
    "grappling": ("int", 20, None),
    "hurtCooldowns": ("int", 6, "ImmunityCooldownID.Count"),
    "doubleTapCardinalTimer": ("int", 4, None),
    "holdDownCardinalTimer": ("int", 4, None),
    "ownedProjectileCounts": ("int", 1136, "ProjectileID.Count"),
    "npcTypeNoAggro": ("bits", 697, "NPCID.Count"),
    "meleeNPCHitCooldown": ("int", 200, "Main.maxNPCs"),
    "builderAccStatus": ("int", 12, "Player.BuilderAccToggleIDs.Count"),
    # Plan 72 10b-8 part 3: the social shadow's history (UpdateSocialShadow).
    "shadowPos": ("Vector2", 3, None),
    "shadowRotation": ("float", 3, None),
    "shadowOrigin": ("Vector2", 3, None),
    "shadowDirection": ("int", 3, None),
    "solarShieldPos": ("Vector2", 3, None),
    "solarShieldVel": ("Vector2", 3, None),
    "beetlePos": ("Vector2", 3, None),
    "beetleVel": ("Vector2", 3, None),
    # private (made internal by the rewriter mode player-private-fields): the torch god / torch luck state
    "nearbyTorch": ("bits", 24, "TorchID.Count"),
    "unlitTorchX": ("int", 200, None),
    "unlitTorchY": ("int", 200, None),
}

# Synthetic members: (record name, kind, rust type, C# type, size, (pack statement, apply statement or None)).
SYNTH = [
    ("portableStoolHasAStool", "bool", "u8", "byte", 1, ("r.portableStoolHasAStool = p.portableStoolInfo.HasAStool ? (byte)1 : (byte)0;", "p.portableStoolInfo.HasAStool = r.portableStoolHasAStool != 0;")),
    ("portableStoolIsInUse", "bool", "u8", "byte", 1, ("r.portableStoolIsInUse = p.portableStoolInfo.IsInUse ? (byte)1 : (byte)0;", "p.portableStoolInfo.IsInUse = r.portableStoolIsInUse != 0;")),
    ("portableStoolHeightBoost", "scalar", "i32", "int", 4, ("r.portableStoolHeightBoost = p.portableStoolInfo.HeightBoost;", "p.portableStoolInfo.HeightBoost = r.portableStoolHeightBoost;")),
    ("portableStoolVisualYOffset", "scalar", "i32", "int", 4, ("r.portableStoolVisualYOffset = p.portableStoolInfo.VisualYOffset;", "p.portableStoolInfo.VisualYOffset = r.portableStoolVisualYOffset;")),
    ("portableStoolMapYOffset", "scalar", "i32", "int", 4, ("r.portableStoolMapYOffset = p.portableStoolInfo.MapYOffset;", "p.portableStoolInfo.MapYOffset = r.portableStoolMapYOffset;")),
    # Plan 72 10b-8 part 6: the helper structs held by Player (sitting, sleeping, shimmer unstuck) and the intention guesser object.
    ("sittingIsSitting", "bool", "u8", "byte", 1, ("r.sittingIsSitting = p.sitting.isSitting ? (byte)1 : (byte)0;", "p.sitting.isSitting = r.sittingIsSitting != 0;")),
    ("sittingOffsetX", "scalar", "f32", "float", 4, ("r.sittingOffsetX = p.sitting.offsetForSeat.X;", "p.sitting.offsetForSeat = new Vector2(r.sittingOffsetX, r.sittingOffsetY);")),
    ("sittingOffsetY", "scalar", "f32", "float", 4, ("r.sittingOffsetY = p.sitting.offsetForSeat.Y;", "")),
    ("sittingIndex", "scalar", "i32", "int", 4, ("r.sittingIndex = p.sitting.sittingIndex;", "p.sitting.sittingIndex = r.sittingIndex;")),
    ("sittingIsAToilet", "bool", "u8", "byte", 1, ("r.sittingIsAToilet = p.sitting.details.IsAToilet ? (byte)1 : (byte)0;", "p.sitting.details.IsAToilet = r.sittingIsAToilet != 0;")),
    ("sleepingIsSleeping", "bool", "u8", "byte", 1, ("r.sleepingIsSleeping = p.sleeping.isSleeping ? (byte)1 : (byte)0;", "p.sleeping.isSleeping = r.sleepingIsSleeping != 0;")),
    ("sleepingIndex", "scalar", "i32", "int", 4, ("r.sleepingIndex = p.sleeping.sleepingIndex;", "p.sleeping.sleepingIndex = r.sleepingIndex;")),
    ("sleepingTime", "scalar", "i32", "int", 4, ("r.sleepingTime = p.sleeping.timeSleeping;", "p.sleeping.timeSleeping = r.sleepingTime;")),
    ("sleepingOffsetX", "scalar", "f32", "float", 4, ("r.sleepingOffsetX = p.sleeping.visualOffsetOfBedBase.X;", "p.sleeping.visualOffsetOfBedBase = new Vector2(r.sleepingOffsetX, r.sleepingOffsetY);")),
    ("sleepingOffsetY", "scalar", "f32", "float", 4, ("r.sleepingOffsetY = p.sleeping.visualOffsetOfBedBase.Y;", "")),
    ("shimmerTimeLeftUnstuck", "scalar", "i32", "int", 4, ("r.shimmerTimeLeftUnstuck = p.shimmerUnstuckHelper.TimeLeftUnstuck;", "p.shimmerUnstuckHelper.TimeLeftUnstuck = r.shimmerTimeLeftUnstuck;")),
    ("shimmerIndefiniteProtection", "bool", "u8", "byte", 1, ("r.shimmerIndefiniteProtection = p.shimmerUnstuckHelper.IndefiniteProtectionActive ? (byte)1 : (byte)0;", "p.shimmerUnstuckHelper.IndefiniteProtectionActive = r.shimmerIndefiniteProtection != 0;")),
    ("intentionTime", "scalar", "i32", "int", 4, ("r.intentionTime = p.IntentionGuesser != null ? p.IntentionGuesser.TimeWithIntention : 0;", "if (p.IntentionGuesser != null) p.IntentionGuesser.TimeWithIntention = r.intentionTime;")),
    ("intentionActionTimeLeft", "scalar", "i32", "int", 4, ("r.intentionActionTimeLeft = p.IntentionGuesser != null ? p.IntentionGuesser.PlayerActiveActionTimeLeft : 0;", "if (p.IntentionGuesser != null) p.IntentionGuesser.PlayerActiveActionTimeLeft = r.intentionActionTimeLeft;")),
    ("intentionKind", "scalar", "i32", "int", 4, ("r.intentionKind = p.IntentionGuesser != null ? (int)p.IntentionGuesser.Intention : 0;", "if (p.IntentionGuesser != null) p.IntentionGuesser.Intention = (GuessedPlayerIntention)r.intentionKind;")),
    ("intentionLastCenterX", "scalar", "f32", "float", 4, ("r.intentionLastCenterX = p.IntentionGuesser != null ? p.IntentionGuesser.LastCenter.X : 0f;", "if (p.IntentionGuesser != null) p.IntentionGuesser.LastCenter = new Vector2(r.intentionLastCenterX, r.intentionLastCenterY);")),
    ("intentionLastCenterY", "scalar", "f32", "float", 4, ("r.intentionLastCenterY = p.IntentionGuesser != null ? p.IntentionGuesser.LastCenter.Y : 0f;", "")),
    ("isLockedToATile", "bool", "u8", "byte", 1, ("r.isLockedToATile = p.isLockedToATile ? (byte)1 : (byte)0;", None)),
    # Plan 72 10b-8 part 5 (b) (user-approved 2026-12-21): the four client-kept ints of `Player.SelectedItemState` (the struct's fields are made
    # internal by the rewriter, player-unit-boundaries).
    ("selItemSelected", "scalar", "i32", "int", 4, ("r.selItemSelected = p.selectedItemState.selected;", "p.selectedItemState.selected = r.selItemSelected;")),
    ("selItemHotbar", "scalar", "i32", "int", 4, ("r.selItemHotbar = p.selectedItemState.hotbar;", "p.selectedItemState.hotbar = r.selItemHotbar;")),
    ("selItemBuffered", "scalar", "i32", "int", 4, ("r.selItemBuffered = p.selectedItemState.buffered;", "p.selectedItemState.buffered = r.selItemBuffered;")),
    ("selItemOverridden", "scalar", "i32", "int", 4, ("r.selItemOverridden = p.selectedItemState.overridden;", "p.selectedItemState.overridden = r.selItemOverridden;")),
]

# Private fields the rewriter keeps private (their type is a private nested type of Player).
PRIVATE_KEPT = {"_channelShotCache"}

RUST_KEYWORDS = {"type", "move", "loop", "ref", "box", "mod", "use", "self", "crate", "fn", "match", "impl", "trait",
                 "struct", "enum", "where", "async", "await", "dyn", "final", "macro", "override", "priv", "typeof",
                 "unsized", "virtual", "yield", "try", "abstract", "become", "do", "in", "as", "break", "const",
                 "continue", "else", "extern", "false", "for", "if", "let", "mut", "pub", "return", "static", "super",
                 "true", "unsafe", "while", "gen"}

DECL = re.compile(r"^\t(public|internal|private) (?!static\b)(?!const\b)(readonly )?([A-Za-z0-9_\.<>\[\]\?]+) ([A-Za-z_][A-Za-z0-9_]*)( = [^;]*)?;$")


def snake(name):
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s)
    s = re.sub(r"_+", "_", s).strip("_").lower()
    if s in RUST_KEYWORDS:
        s += "_"
    if s[0].isdigit():
        s = "f_" + s
    return s


def declarations(path, cls_line, private_ok):
    """Instance field declarations (one tab deep) of the top-level class starting at `cls_line`. Private ones only when
    `private_ok` (Player, whose private fields the rewriter makes internal)."""
    out = []
    with open(path, encoding="utf-8-sig") as f:
        lines = f.read().split("\n")
    depth_ok = False
    for i, line in enumerate(lines):
        if i < cls_line:
            continue
        m = DECL.match(line)
        if m and m.group(1) == "private" and (not private_ok or m.group(4) in PRIVATE_KEPT):
            continue
        if m:
            out.append((m.group(3), m.group(4), bool(m.group(2)), i + 1))
    return out


def find_class(path, name):
    with open(path, encoding="utf-8-sig") as f:
        for i, line in enumerate(f):
            if re.match(r"^public (abstract )?class " + name + r"\b", line):
                return i
    raise SystemExit("class " + name + " not found in " + path)


# Platform step 0b (plans/62, PLATFORM_ARCHITECTURE §10 rule 5): the extension slot, the last field of the record. It
# is native-only, as the item and mount records' (`kind` "native"): no managed field mirrors it, Pack and Apply leave it
# alone, and the self-check does not compare it. It indexes the per-mod side storage; 0 means none.
EXT_FIELD = dict(cs="ext", kind="native", rt="u32", ct="uint", size=4, src="uint", rs="ext")


def collect():
    fields = []  # (cs_name, kind, rust_type, cs_type, size, extra)
    entity = os.path.join(PRISTINE, "Entity.cs")
    player = os.path.join(PRISTINE, "Player.cs")
    skipped = []
    for path, cls in ((entity, "Entity"), (player, "Player")):
        start = find_class(path, cls)
        for cs_type, name, readonly, line in declarations(path, start, cls == "Player"):
            if readonly:
                skipped.append((name, cs_type, "readonly"))
                continue
            if cs_type in SCALARS:
                rt, ct, size = SCALARS[cs_type]
                fields.append(dict(cs=name, kind="bool" if cs_type == "bool" else "scalar", rt=rt, ct=ct, size=size, src=cs_type))
            elif cs_type == "Rectangle":
                # Plan 72 10b-8 part 2: the four frame rectangles (headFrame, bodyFrame, legFrame, hairFrame) as four ints.
                fields.append(dict(cs=name, kind="rect", rt="i32", ct="int", size=16, src=cs_type))
            elif cs_type in PAIRS:
                rt, ct, size, a, b, ctor = PAIRS[cs_type]
                fields.append(dict(cs=name, kind="pair", rt=rt, ct=ct, size=size * 2, src=cs_type, a=a, b=b, ctor=ctor))
            elif name in ARRAYS:
                elem, length, guard = ARRAYS[name]
                if elem == "bits":
                    words = (length + 31) // 32
                    fields.append(dict(cs=name, kind="bits", rt="u32", ct="uint", size=4 * words, words=words, length=length, src=cs_type))
                elif elem == "Vector2":
                    fields.append(dict(cs=name, kind="vecarray", rt="f32", ct="float", size=8 * length, length=length, src=cs_type))
                else:
                    rt, ct, size = SCALARS[elem]
                    fields.append(dict(cs=name, kind="array", rt=rt, ct=ct, size=size * length, length=length, src=cs_type))
            else:
                skipped.append((name, cs_type, "type"))
    missing = set(ARRAYS) - {f["cs"] for f in fields}
    if missing:
        raise SystemExit("arrays not found: " + ", ".join(sorted(missing)))
    used = set()
    for f in fields:
        base = snake(f["cs"])
        name = base
        k = 2
        while name in used:
            name = base + "_" + str(k)
            k += 1
        used.add(name)
        f["rs"] = name
    # Plan 72 10b-8 part 5 (a) stop 2 (the user's answer to question 4): members of `portableStoolInfo` (a struct field) and the
    # derived `isLockedToATile` property, with their own pack and apply statements (`pack` / `apply` keys; no `apply` = pack-only).
    for name, kind, rt, ct, size, expr in SYNTH:
        f = dict(cs=name, kind=kind, rt=rt, ct=ct, size=size, src="synthetic", pack=expr[0], apply=expr[1], derived=expr[1] is None)
        base = snake(name)
        while base in used:
            base += "_2"
        used.add(base)
        f["rs"] = base
        fields.append(f)
    if "ext" in used:
        raise SystemExit("a managed field is named ext: the extension slot needs another name")
    return fields + [dict(EXT_FIELD)], skipped


def layout_kind(f):
    k = f["kind"]
    if f.get("derived"):
        return "native"  # pack-only (a property): the round-trip self-check does not compare it
    if k == "native":
        return "native"
    if k == "bool":
        return "bool"
    if k == "scalar":
        return {"f32": "f4", "f64": "f8"}.get(f["rt"], "int" + str(f["size"]))
    if k == "pair":
        return "pf" if f["rt"] == "f32" else "pi"
    if k == "rect":
        return "ri"
    if k == "array":
        return "ai"
    if k == "vecarray":
        return "av"
    return "bits"


HEADER = "GENERATED by tools/gen-player-record.py from pristine Entity.cs / Player.cs (plans/58, N32-001). Do not edit by hand."


def rust(fields):
    out = ["//! " + HEADER, "//!",
           "//! `PlayerRecord`: every plain instance field of `Entity` and `Player` (bools as 0/1 bytes, Vector2/Point as two",
           "//! components `_x`/`_y`) plus the fixed simulation arrays, in pristine declaration order. The C# mirror is",
           "//! `NativePlayerRecord` in csharp/common/PortDiag/PlayerRecord.g.cs, with `PlayerBridge.Pack` / `Apply`.",
           "//! Bool arrays are bit sets (`bit b % 32` of word `b / 32`); use the `*_bit` helpers in player.rs.",
           "", "#![allow(clippy::all)]", "",
           "#[repr(C, packed)]", "#[derive(Clone, Copy, Debug, PartialEq)]", "pub struct PlayerRecord {"]
    total = 0
    for f in fields:
        doc = f["cs"] + " (" + f["src"] + ")"
        if f["kind"] in ("bool", "scalar"):
            out.append("    /// `" + doc + "`")
            out.append("    pub " + f["rs"] + ": " + f["rt"] + ",")
        elif f["kind"] == "pair":
            out.append("    /// `" + f["cs"] + "." + f["a"] + "` (" + f["src"] + ")")
            out.append("    pub " + f["rs"] + "_x: " + f["rt"] + ",")
            out.append("    /// `" + f["cs"] + "." + f["b"] + "`")
            out.append("    pub " + f["rs"] + "_y: " + f["rt"] + ",")
        elif f["kind"] == "rect":
            for suffix, comp in (("x", "X"), ("y", "Y"), ("w", "Width"), ("h", "Height")):
                out.append("    /// `" + f["cs"] + "." + comp + "` (Rectangle)")
                out.append("    pub " + f["rs"] + "_" + suffix + ": i32,")
        elif f["kind"] == "array":
            out.append("    /// `" + doc + "`, " + str(f["length"]) + " entries")
            out.append("    pub " + f["rs"] + ": [" + f["rt"] + "; " + str(f["length"]) + "],")
        elif f["kind"] == "vecarray":
            out.append("    /// `" + f["cs"] + "[k].X`, " + str(f["length"]) + " entries")
            out.append("    pub " + f["rs"] + "_x: [f32; " + str(f["length"]) + "],")
            out.append("    /// `" + f["cs"] + "[k].Y`")
            out.append("    pub " + f["rs"] + "_y: [f32; " + str(f["length"]) + "],")
        elif f["kind"] == "bits":
            out.append("    /// `" + f["cs"] + "` (bool[" + str(f["length"]) + "]) as bits")
            out.append("    pub " + f["rs"] + ": [u32; " + str(f["words"]) + "],")
        elif f["kind"] == "native":
            out.append("    /// Extension slot (platform step 0b, §10 rule 5): an index into per-mod side storage; 0 is none. Native")
            out.append("    /// only: no managed field, Pack and Apply leave it alone.")
            out.append("    pub " + f["rs"] + ": " + f["rt"] + ",")
        total += f["size"]
    out.append("}")
    out.append("")
    out.append("/// `size_of::<PlayerRecord>()`; the C# side checks the same number through `trs_player_layout`.")
    out.append("pub const PLAYER_RECORD_SIZE: usize = " + str(total) + ";")
    out.append("/// Number of fields in the record (a Vector2 or an array counts once; the extension slot counts).")
    out.append("pub const PLAYER_RECORD_FIELDS: usize = " + str(len(fields)) + ";")
    # Flag counts of the bit-set fields: the bits above the count (up to the word size) are padding that the C# side never
    # packs (plan 70 8d2e part F correction), so the Rust setters refuse them.
    for f in fields:
        if f["kind"] == "bits":
            out.append("/// Number of flags in `" + f["cs"] + "` (bool[" + str(f["length"]) + "]); bits from here up to the word size are padding.")
            out.append("pub const " + snake(f["cs"]).upper() + "_BITS: usize = " + str(f["length"]) + ";")
    out.append("")
    out.append("impl Default for PlayerRecord {")
    out.append("    /// All zero. Every field is a plain number, so zero is valid.")
    out.append("    fn default() -> Self {")
    out.append("        // SAFETY: `PlayerRecord` is `repr(C, packed)` plain old data (integers and floats only).")
    out.append("        unsafe { std::mem::zeroed() }")
    out.append("    }")
    out.append("}")
    out.append("")
    return "\n".join(out), total


def csharp(fields):
    o = ["// " + HEADER,
         "// NativePlayerRecord mirrors PlayerRecord (rust/crates/terraria_rs/src/player/record.rs) field for field. Pack reads",
         "// a Player into it, Apply writes it back; the startup round trip (PlayerBridge.RoundTripSelfCheck) checks",
         "// Pack -> Apply -> Pack is byte-identical. RecordLayout lists (name, offset, size, kind) for the self-check.",
         "using System;", "using Microsoft.Xna.Framework;", "using Terraria.DataStructures;", "using Terraria.ID;", "", "namespace Terraria.PortDiag;", "",
         "[StructLayout(LayoutKind.Sequential, Pack=1)]".replace("[StructLayout", "[System.Runtime.InteropServices.StructLayout").replace("(LayoutKind", "(System.Runtime.InteropServices.LayoutKind"),
         "internal unsafe struct NativePlayerRecord", "{"]
    for f in fields:
        n = f["cs"]
        if f["kind"] in ("bool", "scalar"):
            o.append("\tinternal " + f["ct"] + " " + n + ";")
        elif f["kind"] == "pair":
            o.append("\tinternal " + f["ct"] + " " + n + "_X, " + n + "_Y;")
        elif f["kind"] == "rect":
            o.append("\tinternal int " + n + "_X, " + n + "_Y, " + n + "_W, " + n + "_H;")
        elif f["kind"] == "array":
            o.append("\tinternal fixed " + f["ct"] + " " + n + "[" + str(f["length"]) + "];")
        elif f["kind"] == "vecarray":
            o.append("\tinternal fixed float " + n + "_X[" + str(f["length"]) + "];")
            o.append("\tinternal fixed float " + n + "_Y[" + str(f["length"]) + "];")
        elif f["kind"] == "bits":
            o.append("\tinternal fixed uint " + n + "[" + str(f["words"]) + "];")
        elif f["kind"] == "native":
            o.append("\tinternal " + f["ct"] + " " + n + "; // extension slot: native only (not packed, not applied)")
    o.append("}")
    o.append("")
    o.append("internal static unsafe partial class PlayerBridge")
    o.append("{")
    o.append("\tinternal const int RecordFieldCount = " + str(len(fields)) + ";")
    o.append("")
    o.append("\tinternal static void Pack(Player p, ref NativePlayerRecord r)")
    o.append("\t{")
    for f in fields:
        n = f["cs"]
        k = f["kind"]
        if f.get("pack"):
            o.append("\t\t" + f["pack"])
            continue
        if k == "bool":
            o.append("\t\tr." + n + " = p." + n + " ? (byte)1 : (byte)0;")
        elif k == "scalar":
            o.append("\t\tr." + n + " = p." + n + ";")
        elif k == "pair":
            o.append("\t\tr." + n + "_X = p." + n + "." + f["a"] + "; r." + n + "_Y = p." + n + "." + f["b"] + ";")
        elif k == "rect":
            o.append("\t\tr." + n + "_X = p." + n + ".X; r." + n + "_Y = p." + n + ".Y; r." + n + "_W = p." + n + ".Width; r." + n + "_H = p." + n + ".Height;")
        elif k == "array":
            L = str(f["length"])
            slow = "for (int k = 0; k < " + L + "; k++) r." + n + "[k] = a != null && k < a.Length ? a[k] : default;"
            if f["length"] >= 64:
                o.append("\t\t{ " + f["ct"] + "[] a = p." + n + "; if (a != null && a.Length >= " + L + ") { fixed (" + f["ct"] + "* s = a) fixed (" + f["ct"] + "* d = r." + n + ") trs_mem_copy((byte*)d, (byte*)s, (UIntPtr)" + str(f["size"]) + "); } else " + slow + " }")
            else:
                o.append("\t\t{ " + f["ct"] + "[] a = p." + n + "; " + slow + " }")
        elif k == "vecarray":
            L = str(f["length"])
            o.append("\t\t{ Vector2[] a = p." + n + "; for (int k = 0; k < " + L + "; k++) { bool has = a != null && k < a.Length; r." + n + "_X[k] = has ? a[k].X : 0f; r." + n + "_Y[k] = has ? a[k].Y : 0f; } }")
        elif k == "bits":
            W = str(f["words"])
            o.append("\t\t{ bool[] a = p." + n + "; for (int w = 0; w < " + W + "; w++) r." + n + "[w] = 0; if (a != null) fixed (bool* s = a) { int len = Math.Min(a.Length, " + str(f["words"] * 32) + "); for (int b = 0; b < len; b++) { if ((b & 7) == 0 && b + 8 <= len && *(ulong*)(s + b) == 0) { b += 7; continue; } if (s[b]) r." + n + "[b >> 5] |= 1u << (b & 31); } } }")
    o.append("\t}")
    o.append("")
    o.append("\tinternal static void Apply(Player p, ref NativePlayerRecord r) => ApplyChanged(p, ref r, null);")
    o.append("")
    o.append("\t/// Apply, skipping each group of fields whose bytes equal `was` (the record last packed from this player; null = write all).")
    o.append("\tinternal static void ApplyChanged(Player p, ref NativePlayerRecord r, NativePlayerRecord* was)")
    o.append("\t{")
    o.append("\t\tfixed (NativePlayerRecord* at = &r)")
    o.append("\t\t{")
    o.append("\t\tbyte* now = (byte*)at, old = (byte*)was;")
    offset, group_end = 0, 0
    for index, f in enumerate(fields):
        n = f["cs"]
        k = f["kind"]
        if offset >= group_end:
            # A group: fields up to 128 bytes, or one larger field alone.
            if offset:
                o.append("\t\t}")
            end = offset + f["size"]
            for g in fields[index + 1:]:
                if end + g["size"] - offset > 128:
                    break
                end += g["size"]
            o.append("\t\tif (old == null || !SameBytes(now + " + str(offset) + ", old + " + str(offset) + ", " + str(end - offset) + "))")
            o.append("\t\t{")
            group_end = end
        offset += f["size"]
        if f.get("pack"):
            if f.get("apply"):
                o.append("\t\t" + f["apply"])
            continue
        if k == "bool":
            o.append("\t\tp." + n + " = r." + n + " != 0;")
        elif k == "scalar":
            o.append("\t\tp." + n + " = r." + n + ";")
        elif k == "pair":
            o.append("\t\tp." + n + " = " + f["ctor"].format(x="r." + n + "_X", y="r." + n + "_Y") + ";")
        elif k == "rect":
            o.append("\t\tp." + n + " = new Rectangle(r." + n + "_X, r." + n + "_Y, r." + n + "_W, r." + n + "_H);")
        elif k == "array":
            L = str(f["length"])
            o.append("\t\t{ " + f["ct"] + "[] a = p." + n + "; if (a != null) for (int k = 0; k < " + L + " && k < a.Length; k++) a[k] = r." + n + "[k]; }")
        elif k == "vecarray":
            L = str(f["length"])
            o.append("\t\t{ Vector2[] a = p." + n + "; if (a != null) for (int k = 0; k < " + L + " && k < a.Length; k++) a[k] = new Vector2(r." + n + "_X[k], r." + n + "_Y[k]); }")
        elif k == "bits":
            o.append("\t\t{ bool[] a = p." + n + "; if (a != null) for (int b = 0; b < a.Length && b < " + str(f["words"] * 32) + "; b++) a[b] = (r." + n + "[b >> 5] & (1u << (b & 31))) != 0; }")
    o.append("\t\t}")
    o.append("\t\t}")
    o.append("\t}")
    o.append("")
    o.append("\t/// (managed field, byte offset, byte size, kind) in NativePlayerRecord order: the round trip names the first field that")
    o.append("\t/// differs, and the self-check fills each field with a value of its kind (bool, int1/int2/int4/int8 = an integer of that")
    o.append("\t/// many bytes, f4 / f8 = float / double, pf / pi = a float / int pair, ri = a Rectangle as four ints, ai = int array, av = Vector2 array, bits).")
    o.append("\tinternal static readonly (string Name, int Offset, int Size, string Kind)[] RecordLayout =")
    o.append("\t{")
    off = 0
    row = []
    for f in fields:
        row.append('("' + f["cs"] + '", ' + str(off) + ", " + str(f["size"]) + ', "' + layout_kind(f) + '")')
        off += f["size"]
        if len(row) == 6:
            o.append("\t\t" + ", ".join(row) + ",")
            row = []
    if row:
        o.append("\t\t" + ", ".join(row) + ",")
    o.append("\t};")
    o.append("")
    o.append("\t/// (bit-set field, flag count) for the bool[] fields kept as bits: the self-check's fill sets only flags below the count,")
    o.append("\t/// because Pack and Apply keep only those (the padding bits of a word are never packed).")
    o.append("\tinternal static readonly (string Name, int Bits)[] RecordBitLengths =")
    o.append("\t{")
    bit_rows = ['("' + f["cs"] + '", ' + str(f["length"]) + ")" for f in fields if f["kind"] == "bits"]
    o.append("\t\t" + ", ".join(bit_rows) + ",")
    o.append("\t};")
    o.append("}")
    o.append("")
    return "\n".join(o)


def main():
    fields, skipped = collect()
    rs, total = rust(fields)
    cs = csharp(fields)
    check = "--check" in sys.argv
    changed = False
    for path, text in ((RUST_OUT, rs), (CS_OUT, cs)):
        old = open(path, encoding="utf-8").read() if os.path.exists(path) else None
        if old != text:
            changed = True
            if not check:
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w", encoding="utf-8") as f:
                    f.write(text)
    kinds = {}
    for f in fields:
        if f["kind"] != "native":
            kinds[f["kind"]] = kinds.get(f["kind"], 0) + 1
    print("player record: %d fields (%s), %d bytes; %d declarations skipped; %s" % (
        len(fields), ", ".join("%s %d" % kv for kv in sorted(kinds.items())), total, len(skipped),
        ("would change" if check else "written") if changed else "unchanged"))
    if "-v" in sys.argv:
        for name, t, why in skipped:
            print("  skipped %s %s (%s)" % (t, name, why))
    return 1 if (check and changed) else 0


if __name__ == "__main__":
    sys.exit(main())
