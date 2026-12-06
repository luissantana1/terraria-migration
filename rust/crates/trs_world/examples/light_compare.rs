//! The lighting check (plans/68-lighting.md, 6c): lights the same areas as vanilla's engine did under `WORLD_LIGHT_DUMP`
//! (csharp/server/PortDiag/WorldLightDump.cs), with the same frames, seeds and scene inputs, and compares every cell.
//! Read-only.
//! `cargo run --release -p trs_world --example light_compare -- World.wld light.bin`
//! `LIGHT_SEEDS` and `LIGHT_TILE_COLOR` as given to the dump (defaults 1,2,3 and 255,255,255).

use trs_world::draw::DrawEnv;
use trs_world::frame::Framer;
use trs_world::light::{Engine, LightEnv, Rect};
use trs_world::rng::UnifiedRandom;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut world = trs_world::wld::load(std::path::Path::new(&args[1])).unwrap_or_else(|e| panic!("{e}"));
    let dump = std::fs::read(&args[2]).unwrap();
    Framer::new(&mut world, UnifiedRandom::new(12345)).frame_all();
    let env = DrawEnv::default();
    let list = |name: &str, d: &str| -> Vec<u64> {
        std::env::var(name).unwrap_or_else(|_| d.to_string()).split(',').map(|v| v.parse().unwrap()).collect()
    };
    let seeds = list("LIGHT_SEEDS", "1,2,3");
    let tc = list("LIGHT_TILE_COLOR", "255,255,255");
    let mut le = LightEnv::default();
    le.tile_color = [tc[0] as u8, tc[1] as u8, tc[2] as u8];
    let mut p = 0usize;
    let i32_at = |p: &mut usize| {
        let v = i32::from_le_bytes(dump[*p..*p + 4].try_into().unwrap());
        *p += 4;
        v
    };
    let count = i32_at(&mut p);
    let mut all_ok = true;
    for n in 0..count {
        let (x, y, w, h) = (i32_at(&mut p), i32_at(&mut p), i32_at(&mut p), i32_at(&mut p));
        // The dump holds the inflated area; the engine inflates the screen area it is given.
        let screen = Rect { x: x + 28, y: y + 28, w: w - 56, h: h - 56 };
        let mut e = Engine::new(seeds[0], seeds[1], seeds[2]);
        let t = std::time::Instant::now();
        e.scan(&world, &env, &le, screen);
        e.blur_and_present(&le);
        let took = t.elapsed();
        assert_eq!(e.active_area, Rect { x, y, w, h }, "area {n}");
        let (mut max_diff, mut over, mut mask_bad, mut lit) = (0f32, 0usize, 0usize, 0usize);
        let mut first = Vec::new();
        for cx in 0..w as usize {
            for cy in 0..h as usize {
                let f = |p: &mut usize| {
                    let v = f32::from_le_bytes(dump[*p..*p + 4].try_into().unwrap());
                    *p += 4;
                    v
                };
                let v = [f(&mut p), f(&mut p), f(&mut p)];
                let m = dump[p];
                p += 1;
                let ours = e.active.get(cx, cy);
                let our_mask = e.active.mask[e.active.index(cx, cy)] as u8;
                if v.iter().any(|&c| c > 0.0) {
                    lit += 1;
                }
                let d = (0..3).map(|k| (ours[k] - v[k]).abs()).fold(0.0, f32::max);
                max_diff = max_diff.max(d);
                if d > 1e-5 {
                    over += 1;
                    if first.len() < 6 {
                        let (tx, ty) = (x + cx as i32, y + cy as i32);
                        let t = world.tile(tx, ty);
                        first.push(format!(
                            "({tx},{ty}) type {} wall {} vanilla {v:?} port {ours:?}",
                            if t.active() { t.tile_type as i32 } else { -1 },
                            t.wall
                        ));
                    }
                }
                if m != our_mask {
                    mask_bad += 1;
                }
            }
        }
        println!(
            "area {n} ({x},{y} {w}x{h}): {} cells, {lit} lit; {over} differ by more than 1e-5 (largest {max_diff:e}); {mask_bad} masks differ; port took {took:?}",
            w * h
        );
        for f in &first {
            println!("  {f}");
        }
        all_ok &= over == 0 && mask_bad == 0;
    }
    println!("RESULT: {}", if all_ok { "PASS" } else { "FAIL" });
}
