//! The framing check (plans/67-world-layers.md, 5c): frames a world with the Rust port and compares every tile with
//! vanilla's own framing of the same world (`WORLD_FRAMES_DUMP`, csharp/server/PortDiag/WorldFramesDump.cs), same
//! seed, same order. Read-only.
//! `cargo run --release -p trs_world --example frame_compare -- World.wld frames.bin [seed]`

use std::collections::BTreeMap;

use trs_world::frame::Framer;
use trs_world::rng::UnifiedRandom;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let world_path = std::path::Path::new(&args[1]);
    let dump = std::fs::read(&args[2]).unwrap();
    let seed: i32 = args.get(3).map_or(12345, |s| s.parse().unwrap());
    let mut world = trs_world::wld::load(world_path).unwrap_or_else(|e| panic!("{e}"));
    let (w, h) = (i32::from_le_bytes(dump[0..4].try_into().unwrap()), i32::from_le_bytes(dump[4..8].try_into().unwrap()));
    assert_eq!((w as usize, h as usize), (world.width, world.height), "dump size");
    let t = std::time::Instant::now();
    Framer::new(&mut world, UnifiedRandom::new(seed)).frame_all();
    println!("framed {}x{} in {:?}", w, h, t.elapsed());

    let mut tiles = 0u64;
    let mut walls = 0u64;
    let (mut tile_bad, mut number_bad, mut wall_bad, mut type_bad) = (0u64, 0u64, 0u64, 0u64);
    let mut by_type: BTreeMap<u16, u64> = BTreeMap::new();
    let mut first: Vec<String> = Vec::new();
    for x in 0..w {
        for y in 0..h {
            let o = 8 + ((x * h + y) as usize) * 12;
            let r = &dump[o..o + 12];
            let fx = i16::from_le_bytes([r[0], r[1]]);
            let fy = i16::from_le_bytes([r[2], r[3]]);
            let (wfx, wfy, fnum, wfnum) = (r[4] as i32 * 36, r[5] as i32 * 36, r[6], r[7]);
            let ty = u16::from_le_bytes([r[8], r[9]]);
            let active = r[10] != 0;
            let t = world.tile(x, y);
            if t.active() != active || (active && t.tile_type != ty) {
                type_bad += 1;
                if first.len() < 12 {
                    first.push(format!("({x},{y}) type/active: vanilla {ty}/{active} port {}/{}", t.tile_type, t.active()));
                }
                continue;
            }
            if active {
                tiles += 1;
                if (t.frame_x, t.frame_y) != (fx, fy) {
                    tile_bad += 1;
                    *by_type.entry(ty).or_default() += 1;
                    if first.len() < 12 {
                        first.push(format!("({x},{y}) type {ty} frame: vanilla ({fx},{fy}) port ({},{})", t.frame_x, t.frame_y));
                    }
                } else if t.frame_number() != fnum {
                    number_bad += 1;
                }
            }
            if t.wall != 0 {
                walls += 1;
                if (t.wall_frame_x(), t.wall_frame_y(), t.wall_frame_number()) != (wfx, wfy, wfnum) {
                    wall_bad += 1;
                    if first.len() < 12 {
                        first.push(format!("({x},{y}) wall {} frame: vanilla ({wfx},{wfy}) #{wfnum} port ({},{}) #{}", t.wall, t.wall_frame_x(), t.wall_frame_y(), t.wall_frame_number()));
                    }
                }
            }
        }
    }
    println!("tiles {tiles}: {tile_bad} frames differ, {number_bad} only the stored variant differs");
    println!("walls {walls}: {wall_bad} differ");
    println!("type/active differences: {type_bad} (tiles vanilla's TileFrame broke or changed)");
    let mut worst: Vec<_> = by_type.into_iter().collect();
    worst.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    println!("frame differences by type: {:?}", &worst[..worst.len().min(15)]);
    for f in &first {
        println!("  {f}");
    }
}
