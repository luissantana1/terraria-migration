#!/usr/bin/env python3
"""Every plain value of projectiles, NPCs, players and the game itself that mods can reach and that has no name in `numbers.rs` yet gets one, by its place in
the state: fields, lists, and what is worked out by a small `get_`.
  tools/mod-fields.py      writes rust/mods/api/src/fields/*.rs (the numbers) and rust/crates/trs_game/src/mods/fields.rs (what they are)
What is in the list keeps its number: built mods know them by it. New ones go to the end."""
import re, os
R = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../rust")
S = f"{R}/crates/trs_game/src/state"
OUT = f"{R}/mods/api/src/fields"
os.makedirs(OUT, exist_ok=True)
reach = open(f"{R}/crates/trs_game/src/mods/reach.rs").read()
numbers = open(f"{R}/mods/api/src/numbers.rs").read()
PLAIN = {"i32", "f32", "bool", "f64", "u8", "i16", "u16", "Color"}
PARTS = {"Vector2": [("_X", "x"), ("_Y", "y")], "Rectangle": [("_X", "x"), ("_Y", "y"), ("_WIDTH", "width"), ("_HEIGHT", "height")]}
NEVER = {"who_am_i", "active", "type_", "inner", "position", "velocity"}

def of(file, kind):
    s = open(f"{S}/{file}.rs").read()
    i = s.index(f"pub struct {kind}")
    return s, re.findall(r"pub ((?:r#)?\w+): Var<(.+)>,\n", s[i:s.index("\n}", i) + 1])

def numbered(file, wanted, taken=(), first=200):
    """`wanted`: (name, source). The numbers of `file`, the old ones first."""
    path = f"{OUT}/{file}.rs"
    all_ = [(n, int(v), src) for n, v, src in re.findall(r"pub const (\w+): i32 = (\d+); // (.+)", open(path).read())] if os.path.exists(path) else []
    known, names = {a[2] for a in all_}, set(taken) | {a[0] for a in all_}
    for n, src in wanted:
        if src in known: continue
        while n in names: n += "_"
        names.add(n)
        all_.append((n, first + len(all_), src))
    open(path, "w").write("// Written by tools/mod-fields.py.\n" + "".join(f"pub const {n}: i32 = {v}; // {src}\n" for n, v, src in all_))
    print(file, len(all_))
    return [a for a in all_ if a[2] in {w[1] for w in wanted}]

def up(f): return f.replace("r#", "").upper()
def flat(fields, had=()):
    w = []
    for f, t in sorted(fields):
        if f in NEVER or f in had: continue
        if t in PLAIN: w.append((up(f), f))
        elif t in PARTS: w += [(up(f) + e, f"{f}.{p}") for e, p in PARTS[t]]
    return w
def lists(fields):
    w = []
    for f, t in sorted(fields):
        m = re.fullmatch(r"Arr<(\w+)>", t)
        if not m: continue
        if m[1] in PLAIN: w.append((up(f), f))
        elif m[1] == "Vector2": w += [(up(f) + e, f"{f}.{p}") for e, p in PARTS["Vector2"]]
    return w
def getters(s, o, this):
    w, args = [], r", this: &Ref<%s::Object>" % o if this else ""
    for f, t in re.findall(r"^pub fn (get_\w+)<'a>\(g: &'a Gen%s\) -> (\w+) " % args, s, re.M):
        n = up(f[4:])
        if f == "get_next_slot": continue
        if t in PLAIN: w.append((n, f + "()"))
        elif t in PARTS: w += [(n + e, f"{f}().{p}") for e, p in PARTS[t]]
    return w

out = ["""//! Written by tools/mod-fields.py: the values of `numbers` that go by the name of their place in the state.

use super::reach::{numbers, Number};
use crate::game::Game;
use crate::state::*;
use trs_worldgen::rt::Ref;

/// `None`: no such number. `Some(Err)`: it cannot be changed.
pub type Found = Option<Result<f64, String>>;
fn fixed<N: Number>(v: N, new: Option<f64>) -> Result<f64, String> {
    if new.is_some() { Err("this value cannot be changed".into()) } else { Ok(v.out()) }
}
macro_rules! of {
    ($new:ident, $v:expr) => {{
        $new.into_iter().for_each(|v| $v.set(Number::into_it(v)));
        Ok($v.get().out())
    }};
    ($new:ident, $v:expr, $p:ident) => {{
        if let Some(v) = $new {
            let mut now = $v.get();
            now.$p = Number::into_it(v);
            $v.set(now);
        }
        Ok($v.get().$p.out())
    }};
}
macro_rules! part {
    ($i:ident, $new:ident, $v:expr) => {{
        let all = $v.get();
        // How long it is.
        if $i == i32::MIN && $new.is_none() && !all.is_null() {
            return Some(Ok(all.len() as f64));
        }
        if all.is_null() || $i < 0 || $i as usize >= all.len() as usize {
            return Some(Err(format!("there is no place {} in this list", $i)));
        }
        of!($new, all.at($i as usize))
    }};
    ($i:ident, $new:ident, $v:expr, $p:ident) => {{
        let all = $v.get();
        // How long it is.
        if $i == i32::MIN && $new.is_none() && !all.is_null() {
            return Some(Ok(all.len() as f64));
        }
        if all.is_null() || $i < 0 || $i as usize >= all.len() as usize {
            return Some(Err(format!("there is no place {} in this list", $i)));
        }
        of!($new, all.at($i as usize), $p)
    }};
}
"""]
def arm(module, n, src, on, call):
    if "()" in src:
        f, p = re.fullmatch(r"(\w+)\(\)(?:\.(\w+))?", src).groups()
        # The one of them that can be set.
        if f == "get_game_mode": return f"        numbers::{module}::{n} => {{\n            new.into_iter().for_each(|v| main::set_game_mode(g, v as i32));\n            Ok(main::get_game_mode(g).out())\n        }}\n"
        return f"        numbers::{module}::{n} => fixed({call(f)}{'.' + p if p else ''}, new),\n"
    f, _, p = src.partition(".")
    return f"        numbers::{module}::{n} => of!(new, {on}.{f}{', ' + p if p else ''}),\n"
def part(module, n, src, on):
    f, _, p = src.partition(".")
    return f"        numbers::{module}::{n} => part!(i, new, {on}.{f}{', ' + p if p else ''}),\n"

for o in ("projectile", "npc", "player", "dust"):
    s, fields = of(o, "Object")
    p = reach[reach.index(f"new, {o};"):]
    p = p[:p.index("{}" if o == "dust" else f"numbers::{o}::KIND")]
    had = {f for _, f in re.findall(r"\b([A-Z][A-Z0-9_]*) (\w+);", p)}
    taken = re.findall(r"\b[A-Z][A-Z0-9_]*\b", numbers[numbers.index(f"pub mod {o} {{"):].split("\n}\n")[0])
    a = numbered(o, flat(fields, had) + getters(s, o, True), taken)
    l = numbered(o + "_list", lists(fields), first=0) if o != "dust" else []
    out.append(f"\npub fn {o}(g: &Game, o: &Ref<{o}::Object>, field: i32, new: Option<f64>) -> Found {{\n    Some(match field {{\n" + "".join(arm(o, n, src, "o", lambda f: f"{o}::{f}(g, o)") for n, _, src in a) + "        _ => return None,\n    })\n}\n")
    if l: out.append(f"pub fn {o}_list(o: &Ref<{o}::Object>, list: i32, i: i32, new: Option<f64>) -> Found {{\n    Some(match list {{\n" + "".join(part(o + "_list", n, src, "o") for n, _, src in l) + "        _ => return None,\n    })\n}\n")
# The game itself: what `Main` has, and which bosses are beaten.
s, fields = of("main", "Statics")
_, more = of("npc", "Statics")
downed = [f for f in more if f[0].startswith("downed_") and f[1] == "bool"]
taken = re.findall(r"\b[A-Z][A-Z0-9_]*\b", numbers[numbers.index("pub mod world {"):].split("\n}\n")[0])
EVENTS = [("DD2_EVENT_ONGOING", "dd2_event:ongoing"), ("SANDSTORM_HAPPENING", "sandstorm:happening"), ("GOLEM_BOSS", "npc:golem_boss"), ("PLANT_BOSS", "npc:plant_boss"), ("MECH_QUEEN", "npc:mech_queen"), ("CRIMSON_BOSS", "npc:crimson_boss"), ("DEERCLOPS_BOSS", "npc:deerclops_boss"),
    ("LUNAR_APOCALYPSE_IS_UP", "npc:lunar_apocalypse_is_up"), ("WAVE_NUMBER", "npc:wave_number")] + [("ORE_" + n.upper(), "world_gen_saved_ore_tiers:" + n) for n in ("copper", "iron", "silver", "gold", "cobalt", "mythril", "adamantite")]
a = numbered("world", flat(fields) + getters(s, "main", False) + [(up(f), "npc:" + f) for f, _ in sorted(downed)] + EVENTS, taken)
l = numbered("world_list", lists(fields), first=0)
IMMUNITY = '        // `Projectile.perIDStaticNPCImmunity`: the kind of projectile times 256 and the NPC.\n        numbers::world_list::ID_NPC_IMMUNITY => {\n            let all = unsafe { g.projectile.per_id_static_npc_immunity.r() };\n            fixed(if (0..g.projectile_id.count.get() as i32).contains(&(i >> 8)) && (i & 255) < 200 { all.at(i >> 8, i & 255).get() as i32 } else { 0 }, new)\n        }\n'
if "ID_NPC_IMMUNITY" not in open(f"{OUT}/world_list.rs").read(): open(f"{R}/mods/api/src/fields/world_list.rs", "a").write(f"pub const ID_NPC_IMMUNITY: i32 = {len(l)}; // read only: until when an NPC is not hit again by a kind of projectile; the place is the kind * 256 + the NPC\n")
out.append("\npub fn world(g: &Game, field: i32, new: Option<f64>) -> Found {\n    Some(match field {\n" + "".join(arm("world", n, src.split(":")[-1], "g." + src.split(":")[0] if ":" in src else "g.main", lambda f: f"main::{f}(g)") for n, _, src in a) + "        _ => return None,\n    })\n}\n")
out.append("pub fn world_list(g: &Game, list: i32, i: i32, new: Option<f64>) -> Found {\n    Some(match list {\n" + "".join(part("world_list", n, src, "g.main") for n, _, src in l) + IMMUNITY + "        _ => return None,\n    })\n}\n")
open(f"{R}/crates/trs_game/src/mods/fields.rs", "w").write("".join(out))
