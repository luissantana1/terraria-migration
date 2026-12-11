#!/usr/bin/env python3
"""Generate rust/crates/trs_present/src/proj_draw_tables.rs (plan 69, 7d1): the per-type tables the projectile draw reads
and the dispatch of vanilla's `Main.DrawProjDirect` and `Projectile.GetAlpha` into their per-type cases.

Read from the migration's pristine copy (`pristine/Terraria`, the line numbers plan 69 cites):
- `PROJ_FRAMES`: `Main.projFrames` (all 1, then the literal assignments of `Initialize_TileAndNPCData1`).
- `ProjectileID.Sets.IsAGolfBall`, `IsAPhaseblade` (bool sets) and `DespawnItemIcon` (int set, `type, item` pairs).
- `draw_case(t, ai_style, bobber)`: the first per-type case of `DrawProjDirect` that the projectile can take, as the pristine
  line of its condition, or `None` when the projectile draws through the generic path only. A per-type case is an `if` /
  `else if` / `case` whose condition names the projectile's type (`proj.type`, a type set, `DespawnItemIcon`), its `aiStyle` or
  `bobber`, at a level the generic path reaches (not inside another case's body, not inside an `if (flag)` block: `flag` is
  the display-doll flag, always false for the world's projectiles). The rest of each condition (the projectile's state, the
  owner, the world) is taken as "may be true", so a type is routed to a case whenever vanilla could draw it there.
  A condition of only `type != N` tests (`if (proj.type != 525 && proj.type != 960) return;`) is the case of those types.
  The generic code the port has (the colour, the offsets `num151`-`num153`, the `dir` rules and the `PhoenixQuivered` sparkle,
  `GENERIC_RANGES`) is not a case.
- `alpha_case(t, ai_style)`: the same for `Projectile.GetAlpha` (its per-type returns and tints); the `aiStyle == 1` feature
  test at its start and the generic tail are ported, not cases.
- Ported cases (plan 69, 7d2b) leave the dispatch: `DRAW_PORTED` (DrawProjDirect lines) and every GetAlpha case but
  `ALPHA_UNPORTED`. `draw_cases()` / `alpha_cases()` give the unported ones; `all_*_cases()` every case.

    tools/gen-proj-draw-tables.py           write the file
    tools/gen-proj-draw-tables.py --check   exit 1 if the file on disk differs

`tools/gen-proj-port-status.py` (the census) imports this module for the same parse.
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(ROOT, "pristine", "Terraria")
MAIN = os.path.join(PRISTINE, "Main.cs")
PROJ = os.path.join(PRISTINE, "Projectile.cs")
IDS = os.path.join(PRISTINE, "ID", "ProjectileID.cs")
OUT = os.path.join(ROOT, "rust", "crates", "trs_present", "src", "proj_draw_tables.rs")

# Lines of DrawProjDirect the port has as generic code (plan 69, 7d1): Main.cs 30158-30645, the projectile colour, the
# offsets num151/num152/num153, the SpriteEffects and the aiStyle 1 PhoenixQuivered sparkle.
GENERIC_RANGES = [(30158, 30645)]
# GetAlpha: its first aiStyle 1 test (the PhoenixQuivered / SeraphNecklaced features) is ported.
ALPHA_GENERIC_RANGES = [(80624, 80631)]
# Plan 69, 7d2b (2026-12-08): GetAlpha's per-type cases are ported (`proj_draw::get_alpha`) except these, which read
# what the projectile draw input does not have: 80800 (350, 351: `WorldGen.SolidTile` at the centre tile). 80889 (601) and
# 80893 (602), `PortalHelper.GetPortalColor`, are ported since 2026-12-11 (the client's `Main.netMode` branch).
ALPHA_UNPORTED = {80800}
# DrawProjDirect cases the port has (plan 69, 7d2b): 28590, the `DespawnItemIcon` block (`TryDespawningProjectile`: the
# local player's hover and right-click despawn; it draws nothing, the draw goes on).
# Plan 69, 7d3a: the final branch's cases of 31748-33039 (`proj_draw_cases_a`), all but 32223 (651: the local player's
# wire tool mode and the world's tiles), 32928 (632) and 32957 (642): `Utils.DrawLaser`, which the probe's recorder does
# not capture.
DRAW_PORTED_7D3A = {31750, 31754, 31800, 31855, 31871, 31893, 31910, 32088, 32132, 32160, 32165, 32170, 32513, 32553, 32568,
                    32590, 32631, 32648, 32668, 32689, 32697, 32819, 32829, 32858, 32896, 32977}
# Plan 69, 7d3b: the final branch's cases of 33040-34736 (`proj_draw_cases_b`): 33121 (443/1110), 33196 (704), the
# type lists of 33276 and 33808; not 33040 (537: `npc[ai[1]].gfxOffY`), 33076 (456: `npc[|ai[0]| - 1].Center`) and 33138
# (656/657: `Collision.ExpandVertically` over the world's tiles).
DRAW_PORTED_7D3B = {33121, 33196, 33276, 33808}
# Plan 69, 7d3c: the rest of the final branch, 34737-35770 (`proj_draw_cases_c`), all but 34737 (466) and 34779 (580):
# `Utils.DrawLaser`, which the probe's recorder does not capture; 34817 (445: the owner's held item at its `scale`, not in
# the snapshot); 35084 (1025: `LocalPlayer.miscCounter`); 35153 and 35174 (966: `npc[(int)ai[1]]`); 35512 (`bobber`:
# `polePosX/Y` from the fishing-line draw, 7d5a); 35621 (1101/1102: `Item.GetPhaseColor` reads
# `LocalPlayer.miscCounterNormalized`).
DRAW_PORTED_7D3C = {34903, 34998, 35019, 35075, 35121, 35131, 35135, 35144, 35203, 35207, 35216, 35221, 35234, 35238,
                    35251, 35260, 35266, 35271, 35276, 35281, 35286, 35291, 35296, 35315, 35373, 35387, 35408, 35424,
                    35438, 35481, 35629, 35633, 35637, 35647, 35654, 35663, 35694, 35736}
# 7d3c cases whose body always returns (the others draw before or after the shared draws and fall through).
DRAW_PORTED_TERMINAL_7D3C = {34903, 34998, 35019, 35121, 35238, 35251, 35260, 35266, 35271, 35276, 35281, 35286, 35291,
                             35296, 35315}
# Plan 69, 7d4: the afterimage and glow group (`proj_draw_afterimage`): the type list of 30699 and 672 (31718). Both are
# the `if` / `else if` before the final branch's `else`: terminal for the dispatch.
DRAW_PORTED_7D4 = {30699, 31718}
# Plan 69, 7d5a: the early special branches, 28421-29599 (`proj_draw_early`). The hook, chain and rope members of the
# `else if` chain 28905-30154: 28909 (32), 28955 (73), 28986 (186), 28997 (74), 29028 (171), 29080 (475), 29141 (505/506),
# 29201 (165), 29232 (393-395), 29273 (230-235), 29305 (753), 29337 (865), 29374 (935), 29411 (256), 29442 (322), 29473
# (315), 29504 (331), 29535 (332), 29591 (the type list but 383: its draw writes `localAI[1]`, `localAI[2]`, a per-projectile
# value the client would have to keep across frames).
# Batch 2: 28456 (the yoyo string of `aiStyle` 99), 28905 (the bobber's fishing line, `DrawProj_FishingLine`) and the
# bobber block of the final branch (35512) that reads its `polePosX/Y`.
# Batch 3: 28573 (the kites, `DrawKite`) and 28584 (the multisegment pets, `DrawMultisegmentPet`); both return.
# Batch 4: 28430 (229 draws nothing), 28434 (734, the void lens; its hover is `ProjEnv::void_lens`), 28598 (1020,
# `DrawContinuousTrail`), 28602 (1117; 1091 since the follow-up: `GetLightningColor` reads the world's `moreLightningSeed`
# and `noLightningSeed`, which `trs_world` reads since the user's decision of 2026-12-08), 28646 (1024) and 28650 (1026, `DrawTrail`), 28792 (923), 28825 (950),
# 28849 (888, `DrawTwinsPet`), 28854 (874, `DrawMurderAurora`), 28859 (871, the pellet storms).
DRAW_PORTED_7D5A_B4 = {28430, 28434, 28598, 28602, 28646, 28650, 28792, 28825, 28849, 28854, 28859}
# 7d5a follow-up (the user's decision of 2026-12-08, the probe's recorder extended): 28578 (the whips, `DrawWhip`),
# 28782 (927, `DrawProj_PiercingStarlight`), 28787 (917, `DrawProj_CoolWhipMinion`), all terminal (`proj_draw_whips`).
DRAW_PORTED_7D5A = DRAW_PORTED_7D5A_B4 | {28578, 28782, 28787, 28573, 28584, 28456, 28905, 35512, 28909, 28955, 28986, 28997, 29028, 29080, 29141, 29201, 29232, 29273, 29305, 29337, 29374, 29411, 29442,
                    29473, 29504, 29535, 29591}
# 7d5b: the plain hook (29747, `aiStyle` 7), 262, 273, 481, 271 (29778-30050), the flails (30154, `DrawProj_FlailChains`; the
# chain's end) and 221's trail (30646, not a chain member and not terminal). 30051 (`aiStyle` 13), which only 23 reaches (262,
# 271, 273, 481 take their own case first), since 2026-12-11: its `localAI[1..2]` is the client's copy (the user's decision).
DRAW_PORTED_7D5B = {29747, 29778, 29825, 29885, 30004, 30051, 30154, 30646}
# Plan 69, 7d6: the `switch (proj.type)` of 28655-28698 (`proj_draw_methods`): 932 (28660, the fairy queen ranged shot),
# 919 (28663, the lance), 972, 973, 982, 997, 1126, 984, 985, 983, 1043 (the sword swings). All return (the case's
# `flag4` stays true). 974 (28666, LightsBane) since L3 part C (the multiply batch is `Blend::ReverseSubtract`). Not: 995 (28693, a shader pass).
DRAW_PORTED_7D6 = {28660, 28663, 28666, 28669, 28672, 28675, 28678, 28681, 28684, 28687, 28690, 28697}
# Plan 69, 7g4 s5: the vertex-strip cases of the 14 types of `strip_drawers::STRIP_TYPES` (28705 FlameLash, 28709 MagicMissile,
# 28713 the gem staff shots, 28755 LightDisc, 28759 FinalFractalHelper, 28763 RainbowRod). Each line holds only strip types; the
# strip is built by the caller (`proj_sweep_check`, and the client later) before the sprites of the later ported cases. 946
# (28767, EmpressBladeDrawer, 946: its sprites are `proj_draw_methods::empress_blade`, drawn by `draw_env` before the early cases).
DRAW_PORTED_7G4_S5 = {28705, 28709, 28713, 28755, 28759, 28763, 28767}
# Plan 69, L2 item 2 (2026-12-11): 35084 (1025, the hands of NPC 594 and the body) and 35621 (1101/1102, the glow in
# `Item.GetPhaseColor`), both on the local player's client-kept `miscCounter`.
DRAW_PORTED_L2 = {35084, 35621}
# Plan 69 L3 part D: the laser drill's held item draw (Main.cs 34817, `laser_drill`; 445's owner holds the Laser Drill in the probe).
DRAW_PORTED_L3 = {34817}
# Plan 69, L4 (995, `_stardewAnimation.Draw`, Main.cs 28693): its two segments are drawn in the case, then the generic sprite
# follows (flag4 is false but the body does not return, so this case is NOT terminal). `proj_draw_stardew`.
DRAW_PORTED_L4 = {28693}
DRAW_PORTED = {28590} | DRAW_PORTED_7D3A | DRAW_PORTED_7D3B | DRAW_PORTED_7D3C | DRAW_PORTED_7D4 | DRAW_PORTED_7D5A | DRAW_PORTED_7D5B | DRAW_PORTED_7D6 | DRAW_PORTED_7G4_S5 | DRAW_PORTED_L2 | DRAW_PORTED_L3 | DRAW_PORTED_L4
# Ported cases whose body always returns: a type they take never reaches a later case, so the dispatch answers `None`
# (the port draws it) at their position even if a later case's condition could match.
# 7d5a cases whose body always returns.
DRAW_PORTED_TERMINAL_7D5A = {28578, 28782, 28787, 28573, 28584, 28430, 28434, 28602, 28792, 28825, 28849, 28854, 28859}
DRAW_PORTED_TERMINAL = set(DRAW_PORTED_7D3A) | DRAW_PORTED_7D3B | DRAW_PORTED_TERMINAL_7D3C | DRAW_PORTED_7D4 | DRAW_PORTED_TERMINAL_7D5A | DRAW_PORTED_7D6
# Types of a ported case that the port does not draw yet: they stay routed to the case's line. 32697 (the 439 group):
# 460 draws projectile 461 inside its draw (`DrawProj(proj2.whoAmI)`). 600 (the portal glow) is drawn since 2026-12-11.
# 33808 (7d3b): 535 draws the owner's projectiles 536 inside its draw, 644 reads projectile 643 by `ProjectileKey` (the
# projectile list is not in the draw input), 764/856/857 call `DrawProjWithStarryTrail` (7d6), 908 draws the owner's
# `PlayerTitaniumStormBuff` render target.
# 34903 (7d3c): 1093, 1112, 1118 draw `Utils.DrawNotificationIcon` (a `SpriteBatch.Draw` in Utils.cs the probe does not
# record; `Main.LocalPlayer.gravDir`).
# 30699 (7d4): 1049 calls `DrawProjWithStarryTrail` (7d6); 933 and 1100 are ported (7g4 s4).
DRAW_PORTED_EXCEPT = {32697: [460], 33808: [535, 644, 908], 34903: [1093, 1112, 1118],
                      # 29591: 383 until its draw-written `localAI[1..2]` got the client's copy (user decision 2026-12-08).
                      # 28456 (7d5a): the six yoyos 541, 545, 546, 551, 560, 564 were routed here until the user decided
                      # (2026-12-08) that the comparer ignores the scale of a zero-extent source rectangle (their last link
                      # is `(int)num5 == 0` px high in one sweep state); now drawn. 28602: 1091, until `trs_world` read
                      # the lightning seed flags (user decision 2026-12-08).
                      }
# Plan 69, 7d5a: an `if` / `else if` chain of cases (`DRAW_CHAINS`, by its first line): a type that certainly takes a ported
# member (its condition holds whatever the state: `rust(tree, False)`, unknown atoms false) never reaches the chain's later
# members; the dispatch and the census skip them for it. A ported member that may not be taken skips nothing.
DRAW_CHAINS = [(28905, 30154)]
# Locals that stand for a per-type set in DrawProjDirect (`int num11 = ProjectileID.Sets.DespawnItemIcon[proj.type];`).
SET_LOCALS = {"num11": "despawn_item_icon(t)"}


def method_lines(path, header):
    lines = open(path, encoding="utf-8").read().split("\n")
    start = next(i for i, l in enumerate(lines) if header in l)
    end = next(i for i in range(start + 1, len(lines)) if lines[i] == "\t}")
    return [(i + 1, lines[i]) for i in range(start, end + 1)]


# ---- condition parser: ('or', [..]) ('and', [..]) ('not', x) ('atom', kind, data) ----

CAST = re.compile(r"^(int|float|double|byte|uint|long|short)$")


def matching(s, i):
    depth = 0
    for j in range(i, len(s)):
        if s[j] == "(":
            depth += 1
        elif s[j] == ")":
            depth -= 1
            if depth == 0:
                return j
    raise ValueError("unbalanced: " + s)


class Parser:
    def __init__(self, s):
        self.s = s
        self.i = 0

    def ws(self):
        while self.i < len(self.s) and self.s[self.i] == " ":
            self.i += 1

    def peek(self, tok):
        self.ws()
        return self.s.startswith(tok, self.i)

    def parse(self):
        e = self.p_or()
        self.ws()
        if self.i != len(self.s):
            raise ValueError("trailing: " + self.s[self.i:])
        return e

    def p_or(self):
        xs = [self.p_and()]
        while self.peek("||"):
            self.i += 2
            xs.append(self.p_and())
        return xs[0] if len(xs) == 1 else ("or", xs)

    def p_and(self):
        xs = [self.p_unary()]
        while self.peek("&&"):
            self.i += 2
            xs.append(self.p_unary())
        return xs[0] if len(xs) == 1 else ("and", xs)

    def p_unary(self):
        if self.peek("!") and not self.peek("!="):
            self.i += 1
            return ("not", self.p_unary())
        self.ws()
        if self.peek("("):
            j = matching(self.s, self.i)
            inner = self.s[self.i + 1:j].strip()
            rest = self.s[j + 1:].lstrip()
            ends = rest == "" or rest.startswith("&&") or rest.startswith("||") or rest.startswith(")")
            if not CAST.match(inner) and ends:
                sub = Parser(inner).parse()
                self.i = j + 1
                return sub
        return self.p_atom()

    def p_atom(self):
        self.ws()
        depth = 0
        j = self.i
        while j < len(self.s):
            c = self.s[j]
            if c == "(":
                depth += 1
            elif c == ")":
                if depth == 0:
                    break
                depth -= 1
            elif depth == 0 and (self.s.startswith("&&", j) or self.s.startswith("||", j)):
                break
            j += 1
        text = self.s[self.i:j].strip()
        self.i = j
        return classify(text)


def classify(text):
    m = re.fullmatch(r"(?:proj\.)?type\s*(==|!=|>=|<=|>|<)\s*(\d+)", text)
    if m:
        return ("atom", "type", (m.group(1), int(m.group(2))))
    m = re.fullmatch(r"(?:proj\.)?aiStyle\s*(==|!=)\s*(\d+)", text)
    if m:
        return ("atom", "ai", (m.group(1), int(m.group(2))))
    if re.fullmatch(r"(?:proj\.)?bobber", text):
        return ("atom", "bobber", None)
    m = re.fullmatch(r"ProjectileID\.Sets\.(IsAGolfBall|IsAPhaseblade)\[(?:proj\.)?type\]", text)
    if m:
        return ("atom", "set", m.group(1))
    if text == "flag":
        return ("atom", "flag", None)
    m = re.fullmatch(r"(\w+)\s*!=\s*0", text)
    if m and m.group(1) in SET_LOCALS:
        return ("atom", "local", m.group(1))
    return ("atom", "unknown", text)


def typed(tree):
    """Whether the condition names the type, the aiStyle, bobber or a per-type set."""
    if tree[0] == "atom":
        return tree[1] in ("type", "ai", "bobber", "set", "local")
    if tree[0] == "not":
        return typed(tree[1])
    return any(typed(x) for x in tree[1])


def only_type_not_equal(tree):
    atoms = []

    def walk(t):
        if t[0] == "atom":
            atoms.append(t)
        elif t[0] == "and":
            for x in t[1]:
                walk(x)
        else:
            atoms.append(("bad",))
    walk(tree)
    return atoms and all(a[0] == "atom" and a[1] == "type" and a[2][0] == "!=" for a in atoms)


# ---- evaluation: Kleene logic, None = may be either ----

def ev(tree, facts):
    k = tree[0]
    if k == "atom":
        kind, data = tree[1], tree[2]
        if kind == "type":
            return cmp(facts["type"], data[0], data[1])
        if kind == "ai":
            return cmp(facts["ai"], data[0], data[1])
        if kind == "bobber":
            return bool(facts["bobber"])
        if kind == "set":
            return facts["type"] in facts["sets"][data]
        if kind == "local":
            return facts["despawn"] != 0
        if kind == "flag":
            return False
        return None
    if k == "not":
        v = ev(tree[1], facts)
        return None if v is None else not v
    vals = [ev(x, facts) for x in tree[1]]
    if k == "and":
        if any(v is False for v in vals):
            return False
        return None if any(v is None for v in vals) else True
    if any(v is True for v in vals):
        return True
    return None if any(v is None for v in vals) else False


def cmp(a, op, b):
    return {"==": a == b, "!=": a != b, ">=": a >= b, "<=": a <= b, ">": a > b, "<": a < b}[op]


# ---- Rust emission (polarity: an unknown atom becomes `true` where positive, `false` where negated) ----

def rust(tree, pos=True):
    k = tree[0]
    if k == "atom":
        kind, data = tree[1], tree[2]
        if kind == "type":
            return "t %s %d" % data
        if kind == "ai":
            return "a %s %d" % data
        if kind == "bobber":
            return "bobber"
        if kind == "set":
            return {"IsAGolfBall": "is_a_golf_ball(t)", "IsAPhaseblade": "is_a_phaseblade(t)"}[data]
        if kind == "local":
            return SET_LOCALS[data] + " != 0"
        if kind == "flag":
            return "false"
        return "true" if pos else "false"
    if k == "not":
        inner = rust(tree[1], not pos)
        if inner in ("true", "false"):
            return "false" if inner == "true" else "true"
        return "!(%s)" % inner
    parts = [rust(x, pos) for x in tree[1]]
    if k == "and":
        if "false" in parts:
            return "false"
        parts = [p for p in parts if p != "true"]
        if not parts:
            return "true"
        return "(" + " && ".join(parts) + ")" if len(parts) > 1 else parts[0]
    if "true" in parts:
        return "true"
    parts = [p for p in parts if p != "false"]
    if not parts:
        return "false"
    return "(" + " || ".join(parts) + ")" if len(parts) > 1 else parts[0]


# ---- the walk: conditions at the generic level ----

def cond_of(stripped):
    for head in ("else if (", "if ("):
        if stripped.startswith(head):
            i = len(head) - 1
            j = matching(stripped, i)
            return stripped[i + 1:j]
    return None


def cases(path, header, generic_ranges):
    """[(line, tree)] of the per-type cases reachable from the generic level, in source order."""
    body = method_lines(path, header)
    out = []
    stack = []  # one entry per open brace: 'live', 'case' or 'dead'
    pending = None  # the kind of the block the next '{' opens
    switch_pending = False
    in_switch = []  # per stack depth: whether that block is a `switch (type)` body
    for lineno, raw in body[1:]:
        s = raw.strip()
        level = stack[-1] if stack else "live"
        if s == "{":
            kind = pending if pending is not None else level
            if level != "live":
                kind = level
            stack.append(kind)
            in_switch.append(switch_pending)
            pending = None
            switch_pending = False
            continue
        if s.startswith("}"):
            if stack:
                stack.pop()
                in_switch.pop()
            pending = None
            continue
        in_generic = any(a <= lineno <= b for a, b in generic_ranges)
        c = cond_of(s)
        if c is not None:
            pending = "live"
            if level != "live":
                continue
            tree = Parser(c).parse()
            if in_generic:
                continue
            if typed(tree):
                if only_type_not_equal(tree):
                    tree = ("or", [("atom", "type", ("==", a[2][1])) for a in flat_atoms(tree)])
                if rust(tree) != "false":
                    out.append((lineno, tree))
                    pending = "case"
                continue
            # No per-type atom: structure (`projFrames[type] > 1`, `ownerHitCheck`): live unless it needs `flag`.
            if rust(("and", [tree, ("atom", "unknown", "x")])) == "false" or ev_dead(tree):
                pending = "dead"
            continue
        if s == "else":
            pending = "live"
            continue
        m = re.match(r"switch \((?:proj\.)?type\)", s)
        if m:
            switch_pending = level == "live" and not in_generic
            pending = "live"
            continue
        if s.startswith("switch") or s.startswith("for") or s.startswith("while") or s.startswith("foreach") or s.startswith("do") or s.startswith("using") or s.startswith("try") or s.startswith("catch") or s.startswith("finally"):
            pending = "live"
            continue
        m = re.fullmatch(r"case (\d+):", s)
        if m and in_switch and in_switch[-1] and level == "live":
            out.append((lineno, ("atom", "type", ("==", int(m.group(1))))))
    return out


def ev_dead(tree):
    """True when the condition needs `flag` (false for world projectiles) whatever the state."""
    return ev_flag(tree) is False


def ev_flag(tree):
    k = tree[0]
    if k == "atom":
        return False if tree[1] == "flag" else None
    if k == "not":
        v = ev_flag(tree[1])
        return None if v is None else not v
    vals = [ev_flag(x) for x in tree[1]]
    if k == "and":
        return False if any(v is False for v in vals) else (None if any(v is None for v in vals) else True)
    return True if any(v is True for v in vals) else (None if any(v is None for v in vals) else False)


def flat_atoms(tree):
    if tree[0] == "atom":
        return [tree]
    if tree[0] == "not":
        return flat_atoms(tree[1])
    return [a for x in tree[1] for a in flat_atoms(x)]


def proj_frames(count):
    body = method_lines(MAIN, "private static void Initialize_TileAndNPCData1()")
    frames = [1] * count
    for _, l in body:
        m = re.fullmatch(r"\s*projFrames\[(\d+)\] = (\d+);", l)
        if m:
            frames[int(m.group(1))] = int(m.group(2))
    return frames


def id_sets():
    text = open(IDS, encoding="utf-8").read()
    count = int(re.search(r"public static readonly short Count = (\d+);", text).group(1))
    sets = {}
    for name in ("IsAGolfBall", "IsAPhaseblade"):
        m = re.search(r"public static bool\[\] %s = Factory\.CreateBoolSet\(false, ([\d, ]+)\);" % name, text)
        sets[name] = sorted({int(x) for x in m.group(1).split(",")})
    m = re.search(r"public static int\[\] DespawnItemIcon = Factory\.CreateIntSet\(0, ([\d, ]+)\);", text)
    nums = [int(x) for x in m.group(1).split(",")]
    despawn = {}
    for i in range(0, len(nums), 2):
        despawn[nums[i]] = nums[i + 1]
    return count, sets, despawn


def int_set(name, default):
    """`ProjectileID.Sets.<name>` (an int set: `Factory.CreateIntSet(default, type, value, ...)`) as {type: value}."""
    text = open(IDS, encoding="utf-8").read()
    m = re.search(r"public static int\[\] %s = Factory\.CreateIntSet\((-?\d+), ([-\d, ]+)\);" % name, text)
    if int(m.group(1)) != default:
        raise SystemExit("%s: default %s" % (name, m.group(1)))
    nums = [int(x) for x in m.group(2).split(",")]
    return {nums[i]: nums[i + 1] for i in range(0, len(nums), 2)}


def all_draw_cases():
    return cases(MAIN, "public void DrawProjDirect(Projectile proj, Player overridePlayer = null)", GENERIC_RANGES)


def all_alpha_cases():
    return cases(PROJ, "public Color GetAlpha(Color newColor)", ALPHA_GENERIC_RANGES)


def except_tree(ln):
    return ("or", [("atom", "type", ("==", t)) for t in DRAW_PORTED_EXCEPT[ln]])


def draw_cases():
    """The DrawProjDirect cases the port has not ported, and the types of a ported case it does not draw yet
    (`DRAW_PORTED_EXCEPT`, as a case of only those types)."""
    out = []
    for ln, t in all_draw_cases():
        if ln not in DRAW_PORTED:
            out.append((ln, t))
        elif ln in DRAW_PORTED_EXCEPT:
            out.append((ln, except_tree(ln)))
    return out


def reachable_draw_cases(facts):
    """The unported DrawProjDirect cases a projectile with these facts (see `ev`) can reach, in source order, as the
    generated `draw_case` walks them: a ported terminal case (`DRAW_PORTED_TERMINAL`) whose condition may hold ends the
    walk (the port draws the type there), as do the types of `DRAW_PORTED_EXCEPT` after their own entry. Plan 69, 7d3c:
    the census uses this, so a type drawn by a terminal case is not counted under a later case."""
    out = []
    skip_to = 0
    for ln, tree in all_draw_cases():
        if ln <= skip_to:
            continue
        if ln not in DRAW_PORTED:
            if ev(tree, facts) is not False:
                out.append(ln)
            continue
        ch = chain_of(ln)
        if ch and ev(tree, facts) is True and not (ln in DRAW_PORTED_EXCEPT and ev(except_tree(ln), facts) is not False):
            skip_to = ch[1]
        if ln in DRAW_PORTED_EXCEPT and ev(except_tree(ln), facts) is not False:
            out.append(ln)
        if ln in DRAW_PORTED_TERMINAL and ev(tree, facts) is not False:
            break
    return out


def chain_of(ln):
    """The `(first, last)` lines of the `else if` chain a case line belongs to, or None."""
    for a, b in DRAW_CHAINS:
        if a <= ln <= b:
            return (a, b)
    return None


def check_chains():
    """Each chain's members after the first are `else if` lines of the source (a guard against a wrong range)."""
    src = open(MAIN, encoding="utf-8").read().split("\n")
    for a, b in DRAW_CHAINS:
        for ln, _ in all_draw_cases():
            if a < ln <= b and not src[ln - 1].strip().startswith("else if ("):
                raise SystemExit("chain %d-%d: line %d is not an else if" % (a, b, ln))


def alpha_cases():
    """The GetAlpha cases the port has not ported."""
    return [(ln, t) for ln, t in all_alpha_cases() if ln in ALPHA_UNPORTED]


def render():
    count, sets, despawn = id_sets()
    frames = proj_frames(count)
    tcl = int_set("TrailCacheLength", 10)
    tmo = int_set("TrailingMode", -1)
    dc = draw_cases()
    ac = alpha_cases()
    lines = [
        "//! Generated by tools/gen-proj-draw-tables.py from the pristine source (Main.cs `Initialize_TileAndNPCData1`,",
        "//! `DrawProjDirect`; Projectile.cs `GetAlpha`; ID/ProjectileID.cs). Do not edit. Plan 69, 7d1.",
        "//!",
        "//! `draw_case` and `alpha_case` give the pristine line of the first per-type case a projectile can take (see the",
        "//! generator's doc): `None` means the generic path only. An unported case is not drawn by the port.",
        "",
        "#![allow(clippy::all, unused_parens)]",
        "",
        "/// `ProjectileID.Count`.",
        "pub const PROJ_TYPE_COUNT: usize = %d;" % count,
        "",
        "/// `Main.projFrames`.",
        "pub const PROJ_FRAMES: [u8; %d] = [" % count,
    ]
    for i in range(0, count, 24):
        lines.append("    " + ", ".join(str(v) for v in frames[i:i + 24]) + ",")
    lines += [
        "];",
        "",
        "/// `Main.projFrames[t]`, 1 outside the table.",
        "pub fn proj_frames(t: i32) -> i32 {",
        "    usize::try_from(t).ok().and_then(|i| PROJ_FRAMES.get(i)).map_or(1, |&f| f as i32)",
        "}",
        "",
        "/// `ProjectileID.Sets.IsAGolfBall`.",
        "pub const IS_A_GOLF_BALL: [i32; %d] = [%s];" % (len(sets["IsAGolfBall"]), ", ".join(map(str, sets["IsAGolfBall"]))),
        "/// `ProjectileID.Sets.IsAPhaseblade`.",
        "pub const IS_A_PHASEBLADE: [i32; %d] = [%s];" % (len(sets["IsAPhaseblade"]), ", ".join(map(str, sets["IsAPhaseblade"]))),
        "/// `ProjectileID.Sets.DespawnItemIcon`: (type, item), sorted by type.",
        "pub const DESPAWN_ITEM_ICON: [(i32, i32); %d] = [%s];" % (
            len(despawn), ", ".join("(%d, %d)" % (k, despawn[k]) for k in sorted(despawn))),
        "",
        "pub fn is_a_golf_ball(t: i32) -> bool {",
        "    IS_A_GOLF_BALL.contains(&t)",
        "}",
        "",
        "pub fn is_a_phaseblade(t: i32) -> bool {",
        "    IS_A_PHASEBLADE.contains(&t)",
        "}",
        "",
        "pub fn despawn_item_icon(t: i32) -> i32 {",
        "    DESPAWN_ITEM_ICON.binary_search_by_key(&t, |e| e.0).map_or(0, |i| DESPAWN_ITEM_ICON[i].1)",
        "}",
        "",
        "/// `ProjectileID.Sets.TrailCacheLength` (default 10): (type, length), sorted by type (plan 69, 7d4).",
        "pub const TRAIL_CACHE_LENGTH: [(i32, i32); %d] = [%s];" % (
            len(tcl), ", ".join("(%d, %d)" % (k, tcl[k]) for k in sorted(tcl))),
        "/// `ProjectileID.Sets.TrailingMode` (default -1): (type, mode), sorted by type (plan 69, 7d4).",
        "pub const TRAILING_MODE: [(i32, i32); %d] = [%s];" % (
            len(tmo), ", ".join("(%d, %d)" % (k, tmo[k]) for k in sorted(tmo))),
        "",
        "pub fn trail_cache_length(t: i32) -> i32 {",
        "    TRAIL_CACHE_LENGTH.binary_search_by_key(&t, |e| e.0).map_or(10, |i| TRAIL_CACHE_LENGTH[i].1)",
        "}",
        "",
        "pub fn trailing_mode(t: i32) -> i32 {",
        "    TRAILING_MODE.binary_search_by_key(&t, |e| e.0).map_or(-1, |i| TRAILING_MODE[i].1)",
        "}",
        "",
        "/// The first unported per-type case of `Main.DrawProjDirect` (pristine Main.cs line) the projectile can take: `t` its",
        "/// type, `a` its `aiStyle`, `bobber` its flag. %d cases (%d ported: %s)." % (
            len(dc), len(DRAW_PORTED), ", ".join(map(str, sorted(DRAW_PORTED)))),
        "#[allow(unused_variables, unused_assignments)]",
        "pub fn draw_case(t: i32, a: i32, bobber: bool) -> Option<u32> {",
    ]
    check_chains()
    for a, b in DRAW_CHAINS:
        lines.append("    // The `else if` chain %d-%d: true once a type certainly took a ported member." % (a, b))
        lines.append("    let mut chain_%d = false;" % a)
    for lineno, tree in all_draw_cases():
        ch = chain_of(lineno)
        guard = "!chain_%d && " % ch[0] if ch else ""
        if lineno not in DRAW_PORTED:
            lines.append("    if %s%s {" % (guard, rust(tree)))
            lines.append("        return Some(%d);" % lineno)
            lines.append("    }")
            continue
        if ch:
            taken = rust(tree, False)
            if lineno in DRAW_PORTED_EXCEPT:
                taken = "(%s && !(%s))" % (taken, rust(except_tree(lineno))) if taken != "false" else "false"
            if taken != "false":
                lines.append("    // %d: ported, a member of the chain %d-%d." % (lineno, ch[0], ch[1]))
                lines.append("    if %s%s {" % (guard, taken))
                lines.append("        chain_%d = true;" % ch[0])
                lines.append("    }")
        if lineno in DRAW_PORTED_EXCEPT:
            lines.append("    if %s%s {" % (guard, rust(except_tree(lineno))))
            lines.append("        return Some(%d);" % lineno)
            lines.append("    }")
        if lineno in DRAW_PORTED_TERMINAL:
            lines.append("    // %d: ported; its body always returns." % lineno)
            lines.append("    if %s%s {" % (guard, rust(tree)))
            lines.append("        return None;")
            lines.append("    }")
    lines += [
        "    None",
        "}",
        "",
        "/// The first unported per-type case of `Projectile.GetAlpha` (pristine Projectile.cs line): %d of its %d cases (the" % (
            len(ac), len(all_alpha_cases())),
        "/// rest are ported in `proj_draw::get_alpha`).",
        "#[allow(unused_variables)]",
        "pub fn alpha_case(t: i32, a: i32) -> Option<u32> {",
    ]
    for lineno, tree in ac:
        r = rust(tree)
        if "bobber" in r:
            raise SystemExit("GetAlpha case reads bobber: %d" % lineno)
        lines.append("    if %s {" % r)
        lines.append("        return Some(%d);" % lineno)
        lines.append("    }")
    lines += ["    None", "}", ""]
    return "\n".join(lines)


def main():
    out = render()
    if "--check" in sys.argv:
        on_disk = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        if on_disk != out:
            print("differs: " + OUT)
            sys.exit(1)
        print("up to date")
        return
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(out)
    print("wrote %s: %d unported draw cases, %d unported GetAlpha cases" % (OUT, len(draw_cases()), len(alpha_cases())))


if __name__ == "__main__":
    main()
