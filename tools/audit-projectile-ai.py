#!/usr/bin/env python3
"""Build the ABI-25 Projectile AI dispatch census from the private pristine source.

Only structural metadata is emitted: style numbers, source line ranges, called AI helpers,
projectile type IDs and host-service categories. Decompiled method bodies are never copied.
"""

from __future__ import annotations

import argparse
import hashlib
import re
from dataclasses import dataclass
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "pristine/Terraria/Projectile.cs"


@dataclass(frozen=True)
class Branch:
    style: int
    start_line: int
    end_line: int
    helpers: tuple[str, ...]
    types: tuple[int, ...]
    services: tuple[str, ...]


def matching_brace(text: str, opening: int) -> int:
    depth = 0
    in_string = False
    verbatim = False
    escaped = False
    for index in range(opening, len(text)):
        char = text[index]
        if in_string:
            if verbatim:
                if char == '"' and index + 1 < len(text) and text[index + 1] == '"':
                    continue
                if char == '"':
                    in_string = False
            elif escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                in_string = False
            continue
        if char == '"':
            in_string = True
            verbatim = index > 0 and text[index - 1] == "@"
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return index
    raise RuntimeError("unterminated block")


def line_number(text: str, offset: int) -> int:
    return text.count("\n", 0, offset) + 1


def method_body(text: str, signature: str) -> tuple[int, int]:
    start = text.index(signature)
    opening = text.index("{", start)
    return opening, matching_brace(text, opening)


def brace_depth(text: str, opening: int, offset: int) -> int:
    depth = 0
    for char in text[opening:offset]:
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
    return depth


SERVICE_MARKERS = {
    "player": ("Main.player", "Player ", "OwnerMinionAttackTargetNPC"),
    "npc": ("Main.npc", "NPC.", "CanBeChasedBy", "FindTarget"),
    "projectile": ("Main.projectile", "NewProjectile", "Projectile.New"),
    "tile": ("Main.tile", "Collision.", "Framing."),
    "worldgen": ("WorldGen.", "Wiring."),
    "item": ("Main.item", "Item.NewItem"),
    "rng": ("Main.rand", "genRand"),
    "network": ("NetMessage.", "Main.netMode", "Netplay."),
    "sound": ("SoundEngine.",),
    "dust-gore": ("Dust.", "Gore.", "ParticleOrchestrator."),
    "lighting": ("Lighting.",),
    "combat": ("Damage()", "AddBuff(", "Hurt("),
}


def type_ids(body: str) -> tuple[int, ...]:
    values = {
        int(value)
        for value in re.findall(r"(?<![.A-Za-z0-9_])type\s*(?:==|!=|>=|<=|>|<)\s*(\d+)", body)
    }
    for lower, upper in re.findall(
        r"(?<![.A-Za-z0-9_])type\s*>=\s*(\d+)\s*&&\s*type\s*<=\s*(\d+)", body
    ):
        values.update(range(int(lower), int(upper) + 1))
    return tuple(sorted(values))


def ai_helper_bodies(text: str) -> dict[str, str]:
    bodies: dict[str, str] = {}
    pattern = re.compile(
        r"(?m)^\s*(?:public|private|internal|protected)\s+(?:static\s+)?[^\n{;=]*?\b(AI_[0-9]{3}[A-Za-z0-9_]*)\s*\([^\n{;]*\)\s*\{"
    )
    for match in pattern.finditer(text):
        name = match.group(1)
        opening = text.index("{", match.start())
        bodies[name] = text[opening : matching_brace(text, opening) + 1]
    return bodies


def helper_closure(initial: tuple[str, ...], bodies: dict[str, str]) -> tuple[str, ...]:
    pending = list(initial)
    seen: set[str] = set()
    while pending:
        name = pending.pop()
        if name in seen:
            continue
        seen.add(name)
        body = bodies.get(name, "")
        pending.extend(re.findall(r"\b(AI_[0-9]{3}[A-Za-z0-9_]*)\s*\(", body))
    return tuple(sorted(seen))


def census(text: str) -> list[Branch]:
    opening, closing = method_body(text, "public void AI()")
    helper_bodies = ai_helper_bodies(text)
    matches: list[tuple[int, int]] = []
    for match in re.finditer(r"\baiStyle\s*==\s*(\d+)", text[opening:closing]):
        absolute = opening + match.start()
        if brace_depth(text, opening, absolute) == 1:
            matches.append((int(match.group(1)), absolute))
    found = [style for style, _ in matches]
    expected = list(range(1, 211))
    if sorted(set(found)) != expected or found != sorted(found):
        missing = sorted(set(expected) - set(found))
        raise RuntimeError(f"dispatch is not exact: missing={missing} order={found}")

    raw: list[Branch] = []
    for style, condition in matches:
        block_open = text.index("{", condition)
        block_close = matching_brace(text, block_open)
        body = text[block_open : block_close + 1]
        direct_helpers = tuple(sorted(set(re.findall(r"\b(AI_[0-9]{3}[A-Za-z0-9_]*)\s*\(", body))))
        helpers = helper_closure(direct_helpers, helper_bodies)
        expanded = body + "".join(helper_bodies.get(name, "") for name in helpers)
        services = tuple(
            name for name, markers in SERVICE_MARKERS.items() if any(marker in expanded for marker in markers)
        )
        raw.append(
            Branch(
                style=style,
                start_line=line_number(text, condition),
                end_line=line_number(text, block_close),
                helpers=helpers,
                types=type_ids(expanded),
                services=services,
            )
        )
    branches: list[Branch] = []
    for style in expected:
        parts = [branch for branch in raw if branch.style == style]
        branches.append(
            Branch(
                style=style,
                start_line=min(branch.start_line for branch in parts),
                end_line=max(branch.end_line for branch in parts),
                helpers=tuple(sorted({value for branch in parts for value in branch.helpers})),
                types=tuple(sorted({value for branch in parts for value in branch.types})),
                services=tuple(
                    name
                    for name in SERVICE_MARKERS
                    if any(name in branch.services for branch in parts)
                ),
            )
        )
    return branches


def compact(values: tuple[int, ...]) -> str:
    if not values:
        return "—"
    if len(values) <= 12:
        return ",".join(map(str, values))
    return ",".join(map(str, values[:12])) + f",…(+{len(values)-12})"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--markdown", action="store_true")
    args = parser.parse_args()
    text = SOURCE.read_text(encoding="utf-8-sig")
    branches = census(text)
    digest = hashlib.sha256(text.encode()).hexdigest()
    helper_count = len({helper for branch in branches for helper in branch.helpers})
    if args.markdown:
        print("# Projectile ABI 25 AI Dispatch Census")
        print()
        print(f"- Source SHA-256: `{digest}`")
        print(f"- Present styles: `{len(branches)}/210`")
        print(f"- Reachable AI helpers referenced: `{helper_count}`")
        print("- Status: census only; every row remains C#-hosted until its Rust slice is accepted.")
        print()
        print("| Style | Private source lines | AI helpers | Type IDs | Host-service categories |")
        print("|---:|---:|---|---|---|")
        for branch in branches:
            helpers = ", ".join(f"`{value}`" for value in branch.helpers) or "—"
            services = ", ".join(branch.services) or "pure state"
            print(
                f"| {branch.style} | {branch.start_line}–{branch.end_line} | {helpers} | "
                f"{compact(branch.types)} | {services} |"
            )
    else:
        print("Projectile AI ABI-25 source census")
        print(f"source_sha256={digest}")
        print(f"styles={len(branches)}")
        print(f"style_min={branches[0].style}")
        print(f"style_max={branches[-1].style}")
        print(f"reachable_helpers={helper_count}")
        print("missing=none")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
