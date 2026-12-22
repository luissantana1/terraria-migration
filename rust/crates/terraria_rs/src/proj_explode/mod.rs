//! Plan 72, 10b-9f part 1: a projectile's blast on tiles and walls, native. `Projectile.Kill_ExplodeTiles` (pristine Projectile.cs
//! 79014-79396), `ExplodeTiles` (80473-80522), `ShouldWallExplode` (80377-80393), `CanExplodeTile` (80401-80471) and
//! `ExplodeCrackedTiles` (80524-80544).
//!
//! The decisions, the blast geometry and the per-type tables are here. The managed game stays behind [`ExplodeEnv`]: the tile reads
//! (`Main.tile`, so the native grid when it is live), the tile sets (`Main.tileDungeon`, `TileID.Sets.BasicChest`,
//! `TileID.Sets.CrackedBricks`; mod-extendable), `Main.rand`, and the world writes made in place (`WorldGen.KillTile`, `KillWall`,
//! `PlaceTile`, `SlopeTile`, `Convert`, `NetMessage.SendData(17, ...)`, `Item.RequestNewItem`, the sound and dust of the
//! 736-738 types, `AchievementsHelper.CurrentlyMining`).

pub mod ffi;

/// One tile as [`ExplodeEnv::tile`] returns it (`None` for a null entry of `Main.tile`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub ty: i32,
    pub active: bool,
    pub nactive: bool,
    pub half_brick: bool,
    pub slope: i32,
}

/// `Item.RequestNewItem` flag bits.
pub mod item_flag {
    /// The position is `Center + new Vector2(0f, -2f)` (else `Center`).
    pub const OFFSET_UP: i32 = 1;
    /// `NewItemOwnership.ReserveForLocalPlayer` (else `None`).
    pub const RESERVE_LOCAL: i32 = 2;
    /// `velocity: Vector2.Zero` is passed (else the default `null`).
    pub const ZERO_VELOCITY: i32 = 4;
}

/// The host side.
pub trait ExplodeEnv {
    fn rand_next(&mut self, max: i32) -> i32;
    /// `Main.tile[i, j]`; `None` for a null entry.
    fn tile(&mut self, i: i32, j: i32) -> Option<Tile>;
    /// `Main.tile[i, j]` read the way vanilla reads it without a null check: the host raises the `NullReferenceException` of a null
    /// entry (and answers a default tile).
    fn tile_strict(&mut self, i: i32, j: i32) -> Tile;
    /// `Main.tile[i, j].wall`; `None` for a null entry.
    fn wall(&mut self, i: i32, j: i32) -> Option<i32>;
    /// `Main.tile[i, j].wall` without a null check (as [`ExplodeEnv::tile_strict`]).
    fn wall_strict(&mut self, i: i32, j: i32) -> i32;
    /// `Main.tile[i, j].frameY`.
    fn frame_y(&mut self, i: i32, j: i32) -> i32;
    /// `Main.tileDungeon[t] || TileID.Sets.BasicChest[t]`.
    fn dungeon_or_chest(&mut self, t: i32) -> bool;
    /// `TileID.Sets.CrackedBricks[t]`.
    fn cracked(&mut self, t: i32) -> bool;
    fn kill_tile(&mut self, i: i32, j: i32);
    fn kill_wall(&mut self, i: i32, j: i32);
    /// `NetMessage.SendData(17, -1, -1, null, kind, i, j, extra)`.
    fn send_tile(&mut self, kind: i32, i: i32, j: i32, extra: i32);
    /// `WorldGen.PlaceTile(i, j, t, mute: false, forced: true)`.
    fn place_tile(&mut self, i: i32, j: i32, t: i32) -> bool;
    /// `WorldGen.SlopeTile(i, j)`.
    fn slope_tile(&mut self, i: i32, j: i32);
    /// `WorldGen.BlockBelowMakesSandFall(i, j)`.
    fn block_below_makes_sand_fall(&mut self, i: i32, j: i32) -> bool;
    /// `WorldGen.SolidTile3(i, j)`.
    fn solid_tile3(&mut self, i: i32, j: i32) -> bool;
    /// `(double)(Center - Main.player[Player.FindClosest(position, width, height)].Center).Length() > (double)Main.MaxWorldViewSize.X * 0.75`.
    fn far_from_closest_player(&mut self) -> bool;
    /// `Item.RequestNewItem(GetItemSource_DropAsItem(), ..., t, stack, 0, ...)` with [`item_flag`] bits.
    fn request_item(&mut self, t: i32, stack: i32, flags: i32);
    /// `WorldGen.Convert(i, j, conversion, 4)`.
    fn convert(&mut self, i: i32, j: i32, conversion: i32);
    /// `AchievementsHelper.CurrentlyMining = on`.
    fn set_mining(&mut self, on: bool);
    /// `SoundEngine.PlaySound(SoundID.Item127, position)`.
    fn sound_item127(&mut self);
    /// `Dust.NewDust(position, 16, 16, t)`.
    fn dust16(&mut self, t: i32);
}

/// Flag bits of [`ExplodeCtx::flags`].
pub mod flag {
    /// `owner == Main.myPlayer`.
    pub const MINE: u32 = 1;
    pub const NO_DROP_ITEM: u32 = 2;
    /// `Main.getGoodWorld`.
    pub const GOOD_WORLD: u32 = 4;
    /// `Main.tenthAnniversaryWorld`.
    pub const TENTH: u32 = 8;
    /// `Main.remixWorld`.
    pub const REMIX: u32 = 16;
    /// `Main.hardMode`.
    pub const HARD_MODE: u32 = 32;
    /// `NPC.downedGolemBoss`.
    pub const DOWNED_GOLEM: u32 = 64;
}

/// What the methods read from the projectile and the world. None of it is written by the host ops during the call.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExplodeCtx {
    pub ty: i32,
    pub ai_style: i32,
    pub flags: u32,
    pub net_mode: i32,
    pub damage: i32,
    pub width: i32,
    pub height: i32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    /// `Main.UnderworldLayer`.
    pub underworld_layer: i32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    /// `Center` (the host's own sum, `position + size / 2`).
    pub center_x: f32,
    pub center_y: f32,
    pub ai0: f32,
    pub ai1: f32,
    pub ai2: f32,
}

impl ExplodeCtx {
    fn has(&self, f: u32) -> bool {
        self.flags & f != 0
    }
}

/// C#'s `(int)f` on x86-64 (`cvttss2si`): truncation, `int.MinValue` for NaN and out-of-range values.
pub fn cs_int(f: f32) -> i32 {
    if f.is_nan() || f >= 2147483648.0 || f < -2147483648.0 {
        i32::MIN
    } else {
        f as i32
    }
}

/// `Math.Max(float, float)`: NaN when either is NaN.
fn cs_max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.Sqrt(num * num + num2 * num2) < (double)radius` with the `float` distances of the three loops.
fn in_radius(i: i32, j: i32, cx: f32, cy: f32, radius: i32) -> bool {
    let num = (i as f32 - cx / 16.0).abs();
    let num2 = (j as f32 - cy / 16.0).abs();
    ((num * num + num2 * num2) as f64).sqrt() < radius as f64
}

/// `Projectile.CanExplodeTile(x, y, explodeHardmodeOres)` (pristine 80401). Vanilla reads `Main.tile[x, y]` without a null check.
pub fn can_explode_tile(c: &ExplodeCtx, env: &mut impl ExplodeEnv, x: i32, y: i32, hard_ores: bool) -> bool {
    let t = env.tile_strict(x, y).ty;
    if env.dungeon_or_chest(t) {
        return false;
    }
    if env.wall_strict(x, y) == 350 {
        return false;
    }
    match t {
        26 | 88 | 121 | 122 | 150 | 211 | 226 | 237 | 248 | 249 | 250 | 346 | 470 | 475 | 504 | 685 | 686 => return false,
        107 | 108 | 111 | 221 | 222 | 223 => return hard_ores,
        37 | 58 => {
            if !c.has(flag::HARD_MODE) {
                return false;
            }
        }
        77 => {
            if !c.has(flag::HARD_MODE) && y >= c.underworld_layer {
                return false;
            }
        }
        48 | 232 => {
            if c.has(flag::GOOD_WORLD) {
                return false;
            }
        }
        137 => {
            if !c.has(flag::DOWNED_GOLEM) {
                let num = env.frame_y(x, y) / 18;
                if (num - 1) as u32 <= 3 {
                    return false;
                }
            }
        }
        _ => {}
    }
    true
}

/// `Projectile.ShouldWallExplode(compareSpot, radius, minI, maxI, minJ, maxJ)` (pristine 80377). The `break` leaves only the inner
/// loop, as in vanilla.
pub fn should_wall_explode(env: &mut impl ExplodeEnv, cx: f32, cy: f32, radius: i32, min_i: i32, max_i: i32, min_j: i32, max_j: i32) -> bool {
    let mut result = false;
    for i in min_i..=max_i {
        for j in min_j..=max_j {
            if in_radius(i, j, cx, cy, radius) && env.wall(i, j) == Some(0) {
                result = true;
                break;
            }
        }
    }
    result
}

/// `Projectile.ExplodeTiles(compareSpot, radius, minI, maxI, minJ, maxJ, wallSplode, explodeHardmodeOres)` (pristine 80473).
#[allow(clippy::too_many_arguments)]
pub fn explode_tiles(c: &ExplodeCtx, env: &mut impl ExplodeEnv, cx: f32, cy: f32, radius: i32, min_i: i32, max_i: i32, min_j: i32, max_j: i32, wall_splode: bool, hard_ores: bool) {
    env.set_mining(true);
    for i in min_i..=max_i {
        for j in min_j..=max_j {
            if !in_radius(i, j, cx, cy, radius) {
                continue;
            }
            let mut flag = true;
            if env.tile(i, j).is_some_and(|t| t.active) {
                flag = can_explode_tile(c, env, i, j, hard_ores);
                if flag {
                    env.kill_tile(i, j);
                    if !env.tile(i, j).is_some_and(|t| t.active) && c.net_mode != 0 {
                        env.send_tile(0, i, j, 0);
                    }
                }
            }
            if !(wall_splode & flag) {
                continue;
            }
            for k in i - 1..=i + 1 {
                for l in j - 1..=j + 1 {
                    if let Some(w) = env.wall(k, l) {
                        if w != 0 && w != 350 {
                            env.kill_wall(k, l);
                            if env.wall(k, l) == Some(0) && c.net_mode != 0 {
                                env.send_tile(2, k, l, 0);
                            }
                        }
                    }
                }
            }
        }
    }
    env.set_mining(false);
}

/// `Projectile.ExplodeCrackedTiles(compareSpot, radius, minI, maxI, minJ, maxJ)` (pristine 80524).
#[allow(clippy::too_many_arguments)]
pub fn explode_cracked_tiles(c: &ExplodeCtx, env: &mut impl ExplodeEnv, cx: f32, cy: f32, radius: i32, min_i: i32, max_i: i32, min_j: i32, max_j: i32) {
    env.set_mining(true);
    for i in min_i..=max_i {
        for j in min_j..=max_j {
            if !in_radius(i, j, cx, cy, radius) {
                continue;
            }
            let Some(t) = env.tile(i, j) else { continue };
            if t.active && env.cracked(t.ty) {
                env.kill_tile(i, j);
                if !env.tile(i, j).is_some_and(|t| t.active) && c.net_mode != 0 {
                    env.send_tile(20, i, j, 0);
                }
            }
        }
    }
    env.set_mining(false);
}

/// The clamped tile box of a blast of `radius` around (`x`, `y`).
fn blast_box(c: &ExplodeCtx, x: f32, y: f32, radius: i32) -> (i32, i32, i32, i32) {
    let r = radius as f32;
    let mut a = cs_int(x / 16.0 - r);
    let mut b = cs_int(x / 16.0 + r);
    let mut d = cs_int(y / 16.0 - r);
    let mut e = cs_int(y / 16.0 + r);
    if a < 0 {
        a = 0;
    }
    if b > c.max_tiles_x {
        b = c.max_tiles_x;
    }
    if d < 0 {
        d = 0;
    }
    if e > c.max_tiles_y {
        e = c.max_tiles_y;
    }
    (a, b, d, e)
}

/// The types of the second block of `Kill_ExplodeTiles` (the bombs, dynamite, rockets and the rest).
fn explodes_tiles(c: &ExplodeCtx) -> bool {
    let t = c.ty;
    matches!(t, 28 | 29 | 37 | 108 | 136 | 137 | 138 | 142 | 143 | 144 | 339 | 341 | 470 | 516 | 519 | 637 | 716 | 718 | 780 | 781 | 782 | 804 | 783 | 863 | 796 | 797 | 798 | 809 | 1086 | 1087)
        || (t == 102 && c.has(flag::GOOD_WORLD) && !c.has(flag::TENTH))
}

/// `Projectile.Kill_ExplodeTiles()` (pristine 79014).
pub fn kill_explode_tiles(c: &ExplodeCtx, env: &mut impl ExplodeEnv) {
    if !c.has(flag::MINE) {
        return;
    }
    let t = c.ty;
    if t == 30 || t == 517 || t == 397 || t == 588 {
        let num = 4;
        let (a, b, d, e) = blast_box(c, c.center_x, c.center_y, num);
        explode_cracked_tiles(c, env, c.center_x, c.center_y, num, a, b, d, e);
    }
    if explodes_tiles(c) {
        let mut num6 = 3;
        let mut hard_ores = false;
        if t == 102 {
            num6 = 4;
        }
        if t == 28 || t == 37 || t == 516 || t == 519 {
            num6 = 4;
        }
        if matches!(t, 29 | 470 | 637 | 796 | 797 | 798 | 809) {
            num6 = 7;
        }
        if t == 1086 || t == 1087 {
            num6 = 9;
            hard_ores = true;
        }
        if matches!(t, 142 | 143 | 144 | 341) {
            num6 = 5;
        }
        if matches!(t, 716 | 780 | 781 | 782 | 804 | 783 | 863) {
            num6 = 3;
        }
        if t == 718 {
            num6 = 5;
        }
        if t == 108 {
            num6 = 10;
        }
        if t == 1002 {
            num6 = 10;
        }
        let (mut x, mut y) = (c.pos_x, c.pos_y);
        if matches!(t, 716 | 718 | 773 | 1086 | 1087) {
            x = c.center_x;
            y = c.center_y;
        }
        let (a, b, d, e) = blast_box(c, x, y, num6);
        let wall_splode = should_wall_explode(env, x, y, num6, a, b, d, e);
        explode_tiles(c, env, x, y, num6, a, b, d, e, wall_splode, hard_ores);
    }
    if !c.has(flag::NO_DROP_ITEM) {
        if (736..=738).contains(&t) {
            env.sound_item127();
            for _ in 0..3 {
                env.dust16(t - 736 + 275);
            }
            let num13 = cs_int(c.center_x / 16.0);
            let num14 = cs_int(c.center_y / 16.0) + 1;
            // `Main.myPlayer == owner` is MINE (checked at the top).
            let below = env.tile_strict(num13, num14);
            if below.active && env.cracked(below.ty) && env.rand_next(2) == 0 {
                env.kill_tile(num13, num14);
                if c.net_mode != 0 {
                    env.send_tile(20, num13, num14, 0);
                }
            }
        } else if c.ai_style == 10 {
            sand_ball_landing(c, env);
        }
        // The ammo-returning projectiles (171, 475, 505, 506): the full item, or the unspent part.
        for (pt, full, part) in [(171, 985, 965), (475, 3005, 2996), (505, 3079, 3077), (506, 3080, 3078)] {
            if t == pt {
                if c.ai1 == 0.0 {
                    env.request_item(full, 1, item_flag::RESERVE_LOCAL);
                } else if c.ai1 < 10.0 {
                    env.request_item(part, cs_int(10.0 - c.ai1), item_flag::RESERVE_LOCAL);
                }
            }
        }
        if t == 12 && c.damage > 500 && !c.has(flag::REMIX) {
            env.request_item(75, 1, 0);
        }
        if t == 155 {
            env.request_item(859, 1, item_flag::ZERO_VELOCITY);
        }
        if t == 861 {
            env.request_item(4743, cs_int(cs_max(c.ai2, 1.0)), item_flag::OFFSET_UP | item_flag::ZERO_VELOCITY);
        }
    }
    if t == 69 || t == 70 || t == 621 {
        let i2 = cs_int(c.pos_x + (c.width / 2) as f32) / 16;
        let j = cs_int(c.pos_y + (c.height / 2) as f32) / 16;
        if t == 69 {
            env.convert(i2, j, 2);
        }
        if t == 70 {
            env.convert(i2, j, 1);
        }
        if t == 621 {
            env.convert(i2, j, 4);
        }
    }
}

/// The tile and item of a falling block projectile (`aiStyle == 10`): (tile type, item type).
fn sand_ball_kind(c: &ExplodeCtx) -> (i32, i32) {
    let (mut num17, mut num18) = (0, 2);
    match c.ty {
        109 => (num17, num18) = (147, 0),
        31 => {
            (num17, num18) = (53, 169);
            if c.ai0 == 2.0 {
                num18 = 0;
            }
        }
        42 => (num17, num18) = (53, 0),
        56 => (num17, num18) = (112, 370),
        65 => (num17, num18) = (112, 0),
        67 => (num17, num18) = (116, 408),
        68 => (num17, num18) = (116, 0),
        71 => (num17, num18) = (123, 424),
        39 => (num17, num18) = (59, 0),
        1081 => (num17, num18) = (59, 176),
        40 => (num17, num18) = (57, 0),
        179 => (num17, num18) = (224, 1103),
        241 => (num17, num18) = (234, 1246),
        354 => (num17, num18) = (234, 0),
        411 => (num17, num18) = (330, 71),
        412 => (num17, num18) = (331, 72),
        413 => (num17, num18) = (332, 73),
        414 => (num17, num18) = (333, 74),
        812 => (num17, num18) = (495, 4090),
        _ => {}
    }
    (num17, num18)
}

fn is_active(env: &mut impl ExplodeEnv, i: i32, j: i32) -> bool {
    env.tile_strict(i, j).active
}

/// The `aiStyle == 10` branch of `Kill_ExplodeTiles` (pristine 79187-79345).
fn sand_ball_landing(c: &ExplodeCtx, env: &mut impl ExplodeEnv) {
    let t = c.ty;
    let mut num15 = cs_int(c.pos_x + (c.width / 2) as f32) / 16;
    let mut num16 = cs_int(c.pos_y + (c.height / 2) as f32) / 16;
    let (mut num17, mut num18) = sand_ball_kind(c);
    if t == 1081 && !env.solid_tile3(num15, num16 + 1) {
        if env.solid_tile3(num15 - 1, num16 + 1) && !is_active(env, num15 - 1, num16) {
            num15 -= 1;
        } else if env.solid_tile3(num15 + 1, num16 + 1) && !is_active(env, num15 + 1, num16) {
            num15 += 1;
        }
    }
    if t == 109 && env.far_from_closest_player() {
        num17 = -1;
        num18 = 593;
    }
    if env.tile_strict(num15, num16).nactive && env.tile_strict(num15, num16).half_brick && c.vel_y > 0.0 && c.vel_y.abs() > c.vel_x.abs() {
        num16 -= 1;
    }
    if !env.tile_strict(num15, num16).active && num17 >= 0 {
        let mut flag = false;
        let mut flag2 = false;
        if num16 < c.max_tiles_y - 2 {
            if let Some(below) = env.tile(num15, num16 + 1) {
                if below.active {
                    if below.ty == 314 {
                        flag2 = true;
                    }
                    if below.ty == 421 || below.ty == 422 {
                        if t == 31 {
                            num18 = 169;
                        }
                        flag2 = true;
                    }
                    if env.block_below_makes_sand_fall(num15, num16) {
                        flag2 = true;
                    }
                }
            }
        }
        if !flag2 {
            flag = env.place_tile(num15, num16, num17);
        }
        if !flag2 && env.tile_strict(num15, num16).active && env.tile_strict(num15, num16).ty == num17 {
            if env.tile_strict(num15, num16 + 1).half_brick || env.tile_strict(num15, num16 + 1).slope != 0 {
                env.slope_tile(num15, num16 + 1);
                if c.net_mode != 0 {
                    env.send_tile(14, num15, num16 + 1, 0);
                }
            }
            if c.net_mode != 0 {
                env.send_tile(1, num15, num16, num17);
            }
        } else if !flag && num18 > 0 {
            env.request_item(num18, 1, item_flag::OFFSET_UP);
        }
    } else if num18 > 0 {
        env.request_item(num18, 1, 0);
    }
}

#[cfg(test)]
mod tests;
