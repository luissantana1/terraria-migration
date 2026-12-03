//! Style 3 helpers: host answers, command builders, draws, player/peer lookups, tile cells on the native grid, and the
//! FNA vector math the fighters use.

use super::*;

pub(crate) type Step = Result<Flow, i32>;

/// The host answer of the yield this phase resumes (taken once).
pub(crate) fn take(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
}

pub(crate) fn flag(state: &NpcAiState, bit: i32) -> bool {
    state.extra[0] & bit != 0
}
pub(crate) fn set_flag(state: &mut NpcAiState, bit: i32, on: bool) {
    if on {
        state.extra[0] |= bit;
    } else {
        state.extra[0] &= !bit;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Commands.

pub(crate) fn pres(id: i32, i1: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = id;
    c.ints[1] = i1;
    c
}

pub(crate) fn svc(id: i32, i1: i32, i2: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = i1;
    c.ints[2] = i2;
    c
}

pub(crate) fn svc_f(id: i32, f0: f32, f1: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.floats[0] = f0;
    c.floats[1] = f1;
    c
}

/// `SoundEngine.PlaySound(type, x, y, style)` (legacy ids; volume 1, pitch 0).
pub(crate) fn sound(ty: i32, x: i32, y: i32, style: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SOUND);
    c.ints[0] = ty;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = style;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

/// `Projectile.NewProjectile(GetSpawnSource_ForProjectile(), x, y, vx, vy, type, damage, knockBack, Main.myPlayer, ai0, ai1)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn projectile(state: &NpcAiState, x: f32, y: f32, vx: f32, vy: f32, ty: i32, damage: i32, knock_back: f32, ai0: f32, ai1: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats[0] = x;
    c.floats[1] = y;
    c.floats[2] = vx;
    c.floats[3] = vy;
    c.floats[4] = knock_back;
    c.floats[5] = ai0;
    c.floats[6] = ai1;
    c.floats[7] = 0.0;
    c.ints[0] = ty;
    c.ints[1] = damage;
    c.ints[2] = state.input.my_player;
    c.ints[3] = 0;
    c
}

/// `NPC.NewNPC(GetSpawnSourceForNPCFromNPCAI(), x, y, type, start, 0, 0, 0, 0, target)`.
pub(crate) fn spawn_npc(x: i32, y: i32, ty: i32, start: i32, target: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
    c.ints[0] = x;
    c.ints[1] = y;
    c.ints[2] = ty;
    c.ints[3] = start;
    c.ints[4] = target;
    c.ints[5] = 0;
    c
}

// ---------------------------------------------------------------------------------------------------------------------
// Draws (Main.rand, native stream).

pub(crate) fn nmax(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}
pub(crate) fn nrange(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}
/// `UnifiedRandom.NextFloat()`: `(float)NextDouble()`.
pub(crate) fn nfloat(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}
/// `Utils.RandomVector2(random, min, max)`.
pub(crate) fn random_vector2(rng: &mut UnifiedRandom, min: f32, max: f32) -> (f32, f32) {
    let x = (max - min) * (rng.next_double() as f32) + min;
    let y = (max - min) * (rng.next_double() as f32) + min;
    (x, y)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entities.

/// `Main.player[index]`. Index 255 is the managed dummy player (inactive, default size at the origin); anything
/// outside 0..=255 throws in pristine and is an error here.
pub(crate) fn tp(ctx: &NpcContext, index: i32) -> Result<NpcPlayer, i32> {
    if index == 255 {
        return Ok(NpcPlayer { index: 255, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() });
    }
    ctx.player(index).copied().ok_or(NPC_ERR_TABLE)
}

/// `Main.npc[index]`: index 200 is the managed dummy (inactive); outside 0..=200 is an error.
pub(crate) fn peer(ctx: &NpcContext, index: i32) -> Result<NpcPeer, i32> {
    if index == NPC_SLOTS as i32 {
        return Ok(NpcPeer { index, ..NpcPeer::default() });
    }
    ctx.npc(index).copied().ok_or(NPC_ERR_TABLE)
}

/// `NPC.CountNPCS(type)` over the context table.
pub(crate) fn count_npcs(ctx: &NpcContext, ty: i32) -> i32 {
    ctx.npcs.iter().filter(|n| n.active != 0 && n.npc_type == ty).count() as i32
}

pub(crate) fn top(r: &NpcRecord) -> (f32, f32) {
    (r.position_x + r.width as f32 / 2.0, r.position_y)
}
pub(crate) fn bottom(r: &NpcRecord) -> (f32, f32) {
    (r.position_x + r.width as f32 / 2.0, r.position_y + r.height as f32)
}
pub(crate) fn p_top(p: &NpcPlayer) -> (f32, f32) {
    (p.position_x + p.width as f32 / 2.0, p.position_y)
}
pub(crate) fn p_bottom(p: &NpcPlayer) -> (f32, f32) {
    (p.position_x + p.width as f32 / 2.0, p.position_y + p.height as f32)
}

/// `Rectangle.Intersects` of the NPC and player hitboxes (`(int)position`, size).
pub(crate) fn hitbox_intersects(r: &NpcRecord, p: &NpcPlayer) -> bool {
    let (ax, ay, aw, ah) = (p.position_x as i32, p.position_y as i32, p.width, p.height);
    let (bx, by, bw, bh) = (r.position_x as i32, r.position_y as i32, r.width, r.height);
    bx < ax + aw && ax < bx + bw && by < ay + ah && ay < by + bh
}

/// `Collision.CanHit(Center, 1, 1, player.Center, 1, 1)` and the other point forms.
pub(crate) fn can_hit_centers(r: &NpcRecord, p: &NpcPlayer, size: i32) -> Result<bool, i32> {
    let (cx, cy) = r.center();
    let (px, py) = p.center();
    can_hit_points(cx, cy, size, size, px, py, size, size)
}

/// `Collision.CanHit(player, this)` (the Entity overload with the player first).
pub(crate) fn can_hit_player_first(r: &NpcRecord, p: &NpcPlayer) -> Result<bool, i32> {
    can_hit_points(p.position_x, p.position_y, p.width, p.height, r.position_x, r.position_y, r.width, r.height)
}

/// `Collision.CanHitLine(p1, w1, h1, p2, w2, h2)` on the native grid.
#[allow(clippy::too_many_arguments)]
pub(crate) fn can_hit_line(input: &NpcAiInput, x1: f32, y1: f32, w1: i32, h1: i32, x2: f32, y2: f32, w2: i32, h2: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_can_hit_line(x1, y1, w1, h1, x2, y2, w2, h2, input.max_tiles_x, input.max_tiles_y)
}

/// `NPC.EncourageDespawn(t)`.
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

/// `NPC.AI_GlobalFiringDistanceCheck(shootPos, targetPos)`: the 1920x1200 view centered on the target (ToPoint
/// truncation), inflated by -50, contains the shooter point.
pub(crate) fn global_firing_distance_check(sx: f32, sy: f32, tx: f32, ty: f32) -> bool {
    let (tpx, tpy) = (tx as i32, ty as i32);
    let (w, h) = (1920, 1200);
    let (mut rx, mut ry, mut rw, mut rh) = (tpx - w / 2, tpy - h / 2, w, h);
    rx += 50;
    ry += 50;
    rw -= 100;
    rh -= 100;
    let (px, py) = (sx as i32, sy as i32);
    rx <= px && px < rx + rw && ry <= py && py < ry + rh
}

// ---------------------------------------------------------------------------------------------------------------------
// Vector math (FNA semantics: float components, Length/sqrt in double, `/ float` as a reciprocal multiply).

/// `Vector2.Length()`.
pub(crate) fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `(velocity * k + add) / d`.
pub(crate) fn blend(vx: f32, vy: f32, k: f32, ax: f32, ay: f32, d: f32) -> (f32, f32) {
    (fna_div(vx * k + ax, d), fna_div(vy * k + ay, d))
}

/// `Vector2.SafeNormalize(Vector2.Zero)`.
pub(crate) fn safe_normalize(x: f32, y: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        (0.0, 0.0)
    } else {
        xna_normalize(x, y)
    }
}

/// `Utils.GetChaseResults(chaser, speed, runner, runnerVelocity)`: `Some((interceptionTime, chaserVelocity))` when the
/// interception happens.
pub(crate) fn chase_results(cx: f32, cy: f32, speed: f32, rx: f32, ry: f32, rvx: f32, rvy: f32) -> Option<(f32, f32, f32)> {
    if cx == rx && cy == ry {
        return Some((0.0, 0.0, 0.0));
    }
    if speed <= 0.0 {
        return None;
    }
    let (vx, vy) = (cx - rx, cy - ry);
    let num = len(vx, vy);
    let num2 = len(rvx, rvy);
    let (time, ix, iy);
    if num2 == 0.0 {
        time = num / speed;
        ix = rx;
        iy = ry;
    } else {
        let a = speed * speed - num2 * num2;
        let b = 2.0 * (vx * rvx + vy * rvy);
        let c = -num * num;
        let disc = b * b - 4.0 * a * c;
        let (r2, r3);
        if disc > 0.0 {
            r2 = (-b + (disc as f64).sqrt() as f32) / (2.0 * a);
            r3 = (-b - (disc as f64).sqrt() as f32) / (2.0 * a);
        } else if disc < 0.0 {
            return None;
        } else {
            r2 = (-b + (disc as f64).sqrt() as f32) / (2.0 * a);
            r3 = r2;
        }
        if r2 < 0.0 && r3 < 0.0 {
            return None;
        }
        time = if r2 > 0.0 && r3 > 0.0 { r2.min(r3) } else { r2.max(r3) };
        ix = rx + rvx * time;
        iy = ry + rvy * time;
    }
    Some((time, fna_div(ix - cx, time), fna_div(iy - cy, time)))
}

/// `Utils.FactorAcceleration(velocity, time, descend, lenience)`.
pub(crate) fn factor_acceleration(vx: f32, vy: f32, time: f32, dx: f32, dy: f32, lenience: i32) -> (f32, f32) {
    let num = (time - lenience as f32).max(0.0);
    let s = num * num;
    let (ax, ay) = (fna_div(fna_div(dx * s, 2.0), time), fna_div(fna_div(dy * s, 2.0), time));
    (vx - ax, vy - ay)
}

/// The common walk: brake when over `max` on the ground, otherwise accelerate toward `direction` by `acc`.
pub(crate) fn walk(r: &mut NpcRecord, max: f32, acc: f32, brake: f32) {
    if r.velocity_x < -max || r.velocity_x > max {
        if r.velocity_y == 0.0 {
            r.velocity_x *= brake;
            r.velocity_y *= brake;
        }
    } else if r.velocity_x < max && r.direction == 1 {
        r.velocity_x += acc;
        if r.velocity_x > max {
            r.velocity_x = max;
        }
    } else if r.velocity_x > -max && r.direction == -1 {
        r.velocity_x -= acc;
        if r.velocity_x < -max {
            r.velocity_x = -max;
        }
    }
}

/// `if ((double)velocity.X > -0.1 && (double)velocity.X < 0.1) velocity.X = 0f;`
pub(crate) fn zero_small_vx(r: &mut NpcRecord, limit: f64) {
    if (r.velocity_x as f64) > -limit && (r.velocity_x as f64) < limit {
        r.velocity_x = 0.0;
    }
}

/// `Math.Sign(float)`: NaN throws in pristine.
pub(crate) fn sign(v: f32) -> Result<i32, i32> {
    if v.is_nan() {
        Err(NPC_ERR_BAD_STATE)
    } else if v > 0.0 {
        Ok(1)
    } else if v < 0.0 {
        Ok(-1)
    } else {
        Ok(0)
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Tiles.

/// One `Main.tile` cell with the tile-type tables it is read with.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Cell {
    /// false for a null `Main.tile` slot.
    pub present: bool,
    pub active: bool,
    pub nactive: bool,
    pub ty: u16,
    pub slope: u8,
    pub half: bool,
    pub wall: u16,
    pub solid: bool,
    pub solid_top: bool,
    pub platform: bool,
}

impl Cell {
    pub fn top_slope(&self) -> bool {
        self.slope == 1 || self.slope == 2
    }
}

/// `Main.tile[x, y]`: an error outside the array (pristine throws), an absent cell for a null slot.
pub(crate) fn cell(x: i32, y: i32) -> Result<Cell, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else {
        return Err(NPC_ERR_TABLE);
    };
    if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
        return Err(NPC_ERR_TABLE);
    }
    let t = grid.records[x as usize * grid.height + y as usize];
    if t.present == 0 {
        return Ok(Cell::default());
    }
    let ty = t.tile_type;
    let s = t.s_header;
    let ti = ty as usize;
    Ok(Cell {
        present: true,
        active: s & 0x20 != 0,
        nactive: s & 0x20 != 0 && s & 0x40 == 0,
        ty,
        slope: ((s & 0x7000) >> 12) as u8,
        half: s & 0x400 != 0,
        wall: t.wall,
        solid: grid.solid.get(ti).copied().unwrap_or(0) != 0,
        solid_top: grid.solid_top.get(ti).copied().unwrap_or(0) != 0,
        platform: grid.platforms.get(ti).copied().unwrap_or(0) != 0,
    })
}

/// `Collision.SolidTiles(startX, endX, startY, endY)` (the int overload, no top surfaces).
pub(crate) fn solid_tiles(input: &NpcAiInput, start_x: i32, end_x: i32, start_y: i32, end_y: i32) -> Result<bool, i32> {
    if start_x < 0 || end_x >= input.max_tiles_x || start_y < 0 || end_y >= input.max_tiles_y - 40 {
        return Ok(true);
    }
    for x in start_x..=end_x {
        for y in start_y..=end_y {
            let c = cell(x, y)?;
            if !c.present {
                return Ok(false);
            }
            if c.active && c.nactive && c.solid && !c.solid_top {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

// WorldGen.SolidTile* predicates on the native grid (tile_grid's WG_SOLID_TILE_* numbering).
pub(crate) fn wg_solid_tile(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid(0, x, y)
}
pub(crate) fn wg_solid_no_platforms(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid(3, x, y)
}
pub(crate) fn wg_solid_allow_bottom_slope(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid(5, x, y)
}

/// `WorldGen.InWorld(x, y, fluff)`.
pub(crate) fn in_world(input: &NpcAiInput, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= input.max_tiles_x - fluff || y < fluff || y >= input.max_tiles_y - fluff)
}

/// The facing test the shooters share: `(player.Center.X < Center.X && direction < 0) || (player.Center.X > Center.X &&
/// direction > 0)`.
pub(crate) fn facing(r: &NpcRecord, p: &NpcPlayer) -> bool {
    let (cx, _) = r.center();
    let (px, _) = p.center();
    (px < cx && r.direction < 0) || (px > cx && r.direction > 0)
}

/// `NPCID.Sets.CritterThatCanTurnOnPlayers`.
pub(crate) fn critter_that_can_turn_on_players(ty: i32) -> bool {
    crate::content_sets::npc::CRITTER_THAT_CAN_TURN_ON_PLAYERS.get(ty) != 0
}

/// `num58`: the stuck threshold (180 for type 120; no style 3 transform produces or leaves type 120).
pub(crate) fn num58(r: &NpcRecord) -> i32 {
    if r.npc_type == 120 {
        180
    } else {
        60
    }
}
