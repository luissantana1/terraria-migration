//! Calls single translated methods with made-up arguments, the native half of csharp/worldgen/Probe.cs: the same rules, line by line. One pass
//! "probe N NAME" per line of generated/calls.txt; its trace must equal the one the original game wrote (`worldgen_check` compares them).

use crate::generated::calls::{call, TABLE};
use crate::generated::statics::Gen;
use crate::rt::{NotPorted, Rand};
use crate::run::PassFn;
use crate::tile::TileRef;
use std::cell::{Cell, RefCell};
use std::fmt::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};

thread_local! {
    static INDEX: Cell<usize> = const { Cell::new(0) };
    static TRACE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The pass of that name, to be run next.
pub fn native(name: &str) -> Option<PassFn> {
    let mut words = name.strip_prefix("probe ")?.split(' ');
    let (i, method) = (words.next()?.parse::<usize>().ok()?, words.next()?);
    let line = TABLE.lines().nth(i)?;
    (line.split('\t').next() == Some(method)).then(|| {
        INDEX.set(i);
        probe as PassFn
    })
}

pub fn take_trace() -> String {
    TRACE.take()
}

fn solid(g: &Gen, t: TileRef) -> bool {
    t.s_tile_header.get() & 32 != 0 && g.main.tile_solid.get().at(t.type_.get() as usize).get()
}

fn probe(g: &Gen) {
    let index = INDEX.get();
    let mut line = TABLE.lines().nth(index).unwrap().split('\t');
    let method = line.next().unwrap();
    let params: Vec<(&str, &str)> = line.map(|p| p.split_once(':').unwrap()).collect();
    let r = Rand::new(index as i32 + 1);
    let (width, height) = (g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
    let place = method.starts_with("Place");
    let calls = if matches!(method, "TileFrame" | "SquareTileFrame" | "KillTile" | "PlaceTile" | "PlaceObject") { 3000 } else { 200 };
    let mut trace = String::new();
    for n in 0..calls {
        let (mut x, mut y) = (r.next_i32_i32(60, width - 60), r.next_i32_i32(60, height - 60));
        let mut mode = r.next_i32(4);
        if !place && r.next_i32(2) == 0 {
            mode = 3;
        }
        if mode == 1 {
            while y < height - 60 && !solid(g, g.grid.at(x, y + 1)) {
                y += 1;
            }
        }
        if mode == 2 {
            while y > 60 && !solid(g, g.grid.at(x, y - 1)) {
                y -= 1;
            }
        }
        if mode == 3 {
            let framed = |x, y| {
                let t = g.grid.at(x, y);
                t.s_tile_header.get() & 32 != 0 && g.main.tile_frame_important.get().at(t.type_.get() as usize).get()
            };
            for _ in 0..3000 {
                if framed(x, y) {
                    break;
                }
                y += 1;
                if y >= height - 60 {
                    y = 60;
                    x = if x + 1 < width - 60 { x + 1 } else { 60 };
                }
            }
        }
        if r.next_i32(2) == 0 {
            let (dx, dy) = (r.next_i32_i32(-2, 3), r.next_i32_i32(-2, 3));
            let t = g.grid.at(x + dx, y + dy);
            t.s_tile_header.set(t.s_tile_header.get() & !32);
        }
        let at = g.grid.at(x, y);
        let tile = at.type_.get() as i32;
        // A tile set over a part of a larger object keeps that part's frame, and some checks then call each other without end.
        if place && g.main.tile_frame_important.get().at(tile as usize).get() {
            at.s_tile_header.set(at.s_tile_header.get() & !32);
            at.frame_x.set(0);
            at.frame_y.set(0);
        }
        let ints: Vec<i32> = params.iter().map(|(name, ty)| argument(g, &r, name, ty, place, x, y, tile)).collect();
        let result = match catch_unwind(AssertUnwindSafe(|| call(g, index, &ints, x, y))) {
            Ok(v) => v.iter().map(i32::to_string).collect::<Vec<_>>().join(" "),
            Err(e) => e.downcast_ref::<NotPorted>().map_or("exception".into(), |e| format!("not ported: {}", e.0)),
        };
        let list = ints.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
        writeln!(trace, "{n} {x},{y} ({list}) = {result} rand {} area {:08X}", g.rand.next(), area(g, x, y, width, height)).unwrap();
        // Vanilla did something here that the generator has no part for: from now on the two worlds are not the same.
        if result.starts_with("not ported") {
            break;
        }
    }
    TRACE.set(trace);
}

#[allow(clippy::too_many_arguments)]
fn argument(g: &Gen, r: &Rand, name: &str, ty: &str, place: bool, x: i32, y: i32, tile: i32) -> i32 {
    if ty.ends_with('&') || matches!(ty, "Tile" | "Point" | "TileColorCache") {
        return 0;
    }
    if ty == "Boolean" {
        return r.next_i32(2);
    }
    match name {
        "i" | "x" | "X" | "X2" | "sx" | "startX" | "spawnX" => x,
        "j" | "y" | "Y" | "Y2" | "sy" | "superY" | "startY" | "spawnY" => y,
        "endX" => x + r.next_i32(6),
        "endY" => y + r.next_i32(6),
        "type" | "Type" | "targetType" if place || name == "targetType" => r.next_i32(g.main.tile_frame_important.get().len()),
        "type" | "Type" => tile,
        "wallType" => r.next_i32(g.main.wall_dungeon.get().len()),
        "direction" => r.next_i32_i32(-1, 2),
        "slope" | "w" | "h" => r.next_i32(5),
        "plr" | "random" | "ignoreType" => -1,
        "alternate" => r.next_i32(3),
        "mode" => r.next_i32(6),
        "anchor" => r.next_i32(256),
        "context" => r.next_i32(4),
        "grass" => 2,
        "dirt" => 0,
        "frameXinc" | "frameYinc" => 18,
        "pileStyle" => r.next_i32(60),
        "pileSize" => r.next_i32(2),
        "rangeToCheck" => 5,
        _ => r.next_i32(12),
    }
}

/// FNV over the 31 x 31 tiles around the place.
fn area(g: &Gen, x: i32, y: i32, width: i32, height: i32) -> u32 {
    let mut h = 2166136261u32;
    for i in (x - 15).max(0)..=(x + 15).min(width - 1) {
        for j in (y - 15).max(0)..=(y + 15).min(height - 1) {
            let t = g.grid.at(i, j).data();
            for v in [t.type_ as i32, t.wall as i32, t.header as i32, t.frame_x as i32, t.frame_y as i32, t.liquid as i32, t.b1 as i32, t.b2 as i32, t.b3 as i32] {
                h = (h ^ v as u32).wrapping_mul(16777619);
            }
        }
    }
    h
}
