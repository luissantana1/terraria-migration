//! Small shared helpers for the styles ported together with style 6 (6, 59, 60, 70, 75, 102, 110, 125): the pump
//! driver, command builders, native draws and FNA math. Private to `npc`; no shared file depends on it.

use crate::npc::*;
use crate::unified_random::UnifiedRandom;

/// The phase a finished call parks in.
pub(in crate::npc) const PH_DONE: u16 = u16::MAX;
/// Resume here to end the call right after the host command (`return` after a host call).
pub(in crate::npc) const PH_FINISH: u16 = u16::MAX - 1;

pub(in crate::npc) type StepFn = fn(&mut NpcAiState, &mut Option<NpcHostResult>, &NpcContext, &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32>;

/// The common `advance`: phase 0 is the start (no host answer), every resume carries the answer of the yield that
/// named the phase. `step` returns `Ok(None)` to continue with the next phase and `Ok(Some)` to yield.
pub(in crate::npc) fn drive(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom, step: StepFn) -> Result<NpcCommand, i32> {
    let mut host = host.copied();
    if host.is_none() != (state.phase == 0) || state.phase == PH_DONE {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    for _ in 0..100_000 {
        if state.phase == PH_FINISH {
            return Ok(finish(state)?.unwrap_or_default());
        }
        if let Some(c) = step(state, &mut host, ctx, rng)? {
            return Ok(c);
        }
    }
    Err(NPC_ERR_BAD_STATE)
}

pub(in crate::npc) fn answer(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
}

pub(in crate::npc) fn yield_cmd(state: &mut NpcAiState, resume: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = resume;
    state.waiting = c.kind;
    Ok(Some(c))
}

pub(in crate::npc) fn finish(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

/// Continue with `next` (no yield).
pub(in crate::npc) fn goto(state: &mut NpcAiState, next: u16) -> Result<Option<NpcCommand>, i32> {
    state.phase = next;
    Ok(None)
}

pub(in crate::npc) fn presentation(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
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

pub(in crate::npc) fn service(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    let mut c = presentation(id, ints, floats);
    c.kind = NPC_CMD_SERVICE;
    c
}

/// `NewNPC(GetSpawnSourceForNPCFromNPCAI(), x, y, type, start, ai0..ai3, target)`.
pub(in crate::npc) fn spawn_npc(x: i32, y: i32, ty: i32, start: i32, ai: [f32; 4], target: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
    c.ints[0] = x;
    c.ints[1] = y;
    c.ints[2] = ty;
    c.ints[3] = start;
    c.ints[4] = target;
    for (i, v) in ai.iter().enumerate() {
        c.floats[i] = *v;
    }
    c
}

/// `Projectile.NewProjectile(GetSpawnSource_ForProjectile(), x, y, vx, vy, type, damage, knockBack, owner, ai0, ai1, ai2)`.
#[allow(clippy::too_many_arguments)]
pub(in crate::npc) fn projectile(x: f32, y: f32, vx: f32, vy: f32, ty: i32, damage: i32, knock_back: f32, owner: i32, ai: [f32; 3]) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    for (i, v) in [x, y, vx, vy, knock_back, ai[0], ai[1], ai[2]].iter().enumerate() {
        c.floats[i] = *v;
    }
    c.ints[0] = ty;
    c.ints[1] = damage;
    c.ints[2] = owner;
    c
}

/// `SoundEngine.PlaySound(type, x, y, style)` (the legacy int overload, volume 1, pitch 0).
pub(in crate::npc) fn legacy_sound(ty: i32, x: i32, y: i32, style: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SOUND);
    for (i, v) in [ty, x, y, style].iter().enumerate() {
        c.ints[i] = *v;
    }
    c.floats[0] = 1.0;
    c
}

/// `NetMessage.SendData(msg, -1, -1, null, number, number2)`.
pub(in crate::npc) fn net_send(msg: i32, number: i32, number2: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c.floats[0] = number2;
    c
}

pub(in crate::npc) fn draw_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}
pub(in crate::npc) fn draw_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}
/// `Main.rand.NextFloat()`.
#[allow(dead_code)]
pub(in crate::npc) fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

pub(in crate::npc) fn bits_f(v: i32) -> f32 {
    f32::from_bits(v as u32)
}
pub(in crate::npc) fn f_bits(v: f32) -> i32 {
    v.to_bits() as i32
}

/// `(float)Math.Sqrt(x * x + y * y)` (Vector2.Length / Distance).
pub(in crate::npc) fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `Vector2.Normalize`.
pub(in crate::npc) fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inv = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inv, y * inv)
}

/// `v.SafeNormalize(def)`.
pub(in crate::npc) fn safe_normalize(x: f32, y: f32, def: (f32, f32)) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        def
    } else {
        normalize(x, y)
    }
}

/// `Utils.GetLerpValue(from, to, t, clamped)`.
pub(in crate::npc) fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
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

/// `MathHelper.Lerp`.
pub(in crate::npc) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax, clamped: true)`.
pub(in crate::npc) fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp(to_min, to_max, get_lerp_value(from_min, from_max, v, true))
}

pub(in crate::npc) const PI: f32 = std::f32::consts::PI;
pub(in crate::npc) const TWO_PI: f32 = std::f32::consts::PI * 2.0;

/// `MathHelper.WrapAngle`.
pub(in crate::npc) fn wrap_angle(mut a: f32) -> f32 {
    if a > -PI && a <= PI {
        return a;
    }
    a %= TWO_PI;
    if a <= -PI {
        return a + TWO_PI;
    }
    if a > PI {
        return a - TWO_PI;
    }
    a
}

/// `Utils.AngleTowards(cur, target, maxChange)`.
pub(in crate::npc) fn angle_towards(cur: f32, target: f32, max: f32) -> f32 {
    let mut cur = wrap_angle(cur);
    let target = wrap_angle(target);
    if cur < target {
        if target - cur > PI {
            cur += TWO_PI;
        }
    } else if cur - target > PI {
        cur -= TWO_PI;
    }
    cur += (target - cur).clamp(-max, max);
    wrap_angle(cur)
}

/// `Vector2.ToRotation()` / `(float)Math.Atan2(y, x)`.
pub(in crate::npc) fn atan2(y: f32, x: f32) -> f32 {
    (y as f64).atan2(x as f64) as f32
}

/// `float.ToRotationVector2()`.
pub(in crate::npc) fn rot_vec(f: f32) -> (f32, f32) {
    ((f as f64).cos() as f32, (f as f64).sin() as f32)
}

/// `NPC.EncourageDespawn`.
pub(in crate::npc) fn encourage_despawn(r: &mut NpcRecord, t: i32) {
    if r.time_left > t {
        r.time_left = t;
    }
    r.despawn_encouraged = 1;
}

/// `WorldGen.InWorld(x, y, fluff)`.
pub(in crate::npc) fn in_world(input: &NpcAiInput, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < input.max_tiles_x - fluff && y >= fluff && y < input.max_tiles_y - fluff
}

/// One tile (`None` for a null `Main.tile` entry or outside the grid).
pub(in crate::npc) fn tile(x: i32, y: i32) -> Result<Option<crate::tile_grid::GolfCell>, i32> {
    crate::tile_grid::projectile_golf_cell(x, y)
}

/// `WorldGen.SolidTile2(x, y)`.
pub(in crate::npc) fn solid_tile2(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid(1, x, y)
}

/// `WorldGen.SolidTile(x, y)`.
pub(in crate::npc) fn solid_tile(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid_tile(x, y)
}

/// `Collision.CanHitLine(p1, w1, h1, p2, w2, h2)`.
#[allow(clippy::too_many_arguments)]
pub(in crate::npc) fn can_hit_line(x1: f32, y1: f32, w1: i32, h1: i32, x2: f32, y2: f32, w2: i32, h2: i32, input: &NpcAiInput) -> Result<bool, i32> {
    crate::tile_grid::projectile_can_hit_line(x1, y1, w1, h1, x2, y2, w2, h2, input.max_tiles_x, input.max_tiles_y)
}

/// The target player row (`Main.player[target]`). Index 255 (a server with no players) is pristine's inactive dummy
/// player at the origin; any other index outside the table is an error.
pub(in crate::npc) fn target_player<'a>(r: &NpcRecord, ctx: &NpcContext<'a>) -> Result<&'a NpcPlayer, i32> {
    static DUMMY_255: std::sync::OnceLock<NpcPlayer> = std::sync::OnceLock::new();
    match ctx.player(r.target) {
        Some(p) => Ok(p),
        None if r.target == 255 => Ok(DUMMY_255.get_or_init(|| NpcPlayer { width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, index: 255, ..NpcPlayer::default() })),
        None => Err(NPC_ERR_TABLE),
    }
}

/// Test scaffolding shared by the styles' unit tests.
#[cfg(test)]
pub(in crate::npc) mod test_support {
    use super::*;

    pub fn test_tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 4000.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, stat_life: 100, stat_life_max2: 100, ..NpcPlayer::default() };
        let ns = (0..NPC_SLOTS).map(|i| NpcPeer { index: i as i32, ..NpcPeer::default() }).collect();
        (ps, ns)
    }

    /// Run one AI call; `host` answers every command (it may edit the record, as the C# loop's repack does).
    pub fn run(
        style: i32,
        record: NpcRecord,
        input: NpcAiInput,
        players: &[NpcPlayer],
        npcs: &[NpcPeer],
        seed: i32,
        mut host: impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult,
    ) -> Result<(NpcRecord, Vec<NpcCommand>), i32> {
        let ctx = NpcContext { input: &input, players, npcs };
        let mut rng = UnifiedRandom::new(seed);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: style, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = crate::npc::dispatch(&mut state, None, &ctx, &mut rng)?;
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 512, "runaway pump");
            let mut h = host(&c, &mut state.record);
            h.record = state.record;
            h.record_changed = 1;
            state.record = h.record;
            c = crate::npc::dispatch(&mut state, Some(&h), &ctx, &mut rng)?;
        }
        Ok((state.record, out))
    }

    pub fn ok(_: &NpcCommand, _: &mut NpcRecord) -> NpcHostResult {
        NpcHostResult::default()
    }

    pub fn ids(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
        cs.iter().map(|c| (c.kind, c.ints[0])).collect()
    }
}

/// `NPCAimedTarget` (kind 0 invalid, 1 player, 2 NPC).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::npc) struct Aimed {
    pub kind: i32,
    pub x: f32,
    pub y: f32,
    pub w: i32,
    pub h: i32,
    pub vx: f32,
    pub vy: f32,
}

impl Aimed {
    pub fn invalid(&self) -> bool {
        self.kind == 0
    }
    /// `Position + Size / 2f`.
    pub fn center(&self) -> (f32, f32) {
        (self.x + fna_div(self.w as f32, 2.0), self.y + fna_div(self.h as f32, 2.0))
    }
}

/// `NPC.GetTargetData()`.
pub(in crate::npc) fn target_data(r: &NpcRecord, ctx: &NpcContext) -> Result<Aimed, i32> {
    if !has_valid_target(r, ctx) {
        return Ok(Aimed::default());
    }
    if ctx.input.uses_new_targeting != 0 && r.has_npc_target() {
        let n = ctx.npc(r.translated_target_index()).ok_or(NPC_ERR_TABLE)?;
        return Ok(Aimed { kind: 2, x: n.position_x, y: n.position_y, w: n.width, h: n.height, vx: n.velocity_x, vy: n.velocity_y });
    }
    let p = target_player(r, ctx)?;
    Ok(Aimed { kind: 1, x: p.position_x, y: p.position_y, w: p.width, h: p.height, vx: p.velocity_x, vy: p.velocity_y })
}
