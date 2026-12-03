//! ABI 33 unit 20 `mining`. **Ported** (every entry admitted).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_USE_MINING_TOOLS` (320): `ItemCheck_UseMiningTools(Item sItem)`
//! * `PLAYER_ENTRY_PICK_TILE` (321): `PickTile(int x, int y, int pickPower, int dealDamageAsIfBaseNumberIs = -1)`
//! * `PLAYER_ENTRY_PICK_WALL` (322): `PickWall(int x, int y, int damage)`
//! * `PLAYER_ENTRY_GET_OTHER_PLAYERS_PICK_TILE` (323): `GetOtherPlayersPickTile(int x, int y, int pickDamage)`
//! * `PLAYER_ENTRY_HAS_ENOUGH_PICK_POWER_TO_HURT_TILE` (324): `HasEnoughPickPowerToHurtTile(int x, int y) -> bool`
//! * `PLAYER_ENTRY_IS_TARGET_TILE_IN_ITEM_RANGE` (325): `IsTargetTileInItemRange(Item sItem) -> bool`
//! * `PLAYER_ENTRY_IS_NEAR_FAIRY` (326): `isNearFairy() -> bool`
//! * `PLAYER_ENTRY_IS_NEAR_NPC` (327): `isNearNPC(int type, float range = -1f) -> bool`
//! * `PLAYER_ENTRY_USE_LAWN_MOWER` (328): `ItemCheck_UseLawnMower(Item sItem)`
//! * `PLAYER_ENTRY_TRY_DESTROYING_DRONES` (329): `ItemCheck_TryDestroyingDrones(Item sItem)`
//! * `PLAYER_ENTRY_USE_TELEPORT_ROD` (330): `ItemCheck_UseTeleportRod(Item sItem)`
//! * `PLAYER_ENTRY_TRY_REPLANTING_HERBS` (331): `TryReplantingHerbs(int herbStyle)`
//! * `PLAYER_ENTRY_CLEAR_MINING_CACHE_AT` (332): `ClearMiningCacheAt(int x, int y, int hitTileCacheType)`
//! * `PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY` (333): `GetTargetTileWithReverseGravity(out int screenTargetTileX, out int screenTargetTileY)`
//!
//! Source (pristine Player.cs, ~1230 lines): GetTargetTileWithReverseGravity 53049-53057, ItemCheck_UseMiningTools 46057-46117, ItemCheck_UseMiningTools_ActuallyUseMiningTool 46119-46256, ItemCheck_UseMiningTools_TryFindingWallToHammer 46307-46381, ItemCheck_UseMiningTools_TryHittingWall 46383-46391, CanPlayerSmashWall 46393-46416, PickWall 46418-46443, ItemCheck_UseMiningTools_TryPoundingTile 46445-46787, IsAHammerTarget 46009-46016, IsTilePoundable 46018-46029, UseShovel 46031-46041, DamageTileWithShovel 46043-46055, IsBottomOfTreeTrunkNoRoots 46258-46277, TryReplantingTree 46279-46297, TryReplantingHerbs 46299-46305, IsTargetTileInItemRange 46789-46792, GetOtherPlayersPickTile 54483-54487, PickTile 54489-54559, PickTile_DetermineDamage 54561-54577, ClearMiningCacheAt 54579-54583, isNearFairy 54585-54598, isNearNPC 54600-54617, HasEnoughPickPowerToHurtTile 54619-54634, GetPickaxeDamage 54636-54825, DoesPickTargetTransformOnKill 54827-54834, GetBestPickaxe 40499-40510, ItemCheck_UseLawnMower 47459-47466, ItemCheck_TryDestroyingDrones 45716-45743, ItemCheck_UseTeleportRod 45949-46007.
//!
//! Ids: presentation and service `player_unit_id(20, 0..=999)` = 220000..=220999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit20Mining.cs` (`PresentationUnit20` / `ServiceUnit20`).
//!
//! # How it is split
//!
//! * Native: every Player-side decision (tool and range gates, GetPickaxeDamage, GetBestPickaxe, the wall search, the
//!   pound/slope choice for platforms, slopes, tracks and the 137 / 424 / 442 frame cycles, IsBottomOfTreeTrunkNoRoots,
//!   IsInTileInteractionRange, the teleport-rod target, the NPC proximity tests, Main.DamageVar). Tiles are read from the
//!   native grid; WorldGen.SolidTile is the grid's; Main.wallHouse is the grid's table (installed by the facts service).
//! * `PickTile` (321) and `PickWall` (322) are entry CALLs from `ItemCheck_UseMiningTools` (pristine calls them by name,
//!   so they run native when admitted), as is `LimitPointToPlayerReachableArea` (275, unit 17) from the teleport rod.
//! * Services: the per-type tile tables that are not in the grid (`Main.tileHammer`, `tileAxe`, `TileID.Sets.*`, ...)
//!   and a few world statics ([`SVC_FACTS`]); the player's `hitTile` / `hitReplace` buffers (reference fields; HitTile's
//!   AddDamage draws `Main.rand` in C#, in order); the WorldGen tile-grid operations (CanKillTile, KillWall, PoundTile,
//!   SlopeTile, CanPoundTile, PlaceTile, Minecart.FrameTrack, TEDisplayDoll.TryChangePose, frame and slope writes,
//!   TryReplantingTree's TileObject placement); IntentionGuesser; Projectile.Kill of owned drones;
//!   NPC.npcsFoundForCheckActive. `WorldGen.KillTile` and `SendTileSquare` are TILE_OP; netcode is NET_SEND.
//! * Presentation: Main.ItemIconCacheUpdate, AchievementsHelper.CurrentlyMining / HandleMining, Main.blockMouse,
//!   LucyAxeMessage.

use super::item_use::{apply_item_time, item_time_is_zero};
use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED && (PLAYER_ENTRY_USE_MINING_TOOLS..=PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY).contains(&entry)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_USE_MINING_TOOLS => use_mining_tools(state, host, ctx, rng),
        PLAYER_ENTRY_PICK_TILE => pick_tile(state, host),
        PLAYER_ENTRY_PICK_WALL => pick_wall(state, host),
        PLAYER_ENTRY_GET_OTHER_PLAYERS_PICK_TILE => get_other_players_pick_tile(state, host),
        PLAYER_ENTRY_HAS_ENOUGH_PICK_POWER_TO_HURT_TILE => has_enough_pick_power(state, host, ctx),
        PLAYER_ENTRY_IS_TARGET_TILE_IN_ITEM_RANGE => is_target_tile_in_item_range(state, ctx),
        PLAYER_ENTRY_IS_NEAR_FAIRY => is_near_npc_entry(state, host, ctx, true),
        PLAYER_ENTRY_IS_NEAR_NPC => is_near_npc_entry(state, host, ctx, false),
        PLAYER_ENTRY_USE_LAWN_MOWER => use_lawn_mower(state, host, ctx),
        PLAYER_ENTRY_TRY_DESTROYING_DRONES => try_destroying_drones(state, host, ctx),
        PLAYER_ENTRY_USE_TELEPORT_ROD => use_teleport_rod(state, host, ctx, rng),
        PLAYER_ENTRY_TRY_REPLANTING_HERBS => try_replanting_herbs(state, host),
        PLAYER_ENTRY_CLEAR_MINING_CACHE_AT => clear_mining_cache_at(state, host),
        PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY => get_target_tile_with_reverse_gravity(state),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Ids.

/// SERVICE: tile-type facts. i1..i7 = tile types (-1 none) -> ints[k] = the `TF_*` bits of type i(k+1) (0 for -1);
/// int_value = the `WF_*` world bits. Also installs the grid's solid / platform / no-attach rules and `Main.wallHouse`
/// (SolidCollisionBridge.EnsureRules and the wall-house table), which native code reads afterwards.
pub const SVC_FACTS: i32 = player_unit_id(PLAYER_UNIT_MINING, 0);
/// SERVICE: `hitTile.HitObject(i1 x, i2 y, i3 hitType)` -> int_value.
pub const SVC_HIT_OBJECT: i32 = player_unit_id(PLAYER_UNIT_MINING, 1);
/// SERVICE: `hitTile.AddDamage(i1 tileId, i2 damageAmount, i3 updateAmount)` -> int_value (draws `Main.rand.NextFloat`
/// when it updates).
pub const SVC_ADD_DAMAGE: i32 = player_unit_id(PLAYER_UNIT_MINING, 2);
/// SERVICE: `hitTile.Prune()`.
pub const SVC_PRUNE: i32 = player_unit_id(PLAYER_UNIT_MINING, 3);
/// SERVICE: `hitTile.Clear(i1 tileId)` (draws HitTile's own private random, not Main.rand).
pub const SVC_CLEAR: i32 = player_unit_id(PLAYER_UNIT_MINING, 4);
/// SERVICE: `hitTile.UpdatePosition(i1 tileId, i2 x, i3 y)`.
pub const SVC_UPDATE_POSITION: i32 = player_unit_id(PLAYER_UNIT_MINING, 5);
/// SERVICE: the body of `ClearMiningCacheAt(i1 x, i2 y)`: `hitReplace.TryClearingAndPruning(x, y, 1);
/// hitTile.TryClearingAndPruning(x, y, 1)`.
pub const SVC_CLEAR_MINING_CACHE: i32 = player_unit_id(PLAYER_UNIT_MINING, 6);
/// SERVICE: `WorldGen.CanKillTile(i1, i2)` -> bool.
pub const SVC_CAN_KILL_TILE: i32 = player_unit_id(PLAYER_UNIT_MINING, 7);
/// SERVICE: `WorldGen.KillWall(i1, i2, fail i3)`.
pub const SVC_KILL_WALL: i32 = player_unit_id(PLAYER_UNIT_MINING, 8);
/// SERVICE: `WorldGen.PoundTile(i1, i2)`.
pub const SVC_POUND_TILE: i32 = player_unit_id(PLAYER_UNIT_MINING, 9);
/// SERVICE: `WorldGen.SlopeTile(i1, i2, slope i3)`.
pub const SVC_SLOPE_TILE: i32 = player_unit_id(PLAYER_UNIT_MINING, 10);
/// SERVICE: `WorldGen.CanPoundTile(i1, i2)` -> bool.
pub const SVC_CAN_POUND_TILE: i32 = player_unit_id(PLAYER_UNIT_MINING, 11);
// 220012 (Minecart.FrameTrack) is native since ABI 42 unit 47: CALL 861 op MOUNT_FX_FRAME_TRACK_APPLY writes its result.
/// SERVICE: `TEDisplayDoll.TryChangePose(i1, i2)`.
pub const SVC_DOLL_CHANGE_POSE: i32 = player_unit_id(PLAYER_UNIT_MINING, 13);
/// SERVICE: `Main.tile[i1, i2].frameX = (short)i3`.
pub const SVC_SET_FRAME_X: i32 = player_unit_id(PLAYER_UNIT_MINING, 14);
/// SERVICE: `Main.tile[i1, i2].slope((byte)i3)`.
pub const SVC_SET_SLOPE: i32 = player_unit_id(PLAYER_UNIT_MINING, 15);
/// SERVICE: `WorldGen.PlaceTile(i1, i2, i3 type, mute i4, forced i5, plr i6, style i7)` -> bool.
pub const SVC_PLACE_TILE: i32 = player_unit_id(PLAYER_UNIT_MINING, 16);
/// SERVICE: `TryReplantingTree()` (TileObject.CanPlace / Place, SquareTileFrame, the post-placement hook and
/// SendObjectPlacement: tile-grid code, run managed as one block).
pub const SVC_REPLANT_TREE: i32 = player_unit_id(PLAYER_UNIT_MINING, 17);
/// SERVICE: `IntentionGuesser.Track(this, i1 x, i2 y, (GuessedPlayerIntention)i3)`.
pub const SVC_INTENTION_TRACK: i32 = player_unit_id(PLAYER_UNIT_MINING, 18);
/// SERVICE: `IntentionGuesser.AllowTracking()`.
pub const SVC_INTENTION_ALLOW: i32 = player_unit_id(PLAYER_UNIT_MINING, 19);
/// SERVICE: `for i in 0..1000: if (Main.projectile[i].owner == whoAmI && Main.projectile[i].type == i1)
/// Main.projectile[i].Kill()` (the drone loops of ItemCheck_TryDestroyingDrones).
pub const SVC_KILL_OWNED_PROJECTILES: i32 = player_unit_id(PLAYER_UNIT_MINING, 20);
/// SERVICE: `NPC.npcsFoundForCheckActive[i1] || [i2] || [i3]` (-1 = none) -> bool.
pub const SVC_NPCS_FOUND: i32 = player_unit_id(PLAYER_UNIT_MINING, 21);

/// PRESENTATION: `LucyAxeMessage`: i1 = 0 Create / 1 TryCreatingMessageWithCooldown(.., i4 cooldown), i2 = source,
/// (f0, f1) = position, (f2, f3) = velocity.
pub const PRES_LUCY_AXE_MESSAGE: i32 = player_unit_id(PLAYER_UNIT_MINING, 500);
/// PRESENTATION: `Main.ItemIconCacheUpdate(i1)`.
pub const PRES_ITEM_ICON_CACHE_UPDATE: i32 = player_unit_id(PLAYER_UNIT_MINING, 501);
/// PRESENTATION: `AchievementsHelper.CurrentlyMining = i1 != 0`.
pub const PRES_CURRENTLY_MINING: i32 = player_unit_id(PLAYER_UNIT_MINING, 502);
/// PRESENTATION: `AchievementsHelper.HandleMining()`.
pub const PRES_HANDLE_MINING: i32 = player_unit_id(PLAYER_UNIT_MINING, 503);
/// PRESENTATION: `Main.blockMouse = true`.
pub const PRES_BLOCK_MOUSE: i32 = player_unit_id(PLAYER_UNIT_MINING, 504);

// Tile-type fact bits (SVC_FACTS ints[k]).
pub const TF_HAMMER: i32 = 1 << 0; // Main.tileHammer
pub const TF_AXE: i32 = 1 << 1; // Main.tileAxe
pub const TF_NO_FAIL: i32 = 1 << 2; // Main.tileNoFail
pub const TF_DUNGEON: i32 = 1 << 3; // Main.tileDungeon
pub const TF_CLOUDS: i32 = 1 << 4; // TileID.Sets.Clouds
pub const TF_ROPE: i32 = 1 << 5; // Main.tileRope
pub const TF_CONTAINER: i32 = 1 << 6; // Main.tileContainer
pub const TF_MOSS: i32 = 1 << 7; // Main.tileMoss
pub const TF_MOSS_BRICK: i32 = 1 << 8; // TileID.Sets.tileMossBrick
pub const TF_TREE_TRUNK: i32 = 1 << 9; // TileID.Sets.IsATreeTrunk
pub const TF_GEM_TREE: i32 = 1 << 10; // TileID.Sets.CountsAsGemTree
pub const TF_SHOVEL: i32 = 1 << 11; // TileID.Sets.CanBeDugByShovel
pub const TF_GRASS: i32 = 1 << 12; // TileID.Sets.Conversion.Grass
pub const TF_JUNGLE_GRASS: i32 = 1 << 13; // TileID.Sets.Conversion.JungleGrass
pub const TF_LIVING_FIRE: i32 = 1 << 14; // TileID.Sets.IsLivingFire
pub const TF_SOLID: i32 = 1 << 15; // Main.tileSolid
pub const TF_SOLID_TOP: i32 = 1 << 16; // Main.tileSolidTop
pub const TF_PLATFORM: i32 = 1 << 17; // TileID.Sets.Platforms
pub const TF_NO_ATTACH: i32 = 1 << 18; // Main.tileNoAttach
pub const TF_BEAM: i32 = 1 << 19; // TileID.Sets.IsBeam
pub const TF_TREE_TYPE: i32 = 1 << 20; // WorldGen.IsTreeType

// World bits (SVC_FACTS int_value).
pub const WF_INFECTED_SEED: i32 = 1 << 0; // Main.infectedSeed
pub const WF_TENTH_ANNIVERSARY: i32 = 1 << 1; // Main.tenthAnniversaryWorld
pub const WF_DOWNED_PLANT_BOSS: i32 = 1 << 2; // NPC.downedPlantBoss
pub const WF_DED_SERV: i32 = 1 << 3; // Main.dedServ
pub const WF_GAMEPAD_DISABLE_CURSOR_ITEM_ICON: i32 = 1 << 4; // Main.GamepadDisableCursorItemIcon

// ---------------------------------------------------------------------------------------------------------------------
// Commands.

fn svc(id: i32, args: &[i32]) -> PlayerCommand {
    let mut c = service(id);
    for (k, v) in args.iter().enumerate().take(7) {
        c.ints[1 + k] = *v;
    }
    c
}

fn pres(id: i32, args: &[i32]) -> PlayerCommand {
    let mut c = presentation(id);
    for (k, v) in args.iter().enumerate().take(7) {
        c.ints[1 + k] = *v;
    }
    c
}

/// SVC_FACTS for up to 7 tile types (missing ones are -1).
fn facts_cmd(types: &[i32]) -> PlayerCommand {
    let mut c = service(SVC_FACTS);
    for k in 0..7 {
        c.ints[1 + k] = types.get(k).copied().unwrap_or(-1);
    }
    c
}

/// `NetMessage.SendData(msg, -1, -1, null, number, number2, number3, number4, number5)`.
fn net_send(msg: i32, number: i32, number2: f32, number3: f32, number4: f32, number5: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c.floats[0] = number2;
    c.floats[1] = number3;
    c.floats[2] = number4;
    c.ints[4] = number5;
    c
}

/// TILE_OP 0: `WorldGen.KillTile(x, y, fail, effectOnly)` (noItem false).
fn kill_tile(x: i32, y: i32, fail: bool, effect_only: bool) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_TILE_OP);
    c.ints[0] = 0;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = fail as i32;
    c.ints[4] = effect_only as i32;
    c.ints[5] = 0;
    c
}

/// TILE_OP 2: `NetMessage.SendTileSquare(-1, x, y)` (size 1).
fn send_tile_square(x: i32, y: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_TILE_OP);
    c.ints[0] = 2;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = 1;
    c
}

/// `SoundEngine.PlaySound(type, x, y)` (Style 1, volume 1, pitch 0).
fn sound(legacy_type: i32, x: i32, y: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = legacy_type;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = 1;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

/// CALL 96: `Hurt(PlayerDeathReason.ByOther(reason), damage, hitDirection, pvp false, quiet false, Crit false,
/// cooldownCounter)`.
fn hurt_by_other(reason: i32, damage: i32, hit_direction: i32, cooldown_counter: i32) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_HURT_BY_OTHER);
    c.ints[1] = reason;
    c.ints[2] = damage;
    c.ints[3] = hit_direction;
    c.ints[4] = 0;
    c.ints[5] = 0;
    c.ints[6] = 0;
    c.ints[7] = cooldown_counter;
    c
}

/// The host answer of the phase being resumed (`None` when the phase was entered internally).
fn need(h: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    h.ok_or(PLAYER_ERR_BAD_HOST)
}

// ---------------------------------------------------------------------------------------------------------------------
// Tile reads.

/// One `Main.tile` cell as this unit reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cell {
    active: bool,
    nactive: bool,
    half_brick: bool,
    slope: u8,
    tile_type: u16,
    wall: u16,
    frame_x: i16,
    frame_y: i16,
}

impl Cell {
    fn top_slope(&self) -> bool {
        self.slope == 1 || self.slope == 2
    }
    fn bottom_slope(&self) -> bool {
        self.slope == 3 || self.slope == 4
    }
    fn left_slope(&self) -> bool {
        self.slope == 2 || self.slope == 4
    }
    fn right_slope(&self) -> bool {
        self.slope == 1 || self.slope == 3
    }
}

/// `Main.tile[x, y]`: `None` for a null entry; an index outside the array (C# throws) or no native grid is an error.
fn tile_at(x: i32, y: i32) -> Result<Option<Cell>, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        return Err(PLAYER_ERR_GRID);
    }
    let t = g.records[x as usize * g.height + y as usize];
    if t.present == 0 {
        return Ok(None);
    }
    let s = t.s_header;
    Ok(Some(Cell {
        active: s & 0x20 != 0,
        nactive: s & 0x60 == 0x20,
        half_brick: s & 0x400 != 0,
        slope: ((s & 0x7000) >> 12) as u8,
        tile_type: t.tile_type,
        wall: t.wall,
        frame_x: t.frame_x,
        frame_y: t.frame_y,
    }))
}

/// `Main.tile[x, y]` dereferenced: a null entry throws in C#, so it is an error here (the managed body throws too).
fn tile(x: i32, y: i32) -> Result<Cell, i32> {
    tile_at(x, y)?.ok_or(PLAYER_ERR_GRID)
}

/// `Main.wallHouse[wall]` (the grid's table, installed by [`SVC_FACTS`]).
fn wall_house(wall: u16) -> Result<bool, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    Ok(*g.wall_house.get(wall as usize).ok_or(PLAYER_ERR_GRID)? != 0)
}

/// `WorldGen.SolidTile(x, y)`.
fn solid_tile(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid_tile(x, y).map_err(|_| PLAYER_ERR_GRID)
}

/// `WorldGen.InWorld(x, y)`.
fn in_world(input: &PlayerWorldInput, x: i32, y: i32) -> bool {
    !(x < 0 || x >= input.max_tiles_x || y < 0 || y >= input.max_tiles_y)
}

/// `WorldGen.IsLockedDoor(x, y)`.
fn is_locked_door(x: i32, y: i32) -> Result<bool, i32> {
    let t = tile(x, y)?;
    Ok(t.tile_type == 10 && t.frame_y >= 594 && t.frame_y <= 646 && t.frame_x < 54)
}

/// `Collision.AnyWallOfTypeOnLine(x1, y1, x2, y2, wallId)` on the native grid.
fn any_wall_of_type_on_line(input: &PlayerWorldInput, x1: i32, y1: i32, x2: i32, y2: i32, wall: u16) -> Result<bool, i32> {
    let mut out = 0;
    if crate::tile_grid::trs_any_wall_on_line(x1, y1, x2, y2, wall, input.max_tiles_x, input.max_tiles_y, &mut out) != 0 {
        return Err(PLAYER_ERR_GRID);
    }
    Ok(out != 0)
}

// ---------------------------------------------------------------------------------------------------------------------
// Shared Player helpers.

/// `IsInTileInteractionRange(targetX, targetY, TileReachCheckSettings.Simple, TB)` (pristine 32331 and
/// TileReachCheckSettings.GetTileRegion).
fn in_tile_interaction_range(state: &PlayerState, target_x: i32, target_y: i32, tb: i32) -> bool {
    let (mut x, mut y) = (state.statics.tile_range_x, state.statics.tile_range_y);
    if x > 20 {
        x = 20;
    }
    if y > 20 {
        y = 20;
    }
    x += tb;
    y += tb;
    let r = &state.record;
    let (px, py, w, h) = (r.position_x, r.position_y, r.width, r.height);
    let lx = (px / 16.0) as i32 - x;
    let hx = (((px + w as f32) / 16.0) as f64).ceil() as i32 - 1 + x;
    let ly = (py / 16.0) as i32 - y;
    let hy = (((py + h as f32) / 16.0) as f64).ceil() as i32 - 1 + y;
    !(target_x < lx || target_x > hx || target_y < ly || target_y > hy)
}

/// `IsTilePoundable(tile)` with the facts of its type.
fn is_tile_poundable(t: &Cell, f: i32) -> bool {
    if f & TF_HAMMER != 0 {
        return false;
    }
    if f & TF_SOLID == 0 && !matches!(t.tile_type, 314 | 424 | 442 | 351 | 470) {
        return f & TF_LIVING_FIRE != 0;
    }
    true
}

/// `IsAHammerTarget(tile)`.
fn is_a_hammer_target(t: &Cell, f: i32) -> bool {
    if f & TF_HAMMER == 0 {
        return is_tile_poundable(t, f);
    }
    true
}

/// `IsBottomOfTreeTrunkNoRoots(x, y)` with the facts of the tile's type.
fn is_bottom_of_tree_trunk_no_roots(t: &Cell, f: i32) -> bool {
    if !t.active {
        return false;
    }
    if f & TF_TREE_TRUNK == 0 && t.tile_type != 323 {
        return false;
    }
    !(t.tile_type != 323 && t.frame_y >= 132 && t.frame_y <= 176 && (t.frame_x == 22 || t.frame_x == 44))
}

/// `GetBestPickaxe()`: the inventory slot (0..50) of the best pickaxe, or -1.
fn get_best_pickaxe(ctx: &PlayerContext) -> Result<i32, i32> {
    let mut best: Option<(i32, i32)> = None;
    for i in 0..50 {
        let it = ctx.item_record(i).ok_or(PLAYER_ERR_TABLE)?;
        if it.stack > 0 && it.pick > 0 && best.map_or(true, |(_, p)| it.pick > p) {
            best = Some((i, it.pick));
        }
    }
    Ok(best.map_or(-1, |(i, _)| i))
}

/// The side effects `GetPickaxeDamage` leaves for the host: `hitTile.UpdatePosition` calls and `Main.blockMouse`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PickEffects {
    updates: [(i32, i32); 2],
    n: usize,
    block_mouse: bool,
}

/// `GetPickaxeDamage(x, y, pickPower, hitBufferIndex, tileTarget)` (pristine 54636): `f` are the facts of the target
/// tile's type, `world` the SVC_FACTS world bits. The UpdatePosition / blockMouse side effects are returned in order.
fn get_pickaxe_damage(input: &PlayerWorldInput, mut x: i32, mut y: i32, pick: i32, target: Cell, f: i32, world: i32) -> Result<(i32, PickEffects), i32> {
    let mut fx = PickEffects::default();
    let mut tt = target;
    let t = tt.tile_type as i32;
    let has = |bit: i32| f & bit != 0;
    let good = input.has(PLAYER_WORLD_GET_GOOD);
    let mut num = 0;
    if has(TF_NO_FAIL) {
        num = 100;
    }
    if !has(TF_DUNGEON) && t != 58 && t != 25 && t != 117 && t != 203 {
        if t == 85 {
            num = if !good { num + pick } else { num + pick / 4 };
        } else if t != 48 && t != 232 && !has(TF_CLOUDS) {
            if t == 226 {
                num += pick / 4;
            } else if t != 107 && t != 221 {
                if t != 108 && t != 222 {
                    if t == 111 || t == 223 {
                        num += pick / 4;
                    } else {
                        num = if t != 211 { num + pick } else { num + pick / 5 };
                    }
                } else {
                    num += pick / 3;
                }
            } else {
                num += pick / 2;
            }
        } else {
            num += pick * 2;
        }
    } else {
        num += pick / 2;
    }
    if t == 211 && pick < 200 {
        num = 0;
    }
    let world_surface = input.world_surface;
    if world & WF_INFECTED_SEED == 0 && (t == 25 || t == 203) && pick < 65 {
        num = 0;
    } else if t == 117 && pick < 65 {
        num = 0;
    } else if t == 37 && pick < 50 {
        num = 0;
    } else if (t == 22 || t == 204) && y as f64 > world_surface && pick < 55 {
        num = 0;
    } else if t == 56 && pick < 55 {
        num = 0;
    } else if t == 77 && pick < 65 && y >= input.max_tiles_y - 200 {
        num = 0;
    } else if t == 58 && pick < 65 {
        num = 0;
    } else if (t == 226 || t == 237) && pick < 210 {
        num = 0;
    } else if t == 137 && pick < 210 && (!input.has(PLAYER_WORLD_NOT_THE_BEES) || !input.has(PLAYER_WORLD_NO_TRAPS) || world & WF_TENTH_ANNIVERSARY != 0) {
        let num2 = tt.frame_y as i32 / 18;
        if (num2 - 1) as u32 <= 3 {
            num = 0;
        }
    } else if has(TF_DUNGEON) && pick < 100 && y as f64 > world_surface {
        if (x as f64) < input.max_tiles_x as f64 * 0.35 || x as f64 > input.max_tiles_x as f64 * 0.65 {
            num = 0;
        }
    } else if (t == 107 || t == 221) && pick < 100 {
        num = 0;
    } else if (t == 108 || t == 222) && pick < 110 {
        num = 0;
    } else if (t == 111 || t == 223) && pick < 150 {
        num = 0;
    }
    if matches!(t, 147 | 0 | 40 | 53 | 57 | 59 | 123 | 224 | 397) {
        num += pick;
    }
    if t == 404 {
        num += 5;
    }
    if t == 165 || has(TF_ROPE) || t == 199 {
        num = 100;
    }
    fn update(fx: &mut PickEffects, x: i32, y: i32) {
        if fx.n < 2 {
            fx.updates[fx.n] = (x, y);
            fx.n += 1;
        }
    }
    if t == 128 || t == 269 {
        if tt.frame_x == 18 || tt.frame_x == 54 {
            x -= 1;
            tt = tile(x, y)?;
            update(&mut fx, x, y);
        }
        if tt.frame_x >= 100 {
            num = 0;
            fx.block_mouse = true;
        }
    }
    if tt.tile_type == 334 {
        if tt.frame_y == 0 {
            y += 1;
            tt = tile(x, y)?;
            update(&mut fx, x, y);
        }
        if tt.frame_y == 36 {
            y -= 1;
            tt = tile(x, y)?;
            update(&mut fx, x, y);
        }
        let mut frame_x = tt.frame_x as i32;
        let mut flag = frame_x >= 5000;
        let mut flag2 = false;
        if !flag {
            let num3 = (frame_x / 18) % 3;
            x -= num3;
            tt = tile(x, y)?;
            if tt.frame_x >= 5000 {
                flag = true;
            }
        }
        if flag {
            frame_x = tt.frame_x as i32;
            let mut num4 = 0;
            while frame_x >= 5000 {
                frame_x -= 5000;
                num4 += 1;
            }
            if num4 != 0 {
                flag2 = true;
            }
        }
        if flag2 {
            num = 0;
            fx.block_mouse = true;
        }
    }
    Ok((num, fx))
}

/// `DoesPickTargetTransformOnKill`'s type test (after `hitCounter.AddDamage(bufferIndex, damage, false) >= 100`).
fn transforms_on_kill(t: i32, f: i32) -> bool {
    matches!(t, 2 | 477 | 492 | 23 | 60 | 70 | 109 | 199 | 662 | 661 | 633) || f & TF_MOSS != 0 || f & TF_MOSS_BRICK != 0
}

// Effects storage: extra[base..base+7] = n, x0, y0, x1, y1, blockMouse, cursor.
fn store_effects(state: &mut PlayerState, base: usize, fx: &PickEffects) {
    state.extra[base] = fx.n as i32;
    state.extra[base + 1] = fx.updates[0].0;
    state.extra[base + 2] = fx.updates[0].1;
    state.extra[base + 3] = fx.updates[1].0;
    state.extra[base + 4] = fx.updates[1].1;
    state.extra[base + 5] = fx.block_mouse as i32;
    state.extra[base + 6] = 0;
}

/// The next pending `GetPickaxeDamage` side effect (in pristine order: the UpdatePosition calls, then blockMouse), or
/// `None` when all were emitted. `buffer` is the hit buffer index.
fn next_effect(state: &mut PlayerState, base: usize, buffer: i32) -> Option<PlayerCommand> {
    let cursor = state.extra[base + 6];
    if cursor < state.extra[base] {
        let k = cursor as usize;
        let (x, y) = (state.extra[base + 1 + 2 * k], state.extra[base + 2 + 2 * k]);
        state.extra[base + 6] = cursor + 1;
        return Some(svc(SVC_UPDATE_POSITION, &[buffer, x, y]));
    }
    if state.extra[base + 5] != 0 {
        state.extra[base + 5] = 0;
        return Some(pres(PRES_BLOCK_MOUSE, &[]));
    }
    None
}

/// `Main.DamageVar(dmg, luck)` (pristine Main.cs 67610; `DebugOptions.NoDamageVar` is false).
fn damage_var(dmg: f32, luck: f32, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    let roll = |rng: &mut UnifiedRandom| -> Result<f32, i32> { Ok(dmg * (1.0 + rng.next_range(-15, 16).map_err(|_| PLAYER_ERR_RNG)? as f32 * 0.01)) };
    let mut num = roll(rng)?;
    if luck > 0.0 {
        if (rng.next_double() as f32) < luck {
            let num2 = roll(rng)?;
            if num2 > num {
                num = num2;
            }
        }
    } else if luck < 0.0 && (rng.next_double() as f32) < -luck {
        let num3 = roll(rng)?;
        if num3 < num {
            num = num3;
        }
    }
    Ok((num as f64).round_ties_even() as i32)
}

/// FNA `Vector2.Distance`.
fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}

/// `Player.Male` (`PlayerVariantID.Sets.Male[skinVariant]`).
fn male(r: &PlayerRecord) -> bool {
    matches!(r.skin_variant, 0 | 1 | 2 | 3 | 8 | 10)
}

// ---------------------------------------------------------------------------------------------------------------------
// 333 GetTargetTileWithReverseGravity, 325 IsTargetTileInItemRange.

fn get_target_tile_with_reverse_gravity(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let i = state.input;
    let x = (i.mouse_x as f32 + i.screen_position_x) as i32 / 16;
    let mut y = (i.mouse_y as f32 + i.screen_position_y) as i32 / 16;
    if state.record.grav_dir == -1.0 {
        y = (i.screen_position_y + i.screen_height as f32 - i.mouse_y as f32) as i32 / 16;
    }
    let c = OutWriter::done().int(x).int(y).build()?;
    finish(state, c)
}

fn is_target_tile_in_item_range(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
    let v = in_tile_interaction_range(state, state.statics.tile_target_x, state.statics.tile_target_y, s.tile_boost);
    let c = OutWriter::done().bool(v).build()?;
    finish(state, c)
}

// ---------------------------------------------------------------------------------------------------------------------
// 326 isNearFairy, 327 isNearNPC.

fn is_near_npc_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, fairy: bool) -> Result<PlayerCommand, i32> {
    let (types, mut range): ([i32; 3], f32) = if fairy {
        ([583, 584, 585], 1920.0)
    } else {
        let mut a = ArgReader::args(state);
        let t = a.int()?;
        ([t, -1, -1], a.float()?)
    };
    if !fairy && range == -1.0 {
        range = 1920.0; // NPC.sWidth
    }
    match state.phase {
        0 => {
            // npcsFoundForCheckActive[type] out of range throws in C# (a negative type here; a too large one fails the
            // service): the managed body then throws.
            if !fairy && types[0] < 0 {
                return Err(PLAYER_ERR_BAD_ARGUMENT);
            }
            yield_at(state, 1, svc(SVC_NPCS_FOUND, &types))
        }
        1 => {
            let h = need(host)?;
            let mut found = false;
            if h.bool_value != 0 {
                let center = state.record.center();
                for i in 0..200 {
                    let Some(n) = ctx.npc(i) else { break };
                    let nt = n.npc_type;
                    if n.active != 0 && types.contains(&nt) && nt >= 0 && distance(n.center(), center) < range {
                        found = true;
                        break;
                    }
                }
            }
            let c = OutWriter::done().bool(found).build()?;
            finish(state, c)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 332 ClearMiningCacheAt, 323 GetOtherPlayersPickTile.

fn clear_mining_cache_at(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let mut a = ArgReader::args(state);
            let (x, y) = (a.int()?, a.int()?);
            yield_at(state, 1, svc(SVC_CLEAR_MINING_CACHE, &[x, y]))
        }
        (1, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn get_other_players_pick_tile(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let (x, y, dmg) = (a.int()?, a.int()?, a.int()?);
    match (state.phase, host) {
        (0, None) => yield_at(state, 1, svc(SVC_HIT_OBJECT, &[x, y, 1])),
        (1, Some(h)) => {
            let id = h.int_value;
            yield_at(state, 2, svc(SVC_ADD_DAMAGE, &[id, dmg, 1]))
        }
        (2, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 324 HasEnoughPickPowerToHurtTile.

const HE_PICK: usize = 0;
const HE_BUF: usize = 1;
const HE_DMG: usize = 2;
const HE_EFX: usize = 8;

fn has_enough_pick_power(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let (x, y) = (a.int()?, a.int()?);
    let mut pending = host;
    loop {
        let h = pending.take();
        match state.phase {
            0 => {
                let best = get_best_pickaxe(ctx)?;
                if best < 0 {
                    let c = OutWriter::done().bool(false).build()?;
                    return finish(state, c);
                }
                state.extra[HE_PICK] = ctx.item_record(best).ok_or(PLAYER_ERR_TABLE)?.pick;
                let _ = tile(x, y)?; // `_ = tile.type` dereferences the tile
                return yield_at(state, 1, svc(SVC_HIT_OBJECT, &[x, y, 1]));
            }
            1 => {
                state.extra[HE_BUF] = need(h)?.int_value;
                let t = tile(x, y)?;
                return yield_at(state, 2, facts_cmd(&[t.tile_type as i32]));
            }
            2 => {
                let h = need(h)?;
                let t = tile(x, y)?;
                let (dmg, fx) = get_pickaxe_damage(&state.input, x, y, state.extra[HE_PICK], t, { h.ints }[0], h.int_value)?;
                state.extra[HE_DMG] = dmg;
                store_effects(state, HE_EFX, &fx);
                state.phase = 3;
            }
            3 => {
                let buf = state.extra[HE_BUF];
                if let Some(c) = next_effect(state, HE_EFX, buf) {
                    return yield_at(state, 3, c);
                }
                let c = OutWriter::done().bool(state.extra[HE_DMG] != 0).build()?;
                return finish(state, c);
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 321 PickTile (+ PickTile_DetermineDamage, GetPickaxeDamage, DoesPickTargetTransformOnKill).

const PT_FACTS: usize = 0;
const PT_WORLD: usize = 1;
const PT_BUF: usize = 2;
const PT_DMG: usize = 3;
const PT_ACTIVE: usize = 4;
const PT_EFX: usize = 8;

fn pick_tile(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let (x, y, pick, deal) = (a.int()?, a.int()?, a.int()?, a.int()?);
    let net = state.input.net_mode;
    let mut pending = host;
    loop {
        let h = pending.take();
        match state.phase {
            0 => {
                let t = tile(x, y)?;
                if t.tile_type == 504 {
                    return finish(state, done());
                }
                return yield_at(state, 1, facts_cmd(&[t.tile_type as i32]));
            }
            1 => {
                let h = need(h)?;
                state.extra[PT_FACTS] = { h.ints }[0];
                state.extra[PT_WORLD] = h.int_value;
                return yield_at(state, 2, svc(SVC_HIT_OBJECT, &[x, y, 1]));
            }
            2 => {
                let buf = need(h)?.int_value;
                state.extra[PT_BUF] = buf;
                let t = tile(x, y)?;
                let (dmg, fx) = get_pickaxe_damage(&state.input, x, y, pick, t, state.extra[PT_FACTS], state.extra[PT_WORLD])?;
                state.extra[PT_DMG] = dmg;
                store_effects(state, PT_EFX, &fx);
                state.phase = 3;
            }
            3 => {
                let buf = state.extra[PT_BUF];
                if let Some(c) = next_effect(state, PT_EFX, buf) {
                    return yield_at(state, 3, c);
                }
                return yield_at(state, 4, svc(SVC_CAN_KILL_TILE, &[x, y]));
            }
            4 => {
                let h = need(h)?;
                let mut dmg = state.extra[PT_DMG];
                if h.bool_value == 0 {
                    dmg = 0;
                }
                if state.input.has(PLAYER_WORLD_GET_GOOD) {
                    dmg *= 2;
                }
                state.extra[PT_DMG] = dmg;
                // DoesPickTargetTransformOnKill: AddDamage(bufferIndex, damage, updateAmount: false) first.
                return yield_at(state, 5, svc(SVC_ADD_DAMAGE, &[state.extra[PT_BUF], dmg, 0]));
            }
            5 => {
                let h = need(h)?;
                let t = tile(x, y)?;
                let mut dmg = state.extra[PT_DMG];
                if h.int_value >= 100 && transforms_on_kill(t.tile_type as i32, state.extra[PT_FACTS]) {
                    dmg = 0;
                }
                if dmg > 0 && deal != -1 {
                    let num = dmg as f32 / pick as f32;
                    dmg = dmg.min((deal as f32 * num) as i32);
                }
                state.extra[PT_DMG] = dmg;
                return yield_at(state, 6, svc(SVC_ADD_DAMAGE, &[state.extra[PT_BUF], dmg, 1]));
            }
            6 => {
                if need(h)?.int_value >= 100 {
                    return yield_at(state, 7, svc(SVC_INTENTION_ALLOW, &[]));
                }
                return yield_at(state, 20, kill_tile(x, y, true, false));
            }
            7 => return yield_at(state, 8, pres(PRES_CURRENTLY_MINING, &[1])),
            8 => return yield_at(state, 9, svc(SVC_CLEAR_MINING_CACHE, &[x, y])),
            9 => {
                let t = tile(x, y)?;
                // Main.tileContainer of the (unchanged) target type.
                if net == 1 && state.extra[PT_FACTS] & TF_CONTAINER != 0 {
                    if t.tile_type == 470 || t.tile_type == 475 {
                        return yield_at(state, 11, net_send(17, 20, x as f32, y as f32, 0.0, 0));
                    }
                    return yield_at(state, 10, kill_tile(x, y, true, false));
                }
                state.extra[PT_ACTIVE] = t.active as i32;
                return yield_at(state, 15, kill_tile(x, y, false, false));
            }
            10 => return yield_at(state, 11, net_send(17, 0, x as f32, y as f32, 1.0, 0)),
            11 => {
                if tile(x, y)?.tile_type == 21 {
                    return yield_at(state, 12, net_send(34, 1, x as f32, y as f32, 0.0, 0));
                }
                state.phase = 12;
            }
            12 => {
                if tile(x, y)?.tile_type == 467 {
                    return yield_at(state, 13, net_send(34, 5, x as f32, y as f32, 0.0, 0));
                }
                state.phase = 13;
            }
            13 => {
                if tile(x, y)?.tile_type == 88 {
                    return yield_at(state, 17, net_send(34, 3, x as f32, y as f32, 0.0, 0));
                }
                state.phase = 17;
            }
            15 => {
                let world = state.extra[PT_WORLD];
                if (world & WF_DED_SERV == 0) && state.extra[PT_ACTIVE] != 0 && !tile(x, y)?.active {
                    return yield_at(state, 16, pres(PRES_HANDLE_MINING, &[]));
                }
                state.phase = 16;
            }
            16 => {
                if net == 1 {
                    return yield_at(state, 17, net_send(17, 0, x as f32, y as f32, 0.0, 0));
                }
                state.phase = 17;
            }
            17 => return yield_at(state, 30, pres(PRES_CURRENTLY_MINING, &[0])),
            20 => {
                if net == 1 {
                    return yield_at(state, 21, net_send(17, 0, x as f32, y as f32, 1.0, 0));
                }
                state.phase = 30;
            }
            21 => return yield_at(state, 30, net_send(125, state.input.my_player, x as f32, y as f32, state.extra[PT_DMG] as f32, 0)),
            30 => {
                if state.extra[PT_DMG] != 0 {
                    return yield_at(state, 31, svc(SVC_PRUNE, &[]));
                }
                return finish(state, done());
            }
            31 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 322 PickWall.

fn pick_wall(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let (x, y, damage) = (a.int()?, a.int()?, a.int()?);
    let net = state.input.net_mode;
    let mut pending = host;
    loop {
        let h = pending.take();
        match state.phase {
            0 => return yield_at(state, 1, svc(SVC_HIT_OBJECT, &[x, y, 2])),
            1 => {
                let id = need(h)?.int_value;
                state.extra[0] = id;
                return yield_at(state, 2, svc(SVC_ADD_DAMAGE, &[id, damage, 1]));
            }
            2 => {
                if need(h)?.int_value >= 100 {
                    return yield_at(state, 3, svc(SVC_CLEAR, &[state.extra[0]]));
                }
                return yield_at(state, 6, svc(SVC_KILL_WALL, &[x, y, 1]));
            }
            3 => return yield_at(state, 4, svc(SVC_CLEAR_MINING_CACHE, &[x, y])),
            4 => return yield_at(state, 5, svc(SVC_KILL_WALL, &[x, y, 0])),
            5 => {
                if net == 1 {
                    return yield_at(state, 10, net_send(17, 2, x as f32, y as f32, 0.0, 0));
                }
                state.phase = 10;
            }
            6 => {
                if net == 1 {
                    return yield_at(state, 10, net_send(17, 2, x as f32, y as f32, 1.0, 0));
                }
                state.phase = 10;
            }
            10 => {
                if damage != 0 {
                    return yield_at(state, 11, svc(SVC_PRUNE, &[]));
                }
                return finish(state, done());
            }
            11 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 331 TryReplantingHerbs, 328 ItemCheck_UseLawnMower, 329 ItemCheck_TryDestroyingDrones.

fn try_replanting_herbs(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let herb_style = ArgReader::args(state).int()?;
    let (tx, ty) = (state.statics.tile_target_x, state.statics.tile_target_y);
    match (state.phase, host) {
        (0, None) => {
            let below = tile(tx, ty + 1)?;
            if below.active && matches!(below.tile_type, 78 | 380 | 579) {
                let who = state.record.who_am_i;
                return yield_at(state, 1, svc(SVC_PLACE_TILE, &[tx, ty, 82, 0, 0, who, herb_style]));
            }
            finish(state, done())
        }
        (1, Some(h)) => {
            if h.bool_value != 0 {
                return yield_at(state, 2, net_send(17, 1, tx as f32, ty as f32, 82.0, herb_style));
            }
            finish(state, done())
        }
        (2, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn use_lawn_mower(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
    match (state.phase, host) {
        (0, None) => {
            let (tx, ty) = (state.statics.tile_target_x, state.statics.tile_target_y);
            let r = &state.record;
            if s.type_ == 4049 && in_tile_interaction_range(state, tx, ty, s.tile_boost + r.block_range) && r.item_animation > 0 && item_time_is_zero(r) && r.control_use_item != 0 {
                let mut c = call(PLAYER_CALL_MOW_GRASS_TILE);
                c.floats[0] = tx as f32 * 16.0 + 8.0;
                c.floats[1] = ty as f32 * 16.0 + 8.0;
                return yield_at(state, 1, c);
            }
            finish(state, done())
        }
        (1, Some(_)) => {
            apply_item_time(&mut state.record, &s);
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn try_destroying_drones(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
    let gate = |r: &PlayerRecord, item: i32, proj: i32| s.type_ == item && r.owned_projectile_count(proj) > 0 && r.control_use_item != 0 && item_time_is_zero(r) && r.mouse_interface == 0;
    let mut pending = host;
    loop {
        let h = pending.take();
        match state.phase {
            0 => {
                if gate(&state.record, 5451, 1020) {
                    return yield_at(state, 1, svc(SVC_KILL_OWNED_PROJECTILES, &[1020]));
                }
                state.phase = 2;
            }
            1 => {
                need(h)?;
                state.record.release_use_item = 0;
                state.phase = 2;
            }
            2 => {
                if !gate(&state.record, 5738, 1105) {
                    return finish(state, done());
                }
                return yield_at(state, 3, svc(SVC_KILL_OWNED_PROJECTILES, &[1105]));
            }
            3 => {
                need(h)?;
                state.record.release_use_item = 0;
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 330 ItemCheck_UseTeleportRod.

fn use_teleport_rod(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
    let mut pending = host;
    loop {
        let h = pending.take();
        match state.phase {
            0 => {
                let r = &state.record;
                if state.input.my_player != r.who_am_i || (s.type_ != 1326 && s.type_ != 5335) || r.item_animation <= 0 || !item_time_is_zero(r) {
                    return finish(state, done());
                }
                apply_item_time(&mut state.record, &s);
                let i = state.input;
                let r = &state.record;
                let mut px = i.mouse_x as f32 + i.screen_position_x;
                let py = if r.grav_dir == 1.0 {
                    i.mouse_y as f32 + i.screen_position_y - r.height as f32
                } else {
                    i.screen_position_y + i.screen_height as f32 - i.mouse_y as f32
                };
                px -= (r.width / 2) as f32;
                let c = OutWriter::call_entry(PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA).vec2((px, py)).build()?;
                return yield_at(state, 1, c);
            }
            1 => {
                let (px, py) = ArgReader::outputs(need(h)?).vec2()?;
                state.scratch_f[0] = px;
                state.scratch_f[1] = py;
                return yield_at(state, 2, facts_cmd(&[]));
            }
            2 => {
                let world = need(h)?.int_value;
                let (px, py) = (state.scratch_f[0], state.scratch_f[1]);
                let i = state.input;
                let r = state.record;
                let mut flag = px > 50.0 && px < (i.max_tiles_x * 16 - 50) as f32 && py > 50.0 && py < (i.max_tiles_y * 16 - 50) as f32;
                let (cx, cy) = r.center();
                let point = ((cx as i32) >> 4, (cy as i32) >> 4);
                let p2x = px + (r.width / 2) as f32;
                let p2y = py + (r.height / 2) as f32;
                let point2 = ((p2x as i32) >> 4, (p2y as i32) >> 4);
                if any_wall_of_type_on_line(&i, point.0, point.1, point2.0, point2.1, 350)? {
                    flag = false;
                }
                if !flag {
                    return finish(state, done());
                }
                let num = (px / 16.0) as i32;
                let num2 = (py / 16.0) as i32;
                if (tile(num, num2)?.wall == 87 && world & WF_DOWNED_PLANT_BOSS == 0 && (i.has(PLAYER_WORLD_REMIX) || num2 as f64 > i.world_surface)) || solid_collision(px, py, r.width, r.height, false, &i)? {
                    return finish(state, done());
                }
                let c = OutWriter::call(PLAYER_CALL_TELEPORT).vec2((px, py)).int(1).int(0).build()?;
                return yield_at(state, 3, c);
            }
            3 => {
                let (px, py) = (state.scratch_f[0], state.scratch_f[1]);
                let who = state.record.who_am_i;
                return yield_at(state, 4, net_send(65, 0, who as f32, px, py, 1));
            }
            4 => {
                if s.type_ != 1326 {
                    return finish(state, done());
                }
                if state.record.chaos_state != 0 {
                    let r = &mut state.record;
                    r.stat_life -= r.stat_life_max2 / 7;
                    let mut reason = 13;
                    if rng.next_max(2).map_err(|_| PLAYER_ERR_RNG)? == 0 {
                        reason = if male(&state.record) { 14 } else { 15 };
                    }
                    if state.record.stat_life <= 0 {
                        let mut c = call(PLAYER_CALL_KILL_ME_BY_OTHER);
                        let (lo, hi) = f64_to_ints(1.0);
                        c.ints[1] = reason;
                        c.ints[2] = 0;
                        c.ints[3] = 0;
                        c.ints[4] = lo;
                        c.ints[5] = hi;
                        c.floats[0] = 1.0;
                        return yield_at(state, 5, c);
                    }
                    state.phase = 5;
                } else {
                    state.phase = 6;
                }
            }
            5 => {
                state.record.life_regen_count = 0;
                state.record.life_regen_time = 0.0;
                state.phase = 6;
            }
            6 => {
                let mut c = call(PLAYER_CALL_ADD_BUFF);
                c.ints[1] = 88;
                c.ints[2] = 360;
                c.ints[3] = 0;
                return yield_at(state, 7, c);
            }
            7 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 320 ItemCheck_UseMiningTools (+ ActuallyUseMiningTool, TryPoundingTile, TryFindingWallToHammer, TryHittingWall,
// CanPlayerSmashWall, UseShovel, DamageTileWithShovel).

// extra slots of entry 320.
const M_FLAG: usize = 0;
const M_CAN_HIT_WALLS: usize = 1;
const M_X: usize = 2;
const M_Y: usize = 3;
const M_NUM: usize = 4;
const M_NUM2: usize = 5;
const M_FACTS: usize = 6;
const M_TREE: usize = 7;
const M_K: usize = 8;
const M_WX: usize = 9;
const M_WY: usize = 10;
const M_ACTIVE: usize = 11;
const M_TYPE: usize = 12;

// Phases of entry 320.
const M_START: u16 = 0;
const M_GATE: u16 = 1;
const M_USE: u16 = 2;
const M_AFTER: u16 = 3;
const M_WALL_FACTS: u16 = 4;
const M_WALL_DONE: u16 = 5;
const A_START: u16 = 100;
const A_FACTS: u16 = 101;
const A_HIT: u16 = 102;
const A_PICK: u16 = 103;
const A_TAIL: u16 = 190;
const AH_CAN_KILL: u16 = 110;
const AH_MINING: u16 = 111;
const AH_ADD: u16 = 112;
const AH_DAMAGE: u16 = 113;
const AH_KILL: u16 = 114;
const AH_NET: u16 = 115;
const AH_FAIL_NET: u16 = 116;
const AH_PRUNE: u16 = 117;
const AH_END: u16 = 118;
const AX_MINING: u16 = 130;
const AX_CAN_KILL: u16 = 131;
const AX_CAN_KILL_ANSWER: u16 = 132;
const AX_ADD: u16 = 133;
const AX_DAMAGE: u16 = 134;
const AX_CLEAR: u16 = 135;
const AX_KILL: u16 = 136;
const AX_NET: u16 = 137;
const AX_REPLANT: u16 = 138;
const AX_ALLOW: u16 = 139;
const AX_FAIL_NET: u16 = 140;
const AX_PRUNE: u16 = 141;
const AX_END: u16 = 142;
const D_START: u16 = 200;
const D_FACTS: u16 = 201;
const D_DAMAGE: u16 = 202;
const D_SOUND: u16 = 203;
const D_POUND: u16 = 204;
const D_POUND_NET: u16 = 205;
const D_PLATFORM: u16 = 206;
const D_SLOPE_NET: u16 = 207;
const D_CAN_POUND: u16 = 208;
const D_ZERO_SLOPE: u16 = 209;
const D_POUND_23: u16 = 210;
const D_TRACK: u16 = 211;
const D_SQUARE: u16 = 212;
const D_442_A: u16 = 213;
const D_442_B: u16 = 214;
const D_END: u16 = 290;
const S_NEXT: u16 = 400;
const S_FACTS: u16 = 401;
const S_SECOND: u16 = 402;
const S_DONE: u16 = 403;

fn use_mining_tools(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    // sItem is one object for the whole call; its row is repacked after every command.
    let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
    let shovel = s.type_ == 4711;
    let net = state.input.net_mode;
    let mut pending = host;
    loop {
        let h = pending.take();
        let (x, y) = (state.extra[M_X], state.extra[M_Y]);
        match state.phase {
            // ---- ItemCheck_UseMiningTools
            M_START => {
                if s.pick <= 0 && s.axe <= 0 && s.hammer <= 0 && !shovel {
                    return finish(state, done());
                }
                let (tx, ty) = (state.statics.tile_target_x, state.statics.tile_target_y);
                let mut flag = in_tile_interaction_range(state, tx, ty, s.tile_boost);
                if state.record.no_building != 0 {
                    flag = false;
                }
                state.extra[M_FLAG] = flag as i32;
                let r = &state.record;
                let using = r.tool_time == 0 && r.item_animation > 0 && r.control_use_item != 0;
                if !using && !flag {
                    return finish(state, done());
                }
                let t = if using { tile_at(tx, ty)?.map_or(-1, |c| c.tile_type as i32) } else { -1 };
                return yield_at(state, M_GATE, facts_cmd(&[t]));
            }
            M_GATE => {
                let h = need(h)?;
                let r = &state.record;
                if r.tool_time == 0 && r.item_animation > 0 && r.control_use_item != 0 {
                    let t = tile(state.statics.tile_target_x, state.statics.tile_target_y)?;
                    if !t.active || !is_a_hammer_target(&t, { h.ints }[0]) {
                        state.record.pound_release = 0;
                    }
                }
                if state.extra[M_FLAG] == 0 {
                    return finish(state, done());
                }
                if h.int_value & WF_GAMEPAD_DISABLE_CURSOR_ITEM_ICON == 0 {
                    state.record.cursor_item_icon_enabled = 1;
                    return yield_at(state, M_USE, pres(PRES_ITEM_ICON_CACHE_UPDATE, &[s.type_]));
                }
                state.phase = M_USE;
            }
            M_USE => {
                state.extra[M_CAN_HIT_WALLS] = 0;
                let r = &state.record;
                if r.tool_time == 0 && r.item_animation > 0 && r.control_use_item != 0 {
                    state.extra[M_X] = state.statics.tile_target_x;
                    state.extra[M_Y] = state.statics.tile_target_y;
                    if shovel {
                        state.extra[M_K] = 0;
                        state.phase = S_NEXT;
                    } else {
                        state.phase = A_START;
                    }
                } else {
                    state.phase = M_AFTER;
                }
            }
            M_AFTER => {
                if state.record.release_use_item != 0 {
                    state.record.pound_release = 1;
                }
                let r = &state.record;
                if !(r.tool_time == 0 && r.item_animation > 0 && r.control_use_item != 0 && state.extra[M_CAN_HIT_WALLS] != 0) {
                    return finish(state, done());
                }
                let (wx, wy) = try_finding_wall_to_hammer(state)?;
                state.extra[M_WX] = wx;
                state.extra[M_WY] = wy;
                let c = tile(wx, wy)?;
                if c.wall > 0 && c.active && wx == state.statics.tile_target_x && wy == state.statics.tile_target_y {
                    return yield_at(state, M_WALL_FACTS, facts_cmd(&[c.tile_type as i32]));
                }
                state.phase = M_WALL_FACTS;
            }
            M_WALL_FACTS => {
                // ItemCheck_UseMiningTools_TryHittingWall.
                let f = h.map_or(0, |h| { h.ints }[0]);
                let (wx, wy) = (state.extra[M_WX], state.extra[M_WY]);
                let c = tile(wx, wy)?;
                let r = &state.record;
                let (tx, ty) = (state.statics.tile_target_x, state.statics.tile_target_y);
                if c.wall > 0
                    && (!c.active || wx != tx || wy != ty || (f & TF_HAMMER == 0 && r.pound_release == 0))
                    && r.tool_time == 0
                    && r.item_animation > 0
                    && r.control_use_item != 0
                    && s.hammer > 0
                    && can_player_smash_wall(wx, wy)?
                {
                    let damage = (s.hammer as f32 * 1.5) as i32;
                    let c = OutWriter::call_entry(PLAYER_ENTRY_PICK_WALL).int(wx).int(wy).int(damage).build()?;
                    return yield_at(state, M_WALL_DONE, c);
                }
                return finish(state, done());
            }
            M_WALL_DONE => {
                state.record.item_time = s.use_time / 2;
                return finish(state, done());
            }

            // ---- ItemCheck_UseMiningTools_ActuallyUseMiningTool(sItem, out canHitWalls, x, y)
            A_START => {
                state.extra[M_CAN_HIT_WALLS] = 1;
                let t = tile(x, y)?;
                if !t.active {
                    state.phase = M_AFTER;
                    continue;
                }
                return yield_at(state, A_FACTS, facts_cmd(&[t.tile_type as i32]));
            }
            A_FACTS => {
                let f = need(h)?.ints[0];
                state.extra[M_FACTS] = f;
                if (s.pick > 0 && f & TF_AXE == 0 && f & TF_HAMMER == 0) || (s.axe > 0 && f & TF_AXE != 0) || (s.hammer > 0 && f & TF_HAMMER != 0) {
                    state.extra[M_CAN_HIT_WALLS] = 0;
                }
                return yield_at(state, A_HIT, svc(SVC_HIT_OBJECT, &[x, y, 1]));
            }
            A_HIT => {
                state.extra[M_NUM] = need(h)?.int_value;
                let f = state.extra[M_FACTS];
                let t = tile(x, y)?;
                let mut num2 = if f & TF_NO_FAIL != 0 { 100 } else { 0 };
                if f & TF_HAMMER != 0 {
                    state.extra[M_CAN_HIT_WALLS] = 0;
                    if s.hammer > 0 {
                        num2 += s.hammer;
                        state.extra[M_NUM2] = num2;
                        return yield_at(state, AH_CAN_KILL, svc(SVC_CAN_KILL_TILE, &[x, y]));
                    }
                    state.extra[M_NUM2] = num2;
                    state.phase = A_TAIL;
                } else if f & TF_AXE != 0 {
                    num2 = if t.tile_type != 80 { num2 + (s.axe as f32 * 1.2) as i32 } else { num2 + ((s.axe * 3) as f32 * 1.2) as i32 };
                    if state.input.has(PLAYER_WORLD_GET_GOOD) {
                        num2 = (num2 as f64 * 1.3) as i32;
                    }
                    state.extra[M_NUM2] = num2;
                    if s.axe > 0 {
                        return yield_at(state, AX_MINING, svc(SVC_INTENTION_TRACK, &[x, y, 2]));
                    }
                    state.phase = A_TAIL;
                } else if s.pick > 0 {
                    state.extra[M_NUM2] = num2;
                    return yield_at(state, A_PICK, svc(SVC_INTENTION_TRACK, &[x, y, 1]));
                } else {
                    state.extra[M_NUM2] = num2;
                    state.phase = A_TAIL;
                }
            }
            A_PICK => {
                let c = OutWriter::call_entry(PLAYER_ENTRY_PICK_TILE).int(x).int(y).int(s.pick).int(-1).build()?;
                return yield_at(state, A_TAIL, c);
            }

            // hammer tile
            AH_CAN_KILL => {
                let h = need(h)?;
                if h.bool_value == 0 {
                    state.extra[M_NUM2] = 0;
                }
                if tile(x, y)?.tile_type == 26 && (s.hammer < 80 || !state.input.has(PLAYER_WORLD_HARD_MODE)) {
                    state.extra[M_NUM2] = 0;
                    let r = &state.record;
                    return yield_at(state, AH_MINING, hurt_by_other(4, r.stat_life / 2, -r.direction, -1));
                }
                state.phase = AH_MINING;
            }
            AH_MINING => return yield_at(state, AH_ADD, pres(PRES_CURRENTLY_MINING, &[1])),
            AH_ADD => return yield_at(state, AH_DAMAGE, svc(SVC_ADD_DAMAGE, &[state.extra[M_NUM], state.extra[M_NUM2], 1])),
            AH_DAMAGE => {
                if need(h)?.int_value >= 100 {
                    return yield_at(state, AH_KILL, svc(SVC_CLEAR_MINING_CACHE, &[x, y]));
                }
                return yield_at(state, AH_FAIL_NET, kill_tile(x, y, true, false));
            }
            AH_KILL => return yield_at(state, AH_NET, kill_tile(x, y, false, false)),
            AH_NET => {
                if net == 1 {
                    return yield_at(state, AH_PRUNE, net_send(17, 0, x as f32, y as f32, 0.0, 0));
                }
                state.phase = AH_PRUNE;
            }
            AH_FAIL_NET => {
                if net == 1 {
                    return yield_at(state, AH_PRUNE, net_send(17, 0, x as f32, y as f32, 1.0, 0));
                }
                state.phase = AH_PRUNE;
            }
            AH_PRUNE => {
                if state.extra[M_NUM2] != 0 {
                    return yield_at(state, AH_END, svc(SVC_PRUNE, &[]));
                }
                state.phase = AH_END;
            }
            AH_END => {
                apply_item_time(&mut state.record, &s);
                return yield_at(state, A_TAIL, pres(PRES_CURRENTLY_MINING, &[0]));
            }

            // axe tile
            AX_MINING => {
                // IntentionGuesser.Track answered.
                return yield_at(state, AX_CAN_KILL, pres(PRES_CURRENTLY_MINING, &[1]));
            }
            AX_CAN_KILL => return yield_at(state, AX_CAN_KILL_ANSWER, svc(SVC_CAN_KILL_TILE, &[x, y])),
            AX_CAN_KILL_ANSWER => {
                if need(h)?.bool_value == 0 {
                    state.extra[M_NUM2] = 0;
                }
                let r = state.record;
                if state.input.has(PLAYER_WORLD_DONT_STARVE) && state.input.my_player == r.who_am_i && state.extra[M_NUM2] > 0 && tile(x, y)?.tile_type == 80 {
                    let dmg = damage_var(6.0, 0.0 - r.luck, rng)?;
                    return yield_at(state, AX_ADD, hurt_by_other(3, dmg, 0, 0));
                }
                state.phase = AX_ADD;
            }
            AX_ADD => return yield_at(state, AX_DAMAGE, svc(SVC_ADD_DAMAGE, &[state.extra[M_NUM], state.extra[M_NUM2], 1])),
            AX_DAMAGE => {
                if need(h)?.int_value >= 100 {
                    let t = tile(x, y)?;
                    let f = state.extra[M_FACTS];
                    let r = &state.record;
                    if r.who_am_i == state.input.my_player && s.type_ == 5095 && (f & TF_TREE_TRUNK != 0 || t.tile_type == 323 || t.tile_type == 80) {
                        let mut source = 4; // ChoppedTree
                        if f & TF_GEM_TREE != 0 {
                            source = 5; // ChoppedGemTree
                        }
                        let (top_x, top_y) = (r.position_x + r.width as f32 / 2.0, r.position_y);
                        let mut c = presentation(PRES_LUCY_AXE_MESSAGE);
                        c.floats[0] = top_x;
                        c.floats[1] = top_y;
                        c.floats[2] = (r.direction * 7) as f32;
                        c.floats[3] = -7.0;
                        if t.tile_type == 80 {
                            c.ints[1] = 1;
                            c.ints[2] = 6; // ChoppedCactus
                            c.ints[3] = 420;
                        } else {
                            c.ints[1] = 0;
                            c.ints[2] = source;
                        }
                        return yield_at(state, AX_CLEAR, c);
                    }
                    state.phase = AX_CLEAR;
                    continue;
                }
                return yield_at(state, AX_FAIL_NET, kill_tile(x, y, true, false));
            }
            AX_CLEAR => return yield_at(state, AX_KILL, svc(SVC_CLEAR_MINING_CACHE, &[x, y])),
            AX_KILL => {
                let t = tile(x, y)?;
                state.extra[M_TREE] = is_bottom_of_tree_trunk_no_roots(&t, state.extra[M_FACTS]) as i32;
                return yield_at(state, AX_NET, kill_tile(x, y, false, false));
            }
            AX_NET => {
                if net == 1 {
                    return yield_at(state, AX_REPLANT, net_send(17, 0, x as f32, y as f32, 0.0, 0));
                }
                state.phase = AX_REPLANT;
            }
            AX_REPLANT => {
                if s.type_ == 5295 && state.extra[M_TREE] != 0 {
                    return yield_at(state, AX_ALLOW, svc(SVC_REPLANT_TREE, &[]));
                }
                state.phase = AX_ALLOW;
            }
            AX_ALLOW => return yield_at(state, AX_PRUNE, svc(SVC_INTENTION_ALLOW, &[])),
            AX_FAIL_NET => {
                if net == 1 {
                    return yield_at(state, AX_PRUNE, net_send(17, 0, x as f32, y as f32, 1.0, 0));
                }
                state.phase = AX_PRUNE;
            }
            AX_PRUNE => {
                if state.extra[M_NUM2] != 0 {
                    return yield_at(state, AX_END, svc(SVC_PRUNE, &[]));
                }
                state.phase = AX_END;
            }
            AX_END => {
                apply_item_time(&mut state.record, &s);
                return yield_at(state, A_TAIL, pres(PRES_CURRENTLY_MINING, &[0]));
            }

            A_TAIL => {
                if s.pick > 0 {
                    state.record.item_time = (s.use_time as f32 * state.record.pick_speed) as i32;
                }
                state.phase = D_START;
            }

            // ---- ItemCheck_UseMiningTools_TryPoundingTile(sItem, num, ref canHitWalls, x, y)
            D_START => {
                if state.record.pound_release == 0 {
                    state.phase = M_AFTER;
                    continue;
                }
                let t = tile(x, y)?;
                if s.hammer <= 0 || !t.active {
                    state.record.pound_release = 0;
                    state.phase = M_AFTER;
                    continue;
                }
                return yield_at(state, D_FACTS, facts_cmd(&[t.tile_type as i32]));
            }
            D_FACTS => {
                let f = need(h)?.ints[0];
                state.extra[M_FACTS] = f;
                let t = tile(x, y)?;
                if !is_tile_poundable(&t, f) {
                    state.record.pound_release = 0;
                    state.phase = M_AFTER;
                    continue;
                }
                state.extra[M_CAN_HIT_WALLS] = 0;
                apply_item_time(&mut state.record, &s);
                let mut amount = 100;
                if is_locked_door(x, y - 1)? || is_locked_door(x, y + 1)? {
                    amount = 0;
                }
                return yield_at(state, D_DAMAGE, svc(SVC_ADD_DAMAGE, &[state.extra[M_NUM], amount, 1]));
            }
            D_DAMAGE => {
                if need(h)?.int_value < 100 {
                    return yield_at(state, D_SOUND, kill_tile(x, y, true, true));
                }
                return yield_at(state, D_POUND, svc(SVC_CLEAR_MINING_CACHE, &[x, y]));
            }
            D_SOUND => return yield_at(state, M_AFTER, sound(0, x * 16, y * 16)),
            D_POUND => {
                if state.record.pound_release == 0 {
                    state.phase = M_AFTER;
                    continue;
                }
                let t = tile(x, y)?;
                let f = state.extra[M_FACTS];
                if t.tile_type == 470 {
                    return yield_at(state, D_END, svc(SVC_DOLL_CHANGE_POSE, &[x, y]));
                } else if f & TF_PLATFORM != 0 {
                    if t.half_brick {
                        return yield_at(state, D_POUND_NET, svc(SVC_POUND_TILE, &[x, y]));
                    }
                    let a = tile(x + 1, y - 1)?.tile_type as i32;
                    let b = tile_at(x - 1, y + 1)?.map_or(-1, |c| c.tile_type as i32);
                    return yield_at(state, D_PLATFORM, facts_cmd(&[a, b]));
                } else if t.tile_type == 314 {
                    // ABI 42 unit 47: Minecart.FrameTrack(x, y, pound: true) planned natively; the host writes the frames
                    // (and KillTile) and echoes the result for D_TRACK (was service SVC_FRAME_TRACK).
                    let plan = super::minecart::on_grid(|g| super::minecart::frame_track(g, x, y, true, false))?;
                    return yield_at(state, D_TRACK, super::minecart::frame_track_apply(x, y, &plan));
                } else if t.tile_type == 137 {
                    let mut num4 = 0;
                    match t.frame_y / 18 {
                        0 | 1 | 2 | 5 => match t.frame_x / 18 {
                            0 => num4 = 2,
                            1 => num4 = 3,
                            2 => num4 = 4,
                            3 => num4 = 5,
                            4 => num4 = 1,
                            5 => num4 = 0,
                            _ => {}
                        },
                        3 | 4 => match t.frame_x / 18 {
                            0 | 1 => num4 = 3,
                            3 => num4 = 2,
                            2 => num4 = 4,
                            4 => num4 = 0,
                            _ => {}
                        },
                        _ => {}
                    }
                    return yield_at(state, D_SQUARE, svc(SVC_SET_FRAME_X, &[x, y, (num4 * 18) as i16 as i32]));
                } else if t.tile_type == 424 {
                    let v = if t.frame_x == 0 { 18 } else if t.frame_x == 18 { 36 } else { 0 };
                    return yield_at(state, D_SQUARE, svc(SVC_SET_FRAME_X, &[x, y, v]));
                } else if t.tile_type == 442 {
                    let n = neighbors_442(x, y)?;
                    return yield_at(state, D_442_A, facts_cmd(&[n.num5, n.num6, n.num7, n.num8]));
                } else if (t.half_brick || t.slope != 0) && f & TF_SOLID_TOP == 0 {
                    let target = slope_choice(x, y, t.slope as i32)?;
                    return yield_at(state, D_SLOPE_NET, svc(SVC_SLOPE_TILE, &[x, y, target]));
                } else {
                    return yield_at(state, D_POUND_NET, svc(SVC_POUND_TILE, &[x, y]));
                }
            }
            D_POUND_NET => {
                if net == 1 {
                    return yield_at(state, D_END, net_send(17, 7, x as f32, y as f32, 1.0, 0));
                }
                state.phase = D_END;
            }
            D_PLATFORM => {
                let h = need(h)?;
                let (fa, fb) = ({ h.ints }[0], { h.ints }[1]);
                let mut num = 1;
                let mut slope = 2;
                if fa & TF_PLATFORM != 0 || fb & TF_PLATFORM != 0 || (solid_tile(x + 1, y)? && !solid_tile(x - 1, y)?) {
                    num = 2;
                    slope = 1;
                }
                let cur = tile(x, y)?.slope as i32;
                if cur == 0 {
                    return yield_at(state, D_SLOPE_NET, svc(SVC_SLOPE_TILE, &[x, y, num]));
                } else if cur == num {
                    return yield_at(state, D_SLOPE_NET, svc(SVC_SLOPE_TILE, &[x, y, slope]));
                }
                return yield_at(state, D_CAN_POUND, svc(SVC_CAN_POUND_TILE, &[x, y]));
            }
            D_SLOPE_NET => {
                let v = tile(x, y)?.slope as i32;
                if net == 1 {
                    return yield_at(state, D_END, net_send(17, 14, x as f32, y as f32, v as f32, 0));
                }
                state.phase = D_END;
            }
            D_CAN_POUND => {
                if need(h)?.bool_value != 0 {
                    return yield_at(state, D_ZERO_SLOPE, svc(SVC_SET_SLOPE, &[x, y, 0]));
                }
                state.phase = D_END;
            }
            D_ZERO_SLOPE => return yield_at(state, D_POUND_23, svc(SVC_POUND_TILE, &[x, y])),
            D_POUND_23 => {
                if net == 1 {
                    return yield_at(state, D_END, net_send(17, 23, x as f32, y as f32, 0.0, 0));
                }
                state.phase = D_END;
            }
            D_TRACK => {
                if need(h)?.bool_value != 0 && net == 1 {
                    return yield_at(state, D_END, net_send(17, 15, x as f32, y as f32, 1.0, 0));
                }
                state.phase = D_END;
            }
            D_SQUARE => {
                if net == 1 {
                    return yield_at(state, D_END, send_tile_square(x, y));
                }
                state.phase = D_END;
            }
            D_442_A => {
                let h = need(h)?;
                for k in 0..4 {
                    state.scratch[k] = { h.ints }[k];
                }
                let n = neighbors_442(x, y)?;
                return yield_at(state, D_442_B, facts_cmd(&[n.tree, n.tree2, n.tree3, n.tree4]));
            }
            D_442_B => {
                let h = need(h)?;
                let f = [state.scratch[0], state.scratch[1], state.scratch[2], state.scratch[3], { h.ints }[0], { h.ints }[1], { h.ints }[2], { h.ints }[3]];
                let n = neighbors_442(x, y)?;
                let num10 = pound_442(&n, &f, tile(x, y)?.frame_x as i32);
                if num10 != -1 {
                    let v = if num10 == -2 { 0 } else { num10 };
                    return yield_at(state, D_SQUARE, svc(SVC_SET_FRAME_X, &[x, y, (22 * v) as i16 as i32]));
                }
                state.phase = D_END;
            }
            D_END => {
                state.record.pound_release = 0;
                state.phase = M_AFTER;
            }

            // ---- UseShovel(this, sItem, x, y) / DamageTileWithShovel
            S_NEXT => {
                let k = state.extra[M_K];
                if k >= 9 {
                    state.record.item_time = (s.use_time as f32 * state.record.pick_speed) as i32;
                    return finish(state, done());
                }
                let (i, j) = (x - 1 + k / 3, y - 1 + k % 3);
                // Framing.GetTileSafely: a new (inactive, type 0) tile outside the world; a null entry is created there
                // in C#, which native code cannot do (an error: the managed body runs).
                let t = if in_world(&state.input, i, j) { tile(i, j)? } else { Cell::default() };
                state.extra[M_ACTIVE] = t.active as i32;
                state.extra[M_TYPE] = t.tile_type as i32;
                return yield_at(state, S_FACTS, facts_cmd(&[t.tile_type as i32]));
            }
            S_FACTS => {
                let f = need(h)?.ints[0];
                let k = state.extra[M_K];
                let (i, j) = (x - 1 + k / 3, y - 1 + k % 3);
                if f & TF_SHOVEL != 0 {
                    let t = state.extra[M_TYPE];
                    if state.extra[M_ACTIVE] != 0 && (f & TF_GRASS != 0 || f & TF_JUNGLE_GRASS != 0 || t == 70 || t == 633) {
                        let c = OutWriter::call_entry(PLAYER_ENTRY_PICK_TILE).int(i).int(j).int(100).int(-1).build()?;
                        return yield_at(state, S_SECOND, c);
                    }
                    state.phase = S_SECOND;
                } else {
                    state.extra[M_K] = k + 1;
                    state.phase = S_NEXT;
                }
            }
            S_SECOND => {
                let k = state.extra[M_K];
                let (i, j) = (x - 1 + k / 3, y - 1 + k % 3);
                let c = OutWriter::call_entry(PLAYER_ENTRY_PICK_TILE).int(i).int(j).int(30).int(-1).build()?;
                return yield_at(state, S_DONE, c);
            }
            S_DONE => {
                state.extra[M_K] += 1;
                state.phase = S_NEXT;
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `ItemCheck_UseMiningTools_TryFindingWallToHammer(out wX, out wY)` (static; reads the tile target statics and the
/// mouse).
fn try_finding_wall_to_hammer(state: &PlayerState) -> Result<(i32, i32), i32> {
    let (tx, ty) = (state.statics.tile_target_x, state.statics.tile_target_y);
    let mut wx = tx;
    let mut wy = ty;
    let mut flag = true;
    // The 3x3 neighbourhood test (the `break` leaves the inner loop only, as in pristine).
    let same_walls = |wx: i32, wy: i32, flag: &mut bool| -> Result<(), i32> {
        let center = tile(wx, wy)?.wall;
        for i in wx - 1..wx + 2 {
            for j in wy - 1..wy + 2 {
                if tile(i, j)?.wall != center {
                    *flag = false;
                    break;
                }
            }
        }
        Ok(())
    };
    let w = tile(wx, wy)?.wall;
    if w > 0 {
        if !wall_house(w)? {
            same_walls(wx, wy, &mut flag)?;
        } else {
            flag = false;
        }
    }
    if !flag || tile(wx, wy)?.active {
        return Ok((wx, wy));
    }
    let i = state.input;
    let mxf = (i.mouse_x as f32 + i.screen_position_x) / 16.0;
    let myf = (i.mouse_y as f32 + i.screen_position_y) / 16.0;
    let num = if (mxf as f64) < (mxf as f64).round_ties_even() { 0 } else { -1 };
    let num2 = if (myf as f64) < (myf as f64).round_ties_even() { 0 } else { -1 };
    for k in tx + num..=tx + num + 1 {
        for l in ty + num2..=ty + num2 + 1 {
            if !flag {
                continue;
            }
            wx = k;
            wy = l;
            let w = tile(wx, wy)?.wall;
            if w == 0 {
                continue;
            }
            if !wall_house(w)? {
                same_walls(wx, wy, &mut flag)?;
            } else {
                flag = false;
            }
        }
    }
    Ok((wx, wy))
}

/// `CanPlayerSmashWall(X, Y)` (static).
fn can_player_smash_wall(x: i32, y: i32) -> Result<bool, i32> {
    let w = tile(x, y)?.wall;
    if w == 350 {
        return Ok(false);
    }
    let mut result = true;
    if !wall_house(w)? {
        result = false;
        for i in x - 1..x + 2 {
            for j in y - 1..y + 2 {
                let n = tile(i, j)?.wall;
                if n == 0 || wall_house(n)? {
                    result = true;
                    break;
                }
            }
        }
    }
    Ok(result)
}

/// The slope `TryPoundingTile` gives a half brick or sloped solid tile (the `WorldGen.SlopeTile` argument).
fn slope_choice(x: i32, y: i32, cur: i32) -> Result<i32, i32> {
    let mut num11 = 1;
    let mut num12 = 1;
    let mut num13 = 2;
    let right = solid_tile(x + 1, y)? || {
        let s = tile(x + 1, y)?.slope;
        s == 1 || s == 3
    };
    if right && !solid_tile(x - 1, y)? {
        num12 = 2;
        num13 = 1;
    }
    if solid_tile(x, y - 1)? && !solid_tile(x, y + 1)? {
        num11 = -1;
    }
    Ok(if num11 == 1 {
        if cur == 0 {
            num12
        } else if cur == num12 {
            num13
        } else if cur == num13 {
            num12 + 2
        } else if cur == num12 + 2 {
            num13 + 2
        } else {
            0
        }
    } else if cur == 0 {
        num12 + 2
    } else if cur == num12 + 2 {
        num13 + 2
    } else if cur == num13 + 2 {
        num12
    } else if cur == num12 {
        num13
    } else {
        0
    })
}

/// The neighbour types the 442 (projectile pressure pad) re-orientation reads (-1 where pristine keeps -1).
struct Neighbors442 {
    t2: Option<Cell>,
    t3: Option<Cell>,
    t4: Option<Cell>,
    t5: Option<Cell>,
    num5: i32,
    num6: i32,
    num7: i32,
    num8: i32,
    tree: i32,
    tree2: i32,
    tree3: i32,
    tree4: i32,
}

fn neighbors_442(x: i32, y: i32) -> Result<Neighbors442, i32> {
    let t2 = tile_at(x, y - 1)?;
    let t3 = tile_at(x, y + 1)?;
    let t4 = tile_at(x - 1, y)?;
    let t5 = tile_at(x + 1, y)?;
    let t6 = tile_at(x - 1, y + 1)?;
    let t7 = tile_at(x + 1, y + 1)?;
    let t8 = tile_at(x - 1, y - 1)?;
    let t9 = tile_at(x + 1, y - 1)?;
    let ty = |t: &Option<Cell>, ok: &dyn Fn(&Cell) -> bool| t.filter(|c| c.nactive && ok(c)).map_or(-1, |c| c.tile_type as i32);
    Ok(Neighbors442 {
        num6: ty(&t2, &|c| !c.bottom_slope()),
        num5: ty(&t3, &|c| !c.half_brick && !c.top_slope()),
        num7: ty(&t4, &|c| c.slope == 0 || c.slope % 2 != 1),
        num8: ty(&t5, &|c| c.slope == 0 || c.slope % 2 != 0),
        tree: ty(&t6, &|_| true),
        tree2: ty(&t7, &|_| true),
        tree3: ty(&t8, &|_| true),
        tree4: ty(&t9, &|_| true),
        t2,
        t3,
        t4,
        t5,
    })
}

/// The new frame index (`num10`) of a 442 tile; `f` = facts of num5, num6, num7, num8, tree, tree2, tree3, tree4.
fn pound_442(n: &Neighbors442, f: &[i32; 8], frame_x: i32) -> i32 {
    let solid = |k: usize| f[k] & TF_SOLID != 0;
    let no_attach = |k: usize| f[k] & TF_NO_ATTACH != 0;
    let platform = |k: usize| f[k] & TF_PLATFORM != 0;
    let beam = |k: usize| f[k] & TF_BEAM != 0;
    let tree_type = |k: usize| f[k] & TF_TREE_TYPE != 0;
    let (t2, t3, t4, t5) = (n.t2.unwrap_or_default(), n.t3.unwrap_or_default(), n.t4.unwrap_or_default(), n.t5.unwrap_or_default());
    let flag4 = n.num5 >= 0 && solid(0) && (!no_attach(0) || platform(0)) && (t3.bottom_slope() || t3.slope == 0) && !t3.half_brick;
    let flag = n.num6 >= 0 && solid(1) && (!no_attach(1) || (platform(1) && t2.half_brick)) && (t2.top_slope() || t2.slope == 0 || t2.half_brick);
    let flag2 = (n.num7 >= 0 && solid(2) && !no_attach(2) && (t4.left_slope() || t4.slope == 0) && !t4.half_brick)
        || (n.num7 >= 0 && beam(2))
        || (tree_type(2) && tree_type(6) && tree_type(4));
    let flag3 = (n.num8 >= 0 && solid(3) && !no_attach(3) && (t5.right_slope() || t5.slope == 0) && !t5.half_brick)
        || (n.num8 >= 0 && beam(3))
        || (tree_type(3) && tree_type(7) && tree_type(5));
    match frame_x / 22 {
        0 => {
            if !flag2 {
                if flag {
                    1
                } else if !flag3 {
                    -1
                } else {
                    3
                }
            } else {
                2
            }
        }
        2 => {
            if flag {
                1
            } else if !flag3 {
                if !flag4 { -1 } else { 0 }
            } else {
                3
            }
        }
        1 => {
            if !flag3 {
                if !flag4 {
                    if !flag2 { -1 } else { 2 }
                } else {
                    0
                }
            } else {
                3
            }
        }
        3 => {
            if !flag4 {
                if !flag2 {
                    if flag { 1 } else { -1 }
                } else {
                    2
                }
            } else {
                0
            }
        }
        _ => -2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, tables_empty};
    use crate::player::tests_grid::grid_tiles;
    use crate::tile_grid::TileRecord;

    /// Start an item entry with the given statics (the shared helper uses default statics).
    fn start(entry: i32, args: PlayerCommand, record: PlayerRecord, statics: PlayerStatics, input: PlayerWorldInput, items: &mut [PlayerItemRow]) -> (i32, Box<PlayerState>, PlayerCommand) {
        let (ps, ns, js) = tables_empty();
        let rng = PlayerRng::default();
        let mut state = Box::new(PlayerState::default());
        let mut command = PlayerCommand::default();
        let args = PlayerCommand { kind: entry as u16, ..args };
        let facts = PlayerFacts::default();
        let status = trs_player_update_start(&args, &record, &facts, &statics, &input, &rng, ps.as_ptr(), 255, ns.as_ptr(), 200, js.as_ptr(), 1000, items.as_mut_ptr(), PLAYER_ITEM_ROWS as i32, &mut *state, &mut command);
        (status, state, command)
    }

    fn answer(int_value: i32, bool_value: bool, ints: [i32; 8]) -> PlayerHostResult {
        PlayerHostResult { int_value, bool_value: bool_value as u8, ints, ..PlayerHostResult::default() }
    }

    fn ok() -> PlayerHostResult {
        PlayerHostResult::default()
    }

    fn input() -> PlayerWorldInput {
        PlayerWorldInput { max_tiles_x: 40, max_tiles_y: 40, world_surface: 30.0, net_mode: 2, my_player: 0, ..PlayerWorldInput::default() }
    }

    /// A 40x40 grid: dirt (type 0, active) at (20, 20), air elsewhere; wall `wall` everywhere except column 15; the
    /// wall-house table installed (wall 4 is not a house wall).
    fn world(wall: u16) -> std::sync::MutexGuard<'static, ()> {
        let g = grid_tiles(40, 40, |x, y| {
            let mut t = TileRecord { present: 1, ..Default::default() };
            if x == 20 && y == 20 {
                t.s_header = 0x20;
            }
            if x != 15 {
                t.wall = wall;
            }
            t
        });
        let house = [0u8; 400];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_wall_house_rules(house.as_ptr(), 400), 0);
        g
    }

    fn player() -> PlayerRecord {
        // Standing at tile (19, 18): the target (20, 20) is in reach with tileRange 5.
        PlayerRecord { position_x: 19.0 * 16.0, position_y: 18.0 * 16.0, width: 20, height: 42, grav_dir: 1.0, pick_speed: 1.0, item_animation: 10, control_use_item: 1, ..PlayerRecord::default() }
    }

    fn statics() -> PlayerStatics {
        PlayerStatics { tile_range_x: 5, tile_range_y: 4, tile_target_x: 20, tile_target_y: 20, ..PlayerStatics::default() }
    }

    #[test]
    fn target_tile_and_range() {
        let mut items = item_table();
        let mut inp = input();
        inp.mouse_x = 100;
        inp.mouse_y = 50;
        inp.screen_position_x = 60.0;
        inp.screen_position_y = 14.0;
        inp.screen_height = 600;
        let (status, _, c) = start(PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY, PlayerCommand::default(), player(), statics(), inp, &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_DONE, 10, 4));
        let flipped = PlayerRecord { grav_dir: -1.0, ..player() };
        let (_, _, c) = start(PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY, PlayerCommand::default(), flipped, statics(), inp, &mut items);
        assert_eq!({ c.ints }[1], (14.0f32 + 600.0 - 50.0) as i32 / 16);
        let args = OutWriter::done().item(0).build().unwrap();
        let (_, _, c) = start(PLAYER_ENTRY_IS_TARGET_TILE_IN_ITEM_RANGE, args, player(), statics(), inp, &mut items);
        assert_eq!({ c.ints }[0], 1);
        let far = PlayerStatics { tile_target_x: 30, ..statics() };
        let (_, _, c) = start(PLAYER_ENTRY_IS_TARGET_TILE_IN_ITEM_RANGE, args, player(), far, inp, &mut items);
        assert_eq!({ c.ints }[0], 0);
        items[0].record.tile_boost = 5;
        let (_, _, c) = start(PLAYER_ENTRY_IS_TARGET_TILE_IN_ITEM_RANGE, args, player(), far, inp, &mut items);
        assert_eq!({ c.ints }[0], 1, "tileBoost widens the reach");
        assert!(admits(PLAYER_ENTRY_USE_MINING_TOOLS) && admits(PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY) && !admits(PLAYER_ENTRY_PLACE_THING));
    }

    #[test]
    fn pickaxe_damage_rules() {
        let inp = PlayerWorldInput { max_tiles_x: 1000, max_tiles_y: 600, world_surface: 200.0, ..PlayerWorldInput::default() };
        let cell = |t: u16| Cell { active: true, nactive: true, tile_type: t, ..Cell::default() };
        let dmg = |t: u16, pick: i32, f: i32, world: i32, y: i32| get_pickaxe_damage(&inp, 500, y, pick, cell(t), f, world).unwrap().0;
        assert_eq!(dmg(0, 35, 0, 0, 10), 70, "dirt adds the pick power twice");
        assert_eq!(dmg(1, 35, 0, 0, 10), 35);
        assert_eq!(dmg(58, 64, 0, 0, 10), 0, "hellstone needs 65");
        assert_eq!(dmg(58, 65, 0, 0, 10), 32);
        assert_eq!(dmg(25, 64, 0, 0, 10), 0, "ebonstone needs 65");
        assert_eq!(dmg(25, 64, 0, WF_INFECTED_SEED, 10), 32);
        assert_eq!(dmg(22, 54, 0, 0, 300), 0, "demonite below the surface needs 55");
        assert_eq!(dmg(22, 54, 0, 0, 100), 54);
        assert_eq!(dmg(211, 200, 0, 0, 10), 40);
        assert_eq!(dmg(213, 10, TF_ROPE, 0, 10), 100);
        assert_eq!(dmg(41, 99, TF_DUNGEON, 0, 300), 49, "dungeon bricks in the middle third");
        assert_eq!(get_pickaxe_damage(&inp, 100, 300, 99, cell(41), TF_DUNGEON, 0).unwrap().0, 0, "dungeon bricks outside the middle need 100");
        assert_eq!(dmg(189, 10, TF_CLOUDS, 0, 10), 20);
        assert_eq!(dmg(5, 10, TF_NO_FAIL, 0, 10), 110);
    }

    #[test]
    fn pick_tile_kills_dirt() {
        let _g = world(0);
        let mut items = item_table();
        let args = OutWriter::done().int(20).int(20).int(35).int(-1).build().unwrap();
        let (status, s, c) = start(PLAYER_ENTRY_PICK_TILE, args, player(), statics(), input(), &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_SERVICE, SVC_FACTS, 0));
        let (_, s, c) = resume_items(&s, answer(WF_DED_SERV, false, [TF_SOLID | TF_SHOVEL, 0, 0, 0, 0, 0, 0, 0]), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3]), (SVC_HIT_OBJECT, 20, 20, 1));
        let (_, s, c) = resume_items(&s, answer(7, false, [0; 8]), &mut items);
        assert_eq!({ c.ints }[0], SVC_CAN_KILL_TILE);
        let (_, s, c) = resume_items(&s, answer(1, true, [0; 8]), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3]), (SVC_ADD_DAMAGE, 7, 70, 0), "the transform probe");
        let (_, s, c) = resume_items(&s, answer(70, false, [0; 8]), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[2], { c.ints }[3]), (SVC_ADD_DAMAGE, 70, 1));
        let (_, s, c) = resume_items(&s, answer(100, false, [0; 8]), &mut items);
        assert_eq!({ c.ints }[0], SVC_INTENTION_ALLOW);
        let (_, s, c) = resume_items(&s, ok(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_PRESENTATION, PRES_CURRENTLY_MINING, 1));
        let (_, s, c) = resume_items(&s, ok(), &mut items);
        assert_eq!({ c.ints }[0], SVC_CLEAR_MINING_CACHE);
        let (_, s, c) = resume_items(&s, ok(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[3]), (PLAYER_CMD_TILE_OP, 0, 20, 0));
        let (_, s, c) = resume_items(&s, ok(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[1]), (PLAYER_CMD_PRESENTATION, 0), "dedicated server: no HandleMining, no net");
        let (_, s, c) = resume_items(&s, ok(), &mut items);
        assert_eq!({ c.ints }[0], SVC_PRUNE);
        let (status, _, c) = resume_items(&s, ok(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn pickaxe_use_calls_pick_tile() {
        let _g = world(0);
        let mut items = item_table();
        items[0].record.type_ = 1; // Iron Pickaxe
        items[0].record.pick = 40;
        items[0].record.use_time = 19;
        items[0].sets = 0;
        let r = PlayerRecord { pick_speed: 0.5, ..player() };
        let args = OutWriter::done().item(0).build().unwrap();
        let (status, s, c) = start(PLAYER_ENTRY_USE_MINING_TOOLS, args, r, statics(), input(), &mut items);
        assert_eq!((status, { c.ints }[0], { c.ints }[1]), (0, SVC_FACTS, 0));
        let (_, s, c) = resume_items(&s, answer(0, false, [TF_SOLID, 0, 0, 0, 0, 0, 0, 0]), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_PRESENTATION, PRES_ITEM_ICON_CACHE_UPDATE, 1));
        assert_eq!({ s.record.cursor_item_icon_enabled }, 1);
        assert_eq!({ s.record.pound_release }, 0, "dirt is no hammer target");
        let (_, s, c) = resume_items(&s, ok(), &mut items);
        assert_eq!({ c.ints }[0], SVC_FACTS, "ActuallyUseMiningTool reads the tile's facts");
        let (_, s, c) = resume_items(&s, answer(0, false, [TF_SOLID, 0, 0, 0, 0, 0, 0, 0]), &mut items);
        assert_eq!({ c.ints }[0], SVC_HIT_OBJECT);
        let (_, s, c) = resume_items(&s, answer(3, false, [0; 8]), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[3]), (SVC_INTENTION_TRACK, 1));
        let (_, s, c) = resume_items(&s, ok(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3], { c.ints }[4]), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_PICK_TILE, 20, 20, 40, -1));
        let (status, s, c) = resume_items(&s, ok(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE), "a pickaxe on a tile cannot hit walls");
        assert_eq!({ s.record.item_time }, 9);
    }

    #[test]
    fn hammer_on_empty_tile_hits_the_wall() {
        let _g = world(4);
        let mut items = item_table();
        items[0].record.type_ = 2; // a hammer
        items[0].record.hammer = 40;
        items[0].record.use_time = 20;
        items[0].sets = 0;
        let st = PlayerStatics { tile_target_x: 16, tile_target_y: 20, ..statics() };
        let mut inp = input();
        inp.mouse_x = 16 * 16 + 4; // left half of the tile: the 2x2 search starts at the target
        inp.mouse_y = 20 * 16 + 4;
        let args = OutWriter::done().item(0).build().unwrap();
        let (status, s, c) = start(PLAYER_ENTRY_USE_MINING_TOOLS, args, player(), st, inp, &mut items);
        assert_eq!((status, { c.ints }[0], { c.ints }[1]), (0, SVC_FACTS, 0));
        let (_, s, c) = resume_items(&s, answer(WF_GAMEPAD_DISABLE_CURSOR_ITEM_ICON, false, [0; 8]), &mut items);
        // No item icon; the target tile is empty, so ActuallyUseMiningTool returns at once with canHitWalls.
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3]), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_PICK_WALL, 16, 20, 60));
        let (status, s, c) = resume_items(&s, ok(), &mut items);
        assert_eq!((status, { c.kind }, { s.record.item_time }), (0, PLAYER_CMD_DONE, 10));
        // Inside a closed wall patch (no empty or house wall next to it) the wall cannot be smashed.
        let st = PlayerStatics { tile_target_x: 18, ..st };
        let (_, s, _) = start(PLAYER_ENTRY_USE_MINING_TOOLS, args, player(), st, inp, &mut items);
        let (status, _, c) = resume_items(&s, answer(WF_GAMEPAD_DISABLE_CURSOR_ITEM_ICON, false, [0; 8]), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn pick_wall_and_helpers() {
        let mut items = item_table();
        let args = OutWriter::done().int(3).int(4).int(60).build().unwrap();
        let (_, s, c) = start(PLAYER_ENTRY_PICK_WALL, args, player(), statics(), input(), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[3]), (SVC_HIT_OBJECT, 2));
        let (_, s, c) = resume_items(&s, answer(5, false, [0; 8]), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2]), (SVC_ADD_DAMAGE, 5, 60));
        let (_, s, c) = resume_items(&s, answer(60, false, [0; 8]), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[3]), (SVC_KILL_WALL, 1), "not broken yet: a failed KillWall");
        let (_, s, c) = resume_items(&s, ok(), &mut items);
        assert_eq!({ c.ints }[0], SVC_PRUNE);
        let (status, _, c) = resume_items(&s, ok(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // GetBestPickaxe over inventory 0..49.
        let mut ctx_items = item_table();
        ctx_items[4].record.pick = 50;
        ctx_items[4].record.stack = 1;
        ctx_items[9].record.pick = 55;
        ctx_items[9].record.stack = 1;
        ctx_items[52].record.pick = 99;
        ctx_items[52].record.stack = 1;
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = ctx_items.into_iter().map(std::cell::Cell::new).collect();
        let (ps, ns, js) = tables_empty();
        let inp = input();
        let ctx = PlayerContext { input: &inp, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        assert_eq!(get_best_pickaxe(&ctx), Ok(9));
        // Slopes and the 442 pad.
        let n = Neighbors442 { t2: None, t3: None, t4: None, t5: None, num5: -1, num6: -1, num7: -1, num8: -1, tree: -1, tree2: -1, tree3: -1, tree4: -1 };
        assert_eq!(pound_442(&n, &[0; 8], 0), -1);
        let below = Neighbors442 { num5: 1, t3: Some(Cell { active: true, nactive: true, tile_type: 1, ..Cell::default() }), ..n };
        assert_eq!(pound_442(&below, &[TF_SOLID, 0, 0, 0, 0, 0, 0, 0], 22 * 2), 0);
    }

    #[test]
    fn teleport_rod_and_drones_gates() {
        let mut items = item_table();
        items[0].record.type_ = 1326;
        let args = OutWriter::done().item(0).build().unwrap();
        let other = PlayerRecord { who_am_i: 3, ..player() };
        let (status, _, c) = start(PLAYER_ENTRY_USE_TELEPORT_ROD, args, other, statics(), input(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE), "not the local player");
        let (status, s, c) = start(PLAYER_ENTRY_USE_TELEPORT_ROD, args, player(), statics(), input(), &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA));
        assert_eq!({ s.record.item_time }, { items[0].record.use_time });
        items[0].record.type_ = 5451;
        let mut r = player();
        r.owned_projectile_counts[1020] = 1;
        let (_, s, c) = start(PLAYER_ENTRY_TRY_DESTROYING_DRONES, args, r, statics(), input(), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (SVC_KILL_OWNED_PROJECTILES, 1020));
        let r2 = PlayerRecord { release_use_item: 1, ..s.record };
        let s2 = PlayerState { record: r2, ..*s };
        let (status, s, c) = resume_items(&s2, ok(), &mut items);
        assert_eq!((status, { c.kind }, { s.record.release_use_item }), (0, PLAYER_CMD_DONE, 0));
    }
}
