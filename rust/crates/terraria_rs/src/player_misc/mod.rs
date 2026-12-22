//! Plan 72, 10b-9h2e: the last small managed methods behind the player services, native. `Player.ChangeDir` (pristine Player.cs 36520-36545),
//! `RemoveAllGrapplingHooks` (6179-6191), `PlayerNoSpaceTeleport` (6013-6029), `QuickMinecart` (33831-33862) and `QuickMinecartSnap` (33864-33896)
//! with `Collision.GetTilesIn` (Collision.cs 4381-4401), `WorldGen.IsRope` (both overloads) with `GetRopeEnds` (WorldGen.cs 70801-70848),
//! `Mount.CanMount` (Mount.cs 6758-6781) and `TryDismountWithResult` (6199-6207), `NPC.BigMimicSummonCheck` (NPC.cs 78469-78557) and
//! `Projectile.GasTrapCheck` (Projectile.cs 41982-42032). (`Mount.Dismount` was already native: the player module's MountDismount entry.)
//!
//! Field reads and writes use the generated accessors of `player_visuals::fields`; the managed calls are host operations ([`MiscEnv`]).

pub mod ffi;

use crate::player_visuals::fields as f;

pub trait MiscEnv {
    fn get(&mut self, f: i32, a: i32) -> i32;
    fn set(&mut self, f: i32, a: i32, v: i32);
    /// `Main.tile[x, y]`: `None` for a null entry, else (active, type).
    fn tile(&mut self, x: i32, y: i32) -> Option<(bool, i32)>;
    /// `Main.tile[x, y]` dereferenced without a null check (a null entry throws on the host): (active, type).
    fn tile_strict(&mut self, x: i32, y: i32) -> (bool, i32);
    /// (`frameX`, `frameY`) of `Main.tile[x, y]` (unchecked, as vanilla reads them).
    fn frame(&mut self, x: i32, y: i32) -> (i32, i32);
    /// `Collision.SolidCollision(new Vector2(x, y), w, h)`.
    fn solid_collision(&mut self, x: f32, y: f32, w: i32, h: i32) -> bool;
    fn clear_grappling_blacklist(&mut self);
    /// `Main.projectile[i].active && owner == whoAmI && aiStyle == 7`.
    fn own_hook(&mut self, i: i32) -> bool;
    fn kill_projectile(&mut self, i: i32);
    /// `FailedNoSpaceCount = 0`.
    fn reset_failed_no_space(&mut self);
    /// `TeleportHelpers.FindClosestTeleportSpotNoSpace(this, out resultPosition)` (the host keeps the position).
    fn find_no_space_spot(&mut self) -> bool;
    /// `Teleport(resultPosition, 11)`.
    fn teleport_found(&mut self);
    /// `RemoteClient.CheckSection(whoAmI, resultPosition); NetMessage.SendData(65, ..., 0, whoAmI, X, Y, 11, 0)`.
    fn sync_teleport(&mut self);
    fn shellphone_spawn(&mut self);
    /// `TileReachCheckSettings.Simple.GetTileRegion(this, ...)`: (LX, LY, HX, HY).
    fn tile_region(&mut self) -> (i32, i32, i32, i32);
    /// `Framing.GetTileSafely(x, y)`: (active, type).
    fn tile_safely(&mut self, x: i32, y: i32) -> (bool, i32);
    /// `Collision.CanHitLine(Center, 0, 0, new Vector2(x, y), 0, 0)`.
    fn can_hit_line(&mut self, x: f32, y: f32) -> bool;
    /// `LaunchMinecartHook(x, y)`.
    fn launch_minecart_hook(&mut self, x: i32, y: i32);
    /// `Mount.mounts[m].heightBoost`.
    fn mount_height_boost(&mut self, m: i32) -> i32;
    /// `mounts[m].delegations.PlayerSize(player, out size)` with a value: `Some((size.X, size.Y))`.
    fn mount_size_override(&mut self, m: i32) -> Option<(f32, f32)>;
    /// `CanFitInSpaceWithSize(new Vector2(x, y))`.
    fn can_fit(&mut self, x: f32, y: f32) -> bool;
    /// `Collision.WetCollision(new Vector2(x, y), w, h)`.
    fn wet_collision(&mut self, x: f32, y: f32, w: i32, h: i32) -> bool;
    /// `mount.CanDismountWithResult(player)` as its enum value.
    fn can_dismount(&mut self) -> i32;
    /// `mount.Dismount(player)`.
    fn dismount(&mut self);
    // Chest events
    fn find_chest(&mut self, x: i32, y: i32) -> i32;
    /// (`chest.x`, `chest.y`, `chest.maxItems`) of `Main.chest[c]`.
    fn chest(&mut self, c: i32) -> (i32, i32, i32);
    /// `Main.chest[c].item[i]`: `None` for null, else (type, stack).
    fn chest_item(&mut self, c: i32, i: i32) -> Option<(i32, i32)>;
    /// `chest.item[j] = new Item()` for every j < maxItems.
    fn chest_clear_items(&mut self, c: i32);
    fn destroy_chest(&mut self, x: i32, y: i32);
    /// `Main.tile[x, y].ClearTile()`.
    fn clear_tile(&mut self, x: i32, y: i32);
    /// `NetMessage.SendData(34, -1, -1, null, kind, x, y, 0f, number); NetMessage.SendTileSquare(-1, x, y, 3)`.
    fn send_chest_kill(&mut self, kind: i32, x: i32, y: i32, number: i32);
    /// `NewNPC(user.GetNPCSource_TileInteraction(x, y), x * 16 + 16, y * 16 + 32, t)`, its `whoAmI`, `SendData(23)`, `BigMimicSpawnSmoke()`.
    fn spawn_big_mimic(&mut self, x: i32, y: i32, t: i32);
    /// `TileObjectData.CustomPlace(t, 0)`.
    fn custom_place(&mut self, t: i32) -> bool;
    /// `TileObjectData.GetTileData(t, 0)?.Width`.
    fn tile_data_width(&mut self, t: i32) -> Option<i32>;
    /// `Projectile.UseGasTrapInChest(c, Main.chest[c], i, ox, oy)`.
    fn use_gas_trap(&mut self, c: i32, i: i32, ox: i32, oy: i32);
    /// `NewProjectile(user.GetProjectileSource_TileInteraction(x, y), new Vector2(px, py), Vector2.Zero, 1007, 10, 0f, Main.myPlayer)`.
    fn gas_projectile(&mut self, x: i32, y: i32, px: i32, py: i32);
}

fn fl(env: &mut impl MiscEnv, id: i32) -> f32 {
    f32::from_bits(env.get(id, 0) as u32)
}
fn setf(env: &mut impl MiscEnv, id: i32, v: f32) {
    env.set(id, 0, v.to_bits() as i32);
}

/// C#'s `(int)f` on the game's Mono.
fn cs_int(v: f32) -> i32 {
    if v.is_nan() || v >= 2147483648.0 || v < -2147483648.0 {
        i32::MIN
    } else {
        v as i32
    }
}

/// `Utils.Clamp` (the max test first).
fn clamp(v: i32, lo: i32, hi: i32) -> i32 {
    if v > hi {
        hi
    } else if v < lo {
        lo
    } else {
        v
    }
}

/// `Player.ChangeDir(dir)`.
pub fn change_dir(env: &mut impl MiscEnv, dir: i32) {
    if dir == env.get(f::DIRECTION, 0) {
        return;
    }
    if env.get(f::PULLEY, 0) != 0 && env.get(f::PULLEY_DIR, 0) == 2 {
        let (px, w, h) = (fl(env, f::POS_X), env.get(f::WIDTH, 0), env.get(f::HEIGHT, 0));
        let num = cs_int(px + (w / 2) as f32) / 16 * 16 + 8 - w / 2;
        let py = fl(env, f::POS_Y);
        if env.solid_collision(num as f32, py, w, h) {
            return;
        }
        if env.get(f::WHO_AM_I, 0) == env.get(f::MY_PLAYER, 0) {
            let cam = fl(env, f::CAMERA_X) + fl(env, f::POS_X) - num as f32;
            setf(env, f::SET_CAMERA_X, cam);
        }
        env.set(f::PULLEY_DIR, 0, 1);
        setf(env, f::SET_POS_X, num as f32);
    }
    env.set(f::DIRECTION, 0, dir);
    let r = fl(env, f::BACK_ARM_ROT) * -1.0;
    setf(env, f::SET_BACK_ARM_ROT, r);
    let r = fl(env, f::FRONT_ARM_ROT) * -1.0;
    setf(env, f::SET_FRONT_ARM_ROT, r);
    let r = fl(env, f::ITEM_ROTATION) * -1.0;
    setf(env, f::ITEM_ROTATION, r);
    let mc = fl(env, f::MOUNTED_CENTER_X);
    let x = mc + (mc - fl(env, f::ITEM_LOCATION_X));
    setf(env, f::SET_ITEM_LOCATION_X, x);
}

/// `Player.RemoveAllGrapplingHooks()`.
pub fn remove_all_grappling_hooks(env: &mut impl MiscEnv) {
    env.clear_grappling_blacklist();
    env.set(f::SET_GRAPPLING, 0, -1);
    env.set(f::GRAP_COUNT, 0, 0);
    for i in 0..1000 {
        if env.own_hook(i) {
            env.kill_projectile(i);
        }
    }
}

/// `Player.PlayerNoSpaceTeleport()`.
pub fn player_no_space_teleport(env: &mut impl MiscEnv) {
    env.reset_failed_no_space();
    if env.find_no_space_spot() {
        env.teleport_found();
        if env.get(f::NET_MODE, 0) == 2 {
            env.sync_teleport();
        }
    } else {
        env.shellphone_spawn();
    }
}

/// `Collision.GetTilesIn(TopLeft, BottomRight)`.
pub fn tiles_in(env: &mut impl MiscEnv, tl: (f32, f32), br: (f32, f32)) -> Vec<(i32, i32)> {
    let (mx, my) = (env.get(f::MAX_TILES_X, 0), env.get(f::MAX_TILES_Y, 0));
    let p = (cs_int(tl.0) >> 4, cs_int(tl.1) >> 4);
    let q = (cs_int(br.0) >> 4, cs_int(br.1) >> 4);
    let (a, b) = (clamp(p.0, 0, mx - 1), clamp(p.1, 0, my - 40));
    let (c, d) = (clamp(q.0, 0, mx - 1), clamp(q.1, 0, my - 40));
    let mut list = Vec::new();
    for i in a..=c {
        for j in b..=d {
            if env.tile(i, j).is_some() {
                list.push((i, j));
            }
        }
    }
    list
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    let (x, y) = (a.0 - b.0, a.1 - b.1);
    ((x * x + y * y) as f64).sqrt() as f32
}

/// The track search shared by `QuickMinecart` and `QuickMinecartSnap`; `parkour` is `QuickMinecartSnap`'s `oldStyleParkour` rule.
fn nearest_track(env: &mut impl MiscEnv, tiles: &[(i32, i32)], parkour: bool) -> Option<(i32, i32)> {
    let mut point: Option<(i32, i32)> = None;
    let center = (fl(env, f::CENTER_X), fl(env, f::CENTER_Y));
    for &(x, y) in tiles {
        let (active, ty) = env.tile_safely(x, y);
        if active && ty == 314 {
            let v = (x as f32 * 16.0 + 8.0, y as f32 * 16.0 + 8.0);
            if parkour && point.is_none() {
                point = Some((x, y));
            }
            let closer = match point {
                None => true,
                Some((px, py)) => dist(center, v) < dist(center, (px as f32 * 16.0 + 8.0, py as f32 * 16.0 + 8.0)),
            };
            if closer && env.can_hit_line(v.0, v.1) {
                point = Some((x, y));
            }
        }
    }
    point
}

/// `Player.QuickMinecart()`.
pub fn quick_minecart(env: &mut impl MiscEnv) {
    let (mut lx, mut ly, mut hx, mut hy) = env.tile_region();
    let (mx, my) = (env.get(f::MAX_TILES_X, 0), env.get(f::MAX_TILES_Y, 0));
    lx = clamp(lx, 10, mx - 10);
    hx = clamp(hx, 10, mx - 10);
    ly = clamp(ly, 10, my - 10);
    hy = clamp(hy, 10, my - 10);
    let tiles = tiles_in(env, (lx as f32 * 16.0, ly as f32 * 16.0), (hx as f32 * 16.0, hy as f32 * 16.0));
    if tiles.is_empty() {
        return;
    }
    if let Some((x, y)) = nearest_track(env, &tiles, false) {
        env.launch_minecart_hook(x, y);
    }
}

/// `Player.QuickMinecartSnap()`.
pub fn quick_minecart_snap(env: &mut impl MiscEnv) -> bool {
    let (px, py, w, h) = (fl(env, f::POS_X), fl(env, f::POS_Y), env.get(f::WIDTH, 0), env.get(f::HEIGHT, 0));
    let tiles = tiles_in(env, (px - 24.0, py - 24.0), (px + w as f32 + 24.0, py + h as f32 + 24.0));
    if tiles.is_empty() {
        return false;
    }
    let parkour = env.get(f::OLD_STYLE_PARKOUR, 0) != 0;
    if let Some((x, y)) = nearest_track(env, &tiles, parkour) {
        env.launch_minecart_hook(x, y);
        return true;
    }
    false
}

/// `WorldGen.GetRopeEnds(x, y, out top, out bottom, treatEmptyAsTheRopeEnd, rangeToCheck)`.
pub fn rope_ends(env: &mut impl MiscEnv, x: i32, y: i32, empty_is_end: bool, range: i32) -> (i32, i32) {
    let (mx, my) = (env.get(f::MAX_TILES_X, 0), env.get(f::MAX_TILES_Y, 0));
    let in_world = |x: i32, y: i32| !(x < 0 || x >= mx || y < 0 || y >= my);
    let (mut top, mut bottom) = (-1, -1);
    let mut i = 1;
    while i <= range && in_world(x, y - i) {
        let Some((active, ty)) = env.tile(x, y - i) else { break };
        if !active {
            if empty_is_end {
                top = y - i;
            }
            break;
        }
        if env.get(f::SET_TILE_ROPE, ty) != 0 {
            top = y - i;
            break;
        }
        i += 1;
    }
    let num = y - top;
    let mut j = 1 + num;
    while j <= range + 1 && in_world(x, top + j) {
        let Some((active, ty)) = env.tile(x, top + j) else { break };
        if !active {
            if empty_is_end {
                bottom = top + j;
            }
            break;
        }
        if env.get(f::SET_TILE_ROPE, ty) != 0 {
            bottom = top + j;
            break;
        }
        j += 1;
    }
    (top, bottom)
}

/// `WorldGen.IsRope(x, y, out top, out bottom, rangeToCheck)`: (result, top, bottom).
pub fn is_rope(env: &mut impl MiscEnv, x: i32, y: i32, range: i32) -> (bool, i32, i32) {
    let Some((active, ty)) = env.tile(x, y) else { return (false, -1, -1) };
    if !active {
        return (false, -1, -1);
    }
    if env.get(f::SET_TILE_ROPE, ty) != 0 {
        return (true, -1, -1);
    }
    if ty != 314 && ty != 380 && env.get(f::SET_PLATFORMS, ty) == 0 {
        return (false, -1, -1);
    }
    let (top, bottom) = rope_ends(env, x, y, false, range);
    if top != -1 {
        return (bottom != -1, top, bottom);
    }
    (false, top, bottom)
}

/// `Mount.CanMount(m, mountingPlayer)`.
pub fn can_mount(env: &mut impl MiscEnv, m: i32) -> bool {
    let boost = env.mount_height_boost(m);
    let (w, h) = (env.get(f::WIDTH, 0), env.get(f::HEIGHT, 0));
    let mut v = (w as f32 + 0.0, h as f32 + boost as f32);
    if let Some((sx, sy)) = env.mount_size_override(m) {
        v.0 = cs_int(sx) as f32;
        v.1 = cs_int(sy) as f32;
    }
    if !env.can_fit(v.0, v.1) {
        return false;
    }
    if m == 56 {
        if env.get(f::WET, 0) != 0 || env.get(f::DRIPPING, 0) != 0 {
            return false;
        }
        let (px, py) = (fl(env, f::POS_X), fl(env, f::POS_Y));
        let bottom = (px + (w / 2) as f32, py + h as f32);
        let at = (bottom.0 - v.0 * 0.5, bottom.1 - v.1 * 0.5);
        if env.wet_collision(at.0, at.1, cs_int(v.0), cs_int(v.1)) {
            return false;
        }
    }
    if env.get(f::SET_MOUNT_CART, m) == 0 && env.get(f::SET_MOUNT_HOOKS, m) == 0 && env.get(f::GRAPPLING, 0) >= 0 {
        return false;
    }
    true
}

/// `Mount.TryDismountWithResult(mountedPlayer)`: the result's enum value.
pub fn try_dismount_with_result(env: &mut impl MiscEnv) -> i32 {
    let r = env.can_dismount();
    if r == 0 {
        env.dismount();
    }
    r
}

/// `NPC.BigMimicSummonCheck(x, y, user)` (always false).
pub fn big_mimic_summon_check(env: &mut impl MiscEnv, x: i32, y: i32) -> bool {
    if env.get(f::NET_MODE, 0) == 1 || env.get(f::HARD_MODE, 0) == 0 {
        return false;
    }
    let num = env.find_chest(x, y);
    if num < 0 {
        return false;
    }
    let (mut num2, mut num3, mut num4) = (0, 0, 0);
    let (cx, cy, max_items) = env.chest(num);
    let num5 = env.tile_strict(cx, cy).1;
    let num6 = env.frame(cx, cy).0 / 36;
    for i in 0..max_items {
        if env.get(f::SET_BASIC_CHEST, num5) != 0 && (num5 != 21 || num6 < 5 || num6 > 6) {
            if let Some((ty, stack)) = env.chest_item(num, i) {
                if ty > 0 {
                    if ty == 3092 {
                        num2 += stack;
                    } else if ty == 3091 {
                        num3 += stack;
                    } else {
                        num4 += 1;
                    }
                }
            }
        }
    }
    if num4 == 0 && num2 + num3 == 1 {
        let (mut x, mut y) = (x, y);
        let t = env.tile_strict(x, y).1;
        if env.get(f::SET_BASIC_CHEST, t) != 0 {
            if env.frame(x, y).0 % 36 != 0 {
                x -= 1;
            }
            if env.frame(x, y).1 % 36 != 0 {
                y -= 1;
            }
            let number = env.find_chest(x, y);
            env.chest_clear_items(num);
            env.destroy_chest(x, y);
            for k in x..=x + 1 {
                for l in y..=y + 1 {
                    let t = env.tile_strict(k, l).1;
                    if env.get(f::SET_BASIC_CHEST, t) != 0 {
                        env.clear_tile(k, l);
                    }
                }
            }
            let kind = if env.tile_strict(x, y).1 == 467 { 5 } else { 1 };
            env.send_chest_kill(kind, x, y, number);
        }
        let mut num7 = 475;
        if num3 == 1 {
            num7 = if env.get(f::CRIMSON, 0) == 0 { 473 } else { 474 };
        }
        env.spawn_big_mimic(x, y, num7);
    }
    false
}

/// `Projectile.GasTrapCheck(x, y, user)`.
pub fn gas_trap_check(env: &mut impl MiscEnv, x: i32, y: i32) -> bool {
    if env.get(f::NET_MODE, 0) == 1 {
        return false;
    }
    let num = env.find_chest(x, y);
    if num < 0 {
        return false;
    }
    let (cx, cy, max_items) = env.chest(num);
    let (mut num2, mut num3) = (16, 16);
    let mut flag = false;
    for i in 0..max_items {
        let num4 = env.tile_strict(cx, cy).1;
        if env.custom_place(num4) {
            if let Some(w) = env.tile_data_width(num4) {
                let num5 = ((w as f32 / 2.0) as f64).ceil() as i32;
                let num6 = ((w as f32 / 2.0) as f64).ceil() as i32;
                num2 = num5 * 16;
                num3 = num6 * 16;
                if num5 % 2 != 0 {
                    num2 += 8;
                }
                if num6 % 2 != 0 {
                    num3 += 8;
                }
            }
        }
        if env.chest_item(num, i).is_some_and(|(ty, _)| ty == 5346) {
            env.use_gas_trap(num, i, num2, num3);
            flag = true;
            break;
        }
    }
    if flag {
        num3 -= 8;
        env.gas_projectile(x, y, x * 16 + num2, y * 16 + num3);
    }
    flag
}
