//! Plan 72, 10b-12a: `Player.TileInteractionsUse` (pristine Player.cs 32425-33620), the right click on a tile: the snowball launcher, the `else if`
//! chain (the switches to the beds here, the signs to the minecart track in [`more`]) and the crafting stations. Tiles, items, spawns, sounds, sends
//! and the world's own switch methods are host operations made in vanilla's order.

pub mod ffi;
mod more;

/// The host operations: `op(code, a, b, args)`. Floats travel as bits. Positions named `(a, b)` are tile coordinates.
pub mod op {
    /// args: `WiresUI.Open || ownedProjectileCounts[651] > 0`, `releaseUseTile`, `tileInteractAttempted`, `snowBallLauncherInteractionCooldown`.
    pub const FACTS: i32 = 1;
    /// `Main.tile[a, b]`: the type; args: frameX, frameY, active, `Sets.Campfires[type]`, `Sets.Torches[type]`,
    /// `Main.tileSign[type]`, `Sets.BasicChest[type]`.
    pub const TILE: i32 = 2;
    /// `Framing.GetTileSafely(a, b)`: the type; args: frameX, frameY.
    pub const TILE_SAFELY: i32 = 3;
    /// `Main.tile[a, b].frameX += args0; .frameY += args1` (as short; a zero is not written).
    pub const ADD_FRAME: i32 = 4;
    /// `snowBallLauncherInteractionCooldown = a`.
    pub const SET_COOLDOWN: i32 = 5;
    /// `Main.rand.Next(a, b)`; a one-argument `Next(n)` is [`RAND`] with b = 0.
    pub const RAND_RANGE: i32 = 6;
    pub const RAND: i32 = 7;
    /// `PlaySound(SoundID.Item<a>, position)`.
    pub const SOUND_ITEM: i32 = 8;
    /// `PlaySound(28, a, b, 0)`.
    pub const SOUND_28: i32 = 9;
    /// `NewProjectile(TileInteraction(args0, args1), args2.., type a)`: args: source x, y, X, Y, SpeedX, SpeedY, damage, knockBack, ai0, ai1.
    /// b bit 0: the owner is `Main.myPlayer`, else `whoAmI`; bit 1: `originatedFromActivableTile = true`.
    pub const NEW_PROJECTILE: i32 = 10;
    pub const HIT_SWITCH: i32 = 11;
    /// `NetMessage.SendData(a, -1, -1, null, b, args0, args1, args2)`.
    pub const SEND: i32 = 12;
    /// `NetMessage.SendTileSquare(-1, a, b)`; with args0 > 0 the size `args0, args1`.
    pub const SEND_SQUARE: i32 = 13;
    /// `TryOpeningFullscreenMap()`.
    pub const OPEN_MAP: i32 = 14;
    /// `Main.MapPylonTile = new Point16(a, b)`; returns the pylon count.
    pub const SET_MAP_PYLON: i32 = 15;
    /// Pylon a: 1 when revealed, with its position in args.
    pub const PYLON: i32 = 16;
    /// `PanTargetMapFullscreen = false; resetMapFull = false; mapFullscreenPos = (a, b)`; args: screenWidth, screenHeight, mapFullscreenScale.
    pub const MAP_CENTRE: i32 = 17;
    /// `Main.mapFullscreenScale = args0`.
    pub const SET_MAP_SCALE: i32 = 18;
    /// `Animation.NewTemporaryAnimation(2, args0, a, b)` and its send.
    pub const LOCK_ANIMATION: i32 = 19;
    pub const SWITCH_MB: i32 = 20;
    /// `WorldGen.ValidateTileSquareIsActiveAndOfType(a, b, args0, args1, args2)`.
    pub const VALIDATE_SQUARE: i32 = 21;
    pub const SWITCH_FOUNTAIN: i32 = 22;
    pub const SWITCH_MONOLITH: i32 = 23;
    /// `GamepadEnableGrappleCooldown()`.
    pub const GRAPPLE_COOLDOWN: i32 = 24;
    pub const TOGGLE_PARTY: i32 = 25;
    pub const LAUNCH_ROCKET: i32 = 26;
    /// `WorldGen.ShiftTrapdoor(a, b, args0 != 0)`.
    pub const SHIFT_TRAPDOOR: i32 = 27;
    /// `Center.Y` as bits.
    pub const CENTER_Y: i32 = 28;
    /// `WorldGen.ShiftTallGate(a, b, args0 != 0)`.
    pub const SHIFT_TALL_GATE: i32 = 29;
    /// `IsWithinSnappngRangeToTile(a, b, args0)`.
    pub const SNAP_RANGE: i32 = 30;
    pub const SIT_DOWN: i32 = 31;
    pub const LAUNCH_ROCKET_SMALL: i32 = 32;
    /// `projectile[a]`: 1 for this player's golf ball.
    pub const OWN_GOLF_BALL: i32 = 33;
    pub const KILL_PROJECTILE: i32 = 34;
    /// `GetPreferredGolfBallToUse(out type)`.
    pub const GOLF_BALL_TYPE: i32 = 35;
    /// `projectile[args0]`: 1 when active, aiStyle 73, `ai[0] == a` and `ai[1] == b`.
    pub const FOUNTAIN_AT: i32 = 36;
    /// `WorldGen.KillTile(a, b, fail: args0 != 0)`.
    pub const KILL_TILE: i32 = 37;
    /// `Main.netMode`, 0 for the linked host's local player (`LinkedLocal`).
    pub const NET_MODE: i32 = 38;
    /// `DD2Event.Ongoing`.
    pub const DD2_ONGOING: i32 = 39;
    pub const DD2_SKIP_WAIT: i32 = 40;
    /// `!DD2Event.Ongoing && !NPC.AnyNPCs(548) && !Main.pumpkinMoon && !Main.snowMoon`.
    pub const DD2_CAN_START: i32 = 41;
    /// `HasItemInInventoryOrOpenVoidBag(a)`.
    pub const HAS_ITEM_OR_VOID: i32 = 42;
    pub const DD2_WOULD_FAIL: i32 = 43;
    /// `DD2Event.FailureMessage(-1)`.
    pub const DD2_FAILURE: i32 = 44;
    /// `ConsumeItem(a)`; with b != 0 `reverseOrder: true, includeVoidBag: true`.
    pub const CONSUME_ITEM: i32 = 45;
    /// `DD2Event.SummonCrystal(a, b, whoAmI)`.
    pub const DD2_SUMMON: i32 = 46;
    /// `UsingOrReusingItem`.
    pub const USING_ITEM: i32 = 47;
    /// `ItemFitsWeaponRack(inventory[selectedItem])`.
    pub const FITS_RACK: i32 = 48;
    pub const PLACE_WEAPON: i32 = 49;
    /// `HasItem(a) && selectedItem != 58`.
    pub const HAS_GEM: i32 = 50;
    /// `WorldGen.ToggleGemLock(a, b, args0 != 0)`.
    pub const TOGGLE_GEM_LOCK: i32 = 51;
    /// The tile entity of type args0: `TE*.OnPlayerInteraction(this, a, b)`.
    pub const TILE_ENTITY: i32 = 52;
    /// `AddBuff(a, b)`.
    pub const ADD_BUFF: i32 = 53;
    /// a = 0 sundial, 1 moondial: args: `fastForwardTimeTo*`, the cooldown.
    pub const DIAL: i32 = 54;
    /// `Main.Sundialing()` or `Main.Moondialing()`.
    pub const USE_DIAL: i32 = 55;
    /// `sleeping.StartSleeping(this, a, b)`.
    pub const SLEEP: i32 = 56;
    /// `FindSpawn()`; args: SpawnX, SpawnY after it.
    pub const FIND_SPAWN: i32 = 57;
    /// `RemoveSpawn()` and its message.
    pub const REMOVE_SPAWN: i32 = 58;
    pub const CHECK_SPAWN: i32 = 59;
    /// `ChangeSpawn(a, b)` and its message.
    pub const CHANGE_SPAWN: i32 = 60;
    /// `GetCraftingFilterForTile(a, b)`: 1 when not null, after `AdjTiles()` and `InteractWithCraftingStation(filter)`.
    pub const CRAFTING_STATION: i32 = 61;
    /// `tileInteractionHappened = true`.
    pub const HAPPENED: i32 = 62;
    // The second half ([`super::more`])
    /// args: sign, chest, chestX, chestY, editedChestName, `Main.editChest`, direction, `disableVoidBag < 0`, whoAmI, `gravDir == 1f`.
    pub const STATE: i32 = 63;
    /// `Sign.ReadSign(a, b, CreateIfMissing: args0 != 0)`.
    pub const READ_SIGN: i32 = 64;
    pub const CLOSE_SIGN: i32 = 65;
    pub const OPEN_SIGN: i32 = 66;
    /// `Main.dayTime`; args0, args1: `Main.time`'s bits, low half first.
    pub const TIME: i32 = 67;
    /// `Game.Time` with a:b; args0: `TimePastMorning`, else `TimeAtMorning`.
    pub const TELL_TIME: i32 = 68;
    /// `!NPC.AnyNPCs(245) && Main.hardMode && NPC.downedPlantBoss`.
    pub const ALTAR_READY: i32 = 69;
    /// Slot b of the inventory (a = 0) or `bank4` (a = 1): the type; args0 the stack.
    pub const ITEM: i32 = 70;
    /// `stack--`; at 0 the slot gets `new Item()`, or with args0 != 0 `SetDefaults(0)`.
    pub const USE_ITEM: i32 = 71;
    /// `Main.mouseItem = inventory[58].Clone()`.
    pub const MOUSE_ITEM_FROM_SLOT: i32 = 72;
    /// `PlaySound(a)`.
    pub const SOUND: i32 = 73;
    /// `PlaySound(15, (int)position.X, (int)position.Y, 0)`.
    pub const ROAR: i32 = 74;
    /// `NPC.SpawnOnPlayer(whoAmI, a)`.
    pub const SPAWN_ON_PLAYER: i32 = 75;
    pub const IS_LOCKED_DOOR: i32 = 76;
    pub const UNLOCK_DOOR: i32 = 77;
    /// `WorldGen.OpenDoor(a, b, args0)`.
    pub const OPEN_DOOR: i32 = 78;
    pub const CLOSE_DOOR: i32 = 79;
    pub const USE_VOID_BAG: i32 = 80;
    pub const VOID_BAG_SIZE: i32 = 81;
    /// `SetTalkNPC(-1); Main.npcChatCornerItem = 0; Main.npcChatText = ""`.
    pub const CLOSE_CHAT: i32 = 82;
    /// `Main.editChest = false; Main.npcChatText = string.Empty`.
    pub const END_EDIT_CHEST: i32 = 83;
    /// The chest's new name (message 33), then `editedChestName = false`.
    pub const SEND_CHEST_NAME: i32 = 84;
    /// `Main.CancelClothesWindow(quiet: true)`.
    pub const CANCEL_CLOTHES: i32 = 85;
    /// `Main.mouseRightRelease = false`.
    pub const CLEAR_RIGHT_RELEASE: i32 = 86;
    /// `chest = a`.
    pub const SET_CHEST: i32 = 87;
    /// `Main.stackSplit = a`.
    pub const STACK_SPLIT: i32 = 88;
    /// `piggyBankProjTracker.Clear(); voidLensChest.Clear()`.
    pub const CLEAR_BANK_PROJECTILES: i32 = 89;
    pub const FIND_CHEST: i32 = 90;
    /// `OpenChest(a, b, args0)`.
    pub const OPEN_CHEST: i32 = 91;
    /// The dresser's lower half at (a, b): inventory, chest and chat closed, `OpenClothesWindow()`.
    pub const CLOTHES_WINDOW: i32 = 92;
    /// `WorldGen.ShootFromCannon(a, b, args0, args1, 0, 0f, whoAmI, fromWire: false)`.
    pub const SHOOT_CANNON: i32 = 93;
    /// `Chest.IsLocked(Main.tile[a, b])`.
    pub const IS_LOCKED: i32 = 94;
    pub const UNLOCK_CHEST: i32 = 95;
    pub const IS_RIGGED: i32 = 96;
    /// `_framesLeftEligibleForDeadmansChestDeathAchievement = a`.
    pub const DEADMANS_TIMER: i32 = 97;
    /// `AchievementsHelper.HandleSpecialEvent(this, a)`.
    pub const ACHIEVEMENT_EVENT: i32 = 98;
    /// `mount.Active`, plus 2 when also `mount.Cart`.
    pub const MOUNT: i32 = 99;
    pub const TRY_DISMOUNT: i32 = 100;
    pub const MINECART_HOOK: i32 = 101;
}

pub const ARGS: usize = 10;

pub trait UseEnv {
    fn op(&mut self, code: i32, a: i32, b: i32, args: &mut [i32; ARGS]) -> i32;
}

#[derive(Clone, Copy)]
struct Tile {
    ty: i32,
    fx: i32,
    fy: i32,
    active: bool,
    campfire: bool,
    torch: bool,
    sign: bool,
    basic_chest: bool,
}

fn bits(v: f32) -> i32 {
    v.to_bits() as i32
}

/// `Math.Sign(float)`.
fn sign(v: f32) -> i32 {
    (v > 0.0) as i32 - (v < 0.0) as i32
}

/// The buff tiles: (tile, buff, time, `SoundID.Item<n>`), pristine 32842-32883.
const BUFF_TILES: [(i32, i32, i32, i32); 7] =
    [(125, 29, 108000, 4), (621, 192, 7200, 2), (464, 348, 108000, 4), (699, 366, 108000, 179), (377, 159, 108000, 37), (354, 150, 108000, 4), (287, 93, 108000, 149)];
/// The large gems of the gem locks by style (`frameX / 54`).
const GEMS: [i32; 7] = [1526, 1524, 1525, 1523, 1522, 1527, 3643];

struct Use<'a, E: UseEnv> {
    env: &'a mut E,
    x: i32,
    y: i32,
}

impl<E: UseEnv> Use<'_, E> {
    fn ab(&mut self, code: i32, a: i32, b: i32) -> i32 {
        self.env.op(code, a, b, &mut [0; ARGS])
    }
    /// The operation on the clicked tile.
    fn here(&mut self, code: i32) -> i32 {
        self.ab(code, self.x, self.y)
    }
    /// The operation at `(a, b)` with leading arguments.
    fn with(&mut self, code: i32, a: i32, b: i32, lead: &[i32]) -> i32 {
        let mut args = [0; ARGS];
        args[..lead.len()].copy_from_slice(lead);
        self.env.op(code, a, b, &mut args)
    }
    fn tile(&mut self, x: i32, y: i32) -> Tile {
        let mut a = [0; ARGS];
        let ty = self.env.op(op::TILE, x, y, &mut a);
        Tile { ty, fx: a[0], fy: a[1], active: a[2] != 0, campfire: a[3] != 0, torch: a[4] != 0, sign: a[5] != 0, basic_chest: a[6] != 0 }
    }
    /// (`frameX`, `frameY`) of `Framing.GetTileSafely`.
    fn safe_frames(&mut self) -> (i32, i32) {
        let mut a = [0; ARGS];
        self.env.op(op::TILE_SAFELY, self.x, self.y, &mut a);
        (a[0], a[1])
    }
    fn send(&mut self, msg: i32, number: i32, rest: &[f32]) {
        let mut args = [0; ARGS];
        for (d, v) in args.iter_mut().zip(rest) {
            *d = bits(*v);
        }
        self.env.op(op::SEND, msg, number, &mut args);
    }
    #[allow(clippy::too_many_arguments)]
    fn projectile(&mut self, ty: i32, flags: i32, src: (i32, i32), pos: (f32, f32), vel: (f32, f32), damage: i32, knock_back: f32, ai: (f32, f32)) {
        self.with(
            op::NEW_PROJECTILE,
            ty,
            flags,
            &[src.0, src.1, bits(pos.0), bits(pos.1), bits(vel.0), bits(vel.1), damage, bits(knock_back), bits(ai.0), bits(ai.1)],
        );
    }
    /// `Wiring.HitSwitch(myX, myY); NetMessage.SendData(59, ..)`.
    fn hit_switch(&mut self) {
        self.here(op::HIT_SWITCH);
        self.send(59, self.x, &[self.y as f32]);
    }
    fn sound28(&mut self) {
        self.ab(op::SOUND_28, self.x * 16, self.y * 16);
    }
    fn grapple_cooldown(&mut self) {
        self.ab(op::GRAPPLE_COOLDOWN, 0, 0);
    }
    fn multiplayer_client(&mut self) -> bool {
        self.ab(op::NET_MODE, 0, 0) == 1
    }

    /// Tile 212 (pristine 32437-32481).
    fn snowball_launcher(&mut self) {
        self.ab(op::SET_COOLDOWN, 7, 0);
        self.ab(op::SOUND_ITEM, 11, 0);
        let t = self.tile(self.x, self.y);
        let mut num = t.fx / 18;
        let mut style = 0;
        while num >= 3 {
            style += 1;
            num -= 3;
        }
        num = self.x - num;
        let mut num3 = t.fy / 18;
        while num3 >= 3 {
            num3 -= 3;
        }
        num3 = self.y - num3;
        let speed = 12.0f32 + self.ab(op::RAND, 450, 0) as f32 * 0.01f32;
        let mut vx = self.ab(op::RAND_RANGE, 85, 105) as f32;
        let mut vy = self.ab(op::RAND_RANGE, -35, 11) as f32;
        let mut px = ((num + 2) * 16 - 8) as f32;
        let py = ((num3 + 2) * 16 - 8 - 4) as f32;
        if style == 0 {
            vx *= -1.0;
            px -= 14.0;
            px -= 2.0;
        } else {
            px += 14.0;
        }
        let scale = speed / f64::from(vx * vx + vy * vy).sqrt() as f32;
        vx *= scale;
        vy *= scale;
        let ai0 = -self.ab(op::RAND_RANGE, 0, 16);
        self.projectile(166, 3, (num, num3), (px, py), (vx, vy), 35, 3.5, (ai0 as f32, 0.0));
    }

    /// Tile 597: the full map, centred on the revealed pylons.
    fn pylon(&mut self) {
        self.ab(op::OPEN_MAP, 0, 0);
        let (fx, fy) = self.safe_frames();
        let (px, py) = (self.x - fx / 18 % 3, self.y - fy / 18 % 4);
        let count = self.ab(op::SET_MAP_PYLON, px, py);
        // `Rectangle.Including`, kept as (left, top, right, bottom).
        let (mut l, mut t, mut r, mut b) = (px, py, px, py);
        for i in 0..count {
            let mut a = [0; ARGS];
            if self.env.op(op::PYLON, i, 0, &mut a) != 0 {
                (l, t, r, b) = (l.min(a[0]), t.min(a[1]), r.max(a[0]), b.max(a[1]));
            }
        }
        let (l, t, w, h) = (l - 20, t - 20, r - l + 40, b - t + 40);
        let mut a = [0; ARGS];
        self.env.op(op::MAP_CENTRE, l + w / 2, t + h / 2, &mut a);
        let mut scale = f32::from_bits(a[2] as u32);
        for fit in [(a[0] - 40) as f32 / w as f32, (a[1] - 40) as f32 / h as f32] {
            if scale > fit {
                scale = fit;
                self.with(op::SET_MAP_SCALE, 0, 0, &[bits(scale)]);
            }
        }
    }

    fn campfire(&mut self, t: Tile) {
        self.sound28();
        let (x0, y0) = (self.x - t.fx % 54 / 18, self.y - t.fy % 36 / 18);
        if self.with(op::VALIDATE_SQUARE, x0, y0, &[3, 2, t.ty]) == 0 {
            return;
        }
        let d = if self.tile(x0, y0).fy >= 36 { -36 } else { 36 };
        for x in x0..x0 + 3 {
            for y in y0..y0 + 2 {
                let q = self.tile(x, y);
                if q.active && q.ty == t.ty {
                    self.with(op::ADD_FRAME, x, y, &[0, d]);
                }
            }
        }
        self.with(op::SEND_SQUARE, x0, y0, &[3, 2]);
    }

    fn trapdoor(&mut self, t: Tile) {
        let row = (self.y * 16) as f32;
        let cy = self.center_y();
        let mut n = self.with(op::SHIFT_TRAPDOOR, self.x, self.y, &[(row > cy) as i32]);
        if n == 0 {
            let cy = self.center_y();
            n = -self.with(op::SHIFT_TRAPDOOR, self.x, self.y, &[(row <= cy) as i32]);
        }
        if n != 0 {
            let cy = self.center_y();
            self.send(19, 2 + (t.ty != 387) as i32, &[self.x as f32, self.y as f32, (n * sign(row - cy)) as f32]);
        }
    }
    fn center_y(&mut self) -> f32 {
        f32::from_bits(self.ab(op::CENTER_Y, 0, 0) as u32)
    }

    /// Tile 494, the golf tee.
    fn golf_tee(&mut self) {
        for i in 0..1000 {
            if self.ab(op::OWN_GOLF_BALL, i, 0) != 0 {
                self.ab(op::KILL_PROJECTILE, i, 0);
            }
        }
        let ty = self.ab(op::GOLF_BALL_TYPE, 0, 0);
        let pos = ((self.x * 16) as f32 + 8.5, (self.y * 16 + 6) as f32);
        self.projectile(ty, 0, (self.x, self.y), pos, (0.0, 0.0), 0, 0.0, (0.0, -1.0));
    }

    /// Tile 338, the firework fountain.
    fn firework_fountain(&mut self, t: Tile) {
        let (x, y) = (self.x, if t.fy == 18 { self.y - 1 } else { self.y });
        for i in 0..1000 {
            if self.with(op::FOUNTAIN_AT, x, y, &[i]) != 0 {
                return;
            }
        }
        let ty = 419 + self.ab(op::RAND, 4, 0);
        self.projectile(ty, 2, (x, y), ((x * 16 + 8) as f32, (y * 16 + 2) as f32), (0.0, 0.0), 0, 0.0, (x as f32, y as f32));
    }

    /// Tile 466, the Eternia crystal stand.
    fn crystal_stand(&mut self) {
        self.grapple_cooldown();
        let base = self.y
            + match self.safe_frames().1 {
                0 => 3,
                18 => 2,
                36 => 1,
                _ => 0,
            };
        if self.ab(op::DD2_ONGOING, 0, 0) != 0 {
            self.here(op::DD2_SKIP_WAIT);
            return;
        }
        if self.ab(op::DD2_CAN_START, 0, 0) == 0 || self.ab(op::HAS_ITEM_OR_VOID, 3828, 0) == 0 {
            return;
        }
        if self.ab(op::DD2_WOULD_FAIL, self.x, base) != 0 {
            self.ab(op::DD2_FAILURE, 0, 0);
            return;
        }
        if self.ab(op::CONSUME_ITEM, 3828, 1) != 0 {
            self.ab(op::DD2_SUMMON, self.x, base);
        }
    }

    /// Tile 334, the old weapon rack: hang the held weapon, or knock the hung one off.
    fn weapon_rack(&mut self, t: Tile) {
        if self.ab(op::FITS_RACK, 0, 0) != 0 {
            self.grapple_cooldown();
            self.here(op::PLACE_WEAPON);
            return;
        }
        let y = match t.fy {
            0 => self.y + 1,
            36 => self.y - 1,
            _ => self.y,
        };
        let mut frame = self.tile(self.x, y).fx;
        let mut col = frame;
        let mut n = 0;
        while col >= 5000 {
            col -= 5000;
            n += 1;
        }
        if n != 0 {
            col = (n - 1) * 18;
        }
        col %= 54;
        if col == 18 {
            frame = self.tile(self.x - 1, y).fx;
        }
        if col == 36 {
            frame = self.tile(self.x - 2, y).fx;
        }
        if frame >= 5000 {
            self.grapple_cooldown();
            self.with(op::KILL_TILE, self.x, y, &[1]);
            if self.multiplayer_client() {
                self.send(17, 0, &[self.x as f32, y as f32, 1.0]);
            }
        }
    }

    /// Tile 440, the gem locks.
    fn gem_lock(&mut self, t: Tile) {
        let (style, on) = (t.fx / 54, t.fy / 54);
        let Some(&gem) = usize::try_from(style).ok().and_then(|i| GEMS.get(i)) else { return };
        if on == 0 && self.ab(op::HAS_GEM, gem, 0) != 0 {
            self.grapple_cooldown();
            let client = self.multiplayer_client();
            self.ab(op::CONSUME_ITEM, gem, 0);
            if client {
                self.send(105, self.x, &[self.y as f32, 1.0]);
            } else {
                self.with(op::TOGGLE_GEM_LOCK, self.x, self.y, &[1]);
            }
        } else if on == 1 {
            self.grapple_cooldown();
            if self.multiplayer_client() {
                self.send(105, self.x, &[self.y as f32]);
            } else {
                self.with(op::TOGGLE_GEM_LOCK, self.x, self.y, &[0]);
            }
        }
    }

    fn dial(&mut self, which: i32) {
        let mut a = [0; ARGS];
        self.env.op(op::DIAL, which, 0, &mut a);
        if a[0] == 0 && (a[1] == 0 || self.multiplayer_client()) {
            self.ab(op::USE_DIAL, which, 0);
            self.ab(op::SOUND_ITEM, 4, 0);
        }
    }

    /// Tile 79: the head side sleeps, the bottom side sets or removes the spawn point.
    fn bed(&mut self, t: Tile) {
        let sx = self.x - t.fx / 18 + if t.fx >= 72 { 5 } else { 2 };
        let mut row = t.fy / 18;
        while row > 1 {
            row -= 2;
        }
        let sy = self.y - row + 2;
        // `IsHoveringOverABottomSideOfABed`
        let bottom = (t.fx % 72 < 36) != (t.fx / 72 == 1);
        if !bottom {
            if self.with(op::SNAP_RANGE, self.x, self.y, &[96]) != 0 {
                self.grapple_cooldown();
                self.here(op::SLEEP);
            }
            return;
        }
        let mut a = [0; ARGS];
        self.env.op(op::FIND_SPAWN, 0, 0, &mut a);
        if (a[0], a[1]) == (sx, sy) {
            self.ab(op::REMOVE_SPAWN, 0, 0);
        } else if self.ab(op::CHECK_SPAWN, sx, sy) != 0 {
            self.ab(op::CHANGE_SPAWN, sx, sy);
        }
    }

    /// The chain: `None` when no branch takes the tile, else the branch's `flag2`.
    fn chain(&mut self, t: Tile) -> Option<bool> {
        match t.ty {
            132 | 136 | 144 => self.hit_switch(),
            597 => self.pylon(),
            441 | 468 => {
                let mut col = t.fx / 18;
                while col > 1 {
                    col -= 2;
                }
                self.with(op::LOCK_ANIMATION, self.x - col, self.y - t.fy / 18, &[t.ty]);
                self.hit_switch();
            }
            139 => {
                self.sound28();
                self.here(op::SWITCH_MB);
            }
            _ if t.campfire => self.campfire(t),
            207 => {
                self.sound28();
                self.here(op::SWITCH_FOUNTAIN);
            }
            410 | 480 | 509 | 657 | 658 | 720 | 721 | 725 | 733 => {
                self.sound28();
                self.grapple_cooldown();
                self.here(op::SWITCH_MONOLITH);
            }
            455 => {
                self.sound28();
                self.grapple_cooldown();
                self.ab(op::TOGGLE_PARTY, 0, 0);
            }
            216 => {
                self.here(op::LAUNCH_ROCKET);
            }
            386 | 387 => self.trapdoor(t),
            388 | 389 => {
                let closing = (t.ty == 389) as i32;
                if self.with(op::SHIFT_TALL_GATE, self.x, self.y, &[closing]) != 0 {
                    self.send(19, 4 + closing, &[self.x as f32, self.y as f32]);
                }
            }
            15 | 497 | 89 | 102 | 487 => {
                if self.with(op::SNAP_RANGE, self.x, self.y, &[40]) == 0 {
                    return Some(false);
                }
                self.grapple_cooldown();
                self.here(op::SIT_DOWN);
            }
            335 => {
                self.here(op::LAUNCH_ROCKET_SMALL);
            }
            411 if t.fx < 36 => self.hit_switch(),
            494 => self.golf_tee(),
            338 => self.firework_fountain(t),
            33 | 49 | 372 | 174 | 646 => {
                self.with(op::ADD_FRAME, self.x, self.y, &[if t.fx > 0 { -18 } else { 18 }, 0]);
                self.here(op::SEND_SQUARE);
                self.grapple_cooldown();
            }
            _ if t.torch || (t.ty == 50 && t.fx == 90) => {
                self.here(op::KILL_TILE);
                if self.multiplayer_client() {
                    self.send(17, 0, &[self.x as f32, self.y as f32]);
                }
                self.grapple_cooldown();
            }
            466 => self.crystal_stand(),
            334 if self.ab(op::USING_ITEM, 0, 0) == 0 => self.weapon_rack(t),
            440 => self.gem_lock(t),
            395 | 698 if self.ab(op::USING_ITEM, 0, 0) == 0 => {
                self.with(op::TILE_ENTITY, self.x, self.y, &[t.ty]);
            }
            520 | 471 | 470 | 475 => {
                self.with(op::TILE_ENTITY, self.x, self.y, &[t.ty]);
            }
            356 => self.dial(0),
            663 => self.dial(1),
            79 => self.bed(t),
            _ if t.sign => self.sign(t),
            104 => self.clock(),
            237 => self.altar(),
            10 => self.closed_door(),
            11 => self.open_door(),
            88 => self.dresser(t),
            209 => self.cannon(t),
            510 | 511 => self.turntable(t),
            _ if t.basic_chest || matches!(t.ty, 29 | 97 | 463 | 491) => self.container(t),
            314 => self.track()?,
            ty => {
                let &(_, buff, time, sound) = BUFF_TILES.iter().find(|b| b.0 == ty)?;
                self.ab(op::ADD_BUFF, buff, time);
                self.ab(op::SOUND_ITEM, sound, 0);
            }
        }
        Some(true)
    }
}

/// `Player.TileInteractionsUse(x, y)`.
pub fn run(env: &mut impl UseEnv, x: i32, y: i32) {
    let mut u = Use { env, x, y };
    let mut facts = [0; ARGS];
    u.env.op(op::FACTS, 0, 0, &mut facts);
    let [blocked, release, attempted, cooldown, ..] = facts;
    if blocked != 0 || attempted == 0 {
        return;
    }
    let t = u.tile(x, y);
    let launcher = t.ty == 212;
    if release == 0 && !launcher {
        return;
    }
    let mut happened = launcher && cooldown <= 0;
    if happened {
        u.snowball_launcher();
    }
    if release != 0 {
        happened |= u.chain(t).unwrap_or(false);
        happened |= u.here(op::CRAFTING_STATION) != 0;
    }
    if happened {
        u.ab(op::HAPPENED, 0, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One tile everywhere, the operations logged; every query answers 0 except `yes`.
    struct Fake {
        tile: (i32, i32, i32),
        facts: [i32; 4],
        yes: Vec<i32>,
        log: Vec<(i32, i32, i32)>,
    }
    impl UseEnv for Fake {
        fn op(&mut self, code: i32, a: i32, b: i32, args: &mut [i32; ARGS]) -> i32 {
            match code {
                op::FACTS => args[..4].copy_from_slice(&self.facts),
                op::TILE => {
                    args[..3].copy_from_slice(&[self.tile.1, self.tile.2, 1]);
                    return self.tile.0;
                }
                _ => self.log.push((code, a, b)),
            }
            self.yes.contains(&code) as i32
        }
    }
    fn go(tile: (i32, i32, i32), facts: [i32; 4], yes: &[i32]) -> Vec<(i32, i32, i32)> {
        let mut f = Fake { tile, facts, yes: yes.to_vec(), log: vec![] };
        run(&mut f, 100, 50);
        f.log
    }

    #[test]
    fn nothing_happens_without_a_fresh_click() {
        assert_eq!(go((136, 0, 0), [0, 0, 1, 0], &[]), vec![], "held");
        assert_eq!(go((136, 0, 0), [0, 1, 0, 0], &[]), vec![], "no attempt");
        assert_eq!(go((136, 0, 0), [1, 1, 1, 0], &[]), vec![], "the wire menu is open");
    }

    #[test]
    fn a_plain_tile_only_asks_for_a_crafting_station() {
        assert_eq!(go((1, 0, 0), [0, 1, 1, 0], &[]), vec![(op::CRAFTING_STATION, 100, 50)]);
        assert_eq!(go((18, 0, 0), [0, 1, 1, 0], &[op::CRAFTING_STATION]).last(), Some(&(op::HAPPENED, 0, 0)));
    }

    #[test]
    fn a_switch_is_hit_and_sent() {
        let log = go((136, 0, 0), [0, 1, 1, 0], &[]);
        assert_eq!(log, vec![(op::HIT_SWITCH, 100, 50), (op::SEND, 59, 100), (op::CRAFTING_STATION, 100, 50), (op::HAPPENED, 0, 0)]);
    }

    #[test]
    fn a_seat_out_of_reach_is_not_an_interaction() {
        assert_eq!(go((15, 0, 0), [0, 1, 1, 0], &[]).last().unwrap().0, op::CRAFTING_STATION);
    }

    #[test]
    fn the_bed_sides() {
        assert!(go((79, 0, 0), [0, 1, 1, 0], &[op::CHECK_SPAWN]).contains(&(op::CHANGE_SPAWN, 102, 52)));
        assert!(go((79, 54, 18), [0, 1, 1, 0], &[op::SNAP_RANGE]).contains(&(op::SLEEP, 100, 50)));
        assert!(go((79, 126, 0), [0, 1, 1, 0], &[op::CHECK_SPAWN]).contains(&(op::CHANGE_SPAWN, 98, 52)), "the mirrored bed");
    }

    #[test]
    fn the_launcher_fires_while_held_and_cools_down() {
        assert!(go((212, 0, 0), [0, 0, 1, 0], &[]).iter().any(|l| l.0 == op::NEW_PROJECTILE));
        assert_eq!(go((212, 0, 0), [0, 0, 1, 3], &[]), vec![]);
    }

    #[test]
    fn a_door_is_tried_both_ways_and_a_piggy_bank_opens() {
        assert_eq!(go((10, 0, 0), [0, 1, 1, 0], &[]).iter().filter(|l| l.0 == op::OPEN_DOOR).count(), 2, "still closed after the first");
        // The fake's open chest is 0, so the bank replaces it.
        assert!(go((29, 0, 0), [0, 1, 1, 0], &[]).contains(&(op::OPEN_CHEST, 100, 50)));
    }
}
