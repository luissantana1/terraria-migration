#!/usr/bin/env python3
"""Summarise a TRS_CENSUS=1 run (plan 72, 10b-1 live census).

usage: tools/census-summary.py LABEL=LOG [LABEL=LOG ...]

Reads the [CENSUS] table the server prints at exit (csharp/common/PortDiag/CensusCounter.cs) and, for the
coverage gap, the id universes of the C# constants (PlayerCall, NpcCall) and the Rust SVC_ constants
(rust/crates/terraria_rs/src/player/*.rs, player_unit_id(N, n) = 200000 + N * 1000 + n). Prints markdown.
Read only: no file under the repo or the sandbox is written.
"""
import collections
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LINE = re.compile(r"^\[CENSUS\] family=(\S+) id=(-?\d+) sub=(-?\d+) count=(\d+)$")
# Named keys (plan 72, 10b-1 follow-up): rand.draw phase=<k> bridge=<class> draw=<label> method=<Type.Method> count=<n>.
NAMED = re.compile(r"^\[CENSUS\] rand\.draw phase=(-?\d+) bridge=(\S+) draw=(\S+) method=(\S+) count=(\d+)$")

# Coarse caller buckets for a tile write or a draw, by the sim phase that was running (CensusCounter.Origin). A phase
# name maps to one bucket; -1 is outside the tick phases (world load, network, worldgen).
PHASE_BUCKET = {"UpdatePlayers": "Player/Item", "UpdateItems": "Player/Item", "SpawnNPCs": "NPC", "UpdateNPCs": "NPC",
                "RevengeManager": "NPC", "UpdateProjectiles": "Projectile", "UpdatePressurePlates": "Wiring"}


def bucket_of(phase, phases):
    if phase < 0 or phase >= len(phases):
        return "outside phases"
    name = phases[phase]
    for key, bucket in PHASE_BUCKET.items():
        if key in name:
            return bucket
    return "other"


def read_named(path):
    named = collections.Counter()
    for line in open(path, encoding="utf-8", errors="replace"):
        m = NAMED.match(line.strip())
        if m:
            named[(int(m.group(1)), m.group(2), m.group(3), m.group(4))] += int(m.group(5))
    return named


def read_census(path):
    counts = collections.Counter()
    for line in open(path, encoding="utf-8", errors="replace"):
        m = LINE.match(line.strip())
        if m:
            counts[(m.group(1), int(m.group(2)), int(m.group(3)))] += int(m.group(4))
    return counts


def read_summaries(path):
    keep = []
    for line in open(path, encoding="utf-8", errors="replace"):
        if line.startswith(("[PLAYER] update:", "[NPC] update:", "[TILE-GRID-OWNER]", "[ITEM-CENSUS] phase", "[PROJECTILE", "[PLAYER-CENSUS]", "[SIM] ticks", "[SIM] layout")):
            keep.append(line.rstrip()[:400])
    return keep


def universe_player_calls():
    """Player CALL ids: the PlayerCallTable rows, the reflected and item-entry tables (PlayerItems.cs) and the
    PlayerCall constants (csharp/common/PortDiag/PlayerCalls.cs, PlayerItems.cs)."""
    out = {}
    calls = (ROOT / "csharp/common/PortDiag/PlayerCalls.cs").read_text(encoding="utf-8")
    items = (ROOT / "csharp/common/PortDiag/PlayerItems.cs").read_text(encoding="utf-8")
    for i, name in re.findall(r'\{ (\d+), \("([A-Za-z0-9_]+)"', calls):
        out[int(i)] = name
    for table in ("ItemEntryMethods", "ReflectedCalls"):
        block = items.split(table + " = new", 1)[1].split("};", 1)[0]
        for i, name in re.findall(r'\{ (\d+), \("([A-Za-z0-9_]+)"', block):
            out.setdefault(int(i), name)
    body = calls.split("internal static class PlayerCall", 1)[1].split("}", 1)[0]
    for name, v in re.findall(r"([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(\d+)", body):
        if name not in ("Slots", "EntryBase"):
            out.setdefault(int(v), name)
    return out


def universe_npc_calls():
    src = (ROOT / "csharp/common/PortDiag/NpcUpdateBridge.cs").read_text(encoding="utf-8")
    body = src.split("internal static class NpcCall", 1)[1].split("}", 1)[0]
    return {int(v): k for k, v in re.findall(r"([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(\d+)", body)}


def universe_svc():
    """Player service ids: the SVC_ constants (Rust, player_unit_id(N, n) = 200000 + N * 1000 + n) and every
    `case 2xxxxx:` label of the C# unit partials (csharp/common/PortDiag/PlayerUnit*.cs)."""
    out = {}
    for path in (ROOT / "rust/crates/terraria_rs/src").rglob("*.rs"):
        for name, unit, n in re.findall(r"pub const ([A-Z0-9_]+): i32 = player_unit_id\((\d+), (\d+)\);", path.read_text(encoding="utf-8")):
            out[200000 + int(unit) * 1000 + int(n)] = name
    for path in (ROOT / "csharp/common/PortDiag").glob("PlayerUnit*.cs"):
        text = path.read_text(encoding="utf-8")
        for name, v in re.findall(r"([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(2\d{5})\b", text):
            out.setdefault(int(v), name)
        for v in re.findall(r"case (2\d{5}):", text):
            out.setdefault(int(v), "case" + v)
    # Plan 72, 10b-1 rerun: the two services declared in PlayerBridge.cs (ServiceSelfTestEcho is a diagnostic echo).
    text = (ROOT / "csharp/common/PortDiag/PlayerBridge.cs").read_text(encoding="utf-8")
    for name, v in re.findall(r"(Service[A-Za-z0-9_]*)\s*=\s*(2\d{5})\b", text):
        out[int(v)] = name
    return out


def phase_names():
    src = (ROOT / "server/Terraria/Main.cs").read_text(encoding="utf-8", errors="replace")
    m = re.search(r"__SimPhaseNames = new string\[\] \{ (.*?) \};", src)
    if not m:
        return []
    return [s.strip().strip('"') for s in re.findall(r'"(?:[^"\\]|\\.)*"', m.group(1))]


def main(argv):
    runs = []
    for arg in argv:
        label, _, path = arg.partition("=")
        runs.append((label, read_census(path), read_summaries(path), read_named(path)))
    labels = [r[0] for r in runs]
    phases = phase_names()
    field_names = ["type", "wall", "liquid", "sTileHeader", "bTileHeader", "bTileHeader2", "bTileHeader3", "frameX", "frameY"]

    def total(counts, family):
        return sum(v for (f, _, _), v in counts.items() if f == family)

    print("## Totals per run\n")
    print("| family | " + " | ".join(labels) + " |")
    print("|---|" + "---|" * len(runs))
    for fam in ["tick", "phase", "tile.write", "player.kind", "player.call", "player.service", "player.presentation",
                "npc.kind", "npc.call", "npc.service", "npc.presentation", "item.kind", "item.call", "item.service",
                "item.presentation", "proj.sched", "proj.kill", "proj.damage", "proj.simpleai"]:
        print("| " + fam + " | " + " | ".join(str(total(c, fam)) for _, c, _, _ in runs) + " |")
    print()
    for label, _, summ, _ in runs:
        print(f"Summary lines, {label}:")
        for s in summ:
            print("- `" + s + "`")
        print()

    # Ids hit, per family, per run, with the coverage gap against the universes.
    uni = {"player.call": (universe_player_calls(), "PlayerCall"),
           "npc.call": (universe_npc_calls(), "NpcCall"),
           "player.service": (universe_svc(), "SVC")}
    # NPC services and projectile commands have no universe table here; their hit lists are printed as they are.
    for fam, (names, tag) in uni.items():
        if fam == "player.service":
            # Plan 72, 10b-1 rerun: the service universe is the 2xxxxx ids minus presentation and debug names (PRES_,
            # D_PRES, D_SOUND, D_EFFECT; the native side yields them as kind 11 presentations). The header and the
            # never-hit line use the same set.
            all_ids = len(names)
            names = {i: n for i, n in names.items() if not n.startswith(("PRES_", "D_PRES", "D_SOUND", "D_EFFECT"))}
            unnamed = sum(1 for n in names.values() if n.startswith("case"))
            print(f"## {fam}: hit / never hit (SVC universe: {len(names)} service ids = {all_ids} 2xxxxx ids minus "
                  f"{all_ids - len(names)} presentation/debug names; {unnamed} are unnamed case labels)\n")
        else:
            print(f"## {fam}: hit / never hit ({tag} universe: {len(names)} ids)\n")
        hit_any = set()
        for label, counts, _, _ in runs:
            rows = collections.Counter()
            for (f, i, s), v in counts.items():
                if f == fam:
                    rows[i] += v
            hit_any |= set(rows)
            print(f"- {label}: {len(rows)} distinct ids, {sum(rows.values())} calls. Top 25: " +
                  ", ".join(f"{names.get(i, i)}={v}" for i, v in rows.most_common(25)))
        never = sorted(set(names) - hit_any)
        print(f"- never hit in any run: {len(never)} of {len(names)}")
        if fam == "player.service":
            print("- hit ids outside the universe: " + str(sorted(i for i in hit_any if i not in names)[:40]))
        print("- never hit (name): " + ", ".join(names[i] for i in never))
        print()

    # Phases: counts per index with the names from the generated table.
    for fam in ["player.presentation", "npc.presentation", "npc.service"]:
        print(f"## {fam} (ids as the native side yields them; no universe table)\n")
        for label, counts, _, _ in runs:
            rows = collections.Counter()
            for (f, i, s), v in counts.items():
                if f == fam:
                    rows[i] += v
            print(f"- {label}: {len(rows)} distinct ids, {sum(rows.values())} calls. Top 40: " +
                  ", ".join(f"{i}={v}" for i, v in rows.most_common(40)))
        print()

    print("## Tick phases (SimHost.RunPhases -> Main.__SimPhase)\n")
    print("| index | phase | " + " | ".join(labels) + " |")
    print("|---|---|" + "---|" * len(runs))
    for k, n in enumerate(phases):
        cells = [str(sum(v for (f, i, _), v in c.items() if f == "phase" and i == k)) for _, c, _, _ in runs]
        print(f"| {k} | `{n}` | " + " | ".join(cells) + " |")
    print()

    # Main.rand round trips by native site (entry * 1000 + phase) and by kind.
    print("## Main.rand round trips (commands RngNextMax/Range/Float = kinds 1, 2, 3)\n")
    for label, counts, _, _ in runs:
        by_site = collections.Counter()
        by_fam = collections.Counter()
        for (f, i, s), v in counts.items():
            if f.endswith(".kind") and i in (1, 2, 3):
                by_fam[f] += v
                by_site[(f, s)] += v
        print(f"- {label}: " + ", ".join(f"{f}={v}" for f, v in by_fam.most_common()))
        print(f"  top sites (family, entry*1000+phase, -1 = not known): " +
              ", ".join(f"{f}@{s}={v}" for (f, s), v in by_site.most_common(20)))
    print()

    print("## Command kinds by family (all runs)\n")
    for label, counts, _, _ in runs:
        rows = collections.Counter()
        for (f, i, s), v in counts.items():
            if f.endswith(".kind"):
                rows[(f, i)] += v
        print(f"- {label}: " + ", ".join(f"{f}:{i}={v}" for (f, i), v in sorted(rows.items())))
    print()

    print("## Projectile command ids (proj.sched, proj.kill, proj.damage, proj.simpleai)\n")
    for label, counts, _, _ in runs:
        for fam in ["proj.sched", "proj.kill", "proj.damage", "proj.simpleai"]:
            rows = collections.Counter()
            for (f, i, s), v in counts.items():
                if f == fam:
                    rows[i] += v
            print(f"- {label} {fam}: {len(rows)} ids, {sum(rows.values())} commands; top: " +
                  ", ".join(f"{i}={v}" for i, v in rows.most_common(30)))
    print()

    # Tile writes (rewriter tile-census): by field, and by the phase bucket of the phase that wrote.
    print("## Tile writes through the Tile setters (tile-census; field = Tile setter, bucket = sim phase)\n")
    for label, counts, _, _ in runs:
        by_field = collections.Counter()
        by_bucket = collections.Counter()
        by_phase = collections.Counter()
        for (f, i, s), v in counts.items():
            if f == "tile.write":
                by_field[i] += v
                by_bucket[bucket_of(s, phases)] += v
                by_phase[s] += v
        total_w = sum(by_field.values())
        print(f"- {label}: {total_w} tile setter writes")
        print("  by field: " + ", ".join(f"{field_names[i] if 0 <= i < len(field_names) else i}={v}" for i, v in sorted(by_field.items())))
        print("  by bucket: " + ", ".join(f"{b}={v}" for b, v in by_bucket.most_common()))
        print("  by phase (index `name`=writes): " + ", ".join(f"{k}`{phases[k] if 0 <= k < len(phases) else '-'}`={v}" for k, v in sorted(by_phase.items())))
    print()

    # Main.rand draws (rand-census). Totals per phase are exact (family rand.total, id = phase). The bridge, draw and method
    # breakdown is a 1-in-SAMPLE stack sample (CensusCounter.SampleEvery), scaled by SAMPLE here.
    SAMPLE = 16
    print("## Main.rand draws (rand-census; direct, i.e. not the PortDiag command round trip)\n")
    for label, counts, _, named in runs:
        ticks = sum(v for (f, _, _), v in counts.items() if f == "tick")
        exact = collections.Counter()
        for (f, i, s), v in counts.items():
            if f == "rand.total":
                exact[i] += v
        total_d = sum(exact.values())
        per = (total_d / ticks) if ticks else float("nan")
        print(f"- {label}: {total_d} draws over {ticks} ticks = {per:.2f} draws per tick (exact, by phase)")
        print("  by phase (index `name`=draws, per tick): " + ", ".join(
            f"{k}`{phases[k] if 0 <= k < len(phases) else '-'}`={v}({(v / ticks) if ticks else 0:.2f})" for k, v in sorted(exact.items())))
        by_bridge = collections.Counter()
        by_method = collections.Counter()
        by_draw = collections.Counter()
        by_bucket = collections.Counter()
        for (k, bridge, draw, method), v in named.items():
            by_bridge[bridge] += v * SAMPLE
            by_draw[draw] += v * SAMPLE
            by_method[(k, method)] += v * SAMPLE
            by_bucket[bucket_of(k, phases)] += v * SAMPLE
        print("  sampled breakdown (estimates, x%d): by draw: %s" % (SAMPLE, ", ".join(f"{d}~{v}" for d, v in by_draw.most_common())))
        print("  by bridge (caller class in Terraria.PortDiag; 'managed' = no PortDiag frame): " + ", ".join(f"{b}~{v}" for b, v in by_bridge.most_common()))
        print("  by bucket: " + ", ".join(f"{b}~{v}" for b, v in by_bucket.most_common()))
        print("  top methods (phase:method~draws): " + ", ".join(f"{k}:{m}~{v}" for (k, m), v in by_method.most_common(25)))
    print()

if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1:])
