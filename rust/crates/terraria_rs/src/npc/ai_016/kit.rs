//! Small helpers shared by the styles of this port batch (16, 20, 27, 44, 48, 52, 53, 55, 57, 72, 87, 89, 107, 113):
//! the phase driver, command builders, draw wrappers and table lookups. Owned by style 16's module so no shared file
//! changes; siblings `use super::ai_016::kit::*`.

use crate::npc::*;
use crate::unified_random::UnifiedRandom;

/// The phase a finished pump parks in.
pub const PH_END: u16 = 0xffff;

pub type Step = fn(&mut NpcAiState, &mut Option<NpcHostResult>, &NpcContext, &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32>;

/// The standard advance: phase 0 starts without a host answer, every other phase resumes with one; the step function
/// runs phases until one yields.
pub fn drive(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom, step: Step) -> Result<NpcCommand, i32> {
    let mut host = host.copied();
    if host.is_none() != (state.phase == 0) || state.phase == PH_END {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    for _ in 0..256 {
        if let Some(c) = step(state, &mut host, ctx, rng)? {
            return Ok(c);
        }
    }
    Err(NPC_ERR_BAD_STATE)
}

pub fn draw_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}
pub fn draw_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}
/// `Main.rand.NextFloat()`.
pub fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

/// The answer of the command the previous phase yielded (taken once).
pub fn answer(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
}

pub fn wait(state: &mut NpcAiState, resume: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = resume;
    state.waiting = c.kind;
    Ok(Some(c))
}

pub fn finish(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = PH_END;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

/// Continue with another phase in the same step loop.
pub fn goto(state: &mut NpcAiState, phase: u16) -> Result<Option<NpcCommand>, i32> {
    state.phase = phase;
    Ok(None)
}

fn with_args(kind: u16, id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    c.ints[0] = id;
    for (i, v) in ints.iter().take(7).enumerate() {
        c.ints[i + 1] = *v;
    }
    for (i, v) in floats.iter().take(8).enumerate() {
        c.floats[i] = *v;
    }
    c
}

/// PRESENTATION: i0 = id, i1.. = `ints`, f0.. = `floats`.
pub fn pres(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    with_args(NPC_CMD_PRESENTATION, id, ints, floats)
}
/// SERVICE: i0 = id, i1.. = `ints`, f0.. = `floats`.
pub fn svc(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    with_args(NPC_CMD_SERVICE, id, ints, floats)
}

/// Legacy `SoundEngine.PlaySound(type, x, y, style)` with the default volume and pitch.
pub fn sound(ty: i32, x: i32, y: i32, style: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SOUND);
    c.ints[0] = ty;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = style;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

/// `Projectile.NewProjectile(GetSpawnSource_ForProjectile(), x, y, vx, vy, type, damage, knockBack, owner, ai0, ai1)`.
#[allow(clippy::too_many_arguments)]
pub fn projectile(x: f32, y: f32, vx: f32, vy: f32, ty: i32, damage: i32, knock_back: f32, owner: i32, ai0: f32, ai1: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats[0] = x;
    c.floats[1] = y;
    c.floats[2] = vx;
    c.floats[3] = vy;
    c.floats[4] = knock_back;
    c.floats[5] = ai0;
    c.floats[6] = ai1;
    c.ints[0] = ty;
    c.ints[1] = damage;
    c.ints[2] = owner;
    c
}

/// `NPC.NewNPC(GetSpawnSourceForNPCFromNPCAI(), x, y, type, start, ai0, ai1, ai2, ai3, target)`.
pub fn spawn_npc(x: i32, y: i32, ty: i32, start: i32, ai: [f32; 4], target: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
    c.ints[0] = x;
    c.ints[1] = y;
    c.ints[2] = ty;
    c.ints[3] = start;
    c.ints[4] = target;
    c.floats = [ai[0], ai[1], ai[2], ai[3], 0.0, 0.0, 0.0, 0.0];
    c
}

/// `NetMessage.SendData(msg, -1, -1, null, number, number2)`.
pub fn net_send(msg: i32, number: i32, number2: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c.floats[0] = number2;
    c
}

/// `StrikeNPCNoInteraction(damage, knockBack, hitDirection)` on this NPC.
pub fn strike_self(r: &NpcRecord, damage: i32, knock_back: f32, hit_direction: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_STRIKE_NPC);
    c.ints[0] = r.who_am_i;
    c.ints[1] = damage;
    c.ints[2] = hit_direction;
    c.ints[3] = 1;
    c.floats[0] = knock_back;
    c
}

/// `(float)Math.Sqrt(x * x + y * y)` with the float sum (also `Vector2.Length()` / `Distance`).
pub fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// FNA `Vector2.Normalize()` (a zero vector gives NaN, as in the C#).
pub fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inv = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inv, y * inv)
}

/// `Utils.SafeNormalize(v, Vector2.Zero)`.
pub fn safe_normalize(x: f32, y: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        (0.0, 0.0)
    } else {
        normalize(x, y)
    }
}

/// `MathHelper.WrapAngle` (FNA).
pub fn wrap_angle(angle: f32) -> f32 {
    let pi = std::f32::consts::PI;
    let two_pi = std::f32::consts::TAU;
    if angle > -pi && angle <= pi {
        return angle;
    }
    let a = angle % two_pi;
    if a <= -pi {
        return a + two_pi;
    }
    if a > pi {
        return a - two_pi;
    }
    a
}

/// `Main.player[i]`: the packed row, or a default player (as `Main.player[255]`, the server's dummy) for an index the
/// table does not hold.
pub fn player_at(ctx: &NpcContext, i: i32) -> NpcPlayer {
    ctx.player(i).copied().unwrap_or(NpcPlayer { width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, index: i, ..NpcPlayer::default() })
}

/// `Main.npc[i]` for 0..200; an index past the table is a bad state (the managed code would read `Main.npc[200]` or
/// throw).
pub fn peer_at(ctx: &NpcContext, i: i32) -> Result<NpcPeer, i32> {
    ctx.npc(i).copied().ok_or(NPC_ERR_TABLE)
}

/// `NPC.CountNPCS(type)` over the context table.
pub fn count_npcs(ctx: &NpcContext, ty: i32) -> i32 {
    ctx.npcs.iter().filter(|n| n.active != 0 && n.npc_type == ty).count() as i32
}

/// `Entity.Bottom`.
pub fn bottom(r: &NpcRecord) -> (f32, f32) {
    (r.position_x + r.width as f32 / 2.0, r.position_y + r.height as f32)
}

/// `Entity.Top`.
pub fn top(r: &NpcRecord) -> (f32, f32) {
    (r.position_x + r.width as f32 / 2.0, r.position_y)
}

/// `Entity.Center = (x, y)`.
pub fn set_center(r: &mut NpcRecord, x: f32, y: f32) {
    r.position_x = x - r.width as f32 / 2.0;
    r.position_y = y - r.height as f32 / 2.0;
}

/// `WorldGen.InWorld(x, y, fluff)`.
pub fn in_world(input: &NpcAiInput, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= input.max_tiles_x - fluff || y < fluff || y >= input.max_tiles_y - fluff)
}

/// `WorldGen.SolidTile(x, y)`.
pub fn solid_tile(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid_tile(x, y)
}

/// `Main.tile[x, y].liquid` (0 for an absent tile or outside the grid).
pub fn tile_liquid(x: i32, y: i32) -> Result<u8, i32> {
    Ok(crate::tile_grid::projectile_tile_liquid(x, y)?.1)
}

/// `Collision.CanHit(Vector2, w, h, Vector2, w, h)`.
#[allow(clippy::too_many_arguments)]
pub fn can_hit(x1: f32, y1: f32, w1: i32, h1: i32, x2: f32, y2: f32, w2: i32, h2: i32) -> Result<bool, i32> {
    can_hit_points(x1, y1, w1, h1, x2, y2, w2, h2)
}

/// `Collision.GetWaterLine(x, y, out height)`.
pub fn water_line(input: &NpcAiInput, x: i32, y: i32) -> Result<(bool, f32), i32> {
    let mut result = 0i32;
    let mut height = 0f32;
    let status = crate::tile_grid::trs_get_water_line(x, y, input.max_tiles_x, input.max_tiles_y, 0, &mut result, &mut height);
    if status != 0 {
        return Err(NPC_ERR_TABLE);
    }
    Ok((result != 0, height))
}

/// The NPC an aimed target resolves to (`GetTargetData()` with the player tank pets ignored): None when invalid, else
/// (position, size).
pub fn target_data(r: &NpcRecord, ctx: &NpcContext) -> Option<(f32, f32, i32, i32, bool)> {
    if !has_valid_target(r, ctx) {
        return None;
    }
    if ctx.input.uses_new_targeting != 0 && r.has_npc_target() {
        let n = ctx.npc(r.translated_target_index())?;
        return Some((n.position_x, n.position_y, n.width, n.height, true));
    }
    let p = ctx.player(r.target)?;
    Some((p.position_x, p.position_y, p.width, p.height, false))
}

/// `NPCAimedTarget.Center`: `Position + Size / 2f`.
pub fn target_center(t: (f32, f32, i32, i32, bool)) -> (f32, f32) {
    (t.0 + fna_div(t.2 as f32, 2.0), t.1 + fna_div(t.3 as f32, 2.0))
}

/// A record and tables for the style tests.
#[cfg(test)]
pub mod testing {
    use super::*;

    pub fn world() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 600.0, position_y: 400.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = (0..NPC_SLOTS).map(|i| NpcPeer { index: i as i32, ..NpcPeer::default() }).collect();
        (ps, ns)
    }

    pub fn npc(style: i32, ty: i32) -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: ty,
            ai_style: style,
            who_am_i: 5,
            position_x: 400.0,
            position_y: 400.0,
            width: 30,
            height: 30,
            direction: 1,
            direction_y: 1,
            target: 0,
            old_target: 0,
            life: 100,
            life_max: 100,
            scale: 1.0,
            time_left: 750,
            ..NpcRecord::default()
        }
    }

    /// Run one AI call to the end; `host` answers every command (and may edit the record like the C# repack).
    pub fn run(
        advance: fn(&mut NpcAiState, Option<&NpcHostResult>, &NpcContext, &mut UnifiedRandom) -> Result<NpcCommand, i32>,
        record: NpcRecord,
        input: NpcAiInput,
        ps: &[NpcPlayer],
        ns: &[NpcPeer],
        seed: i32,
        mut host: impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult,
    ) -> Result<(NpcRecord, Vec<NpcCommand>), i32> {
        let ctx = NpcContext { input: &input, players: ps, npcs: ns };
        let mut rng = UnifiedRandom::new(seed);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: record.ai_style, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng)?;
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            if out.len() > 200 {
                return Err(-999);
            }
            let h = host(&c, &mut state.record);
            c = advance(&mut state, Some(&h), &ctx, &mut rng)?;
        }
        Ok((state.record, out))
    }

    /// An empty 64x64 native tile grid for the duration of `f` (tests share the global grid, hence the lock).
    pub fn with_grid<T>(f: impl FnOnce() -> T) -> T {
        let _g = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(64, 64, std::mem::size_of::<crate::tile_grid::TileRecord>() as i32, &mut tiles), 0);
        // Every cell present and empty (a null `Main.tile` entry blocks line of sight).
        for i in 0..64 * 64 {
            unsafe { (*tiles.add(i)).present = 1 };
        }
        let solid = [0u8; 512];
        let top = [0u8; 512];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), top.as_ptr(), 512), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(top.as_ptr(), 512, 18), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_no_attach_rules(top.as_ptr(), 512), 0);
        f()
    }

    pub fn input() -> NpcAiInput {
        NpcAiInput { max_tiles_x: 64, max_tiles_y: 64, world_surface: 20.0, rock_layer: 30.0, ..NpcAiInput::default() }
    }

    pub fn ok(_: &NpcCommand, _: &mut NpcRecord) -> NpcHostResult {
        NpcHostResult::default()
    }

    pub fn ids(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
        cs.iter().map(|c| (c.kind, c.ints[0])).collect()
    }
}
