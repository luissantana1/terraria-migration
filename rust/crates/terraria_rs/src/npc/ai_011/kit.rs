//! Shared helpers for the styles ported in one batch with style 11 (11, 26, 32, 43, 45, 46, 50, 56, 61, 62, 76, 80, 82,
//! 91, 123). Each of those styles is a phase machine driven by [`drive`]: a step function runs one phase and either
//! continues (`Ok(None)`) or yields a host command (`Ok(Some)`), with the resume phase stored in `state.phase`.

#![allow(dead_code)]

use super::super::*;

pub(crate) type Step = Result<Option<NpcCommand>, i32>;
pub(crate) type StepFn = fn(&mut NpcAiState, &mut Option<NpcHostResult>, &NpcContext, &mut UnifiedRandom) -> Step;

/// The phase every style ends in (never resumed: the host stops at DONE).
pub(crate) const PH_END: u16 = 999;

/// Run phases until one yields. A start has no host answer and phase 0; a resume has both an answer and phase != 0.
pub(crate) fn drive(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom, step: StepFn) -> Result<NpcCommand, i32> {
    let mut host = host.copied();
    if host.is_none() != (state.phase == 0) || state.phase == PH_END {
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

pub(crate) fn yld(state: &mut NpcAiState, resume: u16, c: NpcCommand) -> Step {
    state.phase = resume;
    state.waiting = c.kind;
    Ok(Some(c))
}

pub(crate) fn goto(state: &mut NpcAiState, phase: u16) -> Step {
    state.phase = phase;
    Ok(None)
}

pub(crate) fn done(state: &mut NpcAiState) -> Step {
    state.phase = PH_END;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

/// The answer of the command the previous phase yielded.
pub(crate) fn answer(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
}

pub(crate) fn cmd(kind: u16, ints: &[i32], floats: &[f32]) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    for (i, v) in ints.iter().take(8).enumerate() {
        c.ints[i] = *v;
    }
    for (i, v) in floats.iter().take(8).enumerate() {
        c.floats[i] = *v;
    }
    c
}

/// PRESENTATION: ints[0] = id, ints[1..] = `ints`, floats[0..] = `floats`.
pub(crate) fn pres(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    let mut c = cmd(NPC_CMD_PRESENTATION, &[id], floats);
    for (i, v) in ints.iter().take(7).enumerate() {
        c.ints[i + 1] = *v;
    }
    c
}

/// SERVICE: ints[0] = id, ints[1..] = `ints`, floats[0..] = `floats`.
pub(crate) fn svc(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    let mut c = pres(id, ints, floats);
    c.kind = NPC_CMD_SERVICE;
    c
}

/// `SoundEngine.PlaySound(type, x, y, style)` (legacy int overload, volume 1, pitch 0).
pub(crate) fn sound(ty: i32, x: i32, y: i32, style: i32) -> NpcCommand {
    cmd(NPC_CMD_SOUND, &[ty, x, y, style], &[1.0, 0.0])
}

/// `Projectile.NewProjectile(GetSpawnSource_ForProjectile(), x, y, vx, vy, type, damage, kb, Main.myPlayer, ai0, ai1, ai2)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn proj(input: &NpcAiInput, x: f32, y: f32, vx: f32, vy: f32, ty: i32, damage: i32, kb: f32, ai0: f32, ai1: f32) -> NpcCommand {
    cmd(NPC_CMD_SPAWN_PROJECTILE, &[ty, damage, input.my_player, 0], &[x, y, vx, vy, kb, ai0, ai1, 0.0])
}

/// `StrikeNPCNoInteraction(damage, knockBack, hitDirection)` on this NPC.
pub(crate) fn strike_self(r: &NpcRecord, damage: i32, kb: f32, dir: i32) -> NpcCommand {
    cmd(NPC_CMD_STRIKE_NPC, &[r.who_am_i, damage, dir, 1, 0], &[kb])
}

/// `NetMessage.SendData(msg, -1, -1, null, number, number2)`.
pub(crate) fn net_send(msg: i32, number: i32, number2: f32) -> NpcCommand {
    cmd(NPC_CMD_NET_SEND, &[msg, -1, -1, number, 0, 0, 0], &[number2, 0.0, 0.0])
}

// Main.rand, natively.
pub(crate) fn nmax(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}
pub(crate) fn nrange(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}
/// `Main.rand.NextFloat()`: `(float)NextDouble()`.
pub(crate) fn nfloat(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

// Math, as the C# computes it.
/// `(float)Math.Sqrt(x * x + y * y)` (the sum in float, the root in double); also `Vector2.Length`/`Distance`.
pub(crate) fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}
pub(crate) fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    len(a.0 - b.0, a.1 - b.1)
}
/// `MathHelper.Lerp`.
pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// `MathHelper.Clamp`.
pub(crate) fn clampf(v: f32, min: f32, max: f32) -> f32 {
    let v = if v > max { max } else { v };
    if v < min {
        min
    } else {
        v
    }
}
/// `Math.Sign(float)` (0 for 0 and NaN-free inputs).
pub(crate) fn signf(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}
/// `Vector2.Normalize()` (FNA): NaN for the zero vector, as in the C#.
pub(crate) fn normalize(x: f32, y: f32) -> (f32, f32) {
    xna_normalize(x, y)
}
/// `Vector2.SafeNormalize(default)`.
pub(crate) fn safe_normalize(x: f32, y: f32, dx: f32, dy: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        (dx, dy)
    } else {
        xna_normalize(x, y)
    }
}
/// `Vector2 / float`.
pub(crate) fn vdiv(x: f32, y: f32, d: f32) -> (f32, f32) {
    (fna_div(x, d), fna_div(y, d))
}
/// `Vector2.Lerp`.
pub(crate) fn vlerp(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (lerp(a.0, b.0, t), lerp(a.1, b.1, t))
}
/// `MathHelper.WrapAngle`.
pub(crate) fn wrap_angle(angle: f32) -> f32 {
    let pi = std::f64::consts::PI as f32;
    let two_pi = (std::f64::consts::PI * 2.0) as f32;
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
/// `Utils.AngleLerp`.
pub(crate) fn angle_lerp(cur: f32, target: f32, amount: f32) -> f32 {
    let two_pi = std::f32::consts::PI * 2.0;
    let angle;
    if target < cur {
        let num = target + two_pi;
        angle = if num - cur > cur - target { lerp(cur, target, amount) } else { lerp(cur, num, amount) };
    } else {
        if !(target > cur) {
            return cur;
        }
        let num = target - two_pi;
        angle = if target - cur > cur - num { lerp(cur, num, amount) } else { lerp(cur, target, amount) };
    }
    wrap_angle(angle)
}
/// `Utils.GetLerpValue`.
pub(crate) fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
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
/// `Utils.Remap(float...)`, clamped.
pub(crate) fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp(to_min, to_max, get_lerp_value(from_min, from_max, v, true))
}

/// `NPC.EncourageDespawn`.
pub(crate) fn encourage_despawn(r: &mut NpcRecord, t: i32) {
    if r.time_left > t {
        r.time_left = t;
    }
    r.despawn_encouraged = 1;
}

/// `Main.IsItDay()`.
pub(crate) fn is_it_day(input: &NpcAiInput) -> bool {
    input.remix_world == 0 && input.day_time != 0
}

/// `WorldGen.InWorld(x, y, fluff)`.
pub(crate) fn in_world(input: &NpcAiInput, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= input.max_tiles_x - fluff || y < fluff || y >= input.max_tiles_y - fluff)
}

/// `Main.player[i]`: the table row, or `Main.player[255]`'s blank dummy (inactive, at the origin, 20 x 42).
pub(crate) fn player(ctx: &NpcContext, i: i32) -> NpcPlayer {
    match ctx.player(i) {
        Some(p) => *p,
        None => NpcPlayer { index: i, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() },
    }
}

/// `NPC.CountNPCS(type)` over the peer table.
pub(crate) fn count_npcs(ctx: &NpcContext, ty: i32) -> i32 {
    ctx.npcs.iter().filter(|n| n.active != 0 && n.npc_type == ty).count() as i32
}

/// One tile as the AI code reads it; a null or out-of-grid entry reads as an empty `new Tile()`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Cell {
    pub nactive: bool,
    pub active: bool,
    pub solid: bool,
    pub solid_top: bool,
    pub half: bool,
    pub slope: u8,
}

impl Cell {
    pub fn top_slope(&self) -> bool {
        self.slope == 1 || self.slope == 2
    }
    /// `nactive() && Main.tileSolid[type]`.
    pub fn solid_on(&self) -> bool {
        self.nactive && self.solid
    }
    /// `nactive() && Main.tileSolid[type] && !Main.tileSolidTop[type]`.
    pub fn solid_block(&self) -> bool {
        self.nactive && self.solid && !self.solid_top
    }
}

pub(crate) fn cell(x: i32, y: i32) -> Result<Cell, i32> {
    Ok(match crate::tile_grid::projectile_golf_cell(x, y)? {
        Some(c) => Cell { nactive: c.nactive, active: c.active, solid: c.solid, solid_top: c.solid_top, half: c.half, slope: c.slope },
        None => Cell::default(),
    })
}

/// `WorldGen.SolidTile(x, y)`.
pub(crate) fn solid_tile(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid_tile(x, y)
}

/// `Vector2.ToTileCoordinates`.
pub(crate) fn to_tile(x: f32, y: f32) -> (i32, i32) {
    ((x as i32) >> 4, (y as i32) >> 4)
}

/// `NPC.FindClosestPlayer(out distance)`.
pub(crate) fn find_closest_player(r: &NpcRecord, ctx: &NpcContext) -> (i32, f32) {
    let c = r.center();
    let mut best = f32::MAX;
    let mut idx = -1;
    for pass in 0..2 {
        for (i, p) in ctx.players.iter().enumerate().take(PLAYER_SLOTS) {
            let ok = if pass == 0 { p.active != 0 && p.dead == 0 && p.ghost == 0 } else { p.active != 0 };
            if ok {
                let pc = p.center();
                let dx = c.0 - pc.0;
                let dy = c.1 - pc.1;
                let d = dx * dx + dy * dy;
                if d < best {
                    best = d;
                    idx = i as i32;
                }
            }
        }
        if idx >= 0 {
            break;
        }
    }
    (idx, (best as f64).sqrt() as f32)
}

/// `NPC.GetTargetData()` (tank pets ignored): (valid, is_player, position, size) of the target.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Aim {
    pub valid: bool,
    pub player: bool,
    pub x: f32,
    pub y: f32,
    pub w: i32,
    pub h: i32,
}

impl Aim {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w as f32 * 0.5, self.y + self.h as f32 * 0.5)
    }
    /// `Hitbox`: `new Rectangle((int)position.X, (int)position.Y, width, height)`.
    pub fn hitbox(&self) -> (i32, i32, i32, i32) {
        (self.x as i32, self.y as i32, self.w, self.h)
    }
}

pub(crate) fn target_data(r: &NpcRecord, ctx: &NpcContext) -> Aim {
    if !has_valid_target(r, ctx) {
        return Aim::default();
    }
    if ctx.input.uses_new_targeting != 0 && r.has_npc_target() {
        if let Some(n) = ctx.npc(r.translated_target_index()) {
            return Aim { valid: true, player: false, x: n.position_x, y: n.position_y, w: n.width, h: n.height };
        }
        return Aim::default();
    }
    let p = player(ctx, r.target);
    Aim { valid: true, player: true, x: p.position_x, y: p.position_y, w: p.width, h: p.height }
}

/// A fresh state for tests.
#[cfg(test)]
pub(crate) mod testkit {
    use super::*;

    pub fn world(px: f32, py: f32) -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: px, position_y: py, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, stat_life: 100, stat_life_max2: 100, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    pub fn npc(style: i32, ty: i32, x: f32, y: f32, w: i32, h: i32) -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: ty,
            ai_style: style,
            position_x: x,
            position_y: y,
            width: w,
            height: h,
            direction: 1,
            target: 0,
            old_target: 0,
            life: 1000,
            life_max: 1000,
            def_life_max: 1000,
            def_damage: 30,
            def_defense: 10,
            damage: 30,
            defense: 10,
            scale: 1.0,
            time_left: 750,
            home_tile_x: -1,
            home_tile_y: -1,
            ..NpcRecord::default()
        }
    }

    /// Run one AI call; `host` answers every command. Returns the record and the commands.
    pub fn run(style: i32, record: NpcRecord, input: NpcAiInput, ps: &[NpcPlayer], ns: &[NpcPeer], seed: i32, mut host: impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult) -> (NpcRecord, Vec<NpcCommand>) {
        let ctx = NpcContext { input: &input, players: ps, npcs: ns };
        let mut rng = UnifiedRandom::new(seed);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: style, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = dispatch(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 256, "runaway pump");
            let mut h = host(&c, &mut state.record);
            h.record = state.record;
            h.record_changed = 1;
            state.record = h.record;
            c = dispatch(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    /// Install a `w` x `h` native tile grid whose cells with `solid(x, y)` hold a solid block (type 1); hold the guard
    /// for the test.
    pub fn grid(w: usize, h: usize, solid: impl Fn(usize, usize) -> bool) -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(w as i32, h as i32, std::mem::size_of::<crate::tile_grid::TileRecord>() as i32, &mut tiles), 0);
        let mut solid_rule = [0u8; 700];
        solid_rule[1] = 1;
        let zero = [0u8; 700];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid_rule.as_ptr(), zero.as_ptr(), 700), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(zero.as_ptr(), 700, 18), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_no_attach_rules(zero.as_ptr(), 700), 0);
        for x in 0..w {
            for y in 0..h {
                let on = solid(x, y);
                unsafe {
                    *tiles.add(x * h + y) = crate::tile_grid::TileRecord { present: 1, tile_type: if on { 1 } else { 0 }, s_header: if on { 0x20 } else { 0 }, ..crate::tile_grid::TileRecord::default() };
                }
            }
        }
        guard
    }

    pub fn ok(_: &NpcCommand, _: &mut NpcRecord) -> NpcHostResult {
        NpcHostResult::default()
    }

    pub fn kinds(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
        cs.iter().map(|c| (c.kind, c.ints[0])).collect()
    }
}
