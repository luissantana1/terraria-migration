//! Shared helpers for the styles ported together with style 8 (8, 10, 17, 21, 33, 35, 39, 41, 42, 58, 77, 84, 99,
//! 111, 119). Visible to the sibling style modules as `super::ai_008::kit`; no other module uses it.
//!
//! The pump contract: `drive` checks the host answer, then calls the style's step function until it yields a command.
//! A step returns `Ok(None)` to run the next phase, `Ok(Some(cmd))` to yield. Phase 0 is the start (no host answer);
//! every later phase is a resume (exactly one host answer, which the phase that needs it `take`s).

use super::super::*;

pub(in crate::npc) type Step = Result<Option<NpcCommand>, i32>;

pub(in crate::npc) const PH_FINISHED: u16 = 0xFFFF;

pub(in crate::npc) fn drive(
    state: &mut NpcAiState,
    host: Option<&NpcHostResult>,
    mut step: impl FnMut(&mut NpcAiState, &mut Option<NpcHostResult>) -> Step,
) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    if host.is_none() != (state.phase == 0) || state.phase == PH_FINISHED {
        return Err(NPC_ERR_BAD_STATE);
    }
    let mut host = host.copied();
    let mut guard = 0u32;
    loop {
        guard += 1;
        if guard > 100_000 {
            return Err(NPC_ERR_BAD_STATE);
        }
        if let Some(c) = step(state, &mut host)? {
            return Ok(c);
        }
    }
}

/// Yield `c` and resume at `phase`.
pub(in crate::npc) fn yield_to(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Step {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(Some(c))
}

/// Continue with `phase` without yielding.
pub(in crate::npc) fn go(state: &mut NpcAiState, phase: u16) -> Step {
    state.phase = phase;
    Ok(None)
}

pub(in crate::npc) fn finish(state: &mut NpcAiState) -> Step {
    state.phase = PH_FINISHED;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

/// The host answer of the yield that resumed this phase (taken once).
pub(in crate::npc) fn take(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
}

// ---------------------------------------------------------------------------------------------------------------------
// Draws (`Main.rand`).

pub(in crate::npc) fn d_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}
pub(in crate::npc) fn d_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}
/// `Utils.RandomVector2(Main.rand, min, max)`.
pub(in crate::npc) fn d_vector2(rng: &mut UnifiedRandom, min: f32, max: f32) -> (f32, f32) {
    let x = (max - min) * (rng.next_double() as f32) + min;
    let y = (max - min) * (rng.next_double() as f32) + min;
    (x, y)
}
/// `v.RotatedByRandom(maxRadians)`: two NextDouble draws, then `RotatedBy`.
pub(in crate::npc) fn d_rotated_by_random(rng: &mut UnifiedRandom, x: f32, y: f32, max_radians: f64) -> (f32, f32) {
    let a = rng.next_double() * max_radians;
    let b = rng.next_double() * max_radians;
    rotated_by(x, y, a - b)
}

// ---------------------------------------------------------------------------------------------------------------------
// Commands.

pub(in crate::npc) trait CmdExt {
    fn i(self, k: usize, v: i32) -> Self;
    fn f(self, k: usize, v: f32) -> Self;
}

impl CmdExt for NpcCommand {
    fn i(mut self, k: usize, v: i32) -> Self {
        let mut ints = self.ints;
        ints[k] = v;
        self.ints = ints;
        self
    }
    fn f(mut self, k: usize, v: f32) -> Self {
        let mut floats = self.floats;
        floats[k] = v;
        self.floats = floats;
        self
    }
}

pub(in crate::npc) fn pres(id: i32) -> NpcCommand {
    NpcCommand::new(NPC_CMD_PRESENTATION).i(0, id)
}
pub(in crate::npc) fn svc(id: i32) -> NpcCommand {
    NpcCommand::new(NPC_CMD_SERVICE).i(0, id)
}
/// `SoundEngine.PlaySound(type, x, y, style)` (volume 1, pitch 0).
pub(in crate::npc) fn sound(ty: i32, x: i32, y: i32, style: i32) -> NpcCommand {
    NpcCommand::new(NPC_CMD_SOUND).i(0, ty).i(1, x).i(2, y).i(3, style).f(0, 1.0).f(1, 0.0)
}
/// `Projectile.NewProjectile(GetSpawnSource_ForProjectile(), x, y, vx, vy, type, damage, knockBack, owner)`; ai0..ai2 via
/// `.f(5..=7, ..)`.
pub(in crate::npc) fn proj(x: f32, y: f32, vx: f32, vy: f32, ty: i32, damage: i32, knock_back: f32, owner: i32) -> NpcCommand {
    NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE).f(0, x).f(1, y).f(2, vx).f(3, vy).f(4, knock_back).i(0, ty).i(1, damage).i(2, owner)
}
/// `NPC.NewNPC(source, x, y, type, start)` with ai = 0 and target 255; source 0 NPCFromNPCAI, 1 ProjectileNPC.
pub(in crate::npc) fn spawn_npc(x: i32, y: i32, ty: i32, start: i32, source: i32) -> NpcCommand {
    NpcCommand::new(NPC_CMD_SPAWN_NPC).i(0, x).i(1, y).i(2, ty).i(3, start).i(4, 255).i(5, source)
}
/// `NetMessage.SendData(msg, -1, -1, null, number, n2, n3, n4)`.
pub(in crate::npc) fn net_send(msg: i32, number: i32, n2: f32) -> NpcCommand {
    NpcCommand::new(NPC_CMD_NET_SEND).i(0, msg).i(1, -1).i(2, -1).i(3, number).f(0, n2)
}

// ---------------------------------------------------------------------------------------------------------------------
// World reads.

/// `Main.player[i]`: index 255 is the managed dummy player (inactive, at the origin, 20x42).
pub(in crate::npc) fn player_at(ctx: &NpcContext, i: i32) -> Result<NpcPlayer, i32> {
    if i == 255 {
        return Ok(NpcPlayer { index: 255, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() });
    }
    ctx.player(i).copied().ok_or(NPC_ERR_TABLE)
}

/// `Main.npc[i]`: index 200 is the managed dummy NPC (inactive, type 0).
pub(in crate::npc) fn npc_at(ctx: &NpcContext, i: i32) -> Result<NpcPeer, i32> {
    if i == NPC_SLOTS as i32 {
        return Ok(NpcPeer { index: i, ..NpcPeer::default() });
    }
    ctx.npc(i).copied().ok_or(NPC_ERR_TABLE)
}

/// `NPC.FindFirstNPC(type)` over the context table.
pub(in crate::npc) fn find_first_npc(ctx: &NpcContext, ty: i32) -> i32 {
    ctx.npcs.iter().position(|n| n.active != 0 && n.npc_type == ty).map_or(-1, |i| i as i32)
}
/// `NPC.CountNPCS(type)`.
pub(in crate::npc) fn count_npcs(ctx: &NpcContext, ty: i32) -> i32 {
    ctx.npcs.iter().filter(|n| n.active != 0 && n.npc_type == ty).count() as i32
}

/// `NPC.GetTargetData()`: (kind 0 none / 1 player / 2 npc, position, size).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::npc) struct TargetData {
    #[allow(dead_code)]
    pub kind: i32,
    pub x: f32,
    pub y: f32,
    pub w: i32,
    pub h: i32,
}
impl TargetData {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w as f32 / 2.0, self.y + self.h as f32 / 2.0)
    }
}
pub(in crate::npc) fn target_data(r: &NpcRecord, ctx: &NpcContext) -> Result<TargetData, i32> {
    if !has_valid_target(r, ctx) {
        return Ok(TargetData::default());
    }
    if ctx.input.uses_new_targeting != 0 && r.has_npc_target() {
        let n = npc_at(ctx, r.translated_target_index())?;
        return Ok(TargetData { kind: 2, x: n.position_x, y: n.position_y, w: n.width, h: n.height });
    }
    let p = player_at(ctx, r.target)?;
    Ok(TargetData { kind: 1, x: p.position_x, y: p.position_y, w: p.width, h: p.height })
}

/// `WorldGen.InWorld(x, y, fluff)`.
pub(in crate::npc) fn in_world(input: &NpcAiInput, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < input.max_tiles_x - fluff && y >= fluff && y < input.max_tiles_y - fluff
}

/// One tile as `Framing.GetTileSafely` sees it (an absent cell is an empty tile).
pub(in crate::npc) fn tile(x: i32, y: i32) -> Result<crate::tile_grid::GolfCell, i32> {
    Ok(crate::tile_grid::projectile_golf_cell(x, y)?.unwrap_or_default())
}

// ---------------------------------------------------------------------------------------------------------------------
// Math.

/// `(float)Math.Sqrt(x * x + y * y)` (also `Vector2.Length()` and `Vector2.Distance`).
pub(in crate::npc) fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}
/// `v.SafeNormalize(default)`.
pub(in crate::npc) fn safe_normalize(x: f32, y: f32, dx: f32, dy: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        (dx, dy)
    } else {
        xna_normalize(x, y)
    }
}
/// `MathHelper.Lerp`.
pub(in crate::npc) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// `Math.Sign(float)` (NaN would throw in .NET; treated as 0 here).
pub(in crate::npc) fn sign(x: f32) -> i32 {
    if x > 0.0 {
        1
    } else if x < 0.0 {
        -1
    } else {
        0
    }
}
/// `Rectangle.Intersects`.
pub(in crate::npc) fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}
/// `NPC.EncourageDespawn`.
pub(in crate::npc) fn encourage_despawn(r: &mut NpcRecord, time: i32) {
    if r.time_left > time {
        r.time_left = time;
    }
    r.despawn_encouraged = 1;
}
/// `NPC.SimpleFlyMovement`.
pub(in crate::npc) fn simple_fly_movement(r: &mut NpcRecord, dx: f32, dy: f32, speed: f32) {
    if r.velocity_x < dx {
        r.velocity_x += speed;
        if r.velocity_x < 0.0 && dx > 0.0 {
            r.velocity_x += speed;
        }
    } else if r.velocity_x > dx {
        r.velocity_x -= speed;
        if r.velocity_x > 0.0 && dx < 0.0 {
            r.velocity_x -= speed;
        }
    }
    if r.velocity_y < dy {
        r.velocity_y += speed;
        if r.velocity_y < 0.0 && dy > 0.0 {
            r.velocity_y += speed;
        }
    } else if r.velocity_y > dy {
        r.velocity_y -= speed;
        if r.velocity_y > 0.0 && dy < 0.0 {
            r.velocity_y -= speed;
        }
    }
}

pub(in crate::npc) fn add_net_offset(r: &mut NpcRecord) {
    r.position_x += r.net_offset_x;
    r.position_y += r.net_offset_y;
}
pub(in crate::npc) fn sub_net_offset(r: &mut NpcRecord) {
    r.position_x -= r.net_offset_x;
    r.position_y -= r.net_offset_y;
}

// ---------------------------------------------------------------------------------------------------------------------
// Test support.

#[cfg(test)]
pub(in crate::npc) mod test {
    use super::*;

    pub fn world() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 1200.0, position_y: 900.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, stat_life: 100, stat_life_max2: 100, ..NpcPlayer::default() };
        let mut ns = vec![NpcPeer::default(); NPC_SLOTS];
        for (i, n) in ns.iter_mut().enumerate() {
            n.index = i as i32;
        }
        (ps, ns)
    }

    pub fn npc(style: i32, ty: i32) -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: ty,
            ai_style: style,
            who_am_i: 5,
            position_x: 1000.0,
            position_y: 1000.0,
            width: 30,
            height: 30,
            direction: 1,
            target: 255,
            old_target: 255,
            life: 100,
            life_max: 100,
            def_life_max: 100,
            def_damage: 20,
            def_defense: 10,
            damage: 20,
            defense: 10,
            scale: 1.0,
            time_left: 750,
            ..NpcRecord::default()
        }
    }

    /// Run one AI call with `advance`; `host` answers every command (it may edit the record, as the C# repack does).
    pub fn run(
        advance: fn(&mut NpcAiState, Option<&NpcHostResult>, &NpcContext, &mut UnifiedRandom) -> Result<NpcCommand, i32>,
        record: NpcRecord,
        input: NpcAiInput,
        tables: &(Vec<NpcPlayer>, Vec<NpcPeer>),
        seed: i32,
        mut host: impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult,
    ) -> (NpcRecord, Vec<NpcCommand>) {
        let ctx = NpcContext { input: &input, players: &tables.0, npcs: &tables.1 };
        let mut rng = UnifiedRandom::new(seed);
        let style = record.ai_style;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: style, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 400, "runaway pump");
            let h = host(&c, &mut state.record);
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    /// An open 200 x 200 native grid (every cell present, nothing solid); hold it while `f` runs.
    pub fn with_grid<T>(f: impl FnOnce() -> T) -> T {
        let _g = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let (w, h) = (200i32, 200i32);
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(w, h, std::mem::size_of::<crate::tile_grid::TileRecord>() as i32, &mut tiles), 0);
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(zero.as_ptr(), zero.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(zero.as_ptr(), 1024, 18), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_no_attach_rules(zero.as_ptr(), 1024), 0);
        for i in 0..(w * h) as usize {
            unsafe { *tiles.add(i) = crate::tile_grid::TileRecord { present: 1, ..crate::tile_grid::TileRecord::default() } }
        }
        f()
    }

    /// World input for a grid test.
    pub fn grid_input() -> NpcAiInput {
        NpcAiInput { max_tiles_x: 200, max_tiles_y: 200, world_surface: 100.0, rock_layer: 150.0, bottom_world: 3200.0, ..NpcAiInput::default() }
    }

    pub fn ok(_: &NpcCommand, _: &mut NpcRecord) -> NpcHostResult {
        NpcHostResult::default()
    }

    pub fn ids(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
        cs.iter().map(|c| (c.kind, c.ints[0])).collect()
    }
}
