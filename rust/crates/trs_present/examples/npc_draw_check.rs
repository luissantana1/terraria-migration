//! Plan 69 (7c part 3 step 3a): the port's generic NPC draw for the states the draw probe dumped.
//!
//! `cargo run --release -p trs_present --example npc_draw_check -- <probe run log>`: reads the probe's `[draw-state]`
//! lines (the NPC state each draw read, under the no-lights stub), runs [`npc_draw::generic_draw`] on each, and prints
//! the draws as JSON lines in the same shape as `DRAW_RECORD` (a `{"mark":...}` line, then one line per draw), so
//! `tools/npc-draw-compare.py` can compare them field by field. Cases the generic path does not cover (668 and 677 have
//! their own draw functions) print a `{"skip":...}` line instead.

use std::io::BufRead;

use trs_present::npc_draw::{
    deerclops_draw, faeling_draw, generic_draw, npc_add_height, DeerclopsState, FaelingState, NpcDraw,
};
use terraria_rs::sim::snapshot::{trail_of, TrailPoint, TrailRow};
use trs_render::TextureId;

fn pair<T: std::str::FromStr>(s: &str) -> (T, T) {
    let (a, b) = s.split_once(',').expect("pair");
    (a.parse().ok().expect("a"), b.parse().ok().expect("b"))
}

fn quad(s: &str) -> [i32; 4] {
    let v: Vec<i32> = s.split(',').map(|x| x.parse().expect("int")).collect();
    [v[0], v[1], v[2], v[3]]
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: npc_draw_check <probe run log>");
    let file = std::fs::File::open(&path).expect("open log");
    for line in std::io::BufReader::new(file).lines().map_while(Result::ok) {
        let Some(rest) = line.strip_prefix("[draw-state] npc ") else {
            continue;
        };
        let mut tokens = rest.split(' ');
        // The label: the type, or the type and a suffix for a second fixture of the same type (`668h`).
        let case: String = tokens.next().unwrap().to_string();
        let mut kv = std::collections::HashMap::new();
        for t in tokens {
            if let Some((k, v)) = t.split_once('=') {
                kv.insert(k.to_string(), v.to_string());
            }
        }
        let npc_type: i32 = kv["type"].parse().unwrap();
        let (px, py): (f32, f32) = pair(&kv["pos"]);
        let (sx, sy): (f32, f32) = pair(&kv["screen"]);
        let (w, h): (i32, i32) = pair(&kv["size"]);
        let (tw, th): (i32, i32) = pair(&kv["tex"].replace('x', ","));
        let (lr, lg, lb, la): (i32, i32, i32, i32) = {
            let v: Vec<i32> = kv["light"].split(',').map(|x| x.parse().unwrap()).collect();
            (v[0], v[1], v[2], v[3])
        };
        let color: Vec<u8> = kv["color"].split(',').map(|x| x.parse().unwrap()).collect();
        let n = NpcDraw {
            dummy: false,
            npc_type,
            position: [px, py],
            width: w,
            height: h,
            scale: kv["scale"].parse().unwrap(),
            rotation: kv["rot"].parse().unwrap(),
            sprite_direction: kv["dir"].parse().unwrap(),
            gfx_offset_y: kv["gfxOffY"].parse().unwrap(),
            alpha: kv["alpha"].parse().unwrap(),
            color: [color[0], color[1], color[2], color[3]],
            frame: quad(&kv["frame"]),
            light: [lr as u8, lg as u8, lb as u8, la as u8],
            shimmer: kv["shimmer"].parse().unwrap(),
            num45: 0.0,
            num46: 0.0,
            // The town inputs of NPCAddHeight's tail: townNPC && ai[0] == 5, and IsTownSlime (the probe dumps both).
            num47: npc_add_height(
                npc_type,
                kv["scale"].parse().unwrap(),
                kv["townNPC"] == "1" && kv["ai0"].parse::<f32>().unwrap() == 5.0,
                kv["townSlime"] == "1",
            ),
            screen: [sx, sy],
            ai0: kv["ai0"].parse().unwrap(),
            ai1: kv["ai1"].parse().unwrap(),
            ai3: 0.0,
            visual_time: kv["tfve"].parse().unwrap(),
            wet: false,
            ai2: 0.0,
            local_ai: [0.0; 4],
            velocity: [0.0; 2],
            global_time: 0.0,
        };
        let mut out = Vec::new();
        if npc_type == 677 {
            // Faeling (plan 69, 7c part 3 step 6): its own draw. The frame index is `frame.Y` (the cell row), the trail is
            // `oldPos` ("x:y;..."), and the time is `Main.timeForVisualEffects`.
            let frame_y: i32 = kv["frame"].split(',').nth(1).unwrap().parse().unwrap();
            // The trail comes from the snapshot's trail side table (version 4): the probe's `oldPos` is packed as the
            // table's rows and points, and the draw reads it back by slot with `snapshot::trail_of`.
            let who_am_i: i32 = kv["whoAmI"].parse().unwrap();
            let points: Vec<TrailPoint> = kv["oldpos"]
                .split(';')
                .map(|e| {
                    let (x, y) = e.split_once(':').expect("trail entry");
                    TrailPoint { x: x.parse().unwrap(), y: y.parse().unwrap(), rot: 0.0, dir: 0 }
                })
                .collect();
            let rows = [TrailRow { kind: terraria_rs::sim::snapshot::SNAP_NPC, index: who_am_i, type_: 677, len: points.len() as i32 }];
            let trail: Vec<[f32; 2]> = trail_of(&rows, &points, who_am_i)
                .expect("Faeling has a trail row")
                .iter()
                .map(|p| [p.x, p.y])
                .collect();
            let st = FaelingState {
                who_am_i,
                frame_index: frame_y,
                time: kv["tfve"].parse().unwrap(),
                trail,
            };
            faeling_draw(&n, &st, TextureId(npc_type as u32), (tw, th), &mut out);
        } else if npc_type == 668 {
            // Deerclops (plan 69, 7c part 3 step 5): its own draw. The frame index is `frame.Y` (the probe's `frame=`
            // field, the second value), and the AI fields come from the probe's dump.
            let frame_y: i32 = kv["frame"].split(',').nth(1).unwrap().parse().unwrap();
            let st = DeerclopsState {
                frame_index: frame_y,
                ai0: kv["ai0"].parse().unwrap(),
                ai1: kv["ai1"].parse().unwrap(),
                local_ai3: kv["localAI3"].parse().unwrap(),
                global_time: kv["gt"].parse().unwrap(),
            };
            deerclops_draw(&n, &st, TextureId(npc_type as u32), (tw, th), TextureId(1_000_245), &mut out);
        } else {
            generic_draw(&n, TextureId(npc_type as u32), (tw, th), &mut out);
        }
        println!("{{\"mark\":\"npc {case}\"}}");
        for (seq, s) in out.iter().enumerate() {
            let c: Vec<i32> = s.color.iter().map(|v| (v * 255.0).round() as i32).collect();
            println!(
                "{{\"seq\":{},\"tex_type\":\"{}\",\"src\":[{},{},{},{}],\"dst\":[{},{}],\"rot\":{},\"origin\":[{},{}],\"scale\":{},\"color\":[{},{},{},{}],\"fx\":{}}}",
                seq + 1,
                // The sprite's asset: the NPC's own sheet, or the glow sheet of the Deerclops hit (`Extra_245`).
                if s.texture == TextureId(1_000_245) {
                    "Images/Extra_245".to_string()
                } else {
                    format!("Images/NPC_{npc_type}")
                },
                s.src[0],
                s.src[1],
                s.src[2],
                s.src[3],
                s.dst[0],
                s.dst[1],
                s.rot,
                s.origin[0],
                s.origin[1],
                // The sprite's own scale: its drawn width over the source width (Faeling's trail scales per sprite).
                s.dst[2] / s.src[2],
                c[0],
                c[1],
                c[2],
                c[3],
                if s.flip_x { 1 } else { 0 }
            );
        }
    }
}
