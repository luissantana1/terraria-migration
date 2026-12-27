//! Plan 69 (7c part 5 step 2): the port's NPC draw and frame selection for every type the all-types sweep dumped.
//!
//! `cargo run --release -p trs_present --example npc_sweep_check -- <sweep run log>`: reads the probe's `NPC_SWEEP_ALL`
//! output (`[draw-state] npc <type><f0|fm|fl>` lines and `[frame-seq] npc <type> t=..` lines, the same formats as the
//! batch's lines; see `tools/npc-sweep-compare.py`). For each draw state it runs [`npc_draw::generic_draw`] (or the
//! Deerclops and Faeling draws) and prints the sprites as JSON lines in the `DRAW_RECORD` shape under a `{"mark":"npc <label>"}`
//! line. For each frame tick it runs [`npc_frame::advance_fx`] (one state per type, seeded from the first tick's
//! `spriteDirection`) and prints `{"frame":T,"t":tk,"index":..,"dir":..,"counter":..,"handled":..,"dust":..,"gore":..,"emote":..}`.
//! Compared by the Python tool, not here. The parsing copies `npc_draw_check`, which stays as it is.

use std::io::BufRead;
use std::collections::HashMap;

use terraria_rs::sim::snapshot::{trail_of, TrailPoint, TrailRow};
use trs_present::npc_draw::{type_offsets, OffsetInput, deerclops_draw, faeling_draw, generic_draw, ghoul_glow_draw, glow_mask_of, mask_glow_draw, npc_add_height, DeerclopsState, FaelingState, NpcDraw};
use trs_present::npc_frame::{advance_fx, FrameEffects, FrameExtra, FrameInput, FrameState};
use trs_render::TextureId;
use trs_world::rng::UnifiedRandom;

thread_local! {
    /// Other named sheets (the bosses' draws): ids 7_000_000 + index, in the order first asked for.
    static OTHER: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The id of an other named sheet (see [`OTHER`]).
fn other_id(name: &str) -> TextureId {
    OTHER.with(|o| {
        let mut o = o.borrow_mut();
        let i = o.iter().position(|x| x == name).unwrap_or_else(|| {
            o.push(name.to_string());
            o.len() - 1
        });
        TextureId(7_000_000 + i as u32)
    })
}

/// The named sheets of `post_glow_name`, as ids 3_000_000 + index.
const POST_GLOW: [&str; 12] = ["Images/Dest1", "Images/Dest2", "Images/Dest3", "Images/Eye_Laser", "Images/Probe", "Images/Wraith_Eyes", "Images/Reaper_Eyes", "Images/Firefly", "Images/LightningBug", "Images/Chaos", "Images/Bone_Laser", "Images/Bone_Eyes"];

fn pair<T: std::str::FromStr>(s: &str) -> (T, T) {
    let (a, b) = s.split_once(',').expect("pair");
    (a.parse().ok().expect("a"), b.parse().ok().expect("b"))
}

fn quad(s: &str) -> [i32; 4] {
    let v: Vec<i32> = s.split(',').map(|x| x.parse().expect("int")).collect();
    [v[0], v[1], v[2], v[3]]
}

fn kvs(tokens: std::str::SplitWhitespace) -> HashMap<String, String> {
    let mut kv = HashMap::new();
    for t in tokens {
        if let Some((k, v)) = t.split_once('=') {
            kv.insert(k.to_string(), v.to_string());
        }
    }
    kv
}

/// The probe's world line (`[sweep] world ...`, printed after the types and read first).
#[derive(Clone, Copy, Default)]
struct ProbeWorld {
    mech_queen_up: bool,
    good_world: bool,
    /// `Main.mouseTextColor` as the probe sets it (vanilla's state at every draw: the probe runs no update).
    mouse_text_color: u8,
    /// `NPC.golemBoss` (-1: the probe spawns no Golem body).
    golem_boss: i32,
}

fn draw_state(label: &str, kv: &HashMap<String, String>, sizes: &HashMap<String, (i32, i32)>, world: &ProbeWorld) {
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
    let scale: f32 = kv["scale"].parse().unwrap();
    let wet = kv.get("wet").is_some_and(|v| v == "1");
    let add_height = npc_add_height(npc_type, scale, kv["townNPC"] == "1" && kv["ai0"].parse::<f32>().unwrap() == 5.0, kv["townSlime"] == "1");
    // The probe sets `direction = spriteDirection`; `ai[2]`, `ai[3]` and `localAI[]` are the row's (0 in the first four states).
    let f = |k: &str| kv.get(k).map_or(0.0f32, |v| v.parse().unwrap());
    let offsets = type_offsets(
        &OffsetInput { npc_type, ai2: f("ai2"), ai3: f("ai3"), local_ai0: f("localAI0"), frame_y: quad(&kv["frame"])[1], direction: kv["dir"].parse().unwrap(), wet },
        add_height,
        scale,
    );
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
        num45: offsets[0],
        num46: offsets[1],
        num47: offsets[2],
        screen: [sx, sy],
        ai0: kv["ai0"].parse().unwrap(),
        ai1: kv["ai1"].parse().unwrap(),
        ai3: f("ai3"),
        visual_time: kv["tfve"].parse().unwrap(),
        wet,
        ai2: f("ai2"),
        local_ai: [f("localAI0"), f("localAI1"), f("localAI2"), f("localAI3")],
        velocity: [0.0, 0.0],
        global_time: kv["gt"].parse().unwrap(),
    };
    let mut out = Vec::new();
    if npc_type == 677 {
        let frame_y: i32 = kv["frame"].split(',').nth(1).unwrap().parse().unwrap();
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
        let st = FaelingState { who_am_i, frame_index: frame_y, time: kv["tfve"].parse().unwrap(), trail };
        faeling_draw(&n, &st, TextureId(npc_type as u32), (tw, th), &mut out);
    } else if npc_type == 668 {
        let frame_y: i32 = kv["frame"].split(',').nth(1).unwrap().parse().unwrap();
        let st = DeerclopsState {
            frame_index: frame_y,
            ai0: kv["ai0"].parse().unwrap(),
            ai1: kv["ai1"].parse().unwrap(),
            local_ai3: kv["localAI3"].parse().unwrap(),
            global_time: kv["gt"].parse().unwrap(),
        };
        deerclops_draw(&n, &st, TextureId(npc_type as u32), (tw, th), TextureId(1_000_245), &mut out);
    } else if trs_present::npc_draw_echo::covers(npc_type) {
        // The named textures: `Images/Glow_N` as 1_000_000 + N, `Images/Extra_N` as 2_000_000 + N, sizes from the probe.
        let named = |name: &str| -> Option<(TextureId, (i32, i32))> {
            let size = *sizes.get(name)?;
            if let Some(g) = name.strip_prefix("Images/Glow_") {
                return Some((TextureId(1_000_000 + g.parse::<u32>().ok()?), size));
            }
            let e = name.strip_prefix("Images/Extra_")?;
            Some((TextureId(2_000_000 + e.parse::<u32>().ok()?), size))
        };
        let trail: Vec<[f32; 2]> = kv["oldpos"]
            .split(';')
            .map(|e| {
                let (x, y) = e.split_once(':').expect("trail entry");
                [x.parse().unwrap(), y.parse().unwrap()]
            })
            .collect();
        trs_present::npc_draw_echo::echo_draw(&n, TextureId(npc_type as u32), (tw, th), n.light, &trail, &named, &mut out);
    } else if npc_type == 402 {
        // 402's own draw (the body from the trail); the probe's trail carries no `oldRot` (0).
        let trail: Vec<[f32; 2]> = kv["oldpos"].split(';').map(|e| {
            let (x, y) = e.split_once(':').expect("trail entry");
            [x.parse().unwrap(), y.parse().unwrap()]
        }).collect();
        let named = |name: &str| -> Option<(TextureId, (i32, i32))> {
            let size = *sizes.get(name)?;
            if let Some(g) = name.strip_prefix("Images/Glow_") {
                return Some((TextureId(1_000_000 + g.parse::<u32>().ok()?), size));
            }
            if let Some(nn) = name.strip_prefix("Images/NPC_") {
                return Some((TextureId(4_000_000 + nn.parse::<u32>().ok()?), size));
            }
            let e = name.strip_prefix("Images/Extra_")?;
            Some((TextureId(2_000_000 + e.parse::<u32>().ok()?), size))
        };
        trs_present::npc_draw::worm_402(&n, TextureId(npc_type as u32), (tw, th), &trail, &[], &named, &mut out);
    } else if npc_type == 416 || npc_type == 686 {
        // 416 on its host (the probe's `Main.npc[ai[0]]` is no active 415) and 686 from its top: their own draws.
        if npc_type == 416 {
            let glow = sizes.get("Images/Glow_156").map(|_| TextureId(1_000_156));
            trs_present::npc_draw::crystal_416(&n, TextureId(npc_type as u32), (tw, th), glow, None, &mut out);
        } else {
            trs_present::npc_draw::top_draw_686(&n, TextureId(npc_type as u32), (tw, th), &mut out);
        }
    } else if trs_present::npc_draw_boss::covers(npc_type) {
        // The bosses and singles with own draws: the probe's `Main.npc[i]` is a blank slot (position 0, size 0), its light the
        // stub's everywhere; the trail carries no `oldRot` (0).
        let trail: Vec<[f32; 2]> = kv["oldpos"].split(';').map(|e| {
            let (x, y) = e.split_once(':').expect("trail entry");
            [x.parse().unwrap(), y.parse().unwrap()]
        }).collect();
        let named = |name: &str| -> Option<(TextureId, (i32, i32))> { Some((other_id(name), *sizes.get(name)?)) };
        let light = n.light;
        let state = "0mlwabshk".find(label.chars().last().unwrap()).unwrap() as i32;
        let rand = std::cell::RefCell::new(UnifiedRandom::new(20261207 + npc_type * 8 + state));
        let ctx = trs_present::npc_draw_boss::BossCtx {
            trail: &trail,
            rots: &[],
            named: &named,
            light_at: &|_, _| light,
            npc: &|_| trs_present::npc_draw_boss::OtherNpc::default(),
            // The probe sets `direction = spriteDirection`; its NPCs are fresh from `SetDefaults` (`life == lifeMax`).
            direction: n.sprite_direction,
            life: (1, 1),
            // The probe's world is not in expert mode (440's colour in the record is 180's).
            expert: false,
            // Golem (246-249): the probe's `NPC.golemBoss`, `Main.mouseTextColor` and `getGoodWorld` (its world line); its
            // NPCs are fresh from `SetDefaults` and their draw runs no `FindFrame` (`frameCounter` 0 unless the line gives it).
            golem_boss: world.golem_boss,
            mouse_text_color: world.mouse_text_color,
            good_world: world.good_world,
            frame_counter: kv.get("frameCounter").map_or(0.0, |v| v.parse().unwrap()),
            // The probe seeds `Main.rand` with `20261207 + type * 8 + state` before each draw (the states `0mlwabshk` in order):
            // the face copies of 325/327 draw from the same stream.
            rand: &rand,
            // The probe's `Main.TileFrameSeed` for this draw state (696).
            tile_frame_seed: kv.get("tileFrameSeed").map_or(0, |v| v.parse().unwrap()),
            // 594: the probe's `Main.npc[(int)ai[3]]` is no active type 1 at `ai[0] == -999` (no slave slime).
            slave: None,
            // 548's squash (plan 69, L4 part 2): the probe's `dontTakeDamageFromHostiles` (the draw-state line; 0 on every other state).
            dont_take_damage_from_hostiles: kv.get("dontTakeDamageFromHostiles").is_some_and(|v| *v == "1"),
            // The lunar pillars' shield state (plan 69, L4 part 4): the probe's `NPC.ShieldStrengthTower*` statics and
            // `ShieldStrengthTowerMax` on the draw-state line (0 when a line has none: the logs before the part 4 probe).
            pillar_shields: trs_present::npc_draw_boss::PillarShields {
                solar: kv.get("shieldSolar").map_or(0, |v| v.parse().unwrap()),
                vortex: kv.get("shieldVortex").map_or(0, |v| v.parse().unwrap()),
                nebula: kv.get("shieldNebula").map_or(0, |v| v.parse().unwrap()),
                stardust: kv.get("shieldStardust").map_or(0, |v| v.parse().unwrap()),
                max: kv.get("shieldMax").map_or(0, |v| v.parse().unwrap()),
            },
            // The probe's world is in the day (`Main.dayTime`): the Empress is enraged.
            empress_enraged: true,
        };
        trs_present::npc_draw_boss::boss_draw(&n, TextureId(npc_type as u32), (tw, th), &ctx, &mut out);
        // 549's elder eye (`DrawElderEye`) draws on `Main.spriteBatch`, which the probe's record does not capture (it records the
        // draws on `DrawNPCDirect`'s `mySpriteBatch`): not compared.
        if npc_type == 549 {
            let eye = other_id("Images/Extra_78");
            out.retain(|s| s.texture != eye);
        }
    } else if npc_type == 384 {
        // 384 draws nothing of its own in vanilla (its sheet is drawn by the 383 it is linked to).
    } else {
        let trail: Vec<[f32; 2]> = kv["oldpos"]
            .split(';')
            .map(|e| {
                let (x, y) = e.split_once(':').expect("trail entry");
                [x.parse().unwrap(), y.parse().unwrap()]
            })
            .collect();
        // The held item of the slimes (`SlimeCanContainItems`, `ai[1] > 0`), before the body; the item sheet's size comes from
        // the vanilla record (`Images/Item_N`). The probe sets `direction = spriteDirection`; no animated item is swept.
        if matches!(npc_type, 1 | 59 | 147 | 184 | 537) && n.ai1 > 0.0 {
            let item = n.ai1 as i32;
            if let Some(&size) = sizes.get(&format!("Images/Item_{item}")) {
                let frame = trs_present::npc_draw::item_draw_frame(item, size, 0);
                trs_present::npc_draw::slime_item_draw(&n, (tw, th), TextureId(5_000_000 + item as u32), frame, n.sprite_direction, n.light, 0.0, &mut out);
            }
        }
        // The named sheets: `Images/Glow_N` as 1_000_000 + N, `Images/Extra_N` as 2_000_000 + N, `Images/NPC_N` as 4_000_000 + N.
        let named = |name: &str| -> Option<(TextureId, (i32, i32))> {
            let size = *sizes.get(name)?;
            if let Some(g) = name.strip_prefix("Images/Glow_") {
                return Some((TextureId(1_000_000 + g.parse::<u32>().ok()?), size));
            }
            if let Some(nn) = name.strip_prefix("Images/NPC_") {
                return Some((TextureId(4_000_000 + nn.parse::<u32>().ok()?), size));
            }
            if name.starts_with("Images/Projectile_") {
                return Some((other_id(name), size));
            }
            let e = name.strip_prefix("Images/Extra_")?;
            Some((TextureId(2_000_000 + e.parse::<u32>().ok()?), size))
        };
        // The town variants (`tnvi`, `alt`: 0 in the probe's states): the Mechanic's wrench, before the body.
        let (variant, alt) = (kv.get("tnvi").map_or(0, |v| v.parse().unwrap()), kv.get("alt").map_or(0, |v| v.parse().unwrap()));
        trs_present::npc_draw_boss::mechanic_wrench_draw(&n, variant, &named, &mut out);
        // The Prime arms' bones, first: the probe's `Main.npc[ai[1]]` is a blank slot (position 0, size 0) and its light the stub's.
        if (128..=131).contains(&npc_type) {
            if let (Some(&bone), Some(sheet)) = (sizes.get("Images/Arm_Bone"), sizes.get("Images/Arm_Bone_2").map(|_| TextureId(6_000_002))) {
                let arm = trs_present::npc_draw::prime_arm(n.position, n.width, n.ai0, [0.0, 0.0], (0, 0));
                let light = n.light;
                trs_present::npc_draw::prime_arm_draw(&n, &arm, sheet, bone, &|_, _| light, &mut out);
            }
        }
        trs_present::npc_draw::afterimage_draw(&n, TextureId(npc_type as u32), (tw, th), n.light, &trail, &mut out);
        // The probe's trail carries no `oldRot` (0 in its states).
        trs_present::npc_draw::pre_trail_draw(&n, (tw, th), &trail, &[], &named, &mut out);
        trs_present::npc_draw::solar_flare_trail(&n, TextureId(npc_type as u32), (tw, th), &trail, &mut out);
        generic_draw(&n, TextureId(npc_type as u32), (tw, th), &mut out);
        // 516's own sheet after the body, then four copies along the velocity (Main.cs 26615-26624).
        if npc_type == 516 {
            mask_glow_draw(&n, TextureId(npc_type as u32), (tw, th), trs_present::npc_draw::GlowColor::Full, &mut out);
        }
        trs_present::npc_draw_boss::town_glow_draw(&n, (tw, th), variant, alt, &named, &mut out);
        // 120's trail is the `Chaos` sheet; 137 and 138 draw their own.
        let trail_sheet = if npc_type == 120 { TextureId(3_000_009) } else { TextureId(npc_type as u32) };
        trs_present::npc_draw::post_trail_draw(&n, trail_sheet, (tw, th), &trail, &mut out);
        if (525..=527).contains(&npc_type) {
            ghoul_glow_draw(&n, TextureId(1_000_169 + (npc_type - 525) as u32), (tw, th), &mut out);
        }
        if let Some(name) = trs_present::npc_draw::post_glow_name(npc_type, n.light) {
            let id = 3_000_000 + POST_GLOW.iter().position(|x| *x == name).unwrap() as u32;
            trs_present::npc_draw::post_glow_draw(&n, TextureId(id), (tw, th), &mut out);
        }
        // The Martian arms and the officer's glow; the probe has no linked 384 (`Main.npc[ai[2] - 1]`), so no shield.
        trs_present::npc_draw::martian_draw(&n, (tw, th), &named, false, &mut out);
        if let Some((g, rule)) = glow_mask_of(npc_type) {
            mask_glow_draw(&n, TextureId(1_000_000 + g as u32), (tw, th), rule, &mut out);
        }
        if npc_type == 425 {
            if let Some((sheet, size)) = named("Images/Extra_98") {
                trs_present::npc_draw::sparkle_425(&n, (tw, th), sheet, size, &mut out);
            }
        }
    }
    println!("{{\"mark\":\"npc {label}\"}}");
    for (seq, s) in out.iter().enumerate() {
        let c: Vec<i32> = s.color.iter().map(|v| (v * 255.0).round() as i32).collect();
        println!(
            "{{\"seq\":{},\"tex_type\":\"{}\",\"src\":[{},{},{},{}],\"dst\":[{},{}],\"rot\":{},\"origin\":[{},{}],\"scale\":{},\"color\":[{},{},{},{}],\"fx\":{},\"blend\":\"{}\",\"shader\":0}}",
            seq + 1,
            if (7_000_000..8_000_000).contains(&s.texture.0) {
                OTHER.with(|o| o.borrow()[(s.texture.0 - 7_000_000) as usize].clone())
            } else if s.texture == TextureId(1_000_245) {
                "Images/Extra_245".to_string()
            } else if (3_000_000..3_000_012).contains(&s.texture.0) {
                POST_GLOW[(s.texture.0 - 3_000_000) as usize].to_string()
            } else if s.texture == TextureId(6_000_002) {
                "Images/Arm_Bone_2".to_string()
            } else if (5_000_000..=5_009_999).contains(&s.texture.0) {
                format!("Images/Item_{}", s.texture.0 - 5_000_000)
            } else if (4_000_000..=4_000_999).contains(&s.texture.0) {
                format!("Images/NPC_{}", s.texture.0 - 4_000_000)
            } else if (2_000_000..=2_000_999).contains(&s.texture.0) {
                format!("Images/Extra_{}", s.texture.0 - 2_000_000)
            } else if (1_000_000..=1_000_999).contains(&s.texture.0) {
                format!("Images/Glow_{}", s.texture.0 - 1_000_000)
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
            s.dst[2] / s.src[2],
            c[0],
            c[1],
            c[2],
            c[3],
            if s.flip_x { 1 } else { 0 },
            match s.blend {
                trs_render::Blend::Alpha => "alpha",
                trs_render::Blend::Additive => "additive",
                trs_render::Blend::ReverseSubtract => "reverse_subtract",
            }
        );
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: npc_sweep_check <sweep run log> [<vanilla draw record>]");
    let file = std::fs::File::open(&path).expect("open log");
    let mut frames: HashMap<i32, (FrameState, UnifiedRandom)> = HashMap::new();
    let mut sizes: HashMap<String, (i32, i32)> = HashMap::new();
    // The probe's world flags (`[sweep] world getGoodWorld=.. mechQueenUp=.. wind=.. mouseTextColor=.. golemBoss=..`, printed
    // after the types).
    let mut world = ProbeWorld { golem_boss: -1, ..Default::default() };
    for line in std::io::BufReader::new(std::fs::File::open(&path).expect("open log")).lines().map_while(Result::ok) {
        if let Some(rest) = line.strip_prefix("[sweep] world ") {
            let kv = kvs(rest.split_whitespace());
            world.mech_queen_up = kv.get("mechQueenUp").is_some_and(|v| v == "1");
            world.good_world = kv.get("getGoodWorld").is_some_and(|v| v == "1");
            world.mouse_text_color = kv.get("mouseTextColor").map_or(0, |v| v.parse().unwrap());
            world.golem_boss = kv.get("golemBoss").map_or(-1, |v| v.parse().unwrap());
        }
    }
    let mech_queen_up = world.mech_queen_up;
    // The sheets the probe's `[tex-size]` lines do not list (the items, the arm bones): from the vanilla record's `tex_size`, when
    // given. The `[tex-size]` lines (read below) take precedence.
    if let Some(record) = std::env::args().nth(2) {
        let file = std::fs::File::open(&record).expect("open record");
        for line in std::io::BufReader::new(file).lines().map_while(Result::ok) {
            let Some(at) = line.find("\"tex\":\"Images/") else { continue };
            let rest = &line[at + 7..];
            let name = &rest[..rest.find('"').unwrap()];
            let Some(ts) = line.find("\"tex_size\":[") else { continue };
            let nums = &line[ts + 12..];
            let nums = &nums[..nums.find(']').unwrap()];
            let (w, h) = nums.split_once(',').unwrap();
            sizes.entry(name.to_string()).or_insert((w.parse().unwrap(), h.parse().unwrap()));
        }
    }
    for line in std::io::BufReader::new(file).lines().map_while(Result::ok) {
        if let Some(rest) = line.strip_prefix("[tex-size] ") {
            // `[tex-size] Images/Extra_89 WxH`: the sizes of the extra and glow sheets (the echo draws read them).
            let mut it = rest.split_whitespace();
            let (name, wh) = (it.next().unwrap(), it.next().unwrap());
            let (w, h) = wh.split_once('x').unwrap();
            sizes.insert(name.to_string(), (w.parse().unwrap(), h.parse().unwrap()));
        } else if let Some(rest) = line.strip_prefix("[draw-state] npc ") {
            let mut tokens = rest.split_whitespace();
            let label = tokens.next().unwrap().to_string();
            let kv = kvs(tokens);
            draw_state(&label, &kv, &sizes, &world);
        } else if let Some(rest) = line.strip_prefix("[frame-seq] npc ") {
            // `<type> t=<tick> ...` (the sweep's frame lines carry no `scen=`).
            let mut tokens = rest.split_whitespace();
            let npc_type: i32 = tokens.next().unwrap().parse().unwrap();
            let kv = kvs(tokens);
            let tk: i32 = kv["t"].parse().unwrap();
            let vx: f32 = kv["vx"].parse().unwrap();
            let vy: f32 = kv["vy"].parse().unwrap();
            let entry = frames.entry(npc_type).or_insert_with(|| {
                let st = FrameState { sprite_direction: kv["pre"].parse().unwrap(), ..Default::default() };
                (st, UnifiedRandom::new(20261207))
            });
            // The probe seeds `Main.rand` with `20261207 + type` before every `FindFrame` call: the port's frame draws from the
            // same stream (the blocks that pick frames with `Main.rand`, plan 69 7c part 5 snapshot data).
            entry.1 = UnifiedRandom::new(20261207 + npc_type);
            let g = |k: &str| kv.get(k).map_or(0.0f32, |v| v.parse().unwrap());
            // `pa0`..`pa3`: `localAI[]` on entry to the call (the snapshot's `local_ai_pre`); `life`, `lifeMax`, `wind` as the
            // probe's NPC and world hold them.
            let extra = FrameExtra {
                local_ai_pre: [g("pa0"), g("pa1"), g("pa2"), g("pa3")],
                life: kv.get("life").map_or(0, |v| v.parse().unwrap()),
                life_max: kv.get("lifeMax").map_or(0, |v| v.parse().unwrap()),
                wind: g("wind"),
                mech_queen_up,
                no_gravity: kv.get("ng").is_some_and(|v| v == "1"),
            };
            let input = FrameInput {
                npc_type,
                ai_action: kv["ai"].parse().unwrap(),
                velocity: [vx, vy],
                direction: kv["dirIn"].parse().unwrap(),
                ai2: kv["ai2"].parse().unwrap(),
                ai0: kv["ai0"].parse().unwrap(),
                ai1: kv.get("ai1").map_or(0.0, |v| v.parse().unwrap()),
                texture_loaded: true,
                talk: Default::default(),
                host: None,
                ai3: kv.get("ai3").map_or(0.0, |v| v.parse().unwrap()),
                local_ai0: kv.get("lai0").map_or(0.0, |v| v.parse().unwrap()),
                local_ai2: kv.get("lai2").map_or(0.0, |v| v.parse().unwrap()),
                local_ai3: kv.get("lai3").map_or(0.0, |v| v.parse().unwrap()),
                wet: kv.get("wet").is_some_and(|v| v == "1"),
                extra,
            };
            let mut fx = FrameEffects::default();
            let handled = advance_fx(&input, &mut entry.0, &mut entry.1, &mut fx);
            let st = entry.0;
            println!(
                "{{\"frame\":{npc_type},\"t\":{tk},\"index\":{},\"dir\":{},\"counter\":{},\"handled\":{},\"dust\":{},\"gore\":{},\"emote\":{}}}",
                st.frame,
                st.sprite_direction,
                st.frame_counter,
                handled,
                // The probe counts the dust kinds 139-142 and 216 only (not 23's kind 6).
                fx.dust + if fx.burst.is_some() { 8 } else { 0 },
                if fx.gore_type.is_some() { 1 } else { 0 },
                // Bubbles: one for `emote`, one for `pick_bubble`, two for the `pair` of 16.
                (fx.emote.is_some() as u32) + (fx.pick_bubble.is_some() as u32) + if fx.pair.is_some() { 2 } else { 0 },
            );
        }
    }
}
