#!/usr/bin/env python3
"""Generate the projectile AI pumps' deferred presentation (platform step 1d, plans/63).

The two AI pumps (simple, context) yield kind 3 ("presentation") with an id in ints[0]. ProjectileBridge.cs answers each
id in its command loops. Kind 3 mixes real presentation with gameplay (a falling star, player writes, tile writes,
spawns, network messages), so this script reads each id's handler (the inline branch and, one level and deeper, the
C# methods it calls) and keeps an id only when nothing in it writes game state or sends anything. Read-only scan of:
  csharp/common/PortDiag/ProjectileBridge.cs and the other csharp/common/PortDiag/Projectile*.cs files.

The kill pump (ExecuteKillCommand) is classified the same way: each command kind, and kind 3's visual recipes one by
one (its `if(command.Ints[0]==N)` chain). Its deferred commands are played by ExecuteKillCommand itself.

Writes:
  rust/crates/terraria_rs/src/projectile/presentation_ids.rs  the ids and kill kinds the pumps defer as effects;
  csharp/common/PortDiag/ProjectileEffects.g.cs               the same ids' branches, copied verbatim, played after
                                                              the tick (SimEffects -> ProjectileEffects.Play).
Run it again after changing a handler; `--check` only reports the classification.
"""
import collections
import glob
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PD = os.path.join(ROOT, "csharp/common/PortDiag")
RUST_OUT = os.path.join(ROOT, "rust/crates/terraria_rs/src/projectile/presentation_ids.rs")
CS_OUT = os.path.join(PD, "ProjectileEffects.g.cs")

bridge = open(os.path.join(PD, "ProjectileBridge.cs")).read()
everything = bridge + "".join(open(f).read() for f in sorted(glob.glob(os.path.join(PD, "Projectile*.cs"))) if not f.endswith(("ProjectileBridge.cs", "ProjectileEffects.g.cs")))

# Anything that is not local presentation: writes to entities, players, NPCs, tiles, items or frame flags, spawns,
# kills, network messages (a particle request with clientOnly:false broadcasts), values returned to the pump, calls
# into the generated server/ code (not scanned), and tracked sounds kept in the projectile's slots.
GAMEPLAY = re.compile(
    r"__PortDiag|RequestParticleSpawn\(clientOnly:\s*false|BroadcastParticleSpawn|BroadcastOrRequest|CreateImpactExplosion"
    r"|SwitchTiles|HitEffect|=\s*SoundEngine\.PlayTrackedSound|result\.|Pack\(|NewProjectile|NewNPC|NewItem|NetMessage|SendData"
    r"|\.Kill\(|AddBuff|WorldGen\.|Wiring\.|\.timeLeft\s*=|\bai\[\d\]\s*[-+*]?=|localAI\[\d\]\s*[-+*]?=|statLife|statMana"
    r"|\.active\s*=|Main\.(?:player|npc|projectile|item)\[(?:[^\[\]]|\[[^\]]*\])*\]\.\w+\s*[-+*]?=(?!=)|projectile\.\w+\s*[-+*]?=(?!=)"
    r"|Main\.CurrentFrameFlags|Star\.|StrikeNPC|Hurt\(|Main\.projectile\[|Main\.item\[|Main\.tile\[|\bTile\b"
    r"|\bp\.\w+\s*=|player\.\w+\s*=|npc\.\w+\s*=|NativeProjectileKillResult")
# The only dotted writes a presentation handler may make (checked after the scan): dust and gore it made, a sound's
# volume, the light delegate's colour.
ALLOWED_WRITES = {"dust", "Main.dust", "gore", "Main.gore", "sound", "DelegateMethods", "d", "obj"}
# Methods a presentation handler may call, by name: dust, gore, sound, light, client-only particles, random draws, and
# pure maths, colour and geometry helpers. Any other method (one on the projectile, a player, an NPC, the world...)
# counts as gameplay, so an unknown call keeps the id a command. Checked on every `Name(` token, comments removed.
ALLOWED_CALLS = {
    "NewDust", "NewDustDirect", "NewDustPerfect", "QuickDust", "QuickDustLine", "CloneDust", "NewGore", "NewGoreDirect",
    "NewGorePerfect", "PlaySound", "PlayTrackedSound", "GetActiveSound", "Stop", "AddLight", "Next", "NextFloat",
    "NextDouble", "NextBool", "NextFloatDirection", "NextVector2Circular", "NextVector2CircularEdge", "NextVector2Square",
    "NextVector2FromRectangle", "NextVector2Unit", "hslToRgb", "RequestParticleSpawn", "GetSecondaryShader",
    "ToRotation", "ToRotationVector2", "RotatedBy", "RotatedByRandom", "SafeNormalize", "Normalize", "Length",
    "LengthSquared", "Distance", "DistanceSQ", "DirectionTo", "DirectionFrom", "ToVector2", "ToVector3", "ToPoint",
    "ToTileCoordinates", "ToWorldCoordinates", "Lerp", "Clamp", "Abs", "Min", "Max", "Sign", "Sqrt", "Sin", "Cos", "Atan2",
    "Floor", "Ceiling", "Round", "Pow", "ToFloat", "FromFloat", "MultiplyRGB", "MultiplyRGBA", "GetPhaseColor",
    "PlotTileLine", "CastLight", "CastLightOpen", "ClosestPointInRect", "Intersects", "Contains", "GetLerpValue",
    "Remap", "SmoothStep", "AngleLerp", "AngleTowards", "WrapAngle", "CenteredRectangle", "Vector2", "Vector3", "Color",
    "Rectangle", "FromNetId", "Equals", "ToString", "Repeat", "Hue2RGB", "ToRadians", "Approach", "dustWater", "RandomVector2",
    "rgbToHsl", "TopLeft",
}
KEYWORDS = {"if", "for", "foreach", "while", "switch", "return", "typeof", "nameof", "sizeof", "catch", "using", "lock",
            "new", "default", "case", "else", "throw", "checked", "unchecked", "when"}


def strip_comments(text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    return re.sub(r"//[^\n]*", "", text)


def unknown_calls(text, own):
    """Methods called in `text` that are neither allowed nor one of the scanned helpers (`own`)."""
    out = []
    for m in re.finditer(r"(new\s+)?\b([A-Za-z_]\w*)\s*\(", strip_comments(text)):
        name = m.group(2)
        if m.group(1) or name in KEYWORDS or name in own or name in ALLOWED_CALLS:
            continue
        out.append("calls " + name)
    return out


CALLED = re.compile(r"\b(Execute\w+|Reference\w+|[A-Z]\w*Presentation|\w+Flame|\w+Beam|\w+Particle\w*)\(")


def loop_region(marker):
    end = bridge.index(marker)
    start = bridge.rindex("while(status==0", 0, end)
    return bridge[start:end]


HEAD = "else if(command.Kind==3&&"
ID_COND = re.compile(r"^\(?(?:\(command\.Ints\[0\]==(\d+)\|\|command\.Ints\[0\]==(\d+)\)|command\.Ints\[0\]>=(\d+)&&command\.Ints\[0\]<=(\d+)|command\.Ints\[0\]==(\d+))\)?$")


def balanced(text, start, open_ch, close_ch):
    """The index just past the bracket that closes the one at `start` (strings and chars skipped)."""
    depth = 0
    k = start
    while k < len(text):
        ch = text[k]
        if ch in "\"'":
            k += 1
            while text[k] != ch:
                k += 2 if text[k] == "\\" else 1
        elif ch == open_ch:
            depth += 1
        elif ch == close_ch:
            depth -= 1
            if depth == 0:
                return k + 1
        k += 1
    raise SystemExit("unbalanced handler")


def branches(region):
    """Each kind-3 branch: id -> (condition, handler). The handler is the whole statement after the condition: a
    brace-balanced block, or a single statement up to its `;`."""
    out = {}
    pos = 0
    while True:
        at = region.find(HEAD, pos)
        if at < 0:
            return out
        cond_start = at + len("else if(")
        cond_end = balanced(region, at + len("else if"), "(", ")")
        cond = region[cond_start:cond_end - 1]
        ids_text = cond[len("command.Kind==3&&"):]
        m = ID_COND.match(ids_text)
        k = cond_end
        while region[k] in " \t\n":
            k += 1
        if region[k] == "{":
            end = balanced(region, k, "{", "}")
        else:
            end = k
            depth = 0
            while not (region[end] == ";" and depth == 0):
                depth += {"(": 1, ")": -1}.get(region[end], 0)
                end += 1
            end += 1
        handler = region[k:end].strip()
        pos = end
        if not m:
            continue
        if m.group(1):
            ids = [int(m.group(1)), int(m.group(2))]
        elif m.group(3):
            ids = list(range(int(m.group(3)), int(m.group(4)) + 1))
        else:
            ids = [int(m.group(5))]
        for i in ids:
            out.setdefault(i, (ids_text, handler))


def method_body(name):
    m = re.search(r"(?:static|private|internal)[^\n;{]*\b" + re.escape(name) + r"\([^)]*\)\s*\{", everything)
    if not m:
        return None
    i = m.end()
    depth = 1
    j = i
    while depth and j < len(everything):
        depth += {"{": 1, "}": -1}.get(everything[j], 0)
        j += 1
    return everything[i:j]


SHOWS = re.compile(r"\b(?:NewDust\w*|QuickDust\w*|NewGore\w*|PlaySound|PlayTrackedSound|GetActiveSound|AddLight|RequestParticleSpawn|CastLight\w*)\b")


def shows_something(text, seen=None):
    """Whether the handler (or a helper it calls) makes dust, gore, sound, light or a particle. A handler that only draws
    from the random stream (a discard that keeps vanilla's sequence) is not presentation."""
    seen = seen or set()
    if SHOWS.search(strip_comments(text)):
        return True
    for call in CALLED.findall(text):
        if call not in seen:
            seen.add(call)
            if shows_something(method_body(call) or "", seen):
                return True
    return False


def reasons(text, seen):
    if not seen and not shows_something(text):
        return ["shows nothing"]
    text = strip_comments(text)
    found = [m.group(0) for m in GAMEPLAY.finditer(text)]
    found += unknown_calls(text, set(CALLED.findall(text)))
    for call in CALLED.findall(text):
        if call in seen:
            continue
        seen.add(call)
        body = method_body(call)
        if body is None:
            found.append("unresolved " + call)
        else:
            found += reasons(body, seen)
    return found


def texts(handler):
    out = [handler]
    for call in CALLED.findall(handler):
        out.append(method_body(call) or "")
    return out


def kill_command_cases():
    """ExecuteKillCommand's cases: kind -> body text (a case's statements up to the next `case`)."""
    m = re.search(r"NativeProjectileKillResult ExecuteKillCommand\(Projectile projectile,ref NativeProjectileKillCommand command\)\s*\{", bridge)
    body = bridge[m.end():balanced(bridge, m.end() - 1, "{", "}")]
    switch = body.index("switch(command.Kind)")
    block_start = body.index("{", switch)
    block = body[block_start + 1:balanced(body, block_start, "{", "}") - 1]
    cases = {}
    marks = [(int(x.group(1)), x.start(), x.end()) for x in re.finditer(r"^\t\tcase (\d+):", block, re.M)]
    for k, (kind, start, end) in enumerate(marks):
        stop = marks[k + 1][1] if k + 1 < len(marks) else len(block)
        cases[kind] = block[end:stop]
    return cases


def recipe_branches(case3):
    """Kind 3's visual recipes: id -> body, from its top-level `if(command.Ints[0]...)` / `else if` chain."""
    out = {}
    pos = 0
    while True:
        at = case3.find("if(command.Ints[0]", pos)
        if at < 0:
            return out
        cond_end = balanced(case3, at + 2, "(", ")")
        cond = case3[at + 3:cond_end - 1]
        k = cond_end
        while case3[k] in " \t\r\n":
            k += 1
        if case3[k] == "{":
            end = balanced(case3, k, "{", "}")
        else:
            end = case3.index(";", k) + 1
        stmt = case3[k:end]
        pos = end
        ids = [int(x) for x in re.findall(r"command\.Ints\[0\]==(\d+)", cond)]
        rng = re.search(r"command\.Ints\[0\]>=(\d+)&&command\.Ints\[0\]<=(\d+)", cond)
        if rng:
            ids += list(range(int(rng.group(1)), int(rng.group(2)) + 1))
        for i in ids:
            out.setdefault(i, stmt)


def kill_classification(report):
    """(kill kinds, kind-3 recipe ids) that only show something locally."""
    kinds = []
    recipes = []
    for kind, body in sorted(kill_command_cases().items()):
        if kind == 3:
            for rid, stmt in sorted(recipe_branches(body).items()):
                why = reasons(stmt, set())
                report.append(f"kill 3.{rid}: {'presentation' if not why else 'gameplay: ' + ', '.join(sorted(set(why)))[:160]}")
                if not why:
                    recipes.append(rid)
            continue
        why = reasons(body, set())
        if "return " in body.replace("return new NativeProjectileKillResult", "NativeProjectileKillResult"):
            why.append("returns")
        report.append(f"kill {kind}: {'presentation' if not why else 'gameplay: ' + ', '.join(sorted(set(why)))[:160]}")
        if not why:
            kinds.append(kind)
    return kinds, recipes


def main():
    check = "--check" in sys.argv
    pumps = [("simple", loop_region('throw new NotSupportedException("ABI-25 simple AI command "')),
             ("context", loop_region('throw new NotSupportedException("ABI-25 context AI command "'))]
    pure = {}
    report = []
    for pump, region in pumps:
        for i, (cond, handler) in sorted(branches(region).items()):
            why = reasons(handler, set())
            if not why:
                local = set(re.findall(r"\b(?:Dust|Gore|Vector2|Vector3|Rectangle|Color|var|float|int)\s+(\w+)\s*[=;]", "".join(texts(handler))))
                for t in texts(handler):
                    for m in re.finditer(r"\b([A-Za-z_]\w*)((?:\.\w+|\[[^\]]*\])+)\s*([-+*/]?=)(?!=)", t):
                        root = m.group(1) if m.group(1) != "Main" else "Main." + m.group(2).split(".")[1].split("[")[0]
                        if root not in ALLOWED_WRITES and root not in local:
                            why.append("writes " + m.group(0))
            uses = [int(k) for k in re.findall(r"Floats\[(\d+)\]", handler)]
            if any(k >= 8 for k in uses):
                why.append("reads Floats[8+] (an effect carries 8)")
            report.append(f"{pump} {i}: {'presentation' if not why else 'gameplay: ' + ', '.join(sorted(set(why)))[:160]}")
            if not why:
                if i in pure and pure[i][1] != handler:
                    sys.exit(f"id {i} is presentation in both pumps with different handlers")
                pure[i] = (cond, handler)
    ai_count = len(report)
    kill_kinds, kill_recipes = kill_classification(report)
    print("\n".join(report))
    print(f"{len(pure)} of {ai_count} AI ids are presentation only; kill: kinds {kill_kinds}, {len(kill_recipes)} visual recipes")
    if check:
        return
    ids = sorted(pure)
    with open(RUST_OUT, "w") as f:
        f.write("// Generated by tools/gen-projectile-effects.py; do not edit.\n")
        f.write("//! The projectile AI pumps' kind-3 ids whose host handler only shows something locally (dust, gore, light,\n")
        f.write("//! sound, client-only particles): deferred as effects (platform step 1d, plans/63). Every other kind-3 id\n")
        f.write("//! stays a command.\n\n")
        f.write(f"pub const PRESENTATION_IDS: [i32; {len(ids)}] = [\n")
        for k in range(0, len(ids), 16):
            f.write("    " + ", ".join(str(i) for i in ids[k:k + 16]) + ",\n")
        f.write("];\n\n")
        f.write("/// The kill pump's command kinds whose ExecuteKillCommand case only shows something locally.\n")
        f.write(f"pub const KILL_KINDS: [u16; {len(kill_kinds)}] = [{', '.join(str(k) for k in kill_kinds)}];\n\n")
        f.write("/// Kind 3's visual recipes (ints[0]) that only show something locally.\n")
        f.write(f"pub const KILL_VISUAL_RECIPES: [i32; {len(kill_recipes)}] = [\n")
        for k in range(0, len(kill_recipes), 16):
            f.write("    " + ", ".join(str(i) for i in kill_recipes[k:k + 16]) + ",\n")
        f.write("];\n")
    with open(CS_OUT, "w") as f:
        f.write("// Generated by tools/gen-projectile-effects.py; do not edit.\n")
        # The bridge's own usings (the branches are its text), plus the namespaces of the calls they make.
        usings = sorted(set(re.findall(r"^using [\w.]+;", bridge, re.M)) | {"using Terraria.Audio;", "using Terraria.GameContent.Drawing;"})
        f.write("\n".join(usings) + "\n\n")
        f.write("namespace Terraria.PortDiag;\n\n")
        f.write("// Platform step 1d (plans/63): the projectile AI pumps' presentation-only kind-3 ids, played after the tick. Each\n")
        f.write("// branch is the command loop's own branch in ProjectileBridge.cs, copied verbatim.\n")
        f.write("internal static unsafe partial class ProjectileBridge\n{\n")
        f.write("\tinternal static bool PlayEffect(Projectile projectile, NativeProjectileKillCommand command)\n\t{\n")
        f.write("\t\tif(command.Kind!=3)return false;\n")
        for i in ids:
            cond, handler = pure[i]
            f.write(f"\t\tif(command.Ints[0]=={i}){{{handler}return true;}}\n")
        f.write("\t\treturn false;\n\t}\n}\n")
    print("wrote", os.path.relpath(RUST_OUT, ROOT), "and", os.path.relpath(CS_OUT, ROOT))


main()
