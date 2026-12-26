//! Plan 69 (7d1): the port's projectile draw for every state the projectile sweep dumped.
//!
//! `cargo run --release -p trs_present --example proj_sweep_check -- <sweep run log>`: reads the probe's `PROJ_SWEEP_ALL`
//! output (`[tex-size]` and `[draw-state] proj <type><s0|sm|sl|sa>` lines), runs [`proj_draw::draw`] on each state and prints,
//! per state, `{"mark":"proj <label>"}`, then `{"route":"generic"|"case"|"alpha_case","line":N}`, then the sprites in the
//! `DRAW_RECORD` field names (`tex`, `src`, `dst`, `rot`, `origin`, `scale` [sx, sy], `color`, `fx`). Compared by
//! `tools/proj-sweep-compare.py`, not here.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::BufRead;

use trs_present::proj_draw::{draw_env, ProjDraw, ProjEnv, ProjOwner, ProjTrailPoint, Route, Sheets};
use trs_render::TextureId;
use trs_world::rng::UnifiedRandom;

fn pair<T: std::str::FromStr>(s: &str) -> (T, T) {
    let (a, b) = s.split_once(',').expect("pair");
    (a.parse().ok().expect("a"), b.parse().ok().expect("b"))
}

fn rgba(s: &str) -> [u8; 4] {
    let v: Vec<u8> = s.split(',').map(|x| x.parse().expect("byte")).collect();
    [v[0], v[1], v[2], v[3]]
}

fn tex_name(id: TextureId, proj_type: i32, names: &RefCell<Vec<String>>) -> String {
    match id.0 {
        1_000_000..=1_999_999 => format!("Images/Glow_{}", id.0 - 1_000_000),
        2_000_000..=2_999_999 => format!("Images/Extra_{}", id.0 - 2_000_000),
        10_000_000.. => names.borrow()[(id.0 - 10_000_000) as usize].clone(),
        _ => format!("Images/Projectile_{proj_type}"),
    }
}

/// A sheet by asset name (`Glow_`, `Extra_`, `NPC_`, `Item_`, `Projectile_`, `Flame_`, `MagicPixel`, ...): the size from
/// the probe's `[tex-size]` lines, else from the game's own files (`trs_assets`; the probe does not print them). Each
/// name gets an id in `names` (10_000_000 + its index) so the output prints the name back.
fn sheet_of(sizes: &HashMap<String, (i32, i32)>, root: Option<&trs_assets::root::AssetRoot>, names: &RefCell<Vec<String>>, name: &str) -> Option<(TextureId, (i32, i32))> {
    let size = match sizes.get(name) {
        Some(&s) => s,
        None => {
            let bytes = root?.read(name).ok()?;
            let t = trs_assets::texture::Texture::from_xnb(&bytes).ok()?;
            (t.width as i32, t.height as i32)
        }
    };
    let mut n = names.borrow_mut();
    let i = match n.iter().position(|x| x == name) {
        Some(i) => i,
        None => {
            n.push(name.to_string());
            n.len() - 1
        }
    };
    Some((TextureId(10_000_000 + i as u32), size))
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: proj_sweep_check <sweep run log>");
    let mut sizes: HashMap<String, (i32, i32)> = HashMap::new();
    let root = trs_assets::root::AssetRoot::find().ok();
    let names: RefCell<Vec<String>> = RefCell::new(Vec::new());
    for line in std::io::BufReader::new(std::fs::File::open(&path).expect("open log")).lines().map_while(Result::ok) {
        if let Some(rest) = line.strip_prefix("[tex-size] ") {
            let mut it = rest.split_whitespace();
            let (name, wh) = (it.next().unwrap(), it.next().unwrap());
            let (w, h) = wh.split_once('x').unwrap();
            sizes.insert(name.to_string(), (w.parse().unwrap(), h.parse().unwrap()));
            continue;
        }
        let Some(rest) = line.strip_prefix("[draw-state] proj ") else { continue };
        let mut tokens = rest.split_whitespace();
        let label = tokens.next().unwrap().to_string();
        let kv: HashMap<&str, &str> = tokens.filter_map(|t| t.split_once('=')).collect();
        let f = |k: &str| -> f32 { kv[k].parse().unwrap() };
        let i = |k: &str| -> i32 { kv[k].parse().unwrap() };
        let proj_type = i("type");
        // plan 69, 7g3 g item 3: the owner's dye ids (the probe's cMinion, cGrapple, cPet, cLight) and the rule of
        // Main.GetProjectileDesiredShader for this type (minion and damage from SetDefaults, as the probe prints them).
        let owner_dyes = trs_present::proj_shader::OwnerDyes { c_minion: i("cMinion"), c_grapple: i("cGrapple"), c_pet: i("cPet"), c_light: i("cLight") };
        let (_, _, _, minion_flag, damage_flag) = trs_present::proj_shader::type_flags(proj_type);
        let shader = trs_present::proj_shader::desired_shader(proj_type, minion_flag, damage_flag, Some(owner_dyes));
        let (w, h): (i32, i32) = pair(kv["size"]);
        // The probe's trail (oldPos, oldRot; oldSpriteDirection = the facing, as the probe sets it) and its owner (a fresh
        // Player: the probe prints its direction, gravDir and MountedCenter).
        let rots: Vec<f32> = kv.get("oldrot").map_or(Vec::new(), |v| v.split(';').map(|x| x.parse().unwrap()).collect());
        let trail: Vec<ProjTrailPoint> = kv.get("oldpos").map_or(Vec::new(), |v| {
            v.split(';')
                .enumerate()
                .map(|(k, xy)| {
                    let (x, y) = xy.split_once(':').unwrap();
                    ProjTrailPoint { pos: [x.parse().unwrap(), y.parse().unwrap()], rot: rots.get(k).copied().unwrap_or(0.0), sprite_direction: i("dir") }
                })
                .collect()
        });
        let rand = std::cell::RefCell::new(UnifiedRandom::new(i("rand")));
        let owner = ProjOwner {
            index: i("owner"),
            direction: i("ownerDir"),
            grav_dir: f("ownerGrav"),
            mounted_center: { let (x, y) = pair(kv["ownerMounted"]); [x, y] },
            // 7d5a: the probe prints the owner's `GetArmPosition()` (the kites' anchor).
            arm_position: kv.get("ownerArm").map_or([0f32, 0f32], |v| { let (x, y) = pair(v); [x, y] }),
            // 7d5a follow-up: the whips' owner state (`ownerHeld`, the sample's `useAnimation`, `itemAnimation`,
            // `itemAnimationMax`, `whipRangeMultiplier`, `miscCounter`); a fresh Player's when the log lacks them.
            held_type: kv.get("ownerHeld").map_or(0, |v| v.parse().unwrap()),
            // `inventory[selectedItem].scale` as the probe prints it (plan 69 L3 part D); a log without it reads 1.
            held_item_scale: kv.get("ownerHeldScale").map_or(1f32, |v| v.parse().unwrap()),
            held_use_animation: kv.get("ownerHeldUseAnim").map_or(100, |v| v.parse().unwrap()),
            item_animation: kv.get("ownerAnim").map_or(0, |v| v.parse().unwrap()),
            item_animation_max: kv.get("ownerAnimMax").map_or(0, |v| v.parse().unwrap()),
            whip_range_multiplier: kv.get("ownerWhipRange").map_or(0f32, |v| v.parse().unwrap()),
            misc_counter: kv.get("ownerMisc").map_or(0, |v| v.parse().unwrap()),
            // plan 69, 7g3 g item 3: the owner's cPet (the dyed pet's trail, 1020: `DrawContinuousTrail` reads `cPet == 0`).
            c_pet: i("cPet"),
            ..ProjOwner::default()
        };
        let p = ProjDraw {
            proj_type,
            ai_style: i("aiStyle"),
            position: { let (x, y) = pair(kv["pos"]); [x, y] },
            width: w,
            height: h,
            velocity: { let (x, y) = pair(kv["vel"]); [x, y] },
            scale: f("scale"),
            rotation: f("rot"),
            sprite_direction: i("dir"),
            direction: i("direction"),
            gfx_offset_y: f("gfxOffY"),
            alpha: i("alpha"),
            frame: i("frame"),
            frame_counter: i("frameCounter"),
            ai: [f("ai0"), f("ai1"), f("ai2")],
            local_ai: [f("localAI0"), f("localAI1"), f("localAI2")],
            glow_mask: i("glowMask"),
            bobber: kv["bobber"] == "1",
            owner_hit_check: kv["ownerHitCheck"] == "1",
            uses_owner_light: kv["usesOwnerLight"] == "1",
            preview_dummy: false,
            preview_display_doll: false,
            owner_index: i("owner"),
            who_am_i: i("whoAmI"),
            visual_index: i("whoAmI"),
            damage: 0,
            extra_updates: i("extraUpdates"),
            light: rgba(kv["light"]),
            owner_light: rgba(kv["ownerLight"]),
            owner,
            trail: &trail,
            screen: { let (x, y) = pair(kv["screen"]); [x, y] },
            global_time: f("gt"),
            time_left: i("timeLeft"),
            mouse_text_color: kv["mtc"].parse().unwrap(),
            // The probe runs no update: `Main.DiscoR/G/B` keep their start values (Main.cs: 255, 0, 0).
            disco: [255, 0, 0],
            // The probe seeds `Main.rand` with `20261208 + type * 8 + state` before each draw (printed as `rand`).
            rand: Some(&rand),
        };
        let tex_size: (i32, i32) = pair(&kv["tex"].replace('x', ","));
        let glow = if p.glow_mask >= 0 {
            sizes.get(&format!("Images/Glow_{}", p.glow_mask)).map(|&s| (TextureId(1_000_000 + p.glow_mask as u32), s))
        } else {
            None
        };
        let sheets = Sheets { glow, extra91: sizes.get("Images/Extra_91").map(|&s| (TextureId(2_000_091), s)) };
        let lookup = |name: &str| sheet_of(&sizes, root.as_ref(), &names, name);
        // The probe's light is uniform (the no-lights stub's black, or the menu's white): `Lighting.GetColor` at any tile
        // is the centre's. The screen size is not printed; the 440/449/606 screen test is true at the probe's position for
        // any size. `Main.timeForVisualEffects` is the probe's `tfve`; the probe's world is not a tenth-anniversary world.
        let env = ProjEnv {
            late: Default::default(),
            sheet: &lookup,
            light_at: None,
            screen_size: [1920, 1080],
            time_for_visual_effects: kv["tfve"].parse().unwrap(),
            tenth_anniversary_world: false,
            // The probe seeds `Main.TileFrameSeed` per state (printed as `tileFrameSeed`); it never pauses and draws no dye.
            tile_frame_seed: kv["tileFrameSeed"].parse().unwrap(),
            game_paused: false,
            entity_shader: shader,
            // `TryInteractingWithMoneyTrough` (525/960) returns 0 in the probe: `gameMenu` in three states, the local
            // player out of range in the fourth.
            money_trough: 0,
            // The probe sets neither `Main.dayTime` nor `Main.time` in this mode: their start values (Main.cs 1254, 1256:
            // true, 13500), not a remix world, so `NPC.ShouldEmpressBeEnraged()` is `Main.dayTime`, true.
            empress_enraged: true,
            world_time: 13500.0,
            // `Lighting.AddLight` from inside the draw is not a sprite: the probe's recorder does not see it.
            add_light: None,
            light_old: None,
            // 7d5a: `Main.WindForVisuals` as the probe prints it.
            wind_for_visuals: kv.get("wind").map_or(0f32, |v| v.parse().unwrap()),
            // `TryInteractingWithVoidLens` (734) returns 0 in the probe, as the money trough's.
            void_lens: 0,
            // The probe's world is not a lightning seed world (`Main.moreLightningSeed`/`noLightningSeed` false).
            more_lightning_seed: false,
            no_lightning_seed: false,
            // 383's draw-written `localAI[1..2]`: each state starts from the probe's row (`ProjDraw::local_ai`).
            draw_local_ai: None,
            // The local player's `miscCounter` as the probe prints it (`localMisc`, 2026-12-11 part A); a log without the
            // field reads 0. Feeds 1025 and 1101/1102; the port reads the snapshot's `PlayerSnap::misc_counter` of the local slot.
            local_misc_counter: kv.get("localMisc").map_or(0, |v| v.parse().unwrap()),
        };
        // `Lighting.GetColor(x, y, oldColor)` in the probe: under `Main.gameMenu` (the white states) it returns `oldColor`
        // unchanged; otherwise the no-lights stub's black times the colour, alpha 255.
        let menu = kv["gameMenu"] == "1";
        let black = rgba(kv["light"]);
        let light_old = move |_x: i32, _y: i32, old: [u8; 4]| -> [u8; 4] {
            if menu {
                old
            } else {
                let ch = |a: u8, b: u8| (a as f32 / 255f32 * (b as f32 / 255f32) * 255f32).clamp(0f32, 255f32) as u8;
                [ch(black[0], old[0]), ch(black[1], old[1]), ch(black[2], old[2]), 255]
            }
        };
        let env = ProjEnv { light_old: Some(&light_old), ..env };
        let mut out = Vec::new();
        let route = draw_env(&p, TextureId(proj_type as u32), tex_size, &sheets, &env, &mut out);
        println!("{{\"mark\":\"proj {label}\"}}");
        match route {
            Route::Generic => println!("{{\"route\":\"generic\",\"line\":0}}"),
            Route::Case(l) => println!("{{\"route\":\"case\",\"line\":{l}}}"),
            Route::AlphaCase(l) => println!("{{\"route\":\"alpha_case\",\"line\":{l}}}"),
            Route::Waiting => println!("{{\"route\":\"waiting\",\"line\":0}}"),
        }
        // plan 69, 7g4 s5: the vertex strip of the drawer that the projectile's case builds before its sprites (the 14 types of
        // `strip_drawers::STRIP_TYPES`); vanilla's record has the strip row first (`DrawRecorder.Strip`). Compared by
        // `tools/proj-sweep-compare.py` with the sprites.
        if trs_present::strip_drawers::STRIP_TYPES.contains(&proj_type) {
            let old_pos: Vec<[f32; 2]> = kv["oldpos"].split(';').map(|e| {
                let (x, y) = e.split_once(':').expect("colon");
                [x.parse().expect("x"), y.parse().expect("y")]
            }).collect();
            let old_rot: Vec<f32> = kv["oldrot"].split(';').map(|x| x.parse().expect("rot")).collect();
            let pr = |s: &str| {
                let (a, b) = s.split_once(',').expect("pair");
                [a.parse::<f32>().expect("a"), b.parse::<f32>().expect("b")]
            };
            let st = trs_present::strip_drawers::StripState {
                type_id: proj_type,
                old_pos: &old_pos,
                old_rot: &old_rot,
                size: pr(kv["size"]),
                screen: pr(kv["screen"]),
                ai1: f("ai1"),
                local_ai0: f("localAI0"),
                gt: f("gt"),
                empress: if proj_type == 946 { Some(trs_present::proj_draw_methods::empress_colours(&p)) } else { None },
            };
            if let Some(d) = trs_present::strip_drawers::strip_draw(&st) {
                println!("{}", trs_present::strip_drawers::strip_json(&d));
            }
        }
        // plan 69, 7g3 g item 3: the state suffix (`s0`, `sm`, `sl`, `sa`, ...) of this label, and the row's shader (the direct draws are 0).
        let state_suffix = label.trim_start_matches(|c: char| c.is_ascii_digit()).to_string();
        for (row_index, s) in out.iter().enumerate() {
            let shader = trs_present::proj_shader::row_shader(proj_type, &state_suffix, row_index, shader);
            let c: Vec<i32> = s.color.iter().map(|v| (v * 255f32).round() as i32).collect();
            println!(
                "{{\"tex\":\"{}\",\"src\":[{},{},{},{}],\"dst\":[{},{}],\"rot\":{},\"origin\":[{},{}],\"scale\":[{},{}],\"color\":[{},{},{},{}],\"fx\":{},\"blend\":\"{}\",\"shader\":{shader}}}",
                tex_name(s.texture, proj_type, &names),
                s.src[0], s.src[1], s.src[2], s.src[3],
                s.dst[0], s.dst[1],
                s.rot,
                s.origin[0], s.origin[1],
                s.dst[2] / s.src[2], s.dst[3] / s.src[3],
                c[0], c[1], c[2], c[3],
                i32::from(s.flip_x) | (i32::from(s.flip_y) << 1),
                blend_name(s.blend)
            );
        }
    }
}

/// plan 69, 7g1 a1/a2: the port's blend as the recorder names it (`alpha`, `additive`). `ReverseSubtract` is vanilla's
/// `_multiplyBlendState` (974's batch, L3 part C), which the recorder names `multiply`.
fn blend_name(b: trs_render::Blend) -> &'static str {
    match b {
        trs_render::Blend::Alpha => "alpha",
        trs_render::Blend::Additive => "additive",
        trs_render::Blend::ReverseSubtract => "multiply",
    }
}
