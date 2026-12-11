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
    // Plan 69, 7g6 s4: the recorded lights (LIGHT_LIGHTS=<LIGHT_RECORD tsv>, LIGHT_LIGHTS_TICK), as the dump's engine was given.
    let lights_path = std::env::var("LIGHT_LIGHTS").ok().filter(|v| !v.is_empty());
    let lights_tick: i64 = std::env::var("LIGHT_LIGHTS_TICK").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let read_lights = |tick: i64| -> Vec<(i32, i32, [f32; 3])> {
        let Some(path) = &lights_path else { return Vec::new() };
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                (f.len() >= 9 && f[0] == "L" && f[1].parse::<i64>().unwrap() == tick)
                    .then(|| (f[4].parse().unwrap(), f[5].parse().unwrap(), [f[6].parse().unwrap(), f[7].parse().unwrap(), f[8].parse().unwrap()]))
            })
            .collect()
    };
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
        if lights_path.is_some() {
            e.game_update_count = Some(1000);
            for (lx, ly, c) in read_lights(lights_tick) {
                e.add_light(lx, ly, c);
            }
        }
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
    // The frame sequences (`<dump>.seq`): the engine driven at each render rate, the update count moving at 60 a second.
    if let Ok(seq) = std::fs::read(format!("{}.seq", args[2])) {
        let ar: Vec<i32> = std::env::var("LIGHT_SEQ_AREA").unwrap().split(',').map(|v| v.parse().unwrap()).collect();
        let ticks: Vec<i64> = std::env::var("LIGHT_SEQ_TICKS").unwrap().split(',').map(|v| v.parse().unwrap()).collect();
        let per_tick: Vec<Vec<(i32, i32, [f32; 3])>> = ticks.iter().map(|&t| read_lights(t)).collect();
        let screen = Rect { x: ar[0], y: ar[1], w: ar[2], h: ar[3] };
        let mut p = 0usize;
        let rd_i = |p: &mut usize| {
            let v = i32::from_le_bytes(seq[*p..*p + 4].try_into().unwrap());
            *p += 4;
            v
        };
        let rd_f = |p: &mut usize| {
            let v = f32::from_le_bytes(seq[*p..*p + 4].try_into().unwrap());
            *p += 4;
            v
        };
        let cases = rd_i(&mut p);
        for _ in 0..cases {
            let (hz, frames) = (rd_i(&mut p), rd_i(&mut p));
            let (x, y, w, h) = (rd_i(&mut p), rd_i(&mut p), rd_i(&mut p), rd_i(&mut p));
            let mut e = Engine::new(seeds[0], seeds[1], seeds[2]);
            e.state = 2;
            let mut added = 0u32;
            let (mut blurs, mut over, mut maxd, mut lit_frames) = (0usize, 0usize, 0f32, 0usize);
            for f in 2..frames + 2 {
                let (count, blurred) = (rd_i(&mut p) as u32, rd_i(&mut p) != 0);
                // The port's count and update lights, as the client drives them.
                assert_eq!(count, (f as i64 * 60 / hz as i64) as u32 + 1, "update count at frame {f}");
                while added < count {
                    added += 1;
                    for &(lx, ly, c) in &per_tick[(added as usize - 1) % ticks.len()] {
                        e.add_light(lx, ly, c);
                    }
                }
                // LIGHT_SEQ_NEGATIVE=1: the engine without the update count (every blur drops its list), which must fail.
                e.game_update_count = if std::env::var("LIGHT_SEQ_NEGATIVE").is_ok() { None } else { Some(count) };
                e.frame(&world, &env, &le, screen);
                if blurred {
                    blurs += 1;
                    assert_eq!(e.active_area, Rect { x, y, w, h }, "sequence area");
                    let mut frame_lit = false;
                    for cx in 0..w as usize {
                        for cy in 0..h as usize {
                            let v = [rd_f(&mut p), rd_f(&mut p), rd_f(&mut p)];
                            let ours = e.active.get(cx, cy);
                            frame_lit |= v.iter().any(|&c| c > 0.0);
                            let d = (0..3).map(|k| (ours[k] - v[k]).abs()).fold(0.0, f32::max);
                            maxd = maxd.max(d);
                            if d > 1e-5 {
                                over += 1;
                            }
                        }
                    }
                    lit_frames += frame_lit as usize;
                }
            }
            println!("sequence {hz} Hz: {frames} frames, {blurs} blurs ({lit_frames} lit); {over} cells differ by more than 1e-5 (largest {maxd:e})");
            all_ok &= over == 0 && blurs > 0;
        }
    }
    println!("RESULT: {}", if all_ok { "PASS" } else { "FAIL" });
}
