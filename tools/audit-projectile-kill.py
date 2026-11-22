#!/usr/bin/env python3
"""Audit the preserved Projectile.Kill source against ABI-23 native admission.

This is deliberately source based.  Runtime coverage can show that exercised paths agree, but it
cannot prove that a projectile family was never omitted from the native dispatcher.
"""

from __future__ import annotations

import hashlib
import re
import struct
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "pristine/Terraria/Projectile.cs"
RUST = ROOT / "rust/crates/terraria_rs/src/projectile.rs"
DEFAULTS = ROOT / "rust/crates/terraria_rs/src/projectile_defaults.bin"


def method_body(source: str, signature: str) -> str:
    start = source.find(signature)
    if start < 0:
        raise RuntimeError(f"missing source method: {signature}")
    opening = source.find("{", start)
    depth = 0
    for at in range(opening, len(source)):
        if source[at] == "{":
            depth += 1
        elif source[at] == "}":
            depth -= 1
            if depth == 0:
                return source[start : at + 1]
    raise RuntimeError(f"unterminated source method: {signature}")


def source_projectile_types(text: str) -> set[int]:
    # A negative look-behind excludes dust.type, tile.type and other host-object tests.
    values = {
        int(match.group(1))
        for match in re.finditer(
            r"(?<![.A-Za-z0-9_])type\s*(?:==|>=|<=)\s*(\d+)", text
        )
    }
    for match in re.finditer(
        r"(?<![.A-Za-z0-9_])type\s*>=\s*(\d+)\s*&&\s*type\s*<=\s*(\d+)",
        text,
    ):
        values.update(range(int(match.group(1)), int(match.group(2)) + 1))
    # The opening `type >= 0 && type < ProjectileID.Count` is an array guard, not a Kill root.
    values.discard(0)
    return values


def native_allow_list(text: str) -> set[int]:
    marker = "// Reject before any command or staged mutation can escape."
    start = text.index(marker)
    end = text.index("state.original_position_x", start)
    return {int(value) for value in re.findall(r"(?<![A-Za-z_])-?\d+", text[start:end])}


def defaults_families() -> tuple[dict[int, list[int]], list[int]]:
    data = DEFAULTS.read_bytes()
    magic, count, record_size = struct.unpack_from("<III", data)
    if magic != 0x32524450 or count != 1136:
        raise RuntimeError("unexpected projectile defaults header")
    # ProjectileRecord is packed. ai_style is at byte 71 and flags_0 at byte 205.
    styles = {style: [] for style in (1, 10, 16, 34, 48)}
    bobbers: list[int] = []
    for projectile_type in range(count):
        offset = 12 + projectile_type * record_size
        ai_style = struct.unpack_from("<i", data, offset + 71)[0]
        flags_0 = struct.unpack_from("<I", data, offset + 205)[0]
        if ai_style in styles:
            styles[ai_style].append(projectile_type)
        if flags_0 & (1 << 2):
            bobbers.append(projectile_type)
    return styles, bobbers


def main() -> int:
    if not SOURCE.exists():
        print(f"missing private reference source: {SOURCE}", file=sys.stderr)
        return 2
    source = SOURCE.read_text()
    kill = method_body(source, "public void Kill()")
    explode = method_body(source, "private void Kill_ExplodeTiles()")
    reviewed = kill + "\n" + explode
    explicit = source_projectile_types(reviewed)
    allowed = native_allow_list(RUST.read_text())
    styles, bobbers = defaults_families()
    generic = {
        "aiStyle=1 SeraphNecklaced": styles[1],
        "aiStyle=10 falling-tile placement": styles[10],
        "aiStyle=16 bomb family": styles[16],
        "aiStyle=34 elemental explosion": styles[34],
        "aiStyle=48 beam endpoint": styles[48],
        "bobber reward": bobbers,
    }
    missing_explicit = sorted(explicit - allowed)
    missing_generic = {
        name: sorted(set(values) - allowed) for name, values in generic.items()
    }
    missing_generic = {name: values for name, values in missing_generic.items() if values}
    cross_entity = sorted(
        set(
            match.group(0).strip()
            for match in re.finditer(
                r"[^;{}\n]*(?:Main\.(?:npc|projectile|tile)\[[^\n]+?\]\.type|"
                r"switch\s*\(Main\.(?:npc|projectile)\[[^\n]+?\]\.type\))[^;{}\n]*",
                reviewed,
            )
        )
    )
    reviewed_cross_entity = {
        "Main.npc[num264].type == 1": "covered:P23-038 native packed NPC colour selection",
        "Main.projectile[num167].type == 642": "covered:kill-children command",
        "Main.projectile[num168].type == 644": "covered:kill-children command",
        "Main.projectile[num212].type == 618": "covered:keyed-child command",
        "Main.projectile[num381].type == 1110": "covered:K23 service 5",
        "Main.projectile[num413].type == 443": "covered:K23 service 10",
        "switch (Main.npc[(int)ai[0]].type)": "covered:K23 service 1",
        "Main.tile[num726, num727].type == 127": "covered:type-80 tile probe",
        "Main.tile[num13, num14].type": "covered:P23-036 cracked-brick command pump",
        "Main.tile[num15, num16].type == num17": "covered:P23-036 aiStyle-10 placement command pump",
    }
    cross_entity_status: list[tuple[str, str]] = []
    for expression in cross_entity:
        statuses = [status for needle, status in reviewed_cross_entity.items() if needle in expression]
        cross_entity_status.append((expression, statuses[0] if len(statuses) == 1 else "UNREVIEWED"))
    unreviewed_cross_entity = [
        expression for expression, status in cross_entity_status if status == "UNREVIEWED"
    ]

    print("Projectile.Kill ABI-23 source census")
    print(f"source_sha256={hashlib.sha256(reviewed.encode()).hexdigest()}")
    print(f"explicit_projectile_ids={len(explicit)}")
    print(f"native_allow_ids={len(allowed)}")
    print("missing_explicit=" + (",".join(map(str, missing_explicit)) or "none"))
    for name, values in generic.items():
        print(f"generic[{name}]={','.join(map(str, values))}")
    for name, values in missing_generic.items():
        print(f"missing_generic[{name}]={','.join(map(str, values))}")
    print(f"cross_entity_type_tests={len(cross_entity)}")
    for expression, status in cross_entity_status:
        print(f"cross_entity[{status}]={expression}")
    print("unreviewed_cross_entity=" + (" | ".join(unreviewed_cross_entity) or "none"))
    return 1 if missing_explicit or missing_generic or unreviewed_cross_entity else 0


if __name__ == "__main__":
    raise SystemExit(main())
