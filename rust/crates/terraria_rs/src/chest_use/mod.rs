//! Plan 72, 10b-12b: the chest writers outside the player and the shops: placing, locking and destroying chests (Chest.cs, WorldGen.cs), the
//! hopper and the chest-fed extractinator ([`wiring`], Wiring.cs), the gas trap and Old One's Army crystals in chests, the Travelling Merchant's
//! arrival ([`travel`], WorldGen.cs) and the minecart track switches. Tiles, items, spawns, sounds and sends are host operations made in vanilla's order.

mod extract;
pub mod ffi;
mod travel;
mod wiring;

pub const ARGS: usize = 10;
/// `Main.chest.Length`.
const CHESTS: i32 = 8000;

/// The entries of [`run`].
pub mod entry {
    pub const SPAWN_TRAVEL_NPC: i32 = 1;
    /// x, y, type, style
    pub const PLACE_3X2: i32 = 2;
    /// x, y, type, notNearOtherChests, style
    pub const PLACE_CHEST: i32 = 3;
    /// x, y, type, style, id
    pub const PLACE_CHEST_DIRECT: i32 = 4;
    pub const UNLOCK: i32 = 5;
    pub const LOCK: i32 = 6;
    pub const FIND_EMPTY_CHEST: i32 = 7;
    pub const NEAR_OTHER_CHESTS: i32 = 8;
    /// x, y, type, style
    pub const AFTER_PLACEMENT: i32 = 9;
    /// X, Y, id
    pub const CREATE_CHEST: i32 = 10;
    pub const CAN_DESTROY_CHEST: i32 = 11;
    pub const DESTROY_CHEST: i32 = 12;
    /// X, Y, id
    pub const DESTROY_CHEST_DIRECT: i32 = 13;
    pub const CLEAR_DD2_CRYSTALS: i32 = 14;
    /// chestIndex, gasTrapIndex, gasOffsetX, gasOffsetY; the chest is the host's bound one
    pub const GAS_TRAP: i32 = 15;
    pub const EXTRACTINATOR: i32 = 16;
    /// mode, extractinator tile type, hardMode -> `(type + 1) * 4096 + stack`
    pub const ROLL_EXTRACT: i32 = 17;
    pub const HOPPER: i32 = 18;
    /// Position.X, Position.Y (bits), Width, Height, MinecartTextureWidth, MagnetOffset.X, .Y (bits)
    pub const HIT_TRACK_SWITCH: i32 = 19;
    pub const FLIP_SWITCH_TRACK: i32 = 20;
}

/// Host operation codes. "The chest" is the one bound last by BIND or BIND_AT.
pub mod op {
    /// `Main.tile[a, b]`: the type, -1 for null; args: frameX, frameY, liquid, bits (see `Tile`).
    pub const TILE: i32 = 1;
    /// `Framing.GetTileSafely(a, b)`, as TILE.
    pub const TILE_SAFELY: i32 = 2;
    pub const SOLID_TILE: i32 = 3;
    pub const SOLID_TILE2: i32 = 4;
    /// `WorldGen.InvalidTileForPilesOrSpeleothems`.
    pub const PILES_INVALID: i32 = 5;
    /// `TileID.Sets.Campfires[a]`.
    pub const CAMPFIRE: i32 = 6;
    /// `active(true)`; args: type, frameX, frameY, 1 = also `halfBrick(false)`.
    pub const SET_TILE: i32 = 7;
    /// `frameX += args0`.
    pub const ADD_FRAME_X: i32 = 8;
    /// `Chest.CreateWorldChest(a, args0, args1)`.
    pub const CREATE_WORLD_CHEST: i32 = 9;
    /// Binds `Main.chest[a]`: `maxItems`, -1 for null; args: x, y, `item.Length`, index.
    pub const BIND: i32 = 10;
    /// Binds `Chest._chestsByCoords[(a, b)]`, as BIND.
    pub const BIND_AT: i32 = 11;
    /// The chest's slot a: the type, -1 for a null slot; args: stack, maxStack, prefix.
    pub const SLOT: i32 = 12;
    pub const SET_STACK: i32 = 13;
    pub const TURN_TO_AIR: i32 = 14;
    pub const SET_DEFAULTS: i32 = 15;
    /// `Chest.RemoveChest(a)`, then the local player's `chest = -1` if it is a.
    pub const REMOVE_CHEST: i32 = 16;
    pub const NET_MODE: i32 = 17;
    /// `NetMessage.SendData(a, -1, -1, null, b, args0, args1, args2)` (integers).
    pub const SEND: i32 = 18;
    /// `TileObject.CanPlace(a, b, args0, args1, 1, out data)`.
    pub const CAN_PLACE: i32 = 19;
    /// `TileObject.Place(data)`; args: data's xCoord, yCoord.
    pub const PLACE: i32 = 20;
    /// `TileObjectData.OriginToTopLeft` for type args0, style args1; args: x, y.
    pub const TOP_LEFT: i32 = 21;
    /// `NPC.downedPlantBoss`.
    pub const PLANT_BOSS: i32 = 22;
    /// `AchievementsHelper.NotifyProgressionEvent(a)`.
    pub const PROGRESSION: i32 = 23;
    /// `SoundEngine.PlaySound(22, a, b)`.
    pub const LOCK_SOUND: i32 = 24;
    /// `Dust.NewDust((a, b), 16, 16, args0)`.
    pub const DUST: i32 = 25;
    /// `Main.player[a].chest`.
    pub const PLAYER_CHEST: i32 = 26;
    /// `Item.NewItem` of a 5356 at (a, b) from the overfull chest.
    pub const DROP_TRAP: i32 = 27;
    /// `Wiring.CheckMech(a, b, 60)`.
    pub const CHECK_MECH: i32 = 28;
    pub const IS_LOCKED: i32 = 29;
    pub const FIND_CHEST: i32 = 30;
    pub const USING_CHEST: i32 = 31;
    /// `ItemID.Sets.ExtractinatorMode[a]`; args0: `Main.hardMode`.
    pub const EXTRACT_MODE: i32 = 32;
    /// `Item.NewItem(EntitySource_Wiring(a, b), a * 16, b * 16, 32, 32, args0, args1, false, -1)`.
    pub const WIRED_ITEM: i32 = 33;
    /// Binds `Main.item[a]`; its type; args: x, y, w, h (Hitbox), bits (1 active, 2 reserved for me, 4 may not be
    /// in an inventory, 8 a coin), stack, prefix, value.
    pub const WORLD_ITEM: i32 = 34;
    pub const WORLD_STACK: i32 = 35;
    pub const WORLD_TO_AIR: i32 = 36;
    /// `chest.item[a] = worldItem.inner.Clone(); newAndShiny = false`.
    pub const CLONE_TO_SLOT: i32 = 37;
    /// `SoundEngine.PlaySound(7)`.
    pub const GRAB_SOUND: i32 = 38;
    /// `ContentSamples.ItemsByType[a].maxStack`.
    pub const MAX_STACK: i32 = 39;
    /// `worldItem.SyncItem()` and `Chest.VisualizeChestTransfer(worldItem.Center, (a, b), args0, Hopper)`.
    pub const HOPPER_MOVED: i32 = 40;
    pub const SORT_CHEST: i32 = 41;
    /// args: maxTilesX, maxTilesY, `worldSurface`'s bits (low, high), NPC.sWidth, sHeight, safeRangeX, safeRangeY.
    pub const WORLD: i32 = 42;
    pub const HIT_SWITCH: i32 = 43;
    /// `Minecart._trackType[a]`.
    pub const TRACK_TYPE: i32 = 44;
    /// frameX = args0, then frameY = args1.
    pub const SET_FRAMES: i32 = 45;
    /// `Minecart.FrameTrack(a, b, pound: true, mute: true)`.
    pub const FRAME_TRACK: i32 = 46;
    /// `NetMessage.SendTileSquare(-1, a, b)`.
    pub const SEND_SQUARE: i32 = 47;
    /// The eclipse, night or invasion that keeps the merchant away.
    pub const TRAVEL_BLOCKED: i32 = 48;
    /// `Chest.SetupTravelShop(); NetMessage.SendTravelShop(-1)`.
    pub const TRAVEL_SHOP: i32 = 49;
    /// `Main.npc[a]`: the type, 0 when inactive; args: bits (1 town, 2 homeless), homeTileX, homeTileY.
    pub const NPC: i32 = 50;
    /// `TownManager.HasRoom(a, out p)`; args: p.
    pub const HAS_ROOM: i32 = 51;
    /// `Main.rand.Next(a, b)`.
    pub const RAND: i32 = 52;
    /// `Main.rand.Next(a)`.
    pub const RAND_TO: i32 = 53;
    /// `WorldGen.bestX = a; bestY = b`.
    pub const SET_BEST: i32 = 54;
    /// The first y in b..args0 with a solid, not actuated tile in column a, or -1.
    pub const FIRST_SOLID: i32 = 55;
    /// `Collision.SolidTiles(a, b, args0, args1)`.
    pub const SOLID_TILES: i32 = 56;
    /// `Main.player[a].active`; args: x, y, width, height.
    pub const PLAYER: i32 = 57;
    /// The merchant at (a, b); args: home x, y, direction (0: as spawned); `netUpdate` and the announcement.
    pub const ARRIVE: i32 = 58;
    /// `Main.maxNPCs`.
    pub const MAX_NPCS: i32 = 59;
}

pub trait Env {
    fn op(&mut self, code: i32, a: i32, b: i32, args: &mut [i32; ARGS]) -> i32;
}

#[derive(Clone, Copy)]
struct Tile {
    /// -1: null
    ty: i32,
    fx: i32,
    fy: i32,
    liquid: i32,
    active: bool,
    nactive: bool,
    solid: bool,
    solid_top: bool,
    boulder: bool,
    basic_chest: bool,
}

#[derive(Clone, Copy)]
struct Slot {
    ty: i32,
    stack: i32,
    max: i32,
    prefix: i32,
}

impl Slot {
    fn null(self) -> bool {
        self.ty == -1
    }
    fn air(self) -> bool {
        self.ty <= 0 || self.stack <= 0
    }
    fn coin(self) -> bool {
        (71..=74).contains(&self.ty)
    }
}

/// A bound chest.
#[derive(Clone, Copy)]
struct Bound {
    max: i32,
    x: i32,
    y: i32,
    len: i32,
    index: i32,
}

struct Do<'a, E: Env>(&'a mut E);

/// Runs an entry; `None` for an unknown one. Booleans are 0 and 1, a `void` entry gives 0.
pub fn run<E: Env>(env: &mut E, e: i32, v: [i32; 8]) -> Option<i32> {
    let mut d = Do(env);
    let [a, b, c, f, g, ..] = v;
    let mut unit = 0;
    match e {
        entry::SPAWN_TRAVEL_NPC => d.spawn_travel_npc(),
        entry::PLACE_3X2 => d.place_3x2(a, b, c, f),
        entry::PLACE_CHEST => unit = d.place_chest(a, b, c, f != 0, g),
        entry::PLACE_CHEST_DIRECT => d.place_chest_direct(a, b, c, f, g),
        entry::UNLOCK => unit = d.unlock(a, b) as i32,
        entry::LOCK => unit = d.lock(a, b) as i32,
        entry::FIND_EMPTY_CHEST => unit = d.find_empty(a, b),
        entry::NEAR_OTHER_CHESTS => unit = d.near_others(a, b) as i32,
        entry::AFTER_PLACEMENT => unit = d.after_placement(a, b, c, f),
        entry::CREATE_CHEST => unit = d.create(a, b, c),
        entry::CAN_DESTROY_CHEST => unit = d.can_destroy(a, b).0 as i32,
        entry::DESTROY_CHEST => {
            let (ok, found) = d.can_destroy(a, b);
            if let (true, Some(c)) = (ok, found) {
                d.ab(op::REMOVE_CHEST, c.index, 0);
            }
            unit = ok as i32;
        }
        entry::DESTROY_CHEST_DIRECT => {
            if (0..CHESTS).contains(&c) && d.bind(c).is_some_and(|q| (q.x, q.y) == (a, b)) {
                d.ab(op::REMOVE_CHEST, c, 0);
            }
        }
        entry::CLEAR_DD2_CRYSTALS => d.clear_dd2_crystals(),
        entry::GAS_TRAP => d.gas_trap(a, b, c, f),
        entry::EXTRACTINATOR => d.extractinator(a, b),
        entry::ROLL_EXTRACT => {
            let (ty, stack) = d.roll_extract(a, b, c != 0);
            unit = (ty + 1) * 4096 + stack;
        }
        entry::HOPPER => d.hopper(a, b),
        entry::HIT_TRACK_SWITCH => {
            let z = v.map(|n| f32::from_bits(n as u32));
            // `(Width / 2) - tex / 2f` and `Height / 2` (an integer division), then the magnet's offset.
            let x = z[0] + ((c / 2) as f32 - z[4] / 2.0) + z[5];
            let y = z[1] + (f / 2) as f32 + z[6];
            let (x, y) = ((x / 16.0) as i32, (y / 16.0) as i32);
            d.ab(op::HIT_SWITCH, x, y);
            d.send(59, x, &[y]);
        }
        entry::FLIP_SWITCH_TRACK => d.flip_track(a, b),
        _ => return None,
    }
    Some(unit)
}

impl<E: Env> Do<'_, E> {
    fn ab(&mut self, code: i32, a: i32, b: i32) -> i32 {
        self.0.op(code, a, b, &mut [0; ARGS])
    }
    fn with(&mut self, code: i32, a: i32, b: i32, v: &[i32]) -> i32 {
        let mut args = [0; ARGS];
        args[..v.len()].copy_from_slice(v);
        self.0.op(code, a, b, &mut args)
    }
    fn send(&mut self, msg: i32, number: i32, v: &[i32]) {
        self.with(op::SEND, msg, number, v);
    }
    fn net_mode(&mut self) -> i32 {
        self.ab(op::NET_MODE, 0, 0)
    }
    fn read_tile(&mut self, code: i32, x: i32, y: i32) -> Tile {
        let mut a = [0; ARGS];
        let ty = self.0.op(code, x, y, &mut a);
        let bit = |n: i32| a[3] & (1 << n) != 0;
        Tile { ty, fx: a[0], fy: a[1], liquid: a[2], active: bit(0), nactive: bit(1), solid: bit(2), solid_top: bit(3), boulder: bit(4), basic_chest: bit(5) }
    }
    fn tile(&mut self, x: i32, y: i32) -> Tile {
        self.read_tile(op::TILE, x, y)
    }
    fn safe_tile(&mut self, x: i32, y: i32) -> Tile {
        self.read_tile(op::TILE_SAFELY, x, y)
    }
    fn bound(&mut self, code: i32, a: i32, b: i32) -> Option<Bound> {
        let mut v = [0; ARGS];
        let max = self.0.op(code, a, b, &mut v);
        (max >= 0).then_some(Bound { max, x: v[0], y: v[1], len: v[2], index: v[3] })
    }
    fn bind(&mut self, i: i32) -> Option<Bound> {
        self.bound(op::BIND, i, 0)
    }
    fn slot(&mut self, i: i32) -> Slot {
        let mut a = [0; ARGS];
        let ty = self.0.op(op::SLOT, i, 0, &mut a);
        Slot { ty, stack: a[0], max: a[1], prefix: a[2] }
    }

    fn find_empty(&mut self, x: i32, y: i32) -> i32 {
        let mut free = -1;
        for i in 0..CHESTS {
            match self.bind(i) {
                Some(c) if (c.x, c.y) == (x, y) => return -1,
                None if free == -1 => free = i,
                _ => {}
            }
        }
        free
    }
    fn create(&mut self, x: i32, y: i32, id: i32) -> i32 {
        let mut n = id;
        if n == -1 {
            n = self.find_empty(x, y);
            if n == -1 || self.net_mode() == 1 {
                return n;
            }
        }
        self.with(op::CREATE_WORLD_CHEST, n, 0, &[x, y]);
        n
    }
    fn near_others(&mut self, x: i32, y: i32) -> bool {
        for i in x - 25..x + 25 {
            for j in y - 8..y + 8 {
                let t = self.safe_tile(i, j);
                if t.active && t.basic_chest {
                    return true;
                }
            }
        }
        false
    }
    fn after_placement(&mut self, x: i32, y: i32, ty: i32, style: i32) -> i32 {
        let mut a = [0; ARGS];
        (a[0], a[1]) = (ty, style);
        self.0.op(op::TOP_LEFT, x, y, &mut a);
        let n = self.find_empty(a[0], a[1]);
        if n == -1 {
            return -1;
        }
        if self.net_mode() != 1 {
            self.with(op::CREATE_WORLD_CHEST, n, 0, &[a[0], a[1]]);
        } else {
            let kind = match ty {
                21 => 0,
                467 => 4,
                _ => 2,
            };
            self.send(34, kind, &[x, y, style]);
        }
        n
    }
    /// Whether the chest at (x, y) is absent or empty, and the chest.
    fn can_destroy(&mut self, x: i32, y: i32) -> (bool, Option<Bound>) {
        let Some(c) = self.bound(op::BIND_AT, x, y) else { return (true, None) };
        let empty = (0..c.max).all(|i| self.slot(i).air());
        (empty, Some(c))
    }

    fn place_chest(&mut self, x: i32, y: i32, ty: i32, spaced: bool, style: i32) -> i32 {
        if self.tile(x, y + 1).boulder || self.tile(x + 1, y + 1).boulder {
            return -1;
        }
        let mut n = -1;
        if self.with(op::CAN_PLACE, x, y, &[ty, style]) != 0 && !(spaced && self.near_others(x - 1, y - 1)) {
            let mut a = [0; ARGS];
            self.0.op(op::PLACE, 0, 0, &mut a);
            n = self.create(a[0], a[1], -1);
        }
        if n != -1 && matches!(ty, 21 | 467) && self.net_mode() == 1 {
            self.send(34, if ty == 21 { 0 } else { 4 }, &[x, y, style]);
        }
        n
    }
    fn place_chest_direct(&mut self, x: i32, y: i32, ty: i32, style: i32, id: i32) {
        self.create(x, y - 1, id);
        for i in 0..2 {
            for j in -1..1 {
                self.safe_tile(x + i, y + j);
            }
        }
        for (dy, fy) in [(-1, 0), (0, 18)] {
            for dx in 0..2 {
                self.with(op::SET_TILE, x + dx, y + dy, &[ty, 18 * dx + 36 * style, fy, 1]);
            }
        }
    }

    fn place_3x2(&mut self, x: i32, y: i32, ty: i32, style: i32) {
        let mut w = [0; ARGS];
        self.0.op(op::WORLD, 0, 0, &mut w);
        if x < 5 || x > w[0] - 5 || y < 5 || y > w[1] - 5 {
            return;
        }
        // The one table that is a single row high.
        let low = ty == 14 && style == 25;
        let campfire = self.ab(op::CAMPFIRE, ty, 0) != 0;
        let on_platforms = matches!(ty, 285 | 286 | 298 | 299 | 310 | 361..=364 | 582 | 619);
        let mut ok = true;
        for i in x - 1..x + 2 {
            for j in (if low { y } else { y - 1 })..y + 1 {
                let t = self.safe_tile(i, j);
                ok &= !t.active && !(campfire && t.liquid > 0);
            }
            let below = self.safe_tile(i, y + 1);
            let firm = self.ab(op::SOLID_TILE2, i, y + 1) != 0;
            if on_platforms {
                ok &= firm || (below.nactive && below.solid_top && below.fy == 0);
            } else {
                if matches!(ty, 186 | 187) && self.ab(op::PILES_INVALID, i, y + 1) != 0 {
                    ok = false;
                }
                ok &= firm && !(ty == 26 && below.boulder);
            }
        }
        if ty == 88 {
            // The chest is made even when the dresser does not fit, as vanilla does.
            if self.create(x - 1, y - 1, -1) == -1 {
                ok = false;
            } else if self.net_mode() == 1 {
                self.send(34, 2, &[x, y, style]);
            }
        }
        if !ok {
            return;
        }
        let rows: &[(i32, i32)] = if low { &[(0, 0)] } else { &[(-1, 0), (0, 18)] };
        for &(dy, fy) in rows {
            for dx in 0..3 {
                self.with(op::SET_TILE, x - 1 + dx, y + dy, &[ty, 54 * style + 18 * dx, fy, 0]);
            }
        }
    }

    /// The type of a chest's four tiles, or `None` when one is null.
    fn chest_corner(&mut self, x: i32, y: i32) -> Option<Tile> {
        for (i, j) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
            if self.tile(i, j).ty == -1 {
                return None;
            }
        }
        Some(self.safe_tile(x, y))
    }
    fn unlock(&mut self, x: i32, y: i32) -> bool {
        let Some(t) = self.chest_corner(x, y) else { return false };
        let (shift, dust, event) = match (t.ty, t.fx / 36) {
            (21, 2) => (36, 11, 19),
            (21, 4 | 36 | 38 | 40) => (36, 11, 0),
            (21, 23..=27) => (180, 11, 20),
            (467, 13) => (36, 11, 20),
            (21 | 467, _) => return false,
            // Any other tile: the sound and dust 0, and true (vanilla).
            _ => (0, 0, 0),
        };
        if event == 20 && self.ab(op::PLANT_BOSS, 0, 0) == 0 {
            return false;
        }
        if event != 0 {
            self.ab(op::PROGRESSION, event, 0);
        }
        self.shift_lock(x, y, t.ty, -shift, Some(dust));
        true
    }
    fn lock(&mut self, x: i32, y: i32) -> bool {
        let Some(t) = self.chest_corner(x, y) else { return false };
        let (shift, plant) = match (t.ty, t.fx / 36) {
            (21, 1 | 3 | 35 | 37 | 39) => (36, false),
            (21, 18..=22) => (180, true),
            (467, 12) => (36, true),
            (21 | 467, _) => return false,
            _ => (0, false),
        };
        if plant && self.ab(op::PLANT_BOSS, 0, 0) == 0 {
            return false;
        }
        if t.ty == 467 {
            self.ab(op::PROGRESSION, 20, 0);
        }
        self.shift_lock(x, y, t.ty, shift, None);
        true
    }
    fn shift_lock(&mut self, x: i32, y: i32, ty: i32, shift: i32, dust: Option<i32>) {
        self.ab(op::LOCK_SOUND, x * 16, y * 16);
        for i in x..x + 2 {
            for j in y..y + 2 {
                if self.safe_tile(i, j).ty != ty {
                    continue;
                }
                self.with(op::ADD_FRAME_X, i, j, &[shift]);
                if let Some(d) = dust {
                    for _ in 0..4 {
                        self.with(op::DUST, i * 16, j * 16, &[d]);
                    }
                }
            }
        }
    }

    /// `DD2Event.ClearAllDD2EnergyCrystalsInChests`.
    fn clear_dd2_crystals(&mut self) {
        let net = self.net_mode();
        if net == 1 {
            return;
        }
        let mut open: Vec<i32> = (0..255).map(|p| self.ab(op::PLAYER_CHEST, p, 0)).filter(|c| (0..CHESTS).contains(c)).collect();
        open.sort_unstable();
        open.dedup();
        for c in open {
            let Some(chest) = self.bind(c) else { continue };
            for i in 0..chest.max {
                let s = self.slot(i);
                if s.ty == 3822 && s.stack > 0 {
                    self.ab(op::TURN_TO_AIR, i, 0);
                    if net != 0 {
                        self.send(32, c, &[i]);
                    }
                }
            }
        }
    }

    /// `Projectile.UseGasTrapInChest`: a sprung trap (5356) replaces one gas trap of the chest.
    fn gas_trap(&mut self, chest: i32, trap: i32, dx: i32, dy: i32) {
        let net = self.net_mode();
        if net == 1 {
            return;
        }
        let Some(c) = self.bound(op::BIND, -1, 0) else { return };
        let sync = |d: &mut Self, i: i32| {
            if net != 0 {
                d.send(32, chest, &[i]);
            }
        };
        let (mut done, mut free) = (false, -1);
        for i in 0..c.max {
            let s = self.slot(i);
            if s.null() {
                continue;
            }
            if s.air() {
                if free == -1 {
                    free = i;
                }
            } else if s.ty == 5356 && s.stack < s.max {
                done = true;
                self.ab(op::SET_STACK, i, s.stack + 1);
                sync(self, i);
                break;
            }
        }
        let left = self.slot(trap).stack - 1;
        self.ab(op::SET_STACK, trap, left);
        if left <= 0 {
            if done {
                self.ab(op::TURN_TO_AIR, trap, 0);
            } else {
                done = true;
                self.ab(op::SET_DEFAULTS, trap, 5356);
            }
        }
        sync(self, trap);
        if !done && free > -1 {
            done = true;
            self.ab(op::SET_DEFAULTS, free, 5356);
            sync(self, free);
        }
        if !done {
            self.ab(op::DROP_TRAP, c.x * 16 + dx, c.y * 16 + dy);
        }
    }

    /// `Minecart.FlipSwitchTrack`.
    fn flip_track(&mut self, x: i32, y: i32) {
        let t = self.tile(x, y);
        // frameX is the front track, frameY the back one.
        if t.fx == -1 {
            return;
        }
        match self.ab(op::TRACK_TYPE, t.fx, 0) {
            0 if t.fy != -1 => {
                self.with(op::SET_FRAMES, x, y, &[t.fy, t.fx]);
            }
            2 => {
                self.ab(op::FRAME_TRACK, x, y);
            }
            _ => return,
        }
        self.ab(op::SEND_SQUARE, x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tiles of one type and frame, one chest (index 3 at (10, 20)) and a log.
    struct Fake {
        tile: (i32, i32),
        slots: Vec<(i32, i32)>,
        log: Vec<(i32, i32, i32)>,
    }
    impl Env for Fake {
        fn op(&mut self, code: i32, a: i32, b: i32, args: &mut [i32; ARGS]) -> i32 {
            match code {
                op::TILE | op::TILE_SAFELY => {
                    args[0] = self.tile.1;
                    self.tile.0
                }
                op::BIND | op::BIND_AT => {
                    let hit = if code == op::BIND { a == 3 || a == -1 } else { (a, b) == (10, 20) };
                    (args[0], args[1], args[2], args[3]) = (10, 20, self.slots.len() as i32, 3);
                    if hit { self.slots.len() as i32 } else { -1 }
                }
                op::SLOT => {
                    let s = self.slots[a as usize];
                    (args[0], args[1]) = (s.1, 9999);
                    s.0
                }
                op::PLAYER_CHEST => if a == 7 { 3 } else { -1 },
                op::NET_MODE | op::PLANT_BOSS => 0,
                _ => {
                    self.log.push((code, a, b));
                    0
                }
            }
        }
    }
    fn go(tile: (i32, i32), slots: &[(i32, i32)], e: i32, v: &[i32]) -> (i32, Vec<(i32, i32, i32)>) {
        let mut f = Fake { tile, slots: slots.to_vec(), log: vec![] };
        let mut a = [0; 8];
        a[..v.len()].copy_from_slice(v);
        (run(&mut f, e, a).unwrap(), f.log)
    }

    #[test]
    fn a_free_slot_and_a_taken_place() {
        assert_eq!(go((0, 0), &[], entry::FIND_EMPTY_CHEST, &[1, 2]).0, 0);
        assert_eq!(go((0, 0), &[], entry::FIND_EMPTY_CHEST, &[10, 20]).0, -1);
    }

    #[test]
    fn a_full_chest_is_not_destroyed() {
        assert_eq!(go((0, 0), &[(0, 0), (9, 1)], entry::DESTROY_CHEST, &[10, 20]), (0, vec![]));
        assert_eq!(go((0, 0), &[(0, 0), (9, 0)], entry::DESTROY_CHEST, &[10, 20]), (1, vec![(op::REMOVE_CHEST, 3, 0)]));
        assert_eq!(go((0, 0), &[(9, 1)], entry::DESTROY_CHEST, &[11, 20]), (1, vec![]), "no chest there");
    }

    #[test]
    fn unlocking() {
        assert_eq!(go((21, 72), &[], entry::UNLOCK, &[5, 6]).0, 1);
        assert_eq!(go((21, 828), &[], entry::UNLOCK, &[5, 6]), (0, vec![]), "a biome chest before Plantera");
        assert_eq!(go((21, 0), &[], entry::UNLOCK, &[5, 6]), (0, vec![]));
    }

    #[test]
    fn crystals_leave_open_chests() {
        let (_, log) = go((0, 0), &[(3822, 5), (3822, 0), (9, 1)], entry::CLEAR_DD2_CRYSTALS, &[]);
        assert_eq!(log, vec![(op::TURN_TO_AIR, 0, 0)]);
    }

    #[test]
    fn the_last_gas_trap_becomes_a_sprung_one() {
        let (_, log) = go((0, 0), &[(5346, 1)], entry::GAS_TRAP, &[3, 0, 0, 0]);
        assert_eq!(log, vec![(op::SET_STACK, 0, 0), (op::SET_DEFAULTS, 0, 5356)]);
        let (_, log) = go((0, 0), &[(5346, 2)], entry::GAS_TRAP, &[3, 0, 1, 2]);
        assert_eq!(log, vec![(op::SET_STACK, 0, 1), (op::DROP_TRAP, 161, 322)]);
    }

    #[test]
    fn an_unknown_entry_is_refused() {
        assert_eq!(run(&mut Fake { tile: (0, 0), slots: vec![], log: vec![] }, 0, [0; 8]), None);
    }
}
