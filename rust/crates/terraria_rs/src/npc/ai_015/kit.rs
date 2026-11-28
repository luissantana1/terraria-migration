//! Shared helpers for the NPC AI styles 15, 22, 28, 29, 37, 65, 71, 74, 90, 109, 116, 120, 122 and 124 (one port
//! batch). Only these style modules use it; it lives under ai_015 so no shared file changes.
//!
//! Conventions: a style's `step` runs one phase and returns `Ok(Some(cmd))` to yield (after `yield_cmd` set the resume
//! phase) or `Ok(None)` to continue; [`drive`] is the common `advance` loop. [`finish`] ends the call.

use super::super::*;
use crate::tile_grid::GolfCell;

pub type StepFn = fn(&mut NpcAiState, &mut Option<NpcHostResult>, &NpcContext, &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32>;

/// The common `advance`: a start has no host answer and phase 0; a resume has one. Phases that need the answer take it
/// once with [`answer`].
pub fn drive(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom, step: StepFn) -> Result<NpcCommand, i32> {
    let mut host = host.copied();
    if host.is_none() != (state.phase == 0) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    for _ in 0..4096 {
        if let Some(c) = step(state, &mut host, ctx, rng)? {
            return Ok(c);
        }
    }
    Err(NPC_ERR_BAD_STATE)
}

pub const PH_FINISHED: u16 = 0xffff;

pub fn finish(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = PH_FINISHED;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

pub fn answer(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
}

pub fn yield_cmd(state: &mut NpcAiState, resume: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = resume;
    state.waiting = c.kind;
    Ok(Some(c))
}

// ---- draws (Main.rand on the native stream) ----

pub fn next_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}
pub fn next_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}
/// `Main.rand.NextFloat()`.
pub fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}
/// `Main.rand.NextFloatDirection()`.
pub fn next_float_direction(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32 * 2.0 - 1.0
}

// ---- commands ----

pub fn presentation(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = id;
    for (i, v) in ints.iter().take(7).enumerate() {
        c.ints[i + 1] = *v;
    }
    for (i, v) in floats.iter().take(8).enumerate() {
        c.floats[i] = *v;
    }
    c
}

pub fn service(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    let mut c = presentation(id, ints, floats);
    c.kind = NPC_CMD_SERVICE;
    c
}

/// `Projectile.NewProjectile(GetSpawnSource_ForProjectile(), x, y, vx, vy, type, damage, knockBack, Main.myPlayer, ai0,
/// ai1, ai2)`.
#[allow(clippy::too_many_arguments)]
pub fn projectile(input: &NpcAiInput, x: f32, y: f32, vx: f32, vy: f32, ty: i32, damage: i32, knock_back: f32, ai0: f32, ai1: f32, ai2: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats = [x, y, vx, vy, knock_back, ai0, ai1, ai2];
    c.ints[0] = ty;
    c.ints[1] = damage;
    c.ints[2] = input.my_player;
    c
}

/// Legacy `SoundEngine.PlaySound(type, x, y, style)`.
pub fn sound(ty: i32, x: i32, y: i32, style: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SOUND);
    c.ints[0] = ty;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = style;
    c.floats[0] = 1.0;
    c
}

/// `NetMessage.SendData(msg, -1, -1, null, number)`.
pub fn net_send(msg: i32, number: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c
}

/// `StrikeNPCNoInteraction(damage, knockBack, hitDirection)` on NPC `index`.
pub fn strike_no_interaction(index: i32, damage: i32, knock_back: f32, hit_direction: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_STRIKE_NPC);
    c.ints[0] = index;
    c.ints[1] = damage;
    c.ints[2] = hit_direction;
    c.ints[3] = 1;
    c.floats[0] = knock_back;
    c
}

// ---- record helpers ----

pub fn encourage_despawn(r: &mut NpcRecord, despawn_time: i32) {
    if r.time_left > despawn_time {
        r.time_left = despawn_time;
    }
    r.despawn_encouraged = 1;
}

/// `NPC.Opacity` getter.
pub fn opacity(r: &NpcRecord) -> f32 {
    1.0 - r.alpha as f32 / 255.0
}
/// `NPC.Opacity` setter.
pub fn set_opacity(r: &mut NpcRecord, value: f32) {
    r.alpha = clampf((1.0 - value) * 255.0, 0.0, 255.0) as i32;
}

/// `MathHelper.Clamp`.
pub fn clampf(v: f32, min: f32, max: f32) -> f32 {
    let v = if v > max { max } else { v };
    if v < min {
        min
    } else {
        v
    }
}

/// `Entity.Top`.
pub fn top(r: &NpcRecord) -> (f32, f32) {
    (r.position_x + r.width as f32 / 2.0, r.position_y)
}
/// `Entity.Center = v` setter.
pub fn set_center(r: &mut NpcRecord, x: f32, y: f32) {
    r.position_x = x - r.width as f32 / 2.0;
    r.position_y = y - r.height as f32 / 2.0;
}

// ---- vector math (FNA / Terraria.Utils semantics) ----

/// `Vector2.Length()`: the float sum, `Math.Sqrt` in double.
pub fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}
/// `Vector2.Distance(a, b)`.
pub fn dist(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    len(ax - bx, ay - by)
}
/// `Vector2.Normalize` (NaN for zero, as in FNA).
pub fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inverse, y * inverse)
}
/// `Utils.SafeNormalize(v, default)`.
pub fn safe_normalize(x: f32, y: f32, dx: f32, dy: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        (dx, dy)
    } else {
        normalize(x, y)
    }
}
/// `MathHelper.Lerp`.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// `Utils.GetLerpValue`.
pub fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}
/// `Utils.MoveTowards(Vector2, Vector2, float)`.
pub fn move_towards(cx: f32, cy: f32, tx: f32, ty: f32, max: f32) -> (f32, f32) {
    let (vx, vy) = (tx - cx, ty - cy);
    if len(vx, vy) < max {
        return (tx, ty);
    }
    let (nx, ny) = safe_normalize(vx, vy, 0.0, 0.0);
    (cx + nx * max, cy + ny * max)
}
/// `Vector2 / float` on both components.
pub fn div2(x: f32, y: f32, d: f32) -> (f32, f32) {
    (fna_div(x, d), fna_div(y, d))
}

static DUMMY_PLAYER: NpcPlayer = NpcPlayer {
    active: 0,
    dead: 0,
    ghost: 0,
    invis: 0,
    gross: 0,
    hostile: 0,
    inside_unbreakable_walls: 0,
    reserved: 0,
    index: 255,
    team: 0,
    position_x: 0.0,
    position_y: 0.0,
    velocity_x: 0.0,
    velocity_y: 0.0,
    width: 20,
    height: 42,
    aggro: 0,
    item_animation: 0,
    stat_life: 100,
    stat_life_max2: 100,
    grav_dir: 1.0,
    tank_pet: -1,
    tank_pet_position_x: 0.0,
    tank_pet_position_y: 0.0,
    tank_pet_width: 0,
    tank_pet_height: 0,
};

/// `Main.player[i]` as pristine reads it. Player 255 is the server's inactive dummy, which the table does not carry: it
/// reads as an inactive, not-dead default player at the origin. Other out-of-range indices would throw in pristine and
/// are a fallback to managed.
pub fn player<'a>(ctx: &NpcContext<'a>, i: i32) -> Result<&'a NpcPlayer, i32> {
    if i == 255 {
        return Ok(&DUMMY_PLAYER);
    }
    ctx.player(i).ok_or(NPC_ERR_TABLE)
}
/// `NPCAimedTarget` (`GetTargetData()`, tank pets ignored).
#[derive(Clone, Copy, Debug, Default)]
pub struct Target {
    pub is_player: bool,
    pub x: f32,
    pub y: f32,
    pub w: i32,
    pub h: i32,
    pub vx: f32,
    pub vy: f32,
}

impl Target {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w as f32 * 0.5, self.y + self.h as f32 * 0.5)
    }
}

/// `NPC.GetTargetData()`: `None` is `Invalid`.
pub fn target_data(r: &NpcRecord, ctx: &NpcContext) -> Option<Target> {
    if !has_valid_target(r, ctx) {
        return None;
    }
    if ctx.input.uses_new_targeting != 0 && r.has_npc_target() {
        let n = ctx.npc(r.translated_target_index())?;
        return Some(Target { is_player: false, x: n.position_x, y: n.position_y, w: n.width, h: n.height, vx: n.velocity_x, vy: n.velocity_y });
    }
    let p = ctx.player(r.target)?;
    Some(Target { is_player: true, x: p.position_x, y: p.position_y, w: p.width, h: p.height, vx: p.velocity_x, vy: p.velocity_y })
}

/// `NPC.AI_GlobalFiringDistanceCheck(shootPos, targetPos)`.
pub fn global_firing_distance_check(sx: f32, sy: f32, tx: f32, ty: f32) -> bool {
    let (cx, cy) = (tx as i32, ty as i32);
    // CenteredRectangle(center, 1920x1200).Inflate(-50, -50)
    let left = cx - 1920 / 2 + 50;
    let topy = cy - 1200 / 2 + 50;
    let w = 1920 - 100;
    let h = 1200 - 100;
    let (px, py) = (sx as i32, sy as i32);
    left <= px && px < left + w && topy <= py && py < topy + h
}

/// `Collision.CanHitLine(p1, w1, h1, p2, w2, h2)` on the native grid.
pub fn can_hit_line(input: &NpcAiInput, x1: f32, y1: f32, w1: i32, h1: i32, x2: f32, y2: f32, w2: i32, h2: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_can_hit_line(x1, y1, w1, h1, x2, y2, w2, h2, input.max_tiles_x, input.max_tiles_y)
}

/// One `Main.tile[x, y]` cell for the column scans: `None` is a null entry (reads as an empty tile). Outside the world
/// array pristine would throw, so that is an error (the call falls back to managed).
pub fn cell(input: &NpcAiInput, x: i32, y: i32) -> Result<Option<GolfCell>, i32> {
    if x < 0 || y < 0 || x >= input.max_tiles_x || y >= input.max_tiles_y {
        return Err(NPC_ERR_TABLE);
    }
    crate::tile_grid::projectile_golf_cell(x, y)
}

/// `(tile.nactive() && Main.tileSolid[tile.type]) || tile.liquid > 0`.
pub fn solid_or_liquid(input: &NpcAiInput, x: i32, y: i32) -> Result<bool, i32> {
    Ok(cell(input, x, y)?.is_some_and(|c| (c.nactive && c.solid) || c.liquid > 0))
}

/// `TileID.Sets.Platforms[tile.type]` for a present cell.
pub fn is_platform(x: i32, y: i32) -> Result<bool, i32> {
    Ok(crate::tile_grid::projectile_tile_bits(x, y)?.5)
}

#[cfg(test)]
pub mod testing {
    use super::*;
    use crate::tile_grid::TileRecord;

    pub struct World {
        pub players: Vec<NpcPlayer>,
        pub npcs: Vec<NpcPeer>,
        pub input: NpcAiInput,
    }

    /// One live player at (px, py); 64x64 tiles.
    pub fn world(px: f32, py: f32) -> World {
        let mut players = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        players[0] = NpcPlayer { active: 1, index: 0, position_x: px, position_y: py, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, stat_life: 100, stat_life_max2: 100, ..NpcPlayer::default() };
        let mut npcs = vec![NpcPeer::default(); NPC_SLOTS];
        for (i, n) in npcs.iter_mut().enumerate() {
            n.index = i as i32;
        }
        let input = NpcAiInput { max_tiles_x: 64, max_tiles_y: 64, world_surface: 300.0, rock_layer: 500.0, bottom_world: 1024.0, ..NpcAiInput::default() };
        World { players, npcs, input }
    }

    pub fn npc(ty: i32, style: i32, x: f32, y: f32, w: i32, h: i32) -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: ty,
            net_id: ty,
            ai_style: style,
            position_x: x,
            position_y: y,
            width: w,
            height: h,
            direction: 1,
            direction_y: 1,
            target: 0,
            old_target: 0,
            life: 100,
            life_max: 100,
            def_life_max: 100,
            damage: 10,
            def_damage: 10,
            scale: 1.0,
            time_left: 750,
            ..NpcRecord::default()
        }
    }

    /// A native grid of empty present tiles (solid / platform tables all zero) while the guard is held. `solid(x, y)`
    /// marks active tiles of type 1, which is made solid.
    pub fn grid(solid: impl Fn(usize, usize) -> bool) -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(64, 64, std::mem::size_of::<TileRecord>() as i32, &mut tiles), 0);
        let mut solids = [0u8; 1024];
        solids[1] = 1;
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solids.as_ptr(), zero.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(zero.as_ptr(), 1024, 18), 0);
        for x in 0..64usize {
            for y in 0..64usize {
                let mut t = TileRecord { present: 1, ..TileRecord::default() };
                if solid(x, y) {
                    t.s_header = 0x20;
                    t.tile_type = 1;
                }
                unsafe { *tiles.add(x * 64 + y) = t };
            }
        }
        guard
    }

    /// Run one AI call through the pump entry points. `host` answers every command (it may change the record, as a
    /// service does) with (int, float, bool). Returns the final record and the commands in order.
    pub fn run(style: i32, record: NpcRecord, w: &World, seed: i32, mut host: impl FnMut(&NpcCommand, &mut NpcRecord) -> (i32, f32, bool)) -> Result<(NpcRecord, Vec<NpcCommand>), i32> {
        let rng = NpcRng::from_rng(&UnifiedRandom::new(seed));
        let mut state = NpcAiState::default();
        let mut c = NpcCommand::default();
        let st = trs_npc_ai_start(style, &record, &w.input, &rng, w.players.as_ptr(), PLAYER_SLOTS as i32, w.npcs.as_ptr(), NPC_SLOTS as i32, &mut state, &mut c);
        if st != 0 {
            return Err(st);
        }
        let mut out = Vec::new();
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            if out.len() > 2000 {
                return Err(-1000);
            }
            let mut rec = state.record;
            let (iv, fv, bv) = host(&c, &mut rec);
            let h = NpcHostResult { int_value: iv, float_value: fv, bool_value: bv as u8, record_changed: 1, record: rec, rng: state.rng, ..NpcHostResult::default() };
            let mut next = NpcAiState::default();
            let st = trs_npc_ai_resume(&state, &h, w.players.as_ptr(), PLAYER_SLOTS as i32, w.npcs.as_ptr(), NPC_SLOTS as i32, &mut next, &mut c);
            if st != 0 {
                return Err(st);
            }
            state = next;
        }
        Ok((state.record, out))
    }

    /// A host that answers 0 / 0.0 / false to everything.
    pub fn quiet(_: &NpcCommand, _: &mut NpcRecord) -> (i32, f32, bool) {
        (0, 0.0, false)
    }

    pub fn kinds(cmds: &[NpcCommand]) -> Vec<(u16, i32)> {
        cmds.iter().map(|c| (c.kind, { c.ints }[0])).collect()
    }
}
