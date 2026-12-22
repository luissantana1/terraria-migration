//! Plan 72, 10b-9h1: `WorldGen.KillTile` (pristine WorldGen.cs 64160-64565), native. The decisions (the mannequin and hat-rack frames, the
//! tile-entity cases, the fail conversions, the For-the-Worthy sand and the cracked-brick chain reactions with their `genRand` draws, the liquid
//! left behind) are here; the recursion into neighbouring tiles is native too. The host operations are 9c's protocol (`tile_place::PlaceEnv`:
//! the tile field reads and setter writes, the content sets, `Main.rand`) plus the ones below for the managed helpers `KillTile` calls in place
//! (`CheckTileBreakability`, the tile-entity drops, `KillTile_GetTileDustAmount`, `KillTile_MakeTileDust` (native since 9a, through its hook),
//! `AttemptFossilShattering`, `ShakeTree`, `KillTile_DropBait`, `KillTile_DropItems`, the tile-entity kills, `SquareTileFrame`, ...). The break
//! sound is 9c's native `KillTile_PlaySounds`.

pub mod ffi;

use crate::tile_place::{self, op as pop, PlaceEnv};

/// Host operations of `KillTile` beyond 9c's (`tile_place::op`). Arguments in the slice.
pub mod op {
    /// A world value: [id] (see [`super::flag`]).
    pub const VALUE: i32 = 200;
    /// `WorldGen.CheckTileBreakability(i, j)`: [i, j].
    pub const CHECK_BREAKABILITY: i32 = 201;
    /// `FixExploitManEaters.SpotProtected(i, j)`: [i, j].
    pub const SPOT_PROTECTED: i32 = 202;
    /// `Item.NewItem(GetItemSource_FromTileBreak(i, j), i * 16, j * 16, 16, 16, type, stack, noBroadcast: false, prefix)`: [i, j, type, stack, prefix].
    pub const NEW_ITEM: i32 = 203;
    /// `Item.headType[k]` / `bodyType[k]` / `legType[k]`: [which 0/1/2, k].
    pub const ARMOR_TYPE: i32 = 204;
    /// The tile-entity drop of `type` 395/698/471/520 at the entity's origin (`TileEntity.TryGetAt<T>(x, y, out e) && e.item.stack > 0`, then
    /// `e.DropItem()` and, off a server, `Main.LocalPlayer.InterruptItemUsageIfOverTile(type)`): [type, x, y] -> 1 when it dropped.
    pub const TE_DROP: i32 = 205;
    /// `TileEntity.TryGetAt<TELeashedEntityAnchorWithItem>(i, j, out e)` then `e.DropItemForTileBreak()`: [i, j].
    pub const LEASH_DROP: i32 = 206;
    /// `WorldGen.CheckTileBreakability2_ShouldTileSurvive(i, j)`: [i, j].
    pub const SHOULD_SURVIVE: i32 = 207;
    /// `WorldGen.KillTile_GetTileDustAmount(fail, Main.tile[i, j])`: [i, j, fail].
    pub const DUST_AMOUNT: i32 = 208;
    /// `WorldGen.KillTile_MakeTileDust(i, j, Main.tile[i, j])`: [i, j].
    pub const MAKE_DUST: i32 = 209;
    /// `WorldGen.AttemptFossilShattering(i, j, Main.tile[i, j], fail)`: [i, j, fail].
    pub const FOSSIL: i32 = 210;
    /// `WorldGen.ShakeTree(i, j)`: [i, j].
    pub const SHAKE_TREE: i32 = 211;
    /// `WorldGen.SquareTileFrame(i, j)`: [i, j].
    pub const SQUARE_TILE_FRAME: i32 = 212;
    /// `WorldGen.SolidTile(i, j)`: [i, j].
    pub const SOLID_TILE: i32 = 213;
    /// `NetMessage.TrySendData(17, -1, -1, null, kind, i, j)`: [kind, i, j].
    pub const SEND17: i32 = 214;
    /// `Projectile.NewProjectile(GetProjectileSource_TileBreak(i, j), i * 16 + 8, j * 16 + 8, 0f, 0.41f, type, damage, 0f, Main.myPlayer)`, then
    /// `netUpdate = true` when `net` is set: [i, j, type, damage, net].
    pub const SPAWN_FALLING: i32 = 215;
    /// `WorldGen.KillTile_DropBait(i, j, tile)` then `KillTile_DropItems(i, j, tile)`: [i, j].
    pub const DROPS: i32 = 216;
    /// The tile-entity kill of `type` 520/423/723/724: [type, i, j].
    pub const TE_KILL: i32 = 217;
    /// `AchievementsHelper.NotifyTileDestroyed(Main.player[Main.myPlayer], type)`: [type].
    pub const NOTIFY_DESTROYED: i32 = 218;
    /// The tile's clear: `active(false); halfBrick(false); frameX = -1; frameY = -1; ClearBlockPaintAndCoating(); frameNumber(0)`: [i, j].
    pub const CLEAR_TILE: i32 = 219;
    /// `lava(true); liquid = 128` ([i, j, 1]) or `liquidType(0); liquid = 64` ([i, j, 0]).
    pub const LEAVE_LIQUID: i32 = 220;
    /// `Wiring.PokeLogicGate(i, j)`: [i, j].
    pub const POKE_LOGIC_GATE: i32 = 221;
    /// `WorldGen.SquareWallFrame(i, j)`: [i, j].
    pub const SQUARE_WALL_FRAME: i32 = 222;
    /// `tile.type = 0; tile.inActive(false)`: [i, j].
    pub const TYPE_ZERO_INACTIVE: i32 = 223;
    /// `WorldGen.CheckExploitDestroyQueue()`.
    pub const DESTROY_QUEUE: i32 = 224;
    /// A content set beyond 9c's: [id, index] (1 `TileID.Sets.IsShakeable`, 2 `TileID.Sets.Ices`, 3 `TileID.Sets.Boulders`).
    pub const SET2: i32 = 225;
    // 10b-9h2c: CanKillTile, the wire tools and Wiring.Actuate.
    /// `WorldGen.CheckBoulderChest(i, j)`: [i, j].
    pub const BOULDER_CHEST: i32 = 226;
    /// `WorldGen.IsLockedDoor(Main.tile[i, j])`: [i, j].
    pub const LOCKED_DOOR: i32 = 227;
    /// `WorldGen.CheckTileBreakability_HasReasonToReturnEarly(type, Main.tile[x, y], scanForContainer: true)`: [type, x, y].
    pub const REASON_EARLY: i32 = 228;
    /// `Chest.CanDestroyChest(x, y)`: [x, y].
    pub const CAN_DESTROY_CHEST: i32 = 229;
    /// `Main.tile[i, j].wire()` / `wire2()` / `wire3()` / `wire4()` / `actuator()`: [i, j, kind 0..4].
    pub const WIRE_GET: i32 = 230;
    /// The setter of the same flag: [i, j, kind, value].
    pub const WIRE_SET: i32 = 231;
    /// `SoundEngine.PlaySound(0, i * 16, j * 16)`: [i, j].
    pub const SOUND_DIG: i32 = 232;
    /// `Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, 50)`: [i, j].
    pub const DUST50: i32 = 233;
    /// `Main.tile[i, j].inActive()`: [i, j].
    pub const INACTIVE: i32 = 234;
    /// `Wiring.ReActive(i, j)`: [i, j].
    pub const REACTIVE: i32 = 235;
    /// `Wiring.DeActive(i, j)`: [i, j].
    pub const DEACTIVE: i32 = 236;
}

/// World values for [`op::VALUE`].
pub mod flag {
    pub const GENERATING: i32 = 1;
    pub const STOP_DROPS: i32 = 2;
    pub const DED_SERV: i32 = 3;
    pub const GAME_MENU: i32 = 4;
    pub const NET_MODE: i32 = 5;
    pub const GOOD_WORLD: i32 = 6;
    pub const REMIX: i32 = 7;
    pub const DRUNK: i32 = 8;
    pub const UNDERWORLD_LAYER: i32 = 9;
    pub const MAX_TILES_X: i32 = 10;
    pub const MAX_TILES_Y: i32 = 11;
}

// 9c's tile field codes.
const F_TYPE: i32 = 1;
const F_ACTIVE: i32 = 2;
const F_WALL: i32 = 4;
const F_FRAME_X: i32 = 6;
const F_FRAME_Y: i32 = 7;
// 9c's set ids.
const S_TILE_MOSS_BRICK: i32 = 12;
const S_TRUNCATES_WALLS: i32 = 14;
const S_TILE_MOSS: i32 = 16;
const S_IS_A_TREE_TRUNK: i32 = 20;

struct K<'a>(&'a dyn PlaceEnv);

impl K<'_> {
    fn c(&self, o: i32, a: &[i32]) -> i32 {
        self.0.call(o, a)
    }
    fn get(&self, i: i32, j: i32, f: i32) -> i32 {
        self.c(pop::TILE_GET, &[i, j, f])
    }
    fn set(&self, i: i32, j: i32, f: i32, v: i32) {
        self.c(pop::TILE_SET, &[i, j, f, v]);
    }
    fn ty(&self, i: i32, j: i32) -> i32 {
        self.get(i, j, F_TYPE)
    }
    fn active(&self, i: i32, j: i32) -> bool {
        self.get(i, j, F_ACTIVE) != 0
    }
    fn flag(&self, id: i32) -> i32 {
        self.c(op::VALUE, &[id])
    }
    fn set_has(&self, id: i32, idx: i32) -> bool {
        self.c(pop::SET, &[id, idx]) != 0
    }
    fn b(&self, o: i32, a: &[i32]) -> bool {
        self.c(o, a) != 0
    }
}

/// `WorldGen.CanKillTile(i, j, out blockDamaged)` (pristine WorldGen.cs 62836-62943): (result, blockDamaged).
pub fn can_kill_tile(env: &dyn PlaceEnv, i: i32, j: i32) -> (bool, bool) {
    let k = K(env);
    if i < 0 || j < 0 || i >= k.flag(flag::MAX_TILES_X) || j >= k.flag(flag::MAX_TILES_Y) {
        return (false, false);
    }
    if k.c(pop::TILE_EXISTS, &[i, j]) == 0 {
        return (false, false);
    }
    if !k.active(i, j) {
        return (false, false);
    }
    if k.get(i, j, F_WALL) == 350 {
        return (false, false);
    }
    let t = k.ty(i, j);
    let above = j >= 1 && k.c(pop::TILE_EXISTS, &[i, j - 1]) != 0;
    if above && k.active(i, j - 1) {
        let ty2 = k.ty(i, j - 1);
        let (fx2, fy2) = (k.get(i, j - 1, F_FRAME_X), k.get(i, j - 1, F_FRAME_Y));
        if k.set_has(S_IS_A_TREE_TRUNK, ty2) && t != ty2 && (fx2 != 66 || fy2 < 0 || fy2 > 44) && (fx2 != 88 || fy2 < 66 || fy2 > 110) && fy2 < 198 {
            return (false, false);
        }
        match ty2 {
            323 => {
                if t != ty2 && (fx2 == 66 || fx2 == 220) {
                    return (false, false);
                }
            }
            21 | 26 | 72 | 77 | 88 | 467 | 488 => {
                if t != ty2 {
                    return (false, false);
                }
            }
            80 => {
                if t != ty2 {
                    let num = fx2 / 18;
                    if (num as u32) <= 1 || ((num - 4) as u32) <= 1 {
                        return (false, false);
                    }
                }
            }
            _ => {}
        }
    }
    if k.b(op::SET2, &[3, t]) && k.b(op::BOULDER_CHEST, &[i, j]) {
        return (false, true);
    }
    let (fx, fy) = (k.get(i, j, F_FRAME_X), k.get(i, j, F_FRAME_Y));
    match t {
        10 => {
            if k.b(op::LOCKED_DOOR, &[i, j]) {
                return (false, true);
            }
        }
        235 => {
            let num2 = i - fx % 54 / 18;
            for kk in 0..3 {
                if k.active(num2 + kk, j - 1) && k.b(op::REASON_EARLY, &[t, num2 + kk, j - 1]) {
                    return (false, true);
                }
            }
        }
        21 | 467 => {
            if !k.b(op::CAN_DESTROY_CHEST, &[i - fx / 18 % 2, j - fy / 18]) {
                return (false, false);
            }
        }
        88 => {
            if !k.b(op::CAN_DESTROY_CHEST, &[i - fx / 18 % 3, j - fy / 18]) {
                return (false, false);
            }
        }
        _ => {}
    }
    (true, false)
}

/// `WorldGen.CanKillTile(i, j, context)` (62813-62828); `mowing` is `context == SpecialKillTileContext.MowingTheGrass`.
pub fn can_kill_tile_ctx(env: &dyn PlaceEnv, i: i32, j: i32, mowing: bool) -> bool {
    let k = K(env);
    if mowing {
        if k.c(pop::TILE_EXISTS, &[i, j]) == 0 {
            return false;
        }
        let t = k.ty(i, j);
        if t == 2 || t == 109 {
            return true;
        }
    }
    can_kill_tile(env, i, j).0
}

/// The wire tools (pristine WorldGen.cs 58614-58832): `kind` 0..3 `wire()`..`wire4()`, 4 `actuator()`; `place` for `PlaceWire*`/`PlaceActuator`,
/// else `KillWire*`/`KillActuator`.
pub fn wire_tool(env: &dyn PlaceEnv, i: i32, j: i32, kind: i32, place: bool) -> bool {
    let k = K(env);
    let has = k.b(op::WIRE_GET, &[i, j, kind]);
    if place {
        if !has {
            k.c(op::SOUND_DIG, &[i, j]);
            k.c(op::WIRE_SET, &[i, j, kind, 1]);
            return true;
        }
        return false;
    }
    if has {
        k.c(op::SOUND_DIG, &[i, j]);
        k.c(op::WIRE_SET, &[i, j, kind, 0]);
        if k.flag(flag::NET_MODE) != 1 {
            k.c(op::NEW_ITEM, &[i, j, if kind == 4 { 849 } else { 530 }, 1, 0]);
        }
        for _ in 0..5 {
            k.c(op::DUST50, &[i, j]);
        }
        return true;
    }
    false
}

/// `Wiring.Actuate(i, j)` (pristine Wiring.cs 389-404).
pub fn actuate(env: &dyn PlaceEnv, i: i32, j: i32) -> bool {
    let k = K(env);
    if !k.b(op::WIRE_GET, &[i, j, 4]) {
        return false;
    }
    if k.b(op::INACTIVE, &[i, j]) {
        k.c(op::REACTIVE, &[i, j]);
    } else {
        k.c(op::DEACTIVE, &[i, j]);
    }
    true
}

/// `WorldGen.KillTile(i, j, fail, effectOnly, noItem)`.
pub fn kill_tile(env: &dyn PlaceEnv, i: i32, j: i32, fail: bool, effect_only: bool, no_item: bool) {
    let k = K(env);
    let (mut fail, mut no_item) = (fail, no_item);
    if i < 0 || j < 0 || i >= k.flag(flag::MAX_TILES_X) || j >= k.flag(flag::MAX_TILES_Y) {
        return;
    }
    if k.c(pop::TILE_EXISTS, &[i, j]) == 0 {
        k.c(pop::NEW_TILE, &[i, j]);
    }
    if !k.active(i, j) {
        return;
    }
    if j >= 1 && k.c(pop::TILE_EXISTS, &[i, j - 1]) == 0 {
        k.c(pop::NEW_TILE, &[i, j - 1]);
    }
    let num = k.c(op::CHECK_BREAKABILITY, &[i, j]);
    if num == 1 {
        fail = true;
    }
    if num == 2 {
        return;
    }
    let generating = k.flag(flag::GENERATING) != 0;
    if generating {
        no_item = true;
    }
    if !effect_only && k.flag(flag::STOP_DROPS) == 0 {
        if !no_item && k.b(op::SPOT_PROTECTED, &[i, j]) {
            return;
        }
        if k.flag(flag::DED_SERV) == 0 && !generating && k.flag(flag::GAME_MENU) == 0 {
            let (t, fx) = (k.ty(i, j), k.get(i, j, F_FRAME_X));
            tile_place::kill_tile_play_sounds(env, i, j, fail, t, fx);
        }
    }
    let net = k.flag(flag::NET_MODE);
    let t = k.ty(i, j);
    if t == 128 || t == 269 {
        let mut num2 = i;
        let mut num3 = k.get(i, j, F_FRAME_X);
        let mut num4 = k.get(i, j, F_FRAME_X);
        while num4 >= 100 {
            num4 -= 100;
        }
        while num4 >= 36 {
            num4 -= 36;
        }
        if num4 == 18 {
            num3 = k.get(i - 1, j, F_FRAME_X);
            num2 -= 1;
        }
        if num3 >= 100 {
            let mut num5 = 0;
            while num3 >= 100 {
                num3 -= 100;
                num5 += 1;
            }
            let num6 = k.get(num2, j, F_FRAME_Y) / 18;
            for (row, which) in [(0, 0), (1, 1), (2, 2)] {
                if num6 == row {
                    let it = k.c(op::ARMOR_TYPE, &[which, num5]);
                    k.c(op::NEW_ITEM, &[i, j, it, 1, 0]);
                }
            }
            num3 = k.get(num2, j, F_FRAME_X);
            while num3 >= 100 {
                num3 -= 100;
            }
            k.set(num2, j, F_FRAME_X, num3 as i16 as i32);
        }
    }
    if t == 334 {
        let mut num7 = i;
        let mut frame_x = k.get(i, j, F_FRAME_X);
        let mut num8 = k.get(i, j, F_FRAME_X);
        let mut num9 = 0;
        while num8 >= 5000 {
            num8 -= 5000;
            num9 += 1;
        }
        if num9 != 0 {
            num8 = (num9 - 1) * 18;
        }
        num8 %= 54;
        if num8 == 18 {
            frame_x = k.get(i - 1, j, F_FRAME_X);
            num7 -= 1;
        }
        if num8 == 36 {
            frame_x = k.get(i - 2, j, F_FRAME_X);
            num7 -= 2;
        }
        if frame_x >= 5000 {
            let num10 = frame_x % 5000 - 100;
            let mut frame_x2 = k.get(num7 + 1, j, F_FRAME_X);
            frame_x2 = if frame_x2 < 25000 { frame_x2 - 10000 } else { frame_x2 - 25000 };
            if net != 1 {
                k.c(op::NEW_ITEM, &[i, j, num10, 1, frame_x2]);
            }
            frame_x = k.get(num7, j, F_FRAME_X);
            let mut num11 = 0;
            while frame_x >= 5000 {
                frame_x -= 5000;
                num11 += 1;
            }
            if num11 != 0 {
                frame_x = (num11 - 1) * 18;
            }
            k.set(num7, j, F_FRAME_X, frame_x as i16 as i32);
            k.set(num7 + 1, j, F_FRAME_X, (frame_x + 18) as i16 as i32);
        }
    }
    // The display tile entities (item frame, dead cells jar, weapons rack, food platter): their origin, then the drop.
    let (fx, fy) = (k.get(i, j, F_FRAME_X), k.get(i, j, F_FRAME_Y));
    let t = k.ty(i, j);
    let te = match t {
        395 => Some((i - fx % 36 / 18, j - fy % 36 / 18)),
        698 => Some((i - fx % 18 / 18, j - fy % 32 / 18)),
        471 => Some((i - fx % 54 / 18, j - fy % 54 / 18)),
        520 => Some((i, j)),
        _ => None,
    };
    if let Some((x, y)) = te {
        if k.b(op::TE_DROP, &[t, x, y]) {
            return;
        }
    }
    if !fail && (t == 723 || t == 724) {
        k.c(op::LEASH_DROP, &[i, j]);
    }
    if (t == 470 && (k.b(op::SHOULD_SURVIVE, &[i, j]) | fail)) || (t == 475 && (k.b(op::SHOULD_SURVIVE, &[i, j]) | fail)) {
        return;
    }
    let num12 = k.c(op::DUST_AMOUNT, &[i, j, fail as i32]);
    for _ in 0..num12 {
        k.c(op::MAKE_DUST, &[i, j]);
    }
    if effect_only {
        return;
    }
    k.c(op::FOSSIL, &[i, j, fail as i32]);
    if fail {
        if net != 1 && k.b(op::SET2, &[1, k.ty(i, j)]) {
            k.c(op::SHAKE_TREE, &[i, j]);
        }
        let t = k.ty(i, j);
        if matches!(t, 2 | 23 | 109 | 199 | 477 | 492) {
            k.set(i, j, F_TYPE, 0);
        }
        if k.ty(i, j) == 633 {
            k.set(i, j, F_TYPE, 57);
        }
        if matches!(k.ty(i, j), 60 | 661 | 662 | 70) {
            k.set(i, j, F_TYPE, 59);
        }
        if k.set_has(S_TILE_MOSS, k.ty(i, j)) {
            k.set(i, j, F_TYPE, 1);
        }
        if k.set_has(S_TILE_MOSS_BRICK, k.ty(i, j)) {
            k.set(i, j, F_TYPE, 38);
        }
        k.c(op::SQUARE_TILE_FRAME, &[i, j]);
        return;
    }
    if k.flag(flag::GOOD_WORLD) != 0 && net != 1 && k.ty(i, j) == 57 {
        for l in 0..8 {
            let (dx, dy) = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)][l];
            let (x, y) = (i + dx, j + dy);
            if k.active(x, y) && env.rand_next(2) == 0 && k.ty(x, y) == 57 && !k.b(op::SOLID_TILE, &[x, y + 1]) {
                kill_tile(env, x, y, false, false, true);
                if net == 2 {
                    k.c(op::SEND17, &[20, x, y]);
                }
                k.c(op::SPAWN_FALLING, &[x, y, 40, 15, 1]);
            }
        }
    }
    let t = k.ty(i, j);
    if net != 1 && (481..=483).contains(&t) {
        for m in 0..8 {
            let mut num16 = 6;
            let (dx, dy) = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)][m];
            if m == 2 {
                num16 /= 2;
            }
            let (x, y) = (i + dx, j + dy);
            if k.active(x, y) && env.rand_next(num16) == 0 && (481..=483).contains(&k.ty(x, y)) {
                k.set(i, j, F_ACTIVE, 0);
                kill_tile(env, x, y, false, false, true);
                if net == 2 {
                    k.c(op::SEND17, &[20, x, y]);
                }
            }
        }
        let ty = k.ty(i, j) - 481 + 736;
        if net == 0 {
            k.c(op::SPAWN_FALLING, &[i, j, ty, 20, 0]);
        } else if net == 2 {
            k.c(op::SPAWN_FALLING, &[i, j, ty, 20, 1]);
        }
    }
    if k.b(op::SHOULD_SURVIVE, &[i, j]) {
        return;
    }
    if k.ty(i, j) == 51 && k.get(i, j, F_WALL) == 62 && env.rand_next(4) != 0 {
        no_item = true;
    }
    if !no_item && k.flag(flag::STOP_DROPS) == 0 && net != 1 {
        k.c(op::DROPS, &[i, j]);
    }
    let t = k.ty(i, j);
    if matches!(t, 520 | 423 | 723 | 724) {
        k.c(op::TE_KILL, &[t, i, j]);
    }
    if net != 2 {
        k.c(op::NOTIFY_DESTROYED, &[k.ty(i, j)]);
    }
    k.c(op::CLEAR_TILE, &[i, j]);
    if net != 1 {
        let t = k.ty(i, j);
        let good = k.flag(flag::GOOD_WORLD) != 0;
        if t == 58 && j > k.flag(flag::UNDERWORLD_LAYER) {
            k.c(op::LEAVE_LIQUID, &[i, j, 1]);
        } else if t == 230 && good && env.rand_next(2) == 0 {
            k.c(op::LEAVE_LIQUID, &[i, j, 1]);
        } else if t > 0 && t < tile_place::TILE_COUNT && (t == 147 || t == 224 || k.b(op::SET2, &[2, t])) && good && k.flag(flag::REMIX) != 0 && k.flag(flag::DRUNK) == 0 && env.rand_next(2) == 0 {
            k.c(op::LEAVE_LIQUID, &[i, j, 0]);
        }
    }
    let t = k.ty(i, j);
    if t == 419 {
        k.c(op::POKE_LOGIC_GATE, &[i, j + 1]);
    } else if k.set_has(S_TRUNCATES_WALLS, t) {
        k.c(op::SQUARE_WALL_FRAME, &[i, j]);
    }
    k.c(op::TYPE_ZERO_INACTIVE, &[i, j]);
    k.c(op::SQUARE_TILE_FRAME, &[i, j]);
    k.c(op::DESTROY_QUEUE, &[]);
}
