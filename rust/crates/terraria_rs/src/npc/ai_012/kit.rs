//! Shared plumbing for one porter's set of styles (12, 14, 19, 40, 47, 49, 79, 81, 83, 93, 95, 105, 112, 121): the
//! phase driver, command builders, native draws and the FNA/Terraria math helpers those styles use. Lives under style
//! 12's directory so it stays inside that porter's files; the other styles reach it as `super::ai_012::kit`.

use super::super::*;

pub(crate) const PH_END: u16 = u16::MAX;

/// One phase: `Ok(None)` continues with the next phase, `Ok(Some)` yields (or finishes, with DONE).
pub(crate) type Step = fn(&mut NpcAiState, &mut Option<NpcHostResult>, &NpcContext, &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32>;

/// The resumable driver every style of the set uses: phase 0 is the start (no host answer), every other phase is a
/// resume point (a host answer, consumed once by the phase that needs it).
pub(crate) fn drive(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom, step: Step) -> Result<NpcCommand, i32> {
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

/// Finish the call.
pub(crate) fn done(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = PH_END;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

/// Yield `c`; the call resumes at `resume` (never 0).
pub(crate) fn yld(state: &mut NpcAiState, resume: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    if resume == 0 || resume == PH_END {
        return Err(NPC_ERR_BAD_STATE);
    }
    state.phase = resume;
    state.waiting = c.kind;
    Ok(Some(c))
}

/// Continue at `next` without yielding.
pub(crate) fn goto(state: &mut NpcAiState, next: u16) -> Result<Option<NpcCommand>, i32> {
    state.phase = next;
    Ok(None)
}

/// The host answer of the phase that yielded.
pub(crate) fn answer(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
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

/// PRESENTATION `id`, args in i1.. and f0...
pub(crate) fn pres(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    with_args(NPC_CMD_PRESENTATION, id, ints, floats)
}

/// SERVICE `id`, args in i1.. and f0...
pub(crate) fn svc(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    with_args(NPC_CMD_SERVICE, id, ints, floats)
}

/// `Projectile.NewProjectile(GetSpawnSource_ForProjectile(), x, y, vx, vy, type, damage, knockBack, owner, ai0, ai1)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn proj(x: f32, y: f32, vx: f32, vy: f32, ty: i32, damage: i32, knock_back: f32, owner: i32, ai0: f32, ai1: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats = [x, y, vx, vy, knock_back, ai0, ai1, 0.0];
    c.ints[0] = ty;
    c.ints[1] = damage;
    c.ints[2] = owner;
    c
}

/// Legacy `SoundEngine.PlaySound(type, x, y, style)` (volume 1, pitch 0).
pub(crate) fn sound(ty: i32, x: i32, y: i32, style: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SOUND);
    c.ints[0] = ty;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = style;
    c.floats[0] = 1.0;
    c
}

/// `NPC.StrikeNPCNoInteraction(damage, knockBack, hitDirection)` on NPC `index`.
pub(crate) fn strike_no_interaction(index: i32, damage: i32, knock_back: f32, hit_direction: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_STRIKE_NPC);
    c.ints[0] = index;
    c.ints[1] = damage;
    c.ints[2] = hit_direction;
    c.ints[3] = 1;
    c.floats[0] = knock_back;
    c
}

// Native draws (Main.rand).
pub(crate) fn next_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}
pub(crate) fn next_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}
/// `Main.rand.NextFloat()`.
pub(crate) fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

/// `Main.npc[i]` from the context table; outside it (index 200 is the inactive dummy) a default, inactive row.
pub(crate) fn peer(ctx: &NpcContext, index: i32) -> NpcPeer {
    ctx.npc(index).copied().unwrap_or_default()
}

/// `Main.player[i]`; outside the table a default (inactive) row, as the dummy player 255 reads.
pub(crate) fn player(ctx: &NpcContext, index: i32) -> NpcPlayer {
    ctx.player(index).copied().unwrap_or_default()
}

/// `(float)Math.Sqrt(x * x + y * y)` with the float sum (`Vector2.Length`, `Vector2.Distance`).
pub(crate) fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `Vector2.Normalize`.
pub(crate) fn normalize(x: f32, y: f32) -> (f32, f32) {
    xna_normalize(x, y)
}

/// `Utils.SafeNormalize(v, default)`.
pub(crate) fn safe_normalize(x: f32, y: f32, def: (f32, f32)) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        def
    } else {
        xna_normalize(x, y)
    }
}

/// `MathHelper.Lerp`.
pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `MathHelper.Clamp`.
pub(crate) fn clamp(v: f32, min: f32, max: f32) -> f32 {
    let v = if v > max { max } else { v };
    if v < min {
        min
    } else {
        v
    }
}

/// `MathHelper.WrapAngle`.
pub(crate) fn wrap_angle(angle: f32) -> f32 {
    let pi = std::f32::consts::PI;
    if angle > -pi && angle <= pi {
        return angle;
    }
    let a = angle % std::f32::consts::TAU;
    if a <= -pi {
        a + std::f32::consts::TAU
    } else if a > pi {
        a - std::f32::consts::TAU
    } else {
        a
    }
}

/// `Utils.AngleLerp`.
pub(crate) fn angle_lerp(cur: f32, target: f32, amount: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let angle = if target < cur {
        let n = target + tau;
        if n - cur > cur - target {
            lerp(cur, target, amount)
        } else {
            lerp(cur, n, amount)
        }
    } else if !(target > cur) {
        return cur;
    } else {
        let n = target - tau;
        if target - cur > cur - n {
            lerp(cur, n, amount)
        } else {
            lerp(cur, target, amount)
        }
    };
    wrap_angle(angle)
}

/// `Utils.AngleTowards`.
pub(crate) fn angle_towards(cur: f32, target: f32, max_change: f32) -> f32 {
    let pi = std::f32::consts::PI;
    let mut cur = wrap_angle(cur);
    let target = wrap_angle(target);
    if cur < target {
        if target - cur > pi {
            cur += pi * 2.0;
        }
    } else if cur - target > pi {
        cur -= pi * 2.0;
    }
    cur += clamp(target - cur, 0.0 - max_change, max_change);
    wrap_angle(cur)
}

/// `float.ToRotationVector2()`.
pub(crate) fn rot_vec(f: f32) -> (f32, f32) {
    ((f as f64).cos() as f32, (f as f64).sin() as f32)
}

/// `Utils.Vector2FromElipse(angleVector, elipseSizes)`.
pub(crate) fn vector2_from_elipse(angle: (f32, f32), sizes: (f32, f32)) -> (f32, f32) {
    if sizes == (0.0, 0.0) || angle == (0.0, 0.0) {
        return (0.0, 0.0);
    }
    let (ax, ay) = xna_normalize(angle.0, angle.1);
    let (nx, ny) = xna_normalize(sizes.0, sizes.1);
    let (ix, iy) = (1.0 / nx, 1.0 / ny);
    let (bx, by) = xna_normalize(ax * ix, ay * iy);
    // `angleVector * elipseSizes / 2f`: FNA's Vector2 / float is a reciprocal multiply.
    (fna_div(bx * sizes.0, 2.0), fna_div(by * sizes.1, 2.0))
}

/// `NPC.AI_GlobalFiringDistanceCheck`: the shooter inside the max world view (1920 x 1200) around the target, shrunk
/// by 50 on every side.
pub(crate) fn firing_distance_ok(shoot: (f32, f32), target: (f32, f32)) -> bool {
    let (tx, ty) = (target.0 as i32, target.1 as i32);
    let (x, y, w, h) = (tx - 1920 / 2 + 50, ty - 1200 / 2 + 50, 1920 - 100, 1200 - 100);
    let (px, py) = (shoot.0 as i32, shoot.1 as i32);
    x <= px && px < x + w && y <= py && py < y + h
}

/// `NPC.EncourageDespawn`.
pub(crate) fn encourage_despawn(r: &mut NpcRecord, despawn_time: i32) {
    if r.time_left > despawn_time {
        r.time_left = despawn_time;
    }
    r.despawn_encouraged = 1;
}

/// `NPC.SimpleFlyMovement`.
pub(crate) fn simple_fly_movement(r: &mut NpcRecord, desired: (f32, f32), move_speed: f32) {
    if r.velocity_x < desired.0 {
        r.velocity_x += move_speed;
        if r.velocity_x < 0.0 && desired.0 > 0.0 {
            r.velocity_x += move_speed;
        }
    } else if r.velocity_x > desired.0 {
        r.velocity_x -= move_speed;
        if r.velocity_x > 0.0 && desired.0 < 0.0 {
            r.velocity_x -= move_speed;
        }
    }
    if r.velocity_y < desired.1 {
        r.velocity_y += move_speed;
        if r.velocity_y < 0.0 && desired.1 > 0.0 {
            r.velocity_y += move_speed;
        }
    } else if r.velocity_y > desired.1 {
        r.velocity_y -= move_speed;
        if r.velocity_y > 0.0 && desired.1 < 0.0 {
            r.velocity_y -= move_speed;
        }
    }
}

/// `Entity.Center = v`.
pub(crate) fn set_center(r: &mut NpcRecord, x: f32, y: f32) {
    r.position_x = x - r.width as f32 / 2.0;
    r.position_y = y - r.height as f32 / 2.0;
}

/// `Entity.Hitbox` as (x, y, w, h).
pub(crate) fn hitbox(r: &NpcRecord) -> (i32, i32, i32, i32) {
    (r.position_x as i32, r.position_y as i32, r.width, r.height)
}

/// `Rectangle.Intersects`.
pub(crate) fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    pub(crate) fn kit_tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 1000.0, position_y: 900.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, stat_life: 100, stat_life_max2: 100, ..NpcPlayer::default() };
        let mut ns = vec![NpcPeer::default(); NPC_SLOTS];
        for (i, n) in ns.iter_mut().enumerate() {
            n.index = i as i32;
        }
        (ps, ns)
    }

    pub(crate) fn record(style: i32, ty: i32) -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: ty,
            net_id: ty,
            ai_style: style,
            who_am_i: 5,
            position_x: 1100.0,
            position_y: 1000.0,
            width: 40,
            height: 40,
            direction: 1,
            direction_y: 1,
            target: 0,
            old_target: 0,
            life: 1000,
            life_max: 1000,
            def_life_max: 1000,
            damage: 20,
            def_damage: 20,
            scale: 1.0,
            time_left: 750,
            ..NpcRecord::default()
        }
    }

    /// Run one AI call; `host` answers each command and may edit the record (the C# loop repacks it).
    pub(crate) fn run(
        style: i32,
        record: NpcRecord,
        input: NpcAiInput,
        ps: &[NpcPlayer],
        ns: &[NpcPeer],
        seed: i32,
        advance: fn(&mut NpcAiState, Option<&NpcHostResult>, &NpcContext, &mut UnifiedRandom) -> Result<NpcCommand, i32>,
        mut host: impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult,
    ) -> (NpcRecord, Vec<NpcCommand>) {
        let ctx = NpcContext { input: &input, players: ps, npcs: ns };
        let mut rng = UnifiedRandom::new(seed);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: style, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 200, "runaway pump");
            let h = host(&c, &mut state.record);
            let h = NpcHostResult { record: state.record, record_changed: 1, ..h };
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    pub(crate) fn ok(_: &NpcCommand, _: &mut NpcRecord) -> NpcHostResult {
        NpcHostResult::default()
    }

    pub(crate) fn ids(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
        cs.iter().map(|c| (c.kind, c.ints[0])).collect()
    }
}
