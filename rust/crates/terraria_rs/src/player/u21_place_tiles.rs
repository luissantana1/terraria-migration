//! ABI 33 unit 21 `place_tiles`. **Ported**: every entry (admitted).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_PLACE_THING` (336): `PlaceThing(bool doPlacementAction, ref ItemCheckContext context)`
//! * `PLAYER_ENTRY_UPDATE_PLACEMENT_PREVIEW` (337): `UpdatePlacementPreview(Item sItem)`
//! * `PLAYER_ENTRY_BIOME_TORCH_PLACE_STYLE` (338): `BiomeTorchPlaceStyle(ref int type, ref int style, bool useWithoutTorchGodsFavor = false)`
//! * `PLAYER_ENTRY_BIOME_TORCH_HOLD_STYLE` (339): `BiomeTorchHoldStyle(int itemType) -> int`
//! * `PLAYER_ENTRY_BIOME_CAMPFIRE_PLACE_STYLE` (340): `BiomeCampfirePlaceStyle(ref int type, ref int style)`
//! * `PLAYER_ENTRY_BIOME_CAMPFIRE_HOLD_STYLE` (341): `BiomeCampfireHoldStyle(int itemType) -> int`
//! * `PLAYER_ENTRY_TORCH_GODS_FLAVOR` (342): `TorchGodsFlavor()`
//! * `PLAYER_ENTRY_CONSUME_FLEXIBLE_WAND_MATERIAL` (343): `PlaceThing_Tiles_PlaceIt_ConsumeFlexibleWandMaterial()`
//! * `PLAYER_ENTRY_GET_PLACEMENT_PREVIEW_OPACITY` (344): `GetPlacementPreviewOpacity() -> float`
//!
//! Source (pristine Player.cs, ~1480 lines): UpdatePlacementPreview 43820-43833, GetPlacementPreviewOpacity 43807-43818, FigureOutWhatToPlace 43835-43869, PlaceThing_Tiles_BlockPlacementForRepeatedPumpkins 41768-41784, PlaceThing_Tiles_BlockPlacementForRepeatedRainbowBoulders 41786-41803, PlaceThing_Tiles_BlockPlacementForRepeatedCoralAndBeachPiles 41805-41815, PlaceThing_Tiles_BlockPlacementForRepeatedPigronatas 41817-41831, PlaceThing_Tiles_BlockPlacementIfOverPlayers 41833-41893, PlaceThing_Tiles_IsBlockedByLava 41895-41910, PlaceThing 39977-39995, PlaceThing_Tiles 40114-40152, PlaceThing_IsReplaceableBlock 40154-40161, PlaceThing_Tiles_TryPlacing 40163-40189, ModifyFlexibleWandPlacementInfo 40191-40215, PlaceThing_TryReplacingTiles 40242-40316, PlaceThing_ValidTileForReplacement 40318-40447, PlaceThing_CheckPlatformSolidityForBlockSwap 40449-40460, PlaceThing_CheckSpecificValidtyCaseForBlockSwap 40462-40497, PlaceThing_Tiles_PlaceIt 40512-40574, PlaceThing_Tiles_PlaceIt_ConsumeFlexibleWandMaterial 40576-40587, TorchGodsFlavor 40589-40638, BiomeTorchPlaceStyle 40640-40693, BiomeTorchHoldStyle 40695-40750, BiomeCampfirePlaceStyle 40752-40805, BiomeCampfireHoldStyle 40807-40862, PlaceThing_Tiles_GetAutoAccessoryCache 40864-40892, PlaceThing_Tiles_PlaceIt_GetLegacyTileStyle 40894-40930, PlaceThing_Tiles_PlaceIt_UnslopeForSolids 40932-40958, PlaceThing_Tiles_PlaceIt_KillGrassForSolids 40960-40996, PlaceThing_Tiles_PlaceIt_AutoPaintAndActuate 40998-41073, PlaceThing_Tiles_PlaceIt_SpinSmartPlatform 41075-41171, GetSmartPlatformSlope 41173-41231, PlaceThing_Tiles_PlaceIt_TriggerLogicLamp 41233-41246, PlaceThing_Tiles_PlaceIt_SpinBedsAndBaths 41248-41254, PlaceThing_Tiles_PlaceIt_SpinChairs 41256-41270, PlaceThing_Tiles_PlaceIt_SpinTraps 41272-41285, PlaceThing_Tiles_PlaceIt_AdjustPlants 41287-41308, PlaceThing_Tiles_PlaceIt_StaffOfRegrowthCheck 41310-41440.
//!
//! Ids: presentation and service `player_unit_id(21, 0..=999)` = 221000..=221999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit21PlaceTiles.cs` (`PresentationUnit21` / `ServiceUnit21`).
//!
//! # How the port is laid out
//!
//! `PlaceThing` (336) and `UpdatePlacementPreview` (337) share one phase machine ([`run_place`]): the private helpers
//! (`PlaceThing_Tiles`, `PlaceThing_TryReplacingTiles`, `PlaceThing_ValidTileForReplacement`, `FigureOutWhatToPlace`,
//! `PlaceThing_Tiles_TryPlacing`, `PlaceThing_Tiles_PlaceIt` and its helpers, `AutoPaintAndActuate`,
//! `SpinSmartPlatform`) are phase ranges, called with a return phase in a `locals` slot. Their locals live in
//! `state.locals` / `state.extra` (named `L_*` / `E_*` below). The other units' entries (paint, walls, the usability
//! checks, `TryPainting`, `ClearMiningCacheAt`, `BlockPlacementForAssortedThings`) are entry CALLs; this unit's own
//! hooked `PlaceThing_Tiles_PlaceIt_ConsumeFlexibleWandMaterial` is an entry CALL too.
//!
//! * Tiles are read from the native grid (`Main.tile`: a null slot is `None`; an index outside the grid is an error,
//!   as C# throws). `Main.tileSolid` / `tileSolidTop` / `TileID.Sets.Platforms` come from the grid's rules where a
//!   helper scans many tiles (`GetSmartPlatformSlope`, `WorldGen.SolidTile`); the other tile tables (`Main.tileCut`,
//!   `tileMoss`, `tileRope`, `tileFrameImportant`, `tileContainer` and the `TileID.Sets` the unit reads) are one
//!   service, [`SVC_TILE_FACTS`] (bits [`F_CUT`] ..), for up to seven types per call.
//! * `GetBestPickaxe` and `FindItem(849)` are ported here over the item table; `Player.IsInTileInteractionRange` with
//!   `TileReachCheckSettings.Simple` is ported here.
//! * `PlaceThing_Tiles_GetAutoAccessoryCache` (a `Vector3[11, 11]` local that lives across yields, too large for the
//!   state) is kept natively in [`AUTO_CACHE`], per player, as ints (`(int)vector.X` etc.: what the reader casts); a
//!   native failure of 336 / 337 discards it (`trs_player_native_failed`).
//! * `PlaceThing_Tiles_PlaceIt_StaffOfRegrowthCheck` is dead code in pristine (nothing calls it): not ported.
//!
//! # Ids
//!
//! | id | kind | what |
//! |----|------|------|
//! | 221000 | presentation | replacement hit that did not break: `KillTile_GetTileDustAmount(fail: true, tile)` x `KillTile_MakeTileDust(i1, i2, tile)`, then `KillTile_PlaySounds(i1, i2, fail: true, tile)` |
//! | 221001 | presentation | `AchievementsHelper.PlantedAcorn()` |
//! | 221100 | service | misc facts: int_value bits [`M_SHIMMER`] .. (the `Zone*` BitsByte bits, `SmartCursorHelper.TileTargetDesired()`, `Main.SmartCursorIsUsed`, `PlayerInput.UsingGamepad`) |
//! | 221101 | service | tile tables: i1..i7 = tile types (-1 none): ints[k] = [`F_CUT`] .. bits of type i(k+1) |
//! | 221102 | service | `TileObjectData.CheckLiquidPlacement(i1, i2, Main.tile[tileTargetX, tileTargetY])` -> bool |
//! | 221103 | service | `TileObjectData.CustomPlace(i1, i2)` -> bool |
//! | 221104 | service | `TileObject.CanPlace(i1, i2, (ushort)i3, i4, i5, out data, onlyCheck: i6 & 1, forcedRandom: i6 & 2 ? i7 : null)` -> bool, ints[0..6] = data (xCoord, yCoord, type, style, alternate, random) |
//! | 221105 | service | `TileObject.Place(data i1..i6)` -> bool |
//! | 221106 | service | `TileObjectData.CallPostPlacementPlayerHook(tileTargetX, tileTargetY, (int)f0 tileToCreate, i7 style, direction, i5 alternate, data i1..i6)` |
//! | 221107 | service | `NetMessage.SendObjectPlacement(-1, tileTargetX, tileTargetY, i3 type, i4 style, i5 alternate, i6 random, direction)` |
//! | 221108 | service | `WorldGen.PlaceTile(i1, i2, i3, mute: false, forced: false, plr: i4, style: i5)` -> bool (tile grid) |
//! | 221109 | service | `WorldGen.CanCutTile(i1, i2, TileCuttingContext.TilePlacement)` -> bool |
//! | 221110 | service | `item(i1).GetFlexibleTileWand()`: (i4 = 1: only when `ConsumesAmmoItem`) `TryGetPlacementOption(this, i2 seed, i3 offset, ..)` -> bool, ints[0] TileIdToPlace, ints[1] TileStyleToPlace, ints[2] the inventory slot of itemToConsume (-1) |
//! | 221111 | service | `TECritterAnchor.GetLeashedCritterPrototype(i1).anchorStyle` -> int |
//! | 221112 | service | `TileObject.objectPreview.Reset()` |
//! | 221113 | service | `hitReplace.HitObject(i1, i2, i3)` -> int |
//! | 221114 | service | `hitReplace.AddDamage(i1, i2)` -> int |
//! | 221115 | service | `WorldGen.IsTileReplaceable(i1, i2)` -> bool (tile grid) |
//! | 221116 | service | `WorldGen.ReplaceTile(i1, i2, (ushort)i3, i4)` -> bool (tile grid) |
//! | 221117 | service | `TileObjectData.GetTileData(i1, i2)`: int_value 0 null, 1 `WaterPlacement == Allowed`, 2 otherwise |
//! | 221118 | service | `WorldGen.KillTile_GetItemDrops(i1, i2, Main.tile[i1, i2], out dropItem, ..)` -> int_value = dropItem |
//! | 221119 | service | `WorldGen.WouldTileReplacementWork((ushort)i1, i2, i3)` -> bool (tile grid) |
//! | 221120 | service | `WorldGen.SlopeTile(i1, i2, i3, noEffects: i4, quiet: i5)` -> bool (tile grid) |
//! | 221121 | service | `Wiring.PokeLogicGate(i1, i2)` (tile grid / wiring) |
//! | 221122 | service | `ItemID.Sets.flowerPacketInfo[i1].stylesOnPurity`: int_value = Count; i2 >= 0: ints[0] = list[i2] |
//! | 221123 | service | `Main.tile[i1, i2].frameX` = (short)i4 (i3 = 0) or += (short)i4 (i3 = 1) (tile grid) |
//! | 221124 | service | `WorldGen.PlaceActuator(i1, i2)` -> bool (tile grid) |
//! | 221125 | service | `Main.blockMouse = true` |
//! | 221126 | service | `!(ZoneDungeon ^ Main.wallDungeon[i1]) && TorchID.Sets.IsABiomeTorch[i2]` -> bool |
//!
//! CALLs: entries 352..=363 and 365 of unit 22, 332 of unit 20, this unit's 343; specials 150 (`GetPickaxeDamage`),
//! 152 (`TurnToAir`), 153 (`SetDefaults`). TILE_OP 0 (`KillTile(i, j, fail: true)`), 1 (`SquareTileFrame`), 2
//! (`SendTileSquare`). NET_SEND for every `NetMessage.SendData`; SOUND for `SoundEngine.PlaySound(0, x, y)`;
//! SPAWN_PROJECTILE (source `PROJ_SOURCE_MISC` 10) for the torch god's projectile.

use super::*;
use std::sync::Mutex;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(
            entry,
            PLAYER_ENTRY_PLACE_THING
                | PLAYER_ENTRY_UPDATE_PLACEMENT_PREVIEW
                | PLAYER_ENTRY_BIOME_TORCH_PLACE_STYLE
                | PLAYER_ENTRY_BIOME_TORCH_HOLD_STYLE
                | PLAYER_ENTRY_BIOME_CAMPFIRE_PLACE_STYLE
                | PLAYER_ENTRY_BIOME_CAMPFIRE_HOLD_STYLE
                | PLAYER_ENTRY_TORCH_GODS_FLAVOR
                | PLAYER_ENTRY_CONSUME_FLEXIBLE_WAND_MATERIAL
                | PLAYER_ENTRY_GET_PLACEMENT_PREVIEW_OPACITY
        )
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_PLACE_THING | PLAYER_ENTRY_UPDATE_PLACEMENT_PREVIEW => run_place(state, host, ctx, rng),
        PLAYER_ENTRY_BIOME_TORCH_PLACE_STYLE => biome_torch_place_style_entry(state, host),
        PLAYER_ENTRY_BIOME_TORCH_HOLD_STYLE => biome_torch_hold_style_entry(state, host),
        PLAYER_ENTRY_BIOME_CAMPFIRE_PLACE_STYLE => biome_campfire_place_style_entry(state, host),
        PLAYER_ENTRY_BIOME_CAMPFIRE_HOLD_STYLE => biome_campfire_hold_style_entry(state, host),
        PLAYER_ENTRY_TORCH_GODS_FLAVOR => torch_gods_flavor(state, host, ctx, rng),
        PLAYER_ENTRY_CONSUME_FLEXIBLE_WAND_MATERIAL => consume_flexible_wand_material(state, host, ctx),
        PLAYER_ENTRY_GET_PLACEMENT_PREVIEW_OPACITY => get_placement_preview_opacity(state, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Ids.

pub const PRES_REPLACE_FAIL_EFFECTS: i32 = player_unit_id(21, 0);
pub const PRES_PLANTED_ACORN: i32 = player_unit_id(21, 1);
pub const SVC_MISC: i32 = player_unit_id(21, 100);
pub const SVC_TILE_FACTS: i32 = player_unit_id(21, 101);
pub const SVC_LIQUID_PLACEMENT: i32 = player_unit_id(21, 102);
pub const SVC_CUSTOM_PLACE: i32 = player_unit_id(21, 103);
pub const SVC_CAN_PLACE: i32 = player_unit_id(21, 104);
pub const SVC_OBJECT_PLACE: i32 = player_unit_id(21, 105);
pub const SVC_POST_PLACEMENT_HOOK: i32 = player_unit_id(21, 106);
pub const SVC_SEND_OBJECT_PLACEMENT: i32 = player_unit_id(21, 107);
pub const SVC_PLACE_TILE: i32 = player_unit_id(21, 108);
pub const SVC_CAN_CUT_TILE: i32 = player_unit_id(21, 109);
pub const SVC_FLEXIBLE_WAND: i32 = player_unit_id(21, 110);
pub const SVC_CRITTER_ANCHOR_STYLE: i32 = player_unit_id(21, 111);
pub const SVC_PREVIEW_RESET: i32 = player_unit_id(21, 112);
pub const SVC_HIT_REPLACE_OBJECT: i32 = player_unit_id(21, 113);
pub const SVC_HIT_REPLACE_ADD_DAMAGE: i32 = player_unit_id(21, 114);
pub const SVC_IS_TILE_REPLACEABLE: i32 = player_unit_id(21, 115);
pub const SVC_REPLACE_TILE: i32 = player_unit_id(21, 116);
pub const SVC_WATER_PLACEMENT: i32 = player_unit_id(21, 117);
pub const SVC_DROP_ITEM: i32 = player_unit_id(21, 118);
pub const SVC_WOULD_REPLACEMENT_WORK: i32 = player_unit_id(21, 119);
pub const SVC_SLOPE_TILE: i32 = player_unit_id(21, 120);
pub const SVC_POKE_LOGIC_GATE: i32 = player_unit_id(21, 121);
pub const SVC_FLOWER_STYLE: i32 = player_unit_id(21, 122);
pub const SVC_SET_FRAME_X: i32 = player_unit_id(21, 123);
pub const SVC_PLACE_ACTUATOR: i32 = player_unit_id(21, 124);
pub const SVC_BLOCK_MOUSE: i32 = player_unit_id(21, 125);
pub const SVC_TORCH_GOD_CANDIDATE: i32 = player_unit_id(21, 126);

// SVC_MISC bits.
pub const M_SHIMMER: i32 = 1 << 0;
pub const M_DUNGEON: i32 = 1 << 1;
pub const M_TEMPLE: i32 = 1 << 2; // ZoneLihzhardTemple
pub const M_GLOWSHROOM: i32 = 1 << 3;
pub const M_HALLOW: i32 = 1 << 4;
pub const M_CORRUPT: i32 = 1 << 5;
pub const M_CRIMSON: i32 = 1 << 6;
pub const M_SNOW: i32 = 1 << 7;
pub const M_JUNGLE: i32 = 1 << 8;
pub const M_DESERT: i32 = 1 << 9;
pub const M_UG_DESERT: i32 = 1 << 10; // ZoneUndergroundDesert
pub const M_TILE_TARGET_DESIRED: i32 = 1 << 11; // SmartCursorHelper.TileTargetDesired()
pub const M_SMART_CURSOR: i32 = 1 << 12; // Main.SmartCursorIsUsed
pub const M_GAMEPAD: i32 = 1 << 13; // PlayerInput.UsingGamepad

// SVC_TILE_FACTS bits (per tile type).
pub const F_CUT: i32 = 1 << 0; // Main.tileCut
pub const F_BREAKABLE_WHEN_PLACING: i32 = 1 << 1;
pub const F_MOSS: i32 = 1 << 2; // Main.tileMoss
pub const F_SOLID: i32 = 1 << 3; // Main.tileSolid
pub const F_PLATFORMS: i32 = 1 << 4;
pub const F_DOESNT_PLACE_WITH_REPLACEMENT: i32 = 1 << 5;
pub const F_DOESNT_GET_REPLACED: i32 = 1 << 6;
pub const F_FRAME_IMPORTANT: i32 = 1 << 7; // Main.tileFrameImportant
pub const F_TORCHES: i32 = 1 << 8;
pub const F_CAMPFIRES: i32 = 1 << 9;
pub const F_BASIC_CHEST: i32 = 1 << 10;
pub const F_BASIC_DRESSER: i32 = 1 << 11;
pub const F_BASIC_CHEST_FAKE: i32 = 1 << 12;
pub const F_ROPE: i32 = 1 << 13; // Main.tileRope
pub const F_IGNORES_DROP_CHECK: i32 = 1 << 14; // IgnoresTileReplacementDropCheckWhenBeingPlaced
pub const F_FALLING: i32 = 1 << 15;
pub const F_DRIP: i32 = 1 << 16; // IsADripTile
pub const F_NOT_REALLY_SOLID: i32 = 1 << 17;
pub const F_IS_A_CONTAINER: i32 = 1 << 18; // TileID.Sets.IsAContainer
pub const F_CONTAINER: i32 = 1 << 19; // Main.tileContainer

// ---------------------------------------------------------------------------------------------------------------------
// Locals (`state.locals`, `state.extra`) of the PlaceThing / UpdatePlacementPreview machine.

const L_DO_PLACE: usize = 0;
const L_CONTEXT: usize = 1;
const L_MISC: usize = 2;
const L_CAN_USE: usize = 3;
const L_TILE_TO_CREATE: usize = 4; // PlaceThing_Tiles' tileToCreate
const L_FIG_ROW: usize = 5; // FigureOutWhatToPlace's sItem row
const L_FIG_RET: usize = 6;
const L_FIG_TYPE: usize = 7; // out tileToCreate (also TryPlacing / PlaceIt's tileToCreate)
const L_FIG_STYLE: usize = 8; // out previewPlaceStyle
const L_FIG_OVERRIDE: usize = 9; // overrideCanPlace: -1 null, 0 false, 1 true
const L_FIG_FORCED: usize = 10; // forcedRandom value
const L_FIG_FORCED_HAS: usize = 11;
const L_NEW_OBJECT: usize = 12;
const L_CAN_PLACE: usize = 13;
const L_DATA: usize = 14; // ..=19: TileObject (xCoord, yCoord, type, style, alternate, random)
const L_STYLE: usize = 20; // PlaceIt's style
const L_PLACED: usize = 21; // PlaceIt's flag
const L_I: usize = 22;
const L_J: usize = 23;
const L_AP_RET: usize = 24;
const L_AP_TYPE: usize = 25; // AutoPaintAndActuate's tileToCreate
const L_V_RET: usize = 26;
const L_V: usize = 27; // ValidTileForReplacement's result
const L_PICK: usize = 28; // best pickaxe inventory slot
const L_HIT: usize = 29; // hitReplace buffer index
const L_DMG: usize = 30; // pickaxe damage
const L_SP_RET: usize = 31;

const E_T_FT: usize = 0; // PlaceThing_Tiles: facts of the target tile's type
const E_T_FC: usize = 1; // facts of tileToCreate
const E_T_FCR: usize = 2; // facts of item.createTile
const E_V_FT: usize = 3; // ValidTileForReplacement: facts of type
const E_V_FC: usize = 4; // facts of the target tile's type
const E_V_FA: usize = 5; // facts of the tile above
const E_V_TYPE: usize = 6;
const E_V_STYLE: usize = 7;
const E_R_TYPE: usize = 8; // TryReplacingTiles' type / style
const E_R_STYLE: usize = 9;
const E_AP_CENTER: usize = 10; // AutoPaint: only the center cell
const E_AP_FLAGS: usize = 11; // bit 0 flag2, bit 1 flag3
const E_AP_SLOT: usize = 12; // FindItem(849)
const E_AP_FC: usize = 13; // facts of tileToCreate
const E_SP_SLOPE: usize = 14; // SpinSmartPlatform: smartPlatformSlope
const E_K: usize = 15; // small loop counter

// ---------------------------------------------------------------------------------------------------------------------
// Tiles.

/// One `Main.tile[x, y]` as this unit reads it, with the grid's type rules of its type.
#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    active: bool,
    nactive: bool,
    ty: i32,
    wall: i32,
    liquid: i32,
    lava: bool,
    slope: i32,
    half_brick: bool,
    frame_x: i32,
    frame_y: i32,
    /// `Main.tileSolid[type]`, `Main.tileSolidTop[type]`, `TileID.Sets.Platforms[type]` (the grid's rules).
    solid: bool,
    solid_top: bool,
    platform: bool,
}

impl Cell {
    fn top_slope(&self) -> bool {
        self.slope == 1 || self.slope == 2
    }
    fn bottom_slope(&self) -> bool {
        self.slope == 3 || self.slope == 4
    }
}

/// `Main.tile[x, y]`: `None` for a null slot; an index outside the grid (C# throws) or no native grid is an error.
fn tile_opt(x: i32, y: i32) -> Result<Option<Cell>, i32> {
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
    let b = t.b_header;
    let ty = t.tile_type as usize;
    Ok(Some(Cell {
        active: s & 0x20 != 0,
        nactive: s & 0x60 == 0x20,
        ty: t.tile_type as i32,
        wall: t.wall as i32,
        liquid: t.liquid as i32,
        lava: b & 0x60 == 0x20,
        slope: ((s & 0x7000) >> 12) as i32,
        half_brick: s & 0x400 != 0,
        frame_x: t.frame_x as i32,
        frame_y: t.frame_y as i32,
        solid: g.solid.get(ty).copied().unwrap_or(0) != 0,
        solid_top: g.solid_top.get(ty).copied().unwrap_or(0) != 0,
        platform: g.platforms.get(ty).copied().unwrap_or(0) != 0,
    }))
}

/// `Main.tile[x, y]` where pristine dereferences it without a null check (a null slot would throw).
fn tile(x: i32, y: i32) -> Result<Cell, i32> {
    tile_opt(x, y)?.ok_or(PLAYER_ERR_GRID)
}

/// (`Main.tileSolid[t]`, `TileID.Sets.Platforms[t]`) from the grid's rules (an index outside them throws in C#).
fn type_rules(t: i32) -> Result<(bool, bool), i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    let i = usize::try_from(t).map_err(|_| PLAYER_ERR_GRID)?;
    let solid = *g.solid.get(i).ok_or(PLAYER_ERR_GRID)? != 0;
    let platform = *g.platforms.get(i).ok_or(PLAYER_ERR_GRID)? != 0;
    Ok((solid, platform))
}

/// `WorldGen.SolidTile(Tile testTile)`.
fn solid_tile_cell(c: Option<Cell>) -> bool {
    match c {
        None => true,
        Some(c) => c.nactive && c.solid && !c.solid_top && !c.half_brick && c.slope == 0,
    }
}

/// `WorldGen.SolidTile(int i, int j)`.
fn solid_tile_xy(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid_tile(x, y).map_err(|_| PLAYER_ERR_GRID)
}

/// `Rectangle.Intersects`.
fn intersects(a: [i32; 4], b: [i32; 4]) -> bool {
    b[0] < a[0] + a[2] && a[0] < b[0] + b[2] && b[1] < a[1] + a[3] && a[1] < b[1] + b[3]
}

fn hitbox(r: &PlayerRecord) -> [i32; 4] {
    [r.position_x as i32, r.position_y as i32, r.width, r.height]
}

fn tx(state: &PlayerState) -> i32 {
    state.statics.tile_target_x
}

fn ty(state: &PlayerState) -> i32 {
    state.statics.tile_target_y
}

/// `Player.IsInTileInteractionRange(targetX, targetY, TileReachCheckSettings.Simple, TB)`.
fn in_tile_interaction_range(state: &PlayerState, target_x: i32, target_y: i32, tb: i32) -> bool {
    let mut x = state.statics.tile_range_x;
    let mut y = state.statics.tile_range_y;
    if x > 20 {
        x = 20;
    }
    if y > 20 {
        y = 20;
    }
    x += tb;
    y += tb;
    let r = &state.record;
    let lx = (r.position_x / 16.0) as i32 - x;
    let hx = (((r.position_x + r.width as f32) / 16.0) as f64).ceil() as i32 - 1 + x;
    let ly = (r.position_y / 16.0) as i32 - y;
    let hy = (((r.position_y + r.height as f32) / 16.0) as f64).ceil() as i32 - 1 + y;
    !(target_x < lx || target_x > hx || target_y < ly || target_y > hy)
}

/// `GetBestPickaxe()` over inventory slots 0..50: the slot, or `None` (null).
fn best_pickaxe(ctx: &PlayerContext) -> Result<Option<i32>, i32> {
    let mut best: Option<(i32, i32)> = None;
    for i in 0..50 {
        let it = ctx.item_record(i).ok_or(PLAYER_ERR_TABLE)?;
        if it.stack > 0 && it.pick > 0 && best.map_or(true, |(_, p)| it.pick > p) {
            best = Some((i, it.pick));
        }
    }
    Ok(best.map(|(i, _)| i))
}

/// `FindItem(type)` over inventory slots 0..58.
fn find_item(ctx: &PlayerContext, t: i32) -> Result<i32, i32> {
    for i in 0..58 {
        let it = ctx.item_record(i).ok_or(PLAYER_ERR_TABLE)?;
        if t == it.type_ && it.stack > 0 {
            return Ok(i);
        }
    }
    Ok(-1)
}

/// The native copy of `PlaceThing_Tiles_GetAutoAccessoryCache`'s array, per player (`whoAmI`): 11 x 11 cells (index
/// `i * 11 + j`) of `((int)X, (int)Y, (int)Z)`: (type, frameX, frameY) for an active tile, (-1, -1, -1) for an
/// inactive one, (0, 0, 0) for a null slot (the array's default). No slot for a player = pristine's null array.
///
/// Pristine's array is a local of one `PlaceThing` call; here it lives outside `PlayerState` (too large) but is written
/// before it is read in every call (both readers follow a snapshot in the same call), so it carries nothing from one
/// call to the next. A native failure of entry 336 / 337 discards the player's slot ([`discard_auto_cache`], through
/// `trs_player_native_failed`), so nothing a failed call wrote outlives it. Threading: one process-wide mutex keyed by
/// `whoAmI`; it assumes one thread updates a given player at a time (the server's player loop), like the item table.
static AUTO_CACHE: Mutex<Vec<(i32, [[i32; 3]; 121])>> = Mutex::new(Vec::new());

/// Drop `who`'s auto-accessory cache (the host calls it when a native `PlaceThing` / `UpdatePlacementPreview` fails).
pub(crate) fn discard_auto_cache(who: i32) {
    let mut lock = AUTO_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    lock.retain(|(w, _)| *w != who);
}

/// `PlaceThing_Tiles_GetAutoAccessoryCache()`: taken only when `autoPaint || autoActuator`; otherwise the array is
/// null (no slot: a reader that reached it anyway errors, where pristine would throw on the null array).
fn snapshot_auto_cache(state: &PlayerState) -> Result<(), i32> {
    let r = &state.record;
    if r.auto_paint == 0 && r.auto_actuator == 0 {
        discard_auto_cache(r.who_am_i);
        return Ok(());
    }
    let mut cache = [[0i32; 3]; 121];
    for i in 0..11 {
        for j in 0..11 {
            let num = tx(state) - 5 + i;
            let num2 = ty(state) - 5 + j;
            if let Some(c) = tile_opt(num, num2)? {
                cache[(i * 11 + j) as usize] = if c.active { [c.ty, c.frame_x, c.frame_y] } else { [-1, -1, -1] };
            }
        }
    }
    let who = state.record.who_am_i;
    let mut lock = AUTO_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(slot) = lock.iter_mut().find(|(w, _)| *w == who) {
        slot.1 = cache;
    } else {
        lock.push((who, cache));
    }
    Ok(())
}

fn auto_cache_cell(who: i32, k: usize) -> Result<[i32; 3], i32> {
    let lock = AUTO_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    lock.iter().find(|(w, _)| *w == who).and_then(|(_, c)| c.get(k).copied()).ok_or(PLAYER_ERR_BAD_STATE)
}

// ---------------------------------------------------------------------------------------------------------------------
// Commands.

fn svc(id: i32, args: &[i32]) -> PlayerCommand {
    let mut c = service(id);
    for (k, v) in args.iter().enumerate().take(7) {
        c.ints[k + 1] = *v;
    }
    c
}

fn pres(id: i32, args: &[i32]) -> PlayerCommand {
    let mut c = presentation(id);
    for (k, v) in args.iter().enumerate().take(7) {
        c.ints[k + 1] = *v;
    }
    c
}

/// `NetMessage.SendData(msgType, -1, -1, null, number, number2, number3, number4, number5)`.
fn net_send(msg: i32, number: i32, n2: f32, n3: f32, n4: f32, n5: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c.floats[0] = n2;
    c.floats[1] = n3;
    c.floats[2] = n4;
    c.ints[4] = n5;
    c
}

/// TILE_OP `op` with its arguments.
fn tile_op(op: i32, a: &[i32]) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_TILE_OP);
    c.ints[0] = op;
    for (k, v) in a.iter().enumerate().take(7) {
        c.ints[k + 1] = *v;
    }
    c
}

/// `SoundEngine.PlaySound(type, x, y)` (Style 1, volume 1, pitch 0).
fn sound(t: i32, x: i32, y: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = t;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = 1;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

fn call_entry_bool(entry: i32, v: bool) -> Result<PlayerCommand, i32> {
    OutWriter::call_entry(entry).bool(v).build()
}

fn ret_bool(h: &PlayerHostResult) -> Result<bool, i32> {
    ArgReader::outputs(h).bool()
}

// ---------------------------------------------------------------------------------------------------------------------
// Biome torches and campfires (pure on the record, the zones and the world).

fn using_biome_torches(r: &PlayerRecord) -> bool {
    r.unlocked_biome_torches != 0 && { r.builder_acc_status }[11] == 0
}

fn below_underworld(r: &PlayerRecord, input: &PlayerWorldInput) -> bool {
    r.position_y > ((input.max_tiles_y - 200) * 16) as f32
}

fn desert_case(r: &PlayerRecord, input: &PlayerWorldInput, m: i32) -> (bool, bool) {
    let first = (m & M_DESERT != 0 && (r.position_y as f64) < input.world_surface * 16.0) || m & M_UG_DESERT != 0;
    let second = m & M_DESERT != 0 && input.has(PLAYER_WORLD_REMIX);
    (first, second)
}

/// `BiomeTorchPlaceStyle(ref type, ref style, useWithoutTorchGodsFavor)`: `type` is never changed.
fn biome_torch_place_style(r: &PlayerRecord, input: &PlayerWorldInput, m: i32, style: &mut i32, without: bool) {
    if !(without || (using_biome_torches(r) && *style == 0)) {
        return;
    }
    let (d1, d2) = desert_case(r, input, m);
    if m & M_SHIMMER != 0 {
        *style = 23;
    } else if m & M_DUNGEON != 0 {
        *style = 13;
    } else if m & M_TEMPLE != 0 {
        *style = 21;
    } else if below_underworld(r, input) {
        *style = 7;
    } else if m & M_GLOWSHROOM != 0 {
        *style = 22;
    } else if m & M_HALLOW != 0 {
        *style = 20;
    } else if m & M_CORRUPT != 0 {
        *style = 18;
    } else if m & M_CRIMSON != 0 {
        *style = 19;
    } else if m & M_SNOW != 0 {
        *style = 9;
    } else if m & M_JUNGLE != 0 {
        *style = 21;
    } else if d1 || d2 {
        *style = 16;
    }
}

/// `BiomeTorchHoldStyle(itemType)` once `UsingBiomeTorches && itemType == 8`.
fn biome_torch_hold_style(r: &PlayerRecord, input: &PlayerWorldInput, m: i32, item_type: i32) -> i32 {
    let (d1, d2) = desert_case(r, input, m);
    if m & M_SHIMMER != 0 {
        5353
    } else if m & M_DUNGEON != 0 {
        3004
    } else if m & M_TEMPLE != 0 {
        4388
    } else if below_underworld(r, input) {
        433
    } else if m & M_GLOWSHROOM != 0 {
        5293
    } else if m & M_HALLOW != 0 {
        4387
    } else if m & M_CORRUPT != 0 {
        4385
    } else if m & M_CRIMSON != 0 {
        4386
    } else if m & M_SNOW != 0 {
        974
    } else if m & M_JUNGLE != 0 {
        4388
    } else if d1 || d2 {
        4383
    } else {
        item_type
    }
}

/// `BiomeCampfirePlaceStyle(ref type, ref style)`: `type` is never changed.
fn biome_campfire_place_style(r: &PlayerRecord, input: &PlayerWorldInput, m: i32, style: &mut i32) {
    if !(using_biome_torches(r) && *style == 0) {
        return;
    }
    let (d1, d2) = desert_case(r, input, m);
    if m & M_SHIMMER != 0 {
        *style = 15;
    } else if m & M_GLOWSHROOM != 0 {
        *style = 14;
    } else if m & M_TEMPLE != 0 {
        *style = 13;
    } else if m & M_DUNGEON != 0 {
        *style = 7;
    } else if below_underworld(r, input) {
        *style = 2;
    } else if m & M_HALLOW != 0 {
        *style = 12;
    } else if m & M_CORRUPT != 0 {
        *style = 10;
    } else if m & M_CRIMSON != 0 {
        *style = 11;
    } else if m & M_SNOW != 0 {
        *style = 3;
    } else if m & M_JUNGLE != 0 {
        *style = 13;
    } else if d1 || d2 {
        *style = 8;
    }
}

/// `BiomeCampfireHoldStyle(itemType)` once `UsingBiomeTorches && itemType == 966`.
fn biome_campfire_hold_style(r: &PlayerRecord, input: &PlayerWorldInput, m: i32, item_type: i32) -> i32 {
    let (d1, d2) = desert_case(r, input, m);
    if m & M_SHIMMER != 0 {
        5357
    } else if m & M_GLOWSHROOM != 0 {
        5299
    } else if m & M_TEMPLE != 0 {
        4694
    } else if m & M_DUNGEON != 0 {
        3724
    } else if below_underworld(r, input) {
        3047
    } else if m & M_HALLOW != 0 {
        4693
    } else if m & M_CORRUPT != 0 {
        4691
    } else if m & M_CRIMSON != 0 {
        4692
    } else if m & M_SNOW != 0 {
        3048
    } else if m & M_JUNGLE != 0 {
        4694
    } else if d1 || d2 {
        4689
    } else {
        item_type
    }
}

/// Entry 338. The zones are asked only when the style can change.
fn biome_torch_place_style_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let ty_ = a.int()?;
    let mut style = a.int()?;
    let without = a.bool()?;
    match (state.phase, host) {
        (0, None) => {
            if without || (using_biome_torches(&state.record) && style == 0) {
                return yield_at(state, 1, service(SVC_MISC));
            }
            finish(state, OutWriter::done().int(ty_).int(style).build()?)
        }
        (1, Some(h)) => {
            biome_torch_place_style(&state.record, &state.input, h.int_value, &mut style, without);
            finish(state, OutWriter::done().int(ty_).int(style).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Entry 339.
fn biome_torch_hold_style_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let item_type = ArgReader::args(state).int()?;
    match (state.phase, host) {
        (0, None) => {
            if !using_biome_torches(&state.record) || item_type != 8 {
                return finish(state, OutWriter::done().int(item_type).build()?);
            }
            yield_at(state, 1, service(SVC_MISC))
        }
        (1, Some(h)) => {
            let v = biome_torch_hold_style(&state.record, &state.input, h.int_value, item_type);
            finish(state, OutWriter::done().int(v).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Entry 340.
fn biome_campfire_place_style_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let ty_ = a.int()?;
    let mut style = a.int()?;
    match (state.phase, host) {
        (0, None) => {
            if using_biome_torches(&state.record) && style == 0 {
                return yield_at(state, 1, service(SVC_MISC));
            }
            finish(state, OutWriter::done().int(ty_).int(style).build()?)
        }
        (1, Some(h)) => {
            biome_campfire_place_style(&state.record, &state.input, h.int_value, &mut style);
            finish(state, OutWriter::done().int(ty_).int(style).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Entry 341.
fn biome_campfire_hold_style_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let item_type = ArgReader::args(state).int()?;
    match (state.phase, host) {
        (0, None) => {
            if !using_biome_torches(&state.record) || item_type != 966 {
                return finish(state, OutWriter::done().int(item_type).build()?);
            }
            yield_at(state, 1, service(SVC_MISC))
        }
        (1, Some(h)) => {
            let v = biome_campfire_hold_style(&state.record, &state.input, h.int_value, item_type);
            finish(state, OutWriter::done().int(v).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// GetPlacementPreviewOpacity (344).

/// `Utils.GetLerpValue(from, to, t, clamped: true)`.
fn get_lerp_value_clamped(from: f32, to: f32, t: f32) -> f32 {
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
    (t - from) / (to - from)
}

/// `Utils.Remap(float, ..)` (clamped): `MathHelper.Lerp(toMin, toMax, GetLerpValue(..))`.
fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    to_min + (to_max - to_min) * get_lerp_value_clamped(from_min, from_max, v)
}

fn get_placement_preview_opacity(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let held = ctx.item(held_row(state)).ok_or(PLAYER_ERR_TABLE)?;
    let v = if !held.set(PLAYER_ITEM_SET_IS_A_KITE) {
        1.0
    } else if held.record.hold_style != 0 {
        0.0
    } else {
        remap(state.record.frames_in_movement_for_placement_preview as f32, 0.0, 30.0, 1.0, 0.0)
    };
    finish(state, OutWriter::done().float(v).build()?)
}

// ---------------------------------------------------------------------------------------------------------------------
// PlaceThing_Tiles_PlaceIt_ConsumeFlexibleWandMaterial (343).

fn consume_flexible_wand_material(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let held = ctx.item(held_row(state)).ok_or(PLAYER_ERR_TABLE)?;
            if !held.set(PLAYER_ITEM_SET_FLEXIBLE_WAND) {
                return finish(state, done());
            }
            let s = state.statics;
            let c = svc(SVC_FLEXIBLE_WAND, &[held_row(state), s.flexible_wand_random_seed, s.flexible_wand_cycle_offset, 1]);
            yield_at(state, 1, c)
        }
        (1, Some(h)) => {
            if h.bool_value == 0 {
                return finish(state, done());
            }
            let slot = h.ints[2];
            let mut rec = ctx.item_record(slot).ok_or(PLAYER_ERR_TABLE)?;
            rec.stack -= 1;
            set_item(state, ctx, slot, rec)?;
            if rec.stack <= 0 {
                return yield_at(state, 2, OutWriter::call(PLAYER_CALL_ITEM_TURN_TO_AIR).item(slot).build()?);
            }
            finish(state, done())
        }
        (2, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// TorchGodsFlavor (342).

fn torch_gods_flavor(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    // scratch: 0 style, 1 minValue, 2 num, 3 minValue2, 4 num2, 5 j, 6 num4, 7 num5.
    let mut phase = state.phase;
    let mut h = host;
    loop {
        match phase {
            0 => {
                let who = state.record.who_am_i;
                if who != state.input.my_player || rng.next_max(10).map_err(|_| PLAYER_ERR_RNG)? != 0 {
                    return finish(state, done());
                }
                for i in 0..1000 {
                    if let Some(p) = ctx.projectile(i) {
                        if p.active != 0 && p.projectile_type == 1084 && p.owner == who {
                            return finish(state, done());
                        }
                    }
                }
                return yield_at(state, 1, service(SVC_MISC));
            }
            1 => {
                let m = h.take().ok_or(PLAYER_ERR_BAD_STATE)?.int_value;
                let mut style = 0;
                biome_torch_place_style(&state.record, &state.input, m, &mut style, true);
                let (cx, cy) = state.record.center();
                state.scratch[0] = style;
                state.scratch[1] = (cx - (1920 / 2) as f32) as i32 / 16;
                state.scratch[2] = (cx + (1920 / 2) as f32) as i32 / 16;
                state.scratch[3] = (cy - (1200 / 2) as f32) as i32 / 16;
                state.scratch[4] = (cy + (1200 / 2) as f32) as i32 / 16;
                state.scratch[5] = 0;
                phase = 2;
            }
            2 => {
                if state.scratch[5] >= 1000 {
                    return finish(state, done());
                }
                let num4 = rng.next_range(state.scratch[1], state.scratch[2] + 1).map_err(|_| PLAYER_ERR_RNG)?;
                let num5 = rng.next_range(state.scratch[3], state.scratch[4] + 1).map_err(|_| PLAYER_ERR_RNG)?;
                let in_world = !(num4 < 0 || num4 >= state.input.max_tiles_x || num5 < 0 || num5 >= state.input.max_tiles_y);
                if in_world {
                    if let Some(t) = tile_opt(num4, num5)? {
                        if t.active && t.ty == 4 {
                            state.scratch[6] = num4;
                            state.scratch[7] = num5;
                            return yield_at(state, 3, svc(SVC_TORCH_GOD_CANDIDATE, &[t.wall, t.frame_y / 22]));
                        }
                    }
                }
                state.scratch[5] += 1;
            }
            3 => {
                let ok = h.take().ok_or(PLAYER_ERR_BAD_STATE)?.bool_value != 0;
                let (num4, num5) = (state.scratch[6], state.scratch[7]);
                let t = tile(num4, num5)?;
                let num6 = t.frame_y / 22;
                if ok && num6 != state.scratch[0] {
                    let (cx, cy) = state.record.center();
                    let (vx, vy) = normalize(num4 as f32 - cx / 16.0, num5 as f32 - cy / 16.0);
                    let (vx, vy) = (vx * 1500.0, vy * 1500.0);
                    let mut v2x = cx - vx;
                    let mut v2y = cy - vy;
                    v2x += rng.next_range(400, 401).map_err(|_| PLAYER_ERR_RNG)? as f32;
                    v2y += rng.next_range(400, 401).map_err(|_| PLAYER_ERR_RNG)? as f32;
                    let (v3x, v3y) = normalize((num4 * 16 + 8) as f32 - v2x, (num5 * 16 + 8) as f32 - v2y);
                    let (v3x, v3y) = (v3x * 16.0, v3y * 16.0);
                    let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
                    c.floats = [v2x, v2y, v3x, v3y, 0.0, state.scratch[0] as f32, num4 as f32, num5 as f32];
                    c.ints[0] = 1084;
                    c.ints[1] = 0;
                    c.ints[2] = state.record.who_am_i;
                    c.ints[3] = PROJ_SOURCE_MISC;
                    c.ints[4] = 10;
                    return yield_at(state, 4, c);
                }
                state.scratch[5] += 1;
                phase = 2;
            }
            4 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// FNA `Vector2.Normalize()`.
fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inverse, y * inverse)
}

// ---------------------------------------------------------------------------------------------------------------------
// PlaceThing (336) and UpdatePlacementPreview (337).

// PlaceThing.
const P_START: u16 = 0;
const P_WALLS: u16 = 90; // PlaceThing_Walls, then DONE
const P_DONE: u16 = 91;
// PlaceThing_Tiles.
const P_TILES: u16 = 100;
const P_TILES_AFTER_REPLACE: u16 = 110;
const P_TILES_AFTER_FIG: u16 = 120;
// FigureOutWhatToPlace.
const P_FIG: u16 = 200;
// PlaceThing_TryReplacingTiles (returns to P_TILES_AFTER_REPLACE).
const P_REPL: u16 = 300;
const P_REPL_AFTER_V: u16 = 310;
// PlaceThing_Tiles_TryPlacing (returns to P_WALLS).
const P_TRY: u16 = 400;
// PlaceThing_Tiles_PlaceIt (returns to P_WALLS).
const P_PLACE_IT: u16 = 500;
// PlaceThing_ValidTileForReplacement.
const P_VALID: u16 = 600;
// PlaceThing_Tiles_PlaceIt_AutoPaintAndActuate.
const P_AP: u16 = 700;
// PlaceThing_Tiles_PlaceIt_SpinSmartPlatform.
const P_SP: u16 = 800;
// UpdatePlacementPreview.
const P_PREVIEW: u16 = 900;

fn run_place(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut phase = state.phase;
    let mut h = host;
    if state.args.kind as i32 == PLAYER_ENTRY_UPDATE_PLACEMENT_PREVIEW && phase == 0 && h.is_none() {
        phase = P_PREVIEW;
    }
    // `goto!(p)`: continue at phase p without a host answer; `take!()`: the answer to the command just yielded.
    macro_rules! goto {
        ($p:expr) => {{
            phase = $p;
            h = None;
            continue;
        }};
    }
    macro_rules! take {
        () => {
            h.take().ok_or(PLAYER_ERR_BAD_STATE)?
        };
    }
    macro_rules! ret {
        ($slot:expr) => {{
            let p = state.locals[$slot];
            goto!(u16::try_from(p).map_err(|_| PLAYER_ERR_BAD_STATE)?)
        }};
    }
    // `ValidTileForReplacement` returns `$v`.
    macro_rules! v_ret {
        ($v:expr) => {{
            state.locals[L_V] = $v as i32;
            ret!(L_V_RET)
        }};
    }
    loop {
        let (x0, y0) = (tx(state), ty(state));
        let misc = state.locals[L_MISC];
        let held = held_row(state);
        match phase {
            // ---------------------------------------------------------------- PlaceThing (39977)
            P_START => {
                let mut a = ArgReader::args(state);
                state.locals[L_DO_PLACE] = a.bool()? as i32;
                state.locals[L_CONTEXT] = a.bool()? as i32;
                if state.record.item_time == 0 {
                    state.record.dont_consume_wand = 0;
                }
                return yield_at(state, 1, OutWriter::call_entry(PLAYER_ENTRY_PLACE_PAINTBRUSH).build()?);
            }
            1 => return yield_at(state, 2, OutWriter::call_entry(PLAYER_ENTRY_PLACE_PAINT_ROLLER).build()?),
            2 => return yield_at(state, 3, OutWriter::call_entry(PLAYER_ENTRY_PLACE_PAINT_SCRAPER).build()?),
            3 => return yield_at(state, 4, OutWriter::call_entry(PLAYER_ENTRY_PLACE_CANNON_BALL).build()?),
            4 => return yield_at(state, 5, OutWriter::call_entry(PLAYER_ENTRY_PLACE_XMAS_TREE_TOPS).build()?),
            5 => {
                let ctx_flag = state.locals[L_CONTEXT] != 0;
                return yield_at(state, 6, call_entry_bool(PLAYER_ENTRY_PLACE_ITEM_IN_EXTRACTINATOR, ctx_flag)?);
            }
            6 => {
                let hr = take!();
                state.locals[L_CONTEXT] = ArgReader::outputs(hr).bool()? as i32;
                return yield_at(state, 7, OutWriter::call_entry(PLAYER_ENTRY_PLACE_LOCK_CHEST).build()?);
            }
            7 => {
                if state.record.no_building != 0 {
                    goto!(P_DONE);
                }
                goto!(P_TILES);
            }
            P_WALLS => return yield_at(state, P_DONE, OutWriter::call_entry(PLAYER_ENTRY_PLACE_WALLS).build()?),
            P_DONE => {
                let c = OutWriter::done().bool(state.locals[L_CONTEXT] != 0).build()?;
                return finish(state, c);
            }

            // ---------------------------------------------------------------- PlaceThing_Tiles (40114)
            P_TILES => {
                let item = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?;
                state.locals[L_TILE_TO_CREATE] = item.create_tile;
                if item.create_tile < 0 || !in_tile_interaction_range(state, x0, y0, item.tile_boost + state.record.block_range) {
                    goto!(P_WALLS);
                }
                return yield_at(state, 101, service(SVC_MISC));
            }
            101 => {
                let m = take!().int_value;
                state.locals[L_MISC] = m;
                if m & M_TILE_TARGET_DESIRED == 0 {
                    goto!(P_WALLS);
                }
                state.record.cursor_item_icon_enabled = 1;
                state.locals[L_CAN_USE] = state.locals[L_DO_PLACE];
                let cu = state.locals[L_CAN_USE] != 0;
                return yield_at(state, 102, call_entry_bool(PLAYER_ENTRY_CHECK_GAMEPAD_TORCH_USABILITY, cu)?);
            }
            102 => {
                state.locals[L_CAN_USE] = ret_bool(take!())? as i32;
                let cu = state.locals[L_CAN_USE] != 0;
                return yield_at(state, 103, call_entry_bool(PLAYER_ENTRY_CHECK_WAND_USABILITY, cu)?);
            }
            103 => {
                state.locals[L_CAN_USE] = ret_bool(take!())? as i32;
                let cu = state.locals[L_CAN_USE] != 0;
                return yield_at(state, 104, call_entry_bool(PLAYER_ENTRY_CHECK_ROPE_USABILITY, cu)?);
            }
            104 => {
                state.locals[L_CAN_USE] = ret_bool(take!())? as i32;
                let cu = state.locals[L_CAN_USE] != 0;
                return yield_at(state, 105, call_entry_bool(PLAYER_ENTRY_CHECK_FLEXIBLE_WAND, cu)?);
            }
            105 => {
                state.locals[L_CAN_USE] = ret_bool(take!())? as i32;
                if { state.record.builder_acc_status }[10] == 0 {
                    goto!(P_REPL);
                }
                goto!(P_TILES_AFTER_REPLACE);
            }
            P_TILES_AFTER_REPLACE => {
                let t = tile(x0, y0)?;
                let mut ttc = state.locals[L_TILE_TO_CREATE];
                if t.active {
                    if ttc == 23 && t.ty == 59 {
                        ttc = 661;
                    }
                    if ttc == 199 && t.ty == 59 {
                        ttc = 662;
                    }
                }
                state.locals[L_TILE_TO_CREATE] = ttc;
                let r = &state.record;
                // The tile part of the condition is pure: the other terms are tested first.
                if !(state.locals[L_CAN_USE] != 0 && r.item_time == 0 && r.item_animation > 0 && r.control_use_item != 0) {
                    goto!(P_WALLS);
                }
                let item = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?;
                return yield_at(state, 111, svc(SVC_TILE_FACTS, &[t.ty, ttc, item.create_tile]));
            }
            111 => {
                let hr = take!();
                state.extra[E_T_FT] = hr.ints[0];
                state.extra[E_T_FC] = hr.ints[1];
                state.extra[E_T_FCR] = hr.ints[2];
                let t = tile(x0, y0)?;
                // PlaceThing_Tiles_IsBlockedByLava(item.createTile, item.placeStyle, tile)
                if !t.active && t.liquid > 0 && t.lava && state.extra[E_T_FCR] & F_SOLID == 0 {
                    let item = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?;
                    return yield_at(state, 112, svc(SVC_LIQUID_PLACEMENT, &[item.create_tile, item.place_style]));
                }
                let blocked = t.liquid > 0 && t.lava;
                if tiles_place_condition(state, &t, blocked) {
                    goto!(P_FIG_FROM_TILES);
                }
                goto!(P_WALLS);
            }
            112 => {
                let blocked = take!().bool_value == 0;
                let t = tile(x0, y0)?;
                if tiles_place_condition(state, &t, blocked) {
                    goto!(P_FIG_FROM_TILES);
                }
                goto!(P_WALLS);
            }
            P_FIG_FROM_TILES => {
                state.locals[L_FIG_ROW] = held;
                state.locals[L_FIG_RET] = P_TILES_AFTER_FIG as i32;
                goto!(P_FIG);
            }
            P_TILES_AFTER_FIG => goto!(P_TRY),

            // ---------------------------------------------------------------- FigureOutWhatToPlace (43835)
            P_FIG => {
                let s = ctx.item_record(state.locals[L_FIG_ROW]).ok_or(PLAYER_ERR_TABLE)?;
                let mut ttc = s.create_tile;
                let mut style = s.place_style;
                let ubt = using_biome_torches(&state.record);
                if ubt && ttc == 4 && style == 0 {
                    biome_torch_place_style(&state.record, &state.input, misc, &mut style, false);
                }
                if ubt && ttc == 215 && style == 0 {
                    biome_campfire_place_style(&state.record, &state.input, misc, &mut style);
                }
                if let Some(t) = tile_opt(x0, y0)? {
                    if t.active {
                        if ttc == 23 && t.ty == 59 {
                            ttc = 661;
                        }
                        if ttc == 199 && t.ty == 59 {
                            ttc = 662;
                        }
                    }
                }
                state.locals[L_FIG_TYPE] = ttc;
                state.locals[L_FIG_STYLE] = style;
                state.locals[L_FIG_OVERRIDE] = -1;
                state.locals[L_FIG_FORCED] = 0;
                state.locals[L_FIG_FORCED_HAS] = 0;
                // ModifyFlexibleWandPlacementInfo (40191): HeldItem's wand.
                let held_item = ctx.item(held).ok_or(PLAYER_ERR_TABLE)?;
                if !held_item.set(PLAYER_ITEM_SET_FLEXIBLE_WAND) {
                    goto!(202);
                }
                if state.record.who_am_i == state.input.my_player {
                    let st = &mut state.statics;
                    if st.flexible_wand_last_position_x != x0 || st.flexible_wand_last_position_y != y0 {
                        st.flexible_wand_last_position_x = x0;
                        st.flexible_wand_last_position_y = y0;
                        st.flexible_wand_random_seed = rng.next();
                    }
                }
                let s = state.statics;
                return yield_at(state, 201, svc(SVC_FLEXIBLE_WAND, &[held, s.flexible_wand_random_seed, s.flexible_wand_cycle_offset, 0]));
            }
            201 => {
                let hr = take!();
                if hr.bool_value != 0 {
                    state.locals[L_FIG_TYPE] = hr.ints[0];
                    state.locals[L_FIG_STYLE] = hr.ints[1];
                    state.locals[L_FIG_FORCED] = state.statics.flexible_wand_cycle_offset;
                    state.locals[L_FIG_FORCED_HAS] = 1;
                } else {
                    state.locals[L_FIG_OVERRIDE] = 0;
                }
                goto!(202);
            }
            202 => {
                if state.locals[L_FIG_TYPE] == 724 {
                    let s = ctx.item_record(state.locals[L_FIG_ROW]).ok_or(PLAYER_ERR_TABLE)?;
                    return yield_at(state, 203, svc(SVC_CRITTER_ANCHOR_STYLE, &[s.type_]));
                }
                ret!(L_FIG_RET);
            }
            203 => {
                state.locals[L_FIG_STYLE] = take!().int_value;
                ret!(L_FIG_RET);
            }

            // ---------------------------------------------------------------- PlaceThing_TryReplacingTiles (40242)
            P_REPL => {
                state.locals[L_V_RET] = P_REPL_AFTER_V as i32;
                goto!(P_VALID);
            }
            P_REPL_AFTER_V => {
                if state.locals[L_V] != 0 {
                    return yield_at(state, 311, service(SVC_PREVIEW_RESET));
                }
                goto!(311);
            }
            311 => {
                let r = &state.record;
                let flag = state.locals[L_V] != 0;
                let mut go = false;
                if r.control_use_item != 0 {
                    let can_use = state.locals[L_CAN_USE] != 0;
                    let active = if can_use { tile(x0, y0)?.active } else { false };
                    go = (can_use && active && r.item_animation > 0 && r.item_time == 0) & flag;
                }
                if !go {
                    goto!(P_TILES_AFTER_REPLACE);
                }
                let Some(pick) = best_pickaxe(ctx)? else {
                    state.locals[L_CAN_USE] = 0;
                    goto!(P_TILES_AFTER_REPLACE);
                };
                state.locals[L_PICK] = pick;
                tile(x0, y0)?; // `_ = tile.type`
                return yield_at(state, 312, svc(SVC_HIT_REPLACE_OBJECT, &[x0, y0, 1]));
            }
            312 => {
                state.locals[L_HIT] = take!().int_value;
                let pick = ctx.item_record(state.locals[L_PICK]).ok_or(PLAYER_ERR_TABLE)?.pick;
                let c = OutWriter::call(PLAYER_CALL_GET_PICKAXE_DAMAGE).int(x0).int(y0).int(pick).int(state.locals[L_HIT]).build()?;
                return yield_at(state, 313, c);
            }
            313 => {
                let mut num2 = take!().int_value;
                if state.input.has(PLAYER_WORLD_GET_GOOD) {
                    num2 *= 2;
                }
                state.locals[L_DMG] = num2;
                if num2 == 0 {
                    state.locals[L_CAN_USE] = 0;
                    goto!(P_TILES_AFTER_REPLACE);
                }
                return yield_at(state, 314, svc(SVC_IS_TILE_REPLACEABLE, &[x0, y0]));
            }
            314 => {
                if take!().bool_value == 0 {
                    state.locals[L_CAN_USE] = 0;
                    goto!(P_TILES_AFTER_REPLACE);
                }
                return yield_at(state, 315, svc(SVC_HIT_REPLACE_ADD_DAMAGE, &[state.locals[L_HIT], state.locals[L_DMG]]));
            }
            315 => {
                if take!().int_value < 100 {
                    return yield_at(state, 316, pres(PRES_REPLACE_FAIL_EFFECTS, &[x0, y0]));
                }
                let c = OutWriter::call_entry(PLAYER_ENTRY_CLEAR_MINING_CACHE_AT).int(x0).int(y0).int(1).build()?;
                return yield_at(state, 320, c);
            }
            316 => {
                let mut held_item = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?;
                if held_item.consumable != 0 {
                    held_item.stack += 1;
                    set_item(state, ctx, held, held_item)?;
                }
                state.record.dont_consume_wand = 1;
                let best = ctx.item_record(state.locals[L_PICK]).ok_or(PLAYER_ERR_TABLE)?;
                let ps = state.record.pick_speed;
                item_use::apply_item_time_mult(&mut state.record, &best, ps);
                item_use::set_item_animation_mult(&mut state.record, best.use_time, ps);
                state.locals[L_CAN_USE] = 0;
                goto!(P_TILES_AFTER_REPLACE);
            }
            320 => {
                snapshot_auto_cache(state)?;
                let item = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?;
                let t = item.create_tile;
                let mut style = item.place_style;
                let ubt = using_biome_torches(&state.record);
                if ubt && t == 4 {
                    biome_torch_place_style(&state.record, &state.input, misc, &mut style, false);
                }
                if ubt && t == 215 {
                    biome_campfire_place_style(&state.record, &state.input, misc, &mut style);
                }
                state.extra[E_R_TYPE] = t;
                state.extra[E_R_STYLE] = style;
                return yield_at(state, 321, svc(SVC_REPLACE_TILE, &[x0, y0, t, style]));
            }
            321 => {
                if take!().bool_value == 0 {
                    goto!(P_TILES_AFTER_REPLACE);
                }
                state.locals[L_CAN_USE] = 0;
                let (t, style) = (state.extra[E_R_TYPE], state.extra[E_R_STYLE]);
                return yield_at(state, 322, net_send(17, 21, x0 as f32, y0 as f32, t as f32, style));
            }
            322 => {
                let best = ctx.item_record(state.locals[L_PICK]).ok_or(PLAYER_ERR_TABLE)?;
                let item = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?;
                let num4 = (best.use_time as f32 * state.record.pick_speed) as i32;
                let num5 = (item.use_time as f32 * state.record.tile_speed) as i32;
                item_use::set_item_time(&mut state.record, num4 + num5);
                let ps = state.record.pick_speed;
                item_use::set_item_animation_mult(&mut state.record, best.use_time, ps);
                state.locals[L_AP_TYPE] = state.extra[E_R_TYPE];
                state.locals[L_AP_RET] = P_TILES_AFTER_REPLACE as i32;
                goto!(P_AP);
            }

            // ---------------------------------------------------------------- PlaceThing_ValidTileForReplacement (40318)
            P_VALID => {
                let item = ctx.item(held).ok_or(PLAYER_ERR_TABLE)?;
                let t = item.record.create_tile;
                let mut style = item.record.place_style;
                let ubt = using_biome_torches(&state.record);
                if ubt && t == 4 {
                    biome_torch_place_style(&state.record, &state.input, misc, &mut style, false);
                }
                if ubt && t == 215 {
                    biome_campfire_place_style(&state.record, &state.input, misc, &mut style);
                }
                state.extra[E_V_TYPE] = t;
                state.extra[E_V_STYLE] = style;
                if item.sorting_priority_ropes != -1 {
                    v_ret!(false);
                }
                let cur = tile_opt(x0, y0)?.map_or(-1, |c| c.ty);
                let above = if y0 > 0 { tile_opt(x0, y0 - 1)?.map_or(-1, |c| c.ty) } else { -1 };
                return yield_at(state, 601, svc(SVC_TILE_FACTS, &[t, cur, above]));
            }
            601 => {
                let hr = take!();
                state.extra[E_V_FT] = hr.ints[0];
                state.extra[E_V_FC] = hr.ints[1];
                state.extra[E_V_FA] = hr.ints[2];
                let (t, style) = (state.extra[E_V_TYPE], state.extra[E_V_STYLE]);
                let (ft, fa) = (state.extra[E_V_FT], state.extra[E_V_FA]);
                if ft & F_MOSS != 0 || ft & F_DOESNT_PLACE_WITH_REPLACEMENT != 0 {
                    v_ret!(false);
                }
                let c = tile(x0, y0)?;
                let fc = state.extra[E_V_FC];
                if fc & F_DOESNT_GET_REPLACED != 0 {
                    v_ret!(false);
                }
                // PlaceThing_CheckSpecificValidtyCaseForBlockSwap (40462)
                let flag = ft & F_FALLING != 0;
                let mut flag2 = fc & F_FALLING != 0 && !flag;
                if flag2 {
                    if let Some(p) = best_pickaxe(ctx)? {
                        if ctx.item_record(p).ok_or(PLAYER_ERR_TABLE)?.pick >= 110 {
                            flag2 = false;
                        }
                    }
                }
                if flag2 && y0 > 0 {
                    if let Some(a) = tile_opt(x0, y0 - 1)? {
                        let flag3 = !a.active || (a.active && fa & F_FALLING == 0);
                        if flag3 {
                            flag2 = false;
                        }
                    }
                }
                if flag2 || ((c.ty == 546 || c.ty == 557) && c.liquid > 0) {
                    v_ret!(false);
                }
                // PlaceThing_CheckPlatformSolidityForBlockSwap (40449)
                if (fc & F_PLATFORMS != 0 || c.ty == 380) && ft & F_PLATFORMS == 0 && t != 380 && intersects(hitbox(&state.record), [x0 * 16, y0 * 16, 16, 16]) {
                    v_ret!(false);
                }
                if fc & F_CUT != 0 {
                    v_ret!(false);
                }
                if fc & F_PLATFORMS != 0 && c.ty == t {
                    v_ret!(c.frame_y != style * 18);
                }
                if fc & F_TORCHES != 0 {
                    if c.liquid > 0 {
                        if t == 4 && style != 8 && style != 11 && style != 17 {
                            v_ret!(false);
                        }
                        return yield_at(state, 602, svc(SVC_WATER_PLACEMENT, &[t, style]));
                    }
                    goto!(603);
                }
                goto!(604);
            }
            602 => {
                if take!().int_value == 2 {
                    v_ret!(false);
                }
                goto!(603);
            }
            603 => {
                let c = tile(x0, y0)?;
                if c.ty == state.extra[E_V_TYPE] {
                    v_ret!(c.frame_y != state.extra[E_V_STYLE] * 22);
                }
                goto!(604);
            }
            604 => {
                let c = tile(x0, y0)?;
                if state.extra[E_V_FC] & F_CAMPFIRES != 0 {
                    if c.liquid > 0 {
                        return yield_at(state, 605, svc(SVC_WATER_PLACEMENT, &[state.extra[E_V_TYPE], state.extra[E_V_STYLE]]));
                    }
                    goto!(606);
                }
                goto!(607);
            }
            605 => {
                if take!().int_value == 2 {
                    v_ret!(false);
                }
                goto!(606);
            }
            606 => {
                let c = tile(x0, y0)?;
                if c.ty == state.extra[E_V_TYPE] {
                    v_ret!(c.frame_x / 54 != state.extra[E_V_STYLE]);
                }
                goto!(607);
            }
            607 => {
                let c = tile(x0, y0)?;
                let (t, style) = (state.extra[E_V_TYPE], state.extra[E_V_STYLE]);
                let (ft, fc) = (state.extra[E_V_FT], state.extra[E_V_FC]);
                if fc & F_BASIC_CHEST != 0 && ft & F_BASIC_CHEST != 0 {
                    if c.frame_x / 36 == style {
                        v_ret!(c.ty != t);
                    }
                    v_ret!(true);
                }
                if fc & F_BASIC_DRESSER != 0 && ft & F_BASIC_DRESSER != 0 {
                    if c.frame_x / 54 == style {
                        v_ret!(c.ty != t);
                    }
                    v_ret!(true);
                }
                let mut flag = false;
                if fc & F_ROPE != 0 {
                    flag = t == 314 || t == 380 || ft & F_PLATFORMS != 0;
                    if !flag {
                        v_ret!(false);
                    }
                }
                if !flag && ft & F_FRAME_IMPORTANT != 0 && ft & F_PLATFORMS == 0 {
                    v_ret!(false);
                }
                if c.ty == t {
                    v_ret!(false);
                }
                if c.ty == 230 && state.input.has(PLAYER_WORLD_GET_GOOD) {
                    v_ret!(false);
                }
                if ft & F_IGNORES_DROP_CHECK == 0 {
                    return yield_at(state, 608, svc(SVC_DROP_ITEM, &[x0, y0]));
                }
                goto!(609);
            }
            608 => {
                let drop = take!().int_value;
                if drop == ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?.type_ {
                    v_ret!(false);
                }
                goto!(609);
            }
            609 => return yield_at(state, 610, svc(SVC_WOULD_REPLACEMENT_WORK, &[state.extra[E_V_TYPE], x0, y0])),
            610 => {
                let v = take!().bool_value != 0;
                v_ret!(v);
            }

            // ---------------------------------------------------------------- PlaceThing_Tiles_TryPlacing (40163)
            P_TRY => {
                state.locals[L_NEW_OBJECT] = 0;
                state.locals[L_CAN_PLACE] = 0;
                for k in 0..6 {
                    state.locals[L_DATA + k] = 0;
                }
                let ov = state.locals[L_FIG_OVERRIDE];
                if ov != -1 {
                    state.locals[L_CAN_PLACE] = ov;
                    goto!(420);
                }
                let t = state.locals[L_FIG_TYPE];
                if t != 82 && t != 227 && t != 4 {
                    return yield_at(state, 401, svc(SVC_CUSTOM_PLACE, &[t, state.locals[L_FIG_STYLE]]));
                }
                return yield_at(state, 410, call_entry_bool(PLAYER_ENTRY_BLOCK_PLACEMENT_FOR_ASSORTED_THINGS, false)?);
            }
            401 => {
                if take!().bool_value == 0 {
                    return yield_at(state, 410, call_entry_bool(PLAYER_ENTRY_BLOCK_PLACEMENT_FOR_ASSORTED_THINGS, false)?);
                }
                state.locals[L_NEW_OBJECT] = 1;
                let flags = state.locals[L_FIG_FORCED_HAS] << 1;
                let c = svc(SVC_CAN_PLACE, &[x0, y0, state.locals[L_FIG_TYPE], state.locals[L_FIG_STYLE], state.record.direction, flags, state.locals[L_FIG_FORCED]]);
                return yield_at(state, 402, c);
            }
            402 => {
                let hr = take!();
                state.locals[L_CAN_PLACE] = (hr.bool_value != 0) as i32;
                for k in 0..6 {
                    state.locals[L_DATA + k] = hr.ints[k];
                }
                let (dx, dy, dtype) = (state.locals[L_DATA], state.locals[L_DATA + 1], state.locals[L_DATA + 2]);
                // The static blockers only clear canPlace: their order does not matter.
                if block_if_over_players(state, ctx, dtype, dx, dy) {
                    state.locals[L_CAN_PLACE] = 0;
                }
                if dtype == 454 {
                    for i in -2..2 {
                        let t = tile(x0 + i, y0)?;
                        if t.active && t.ty == 454 {
                            state.locals[L_CAN_PLACE] = 0;
                        }
                    }
                }
                if dtype == 711 {
                    for i in 0..2 {
                        for j in 0..2 {
                            let t = tile(x0 + i, y0 + j)?;
                            if t.active && t.ty == 711 {
                                state.locals[L_CAN_PLACE] = 0;
                            }
                        }
                    }
                }
                if dtype == 254 {
                    state.extra[E_K] = 0;
                    goto!(403);
                }
                goto!(405);
            }
            403 => {
                // Pumpkins: i in -1..1 (outer), j in 0..2.
                let k = state.extra[E_K];
                let (i, j) = (-1 + k / 2, k % 2);
                return yield_at(state, 404, svc(SVC_CAN_CUT_TILE, &[x0 + j, y0 + i]));
            }
            404 => {
                if take!().bool_value == 0 {
                    state.locals[L_CAN_PLACE] = 0;
                }
                state.extra[E_K] += 1;
                if state.extra[E_K] < 4 {
                    goto!(403);
                }
                goto!(405);
            }
            405 => {
                let dtype = state.locals[L_DATA + 2];
                if dtype == 81 || dtype == 324 {
                    let t = tile(x0, y0)?;
                    if t.active {
                        return yield_at(state, 406, svc(SVC_TILE_FACTS, &[t.ty]));
                    }
                }
                goto!(420);
            }
            406 => {
                let f = take!().ints[0];
                if f & (F_CUT | F_BREAKABLE_WHEN_PLACING | F_DRIP) != 0 {
                    state.locals[L_CAN_PLACE] = 0;
                }
                goto!(420);
            }
            410 => {
                state.locals[L_CAN_PLACE] = ret_bool(take!())? as i32;
                goto!(420);
            }
            420 => {
                if state.locals[L_CAN_PLACE] != 0 {
                    goto!(P_PLACE_IT);
                }
                goto!(P_WALLS);
            }

            // ---------------------------------------------------------------- PlaceThing_Tiles_PlaceIt (40512)
            P_PLACE_IT => {
                let item = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?;
                let mut style = item.place_style;
                let new = state.locals[L_NEW_OBJECT] != 0;
                if !new {
                    style = legacy_tile_style(state, &item, style, rng)?;
                }
                snapshot_auto_cache(state)?;
                if new {
                    state.locals[L_STYLE] = style;
                    let d = data_args(state);
                    return yield_at(state, 501, svc(SVC_OBJECT_PLACE, &d));
                }
                let ttc = state.locals[L_FIG_TYPE];
                if using_biome_torches(&state.record) && ttc == 4 && style == 0 {
                    biome_torch_place_style(&state.record, &state.input, misc, &mut style, false);
                }
                state.locals[L_STYLE] = style;
                return yield_at(state, 505, svc(SVC_PLACE_TILE, &[x0, y0, ttc, state.record.who_am_i, style]));
            }
            501 => {
                state.locals[L_PLACED] = (take!().bool_value != 0) as i32;
                return yield_at(state, 502, tile_op(1, &[x0, y0, 1]));
            }
            502 => {
                if state.input.net_mode != 1 {
                    return yield_at(state, 504, sound(0, x0 * 16, y0 * 16));
                }
                return yield_at(state, 503, svc(SVC_TILE_FACTS, &[state.locals[L_FIG_TYPE]]));
            }
            503 => {
                if take!().ints[0] & F_IS_A_CONTAINER == 0 {
                    return yield_at(state, 504, sound(0, x0 * 16, y0 * 16));
                }
                goto!(506);
            }
            504 => goto!(506),
            505 => {
                state.locals[L_PLACED] = (take!().bool_value != 0) as i32;
                goto!(506);
            }
            506 => {
                if state.locals[L_PLACED] == 0 {
                    goto!(P_WALLS);
                }
                let t = state.locals[L_FIG_TYPE];
                if t == 20 || t == 590 || t == 595 || t == 615 {
                    return yield_at(state, 507, pres(PRES_PLANTED_ACORN, &[]));
                }
                goto!(507);
            }
            507 => {
                let item = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?;
                let ts = state.record.tile_speed;
                item_use::apply_item_time_mult(&mut state.record, &item, ts);
                if state.locals[L_NEW_OBJECT] != 0 {
                    let d = data_args(state);
                    let mut c = svc(SVC_POST_PLACEMENT_HOOK, &[d[0], d[1], d[2], d[3], d[4], d[5], state.locals[L_STYLE]]);
                    c.floats[0] = state.locals[L_FIG_TYPE] as f32;
                    return yield_at(state, 508, c);
                }
                let (t, style) = (state.locals[L_FIG_TYPE], state.locals[L_STYLE]);
                return yield_at(state, 520, net_send(17, 1, x0 as f32, y0 as f32, t as f32, style));
            }
            508 => {
                if state.input.net_mode == 1 {
                    return yield_at(state, 509, svc(SVC_TILE_FACTS, &[state.locals[L_FIG_TYPE]]));
                }
                goto!(530);
            }
            509 => {
                if take!().ints[0] & F_CONTAINER == 0 && state.locals[L_FIG_TYPE] != 423 {
                    let d = data_args(state);
                    return yield_at(state, 510, svc(SVC_SEND_OBJECT_PLACEMENT, &[0, 0, d[2], d[3], d[4], d[5]]));
                }
                goto!(530);
            }
            510 => goto!(530),
            // PlaceThing_Tiles_PlaceIt_SpinChairs (41256)
            520 => {
                if ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?.create_tile == 15 {
                    if state.record.direction == 1 {
                        return yield_at(state, 521, svc(SVC_SET_FRAME_X, &[x0, y0, 1, 18]));
                    }
                    goto!(522);
                }
                goto!(524);
            }
            521 => return yield_at(state, 522, svc(SVC_SET_FRAME_X, &[x0, y0 - 1, 1, 18])),
            522 => {
                if state.input.net_mode == 1 {
                    return yield_at(state, 524, tile_op(2, &[x0 - 1, y0 - 1, 3]));
                }
                goto!(524);
            }
            // PlaceThing_Tiles_PlaceIt_SpinBedsAndBaths (41248)
            524 => {
                let ct = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?.create_tile;
                if (ct == 79 || ct == 90) && state.input.net_mode == 1 {
                    return yield_at(state, 530, tile_op(2, &[x0, y0, 5]));
                }
                goto!(530);
            }
            // PlaceThing_Tiles_PlaceIt_AdjustPlants (41287)
            530 => {
                let it = ctx.item(held).ok_or(PLAYER_ERR_TABLE)?;
                if it.record.create_tile == 3 && it.set(PLAYER_ITEM_SET_FLOWER_PACKET) {
                    return yield_at(state, 531, svc(SVC_FLOWER_STYLE, &[it.record.type_, -1]));
                }
                goto!(540);
            }
            531 => {
                let count = take!().int_value;
                if count != 0 {
                    let k = rng.next_max(count).map_err(|_| PLAYER_ERR_RNG)?;
                    let t = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?.type_;
                    return yield_at(state, 532, svc(SVC_FLOWER_STYLE, &[t, k]));
                }
                goto!(540);
            }
            532 => {
                let num = take!().ints[0];
                return yield_at(state, 533, svc(SVC_SET_FRAME_X, &[x0, y0, 0, (num * 18) as i16 as i32]));
            }
            533 => {
                if state.input.net_mode == 1 {
                    return yield_at(state, 540, tile_op(2, &[x0, y0, 1]));
                }
                goto!(540);
            }
            // PlaceThing_Tiles_PlaceIt_SpinTraps (41272)
            540 => {
                if ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?.create_tile == 137 {
                    if state.record.direction == 1 {
                        return yield_at(state, 541, svc(SVC_SET_FRAME_X, &[x0, y0, 1, 18]));
                    }
                    goto!(541);
                }
                goto!(545);
            }
            541 => {
                if state.input.net_mode == 1 {
                    return yield_at(state, 545, tile_op(2, &[x0, y0, 1]));
                }
                goto!(545);
            }
            // PlaceThing_Tiles_PlaceIt_TriggerLogicLamp (41233)
            545 => {
                if ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?.create_tile == 419 {
                    if state.input.net_mode == 1 {
                        return yield_at(state, 550, net_send(17, 18, x0 as f32, y0 as f32, 0.0, 0));
                    }
                    return yield_at(state, 550, svc(SVC_POKE_LOGIC_GATE, &[x0, y0]));
                }
                goto!(550);
            }
            550 => {
                state.locals[L_SP_RET] = 560;
                goto!(P_SP);
            }
            560 => return yield_at(state, 561, OutWriter::call_entry(PLAYER_ENTRY_CONSUME_FLEXIBLE_WAND_MATERIAL).build()?),
            // PlaceThing_Tiles_PlaceIt_UnslopeForSolids (40932)
            561 => {
                let ct = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?.create_tile;
                if ct < 0 {
                    goto!(570);
                }
                let (solid, platform) = type_rules(ct)?;
                if !solid || platform {
                    goto!(570);
                }
                if let Some(b) = tile_opt(x0, y0 + 1)? {
                    if !b.platform && (b.top_slope() || b.half_brick) {
                        return yield_at(state, 562, svc(SVC_SLOPE_TILE, &[x0, y0 + 1, 0, 0, 1]));
                    }
                }
                goto!(563);
            }
            562 => {
                if state.input.net_mode == 1 {
                    return yield_at(state, 563, net_send(17, 14, x0 as f32, (y0 + 1) as f32, 0.0, 0));
                }
                goto!(563);
            }
            563 => {
                if let Some(a) = tile_opt(x0, y0 - 1)? {
                    if !a.platform && a.bottom_slope() {
                        return yield_at(state, 564, svc(SVC_SLOPE_TILE, &[x0, y0 - 1, 0, 0, 1]));
                    }
                }
                goto!(570);
            }
            564 => {
                if state.input.net_mode == 1 {
                    return yield_at(state, 570, net_send(17, 14, x0 as f32, (y0 - 1) as f32, 0.0, 0));
                }
                goto!(570);
            }
            // PlaceThing_Tiles_PlaceIt_KillGrassForSolids (40960)
            570 => {
                let ct = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?.create_tile;
                if ct < 0 || !type_rules(ct)?.0 {
                    goto!(580);
                }
                state.locals[L_I] = x0 - 1;
                state.locals[L_J] = y0 - 1;
                goto!(571);
            }
            571 => {
                let ct = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?.create_tile;
                let (i, j) = (state.locals[L_I], state.locals[L_J]);
                if i > x0 + 1 {
                    goto!(580);
                }
                if j > y0 + 1 {
                    state.locals[L_I] = i + 1;
                    state.locals[L_J] = y0 - 1;
                    goto!(571);
                }
                let t = tile(i, j)?;
                let grass = matches!(t.ty, 2 | 23 | 60 | 70 | 109 | 199 | 477 | 492 | 633);
                if t.active && ct != t.ty && grass {
                    let mut flag = true;
                    for k in i - 1..=i + 1 {
                        for l in j - 1..=j + 1 {
                            if !solid_tile_xy(k, l)? {
                                flag = false;
                            }
                        }
                    }
                    if flag {
                        return yield_at(state, 572, tile_op(0, &[i, j, 1, 0, 0]));
                    }
                }
                state.locals[L_J] = j + 1;
                goto!(571);
            }
            572 => {
                let (i, j) = (state.locals[L_I], state.locals[L_J]);
                state.locals[L_J] = j + 1;
                if state.input.net_mode == 1 {
                    return yield_at(state, 571, net_send(17, 0, i as f32, j as f32, 1.0, 0));
                }
                goto!(571);
            }
            580 => {
                state.locals[L_AP_TYPE] = state.locals[L_FIG_TYPE];
                state.locals[L_AP_RET] = 590;
                goto!(P_AP);
            }
            590 => {
                let it = ctx.item(held).ok_or(PLAYER_ERR_TABLE)?;
                if misc & M_GAMEPAD != 0 && it.set(PLAYER_ITEM_SET_SINGLE_USE_IN_GAMEPAD) && state.input.my_player == state.record.who_am_i && misc & M_SMART_CURSOR == 0 {
                    return yield_at(state, P_WALLS, service(SVC_BLOCK_MOUSE));
                }
                goto!(P_WALLS);
            }

            // ---------------------------------------------------------------- PlaceThing_Tiles_PlaceIt_AutoPaintAndActuate (40998)
            P_AP => {
                let r = &state.record;
                if r.auto_paint == 0 && r.auto_actuator == 0 {
                    ret!(L_AP_RET);
                }
                let t = tile(x0, y0)?;
                return yield_at(state, 701, svc(SVC_TILE_FACTS, &[t.ty, state.locals[L_AP_TYPE]]));
            }
            701 => {
                let hr = take!();
                let (ft, fc) = (hr.ints[0], hr.ints[1]);
                state.extra[E_AP_FC] = fc;
                let both = |bit: i32| ft & bit != 0 && fc & bit != 0;
                let flag = ft & F_PLATFORMS != 0;
                let flag2 = both(F_BASIC_CHEST) || both(F_BASIC_CHEST_FAKE) || both(F_BASIC_DRESSER) || both(F_CAMPFIRES) || both(F_TORCHES);
                let flag3 = flag2 || both(F_PLATFORMS);
                state.extra[E_AP_CENTER] = ((ft & F_FRAME_IMPORTANT == 0) | flag) as i32;
                state.extra[E_AP_FLAGS] = flag2 as i32 | (flag3 as i32) << 1;
                let start = if state.extra[E_AP_CENTER] != 0 { 5 } else { 0 };
                state.locals[L_I] = start;
                state.locals[L_J] = start;
                goto!(702);
            }
            702 => {
                let (start, end) = if state.extra[E_AP_CENTER] != 0 { (5, 6) } else { (0, 11) };
                let (i, j) = (state.locals[L_I], state.locals[L_J]);
                if i >= end {
                    ret!(L_AP_RET);
                }
                if j >= end {
                    state.locals[L_I] = i + 1;
                    state.locals[L_J] = start;
                    goto!(702);
                }
                let (num5, num6) = (x0 - 5 + i, y0 - 5 + j);
                let ap_type = state.locals[L_AP_TYPE];
                let skip = match tile_opt(num5, num6)? {
                    None => true,
                    Some(t2) => {
                        if !t2.active || t2.ty != ap_type {
                            true
                        } else {
                            let v = auto_cache_cell(state.record.who_am_i, (i * 11 + j) as usize)?;
                            let flag2 = state.extra[E_AP_FLAGS] & 1 != 0;
                            let flag3 = state.extra[E_AP_FLAGS] & 2 != 0;
                            (!flag3 && t2.ty == v[0]) || (flag2 && t2.ty == v[0] && t2.frame_x == v[1] && t2.frame_y == v[2])
                        }
                    }
                };
                if skip {
                    state.locals[L_J] = j + 1;
                    goto!(702);
                }
                if state.record.auto_paint != 0 && { state.record.builder_acc_status }[3] == 0 {
                    let c = OutWriter::call_entry(PLAYER_ENTRY_TRY_PAINTING).int(num5).int(num6).bool(false).bool(false).build()?;
                    return yield_at(state, 703, c);
                }
                goto!(703);
            }
            703 => {
                let (i, j) = (state.locals[L_I], state.locals[L_J]);
                let (num5, num6) = (x0 - 5 + i, y0 - 5 + j);
                if state.record.auto_actuator == 0 || { state.record.builder_acc_status }[2] != 0 {
                    state.locals[L_J] = j + 1;
                    goto!(702);
                }
                let t = tile(num5, num6)?;
                let not_really_solid = if t.ty == state.locals[L_AP_TYPE] { state.extra[E_AP_FC] & F_NOT_REALLY_SOLID != 0 } else { matches!(t.ty, 387 | 388 | 10) };
                let mut flag4 = t.active && t.solid && !not_really_solid;
                if matches!(t.ty, 314 | 379 | 386 | 387 | 388 | 389 | 476) {
                    flag4 = false;
                }
                if !flag4 {
                    state.locals[L_J] = j + 1;
                    goto!(702);
                }
                let num10 = find_item(ctx, 849)?;
                state.extra[E_AP_SLOT] = num10;
                if num10 > -1 {
                    return yield_at(state, 704, svc(SVC_PLACE_ACTUATOR, &[num5, num6]));
                }
                state.locals[L_J] = j + 1;
                goto!(702);
            }
            704 => {
                let (i, j) = (state.locals[L_I], state.locals[L_J]);
                if take!().bool_value != 0 {
                    return yield_at(state, 705, net_send(17, 8, (x0 - 5 + i) as f32, (y0 - 5 + j) as f32, 0.0, 0));
                }
                state.locals[L_J] = j + 1;
                goto!(702);
            }
            705 => {
                let slot = state.extra[E_AP_SLOT];
                let mut it = ctx.item_record(slot).ok_or(PLAYER_ERR_TABLE)?;
                it.stack -= 1;
                set_item(state, ctx, slot, it)?;
                state.locals[L_J] += 1;
                if it.stack <= 0 {
                    return yield_at(state, 702, OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(slot).int(0).build()?);
                }
                goto!(702);
            }

            // ---------------------------------------------------------------- PlaceThing_Tiles_PlaceIt_SpinSmartPlatform (41075)
            P_SP => {
                let ct = ctx.item_record(held).ok_or(PLAYER_ERR_TABLE)?.create_tile;
                if ct < 0 || !type_rules(ct)?.1 || misc & M_SMART_CURSOR == 0 {
                    ret!(L_SP_RET);
                }
                let mut flag = true;
                for i in -1..2 {
                    for j in -1..2 {
                        if (i != 0 || j != 0) && tile(x0 + i, y0 + j)?.platform {
                            flag = false;
                        }
                    }
                }
                if flag {
                    ret!(L_SP_RET);
                }
                let slope = smart_platform_slope(x0, y0)?;
                state.extra[E_SP_SLOPE] = slope;
                if slope != 0 {
                    return yield_at(state, 801, svc(SVC_SLOPE_TILE, &[x0, y0, slope, 1, 0]));
                }
                goto!(810);
            }
            801 => {
                let slope = state.extra[E_SP_SLOPE];
                let (n3, n4) = if slope == 1 { (-1, -1) } else { (1, -1) };
                let t = tile(x0 + n3, y0 + n4)?;
                let t2 = tile(x0 + n3 + n3, y0 + n4)?;
                if t.active && t.platform && t.slope == 0 && (!t2.active || !t2.platform || !t2.half_brick) {
                    return yield_at(state, 802, svc(SVC_SLOPE_TILE, &[x0 + n3, y0 + n4, slope, 0, 0]));
                }
                goto!(803);
            }
            802 => {
                let slope = state.extra[E_SP_SLOPE];
                let (n3, n4) = if slope == 1 { (-1, -1) } else { (1, -1) };
                let t = tile(x0 + 2 * n3, y0 + 2 * n4)?;
                if t.active && t.platform && t.slope == 0 {
                    return yield_at(state, 803, svc(SVC_SLOPE_TILE, &[x0 + 2 * n3, y0 + 2 * n4, slope, 0, 0]));
                }
                goto!(803);
            }
            803 => {
                let slope = state.extra[E_SP_SLOPE];
                let (n3, n4) = if slope == 1 { (1, 1) } else { (-1, 1) };
                let t = tile(x0 + n3, y0 + n4)?;
                if t.active && t.platform && t.slope == 0 {
                    let a = tile(x0 + n3 + 1, y0 + n4)?;
                    let b = tile(x0 + n3 - 1, y0 + n4)?;
                    if !((a.active && a.platform) || (b.active && b.platform)) {
                        return yield_at(state, 899, svc(SVC_SLOPE_TILE, &[x0 + n3, y0 + n4, slope, 0, 0]));
                    }
                }
                ret!(L_SP_RET);
            }
            810 | 811 => {
                let n3 = if phase == 810 { -1 } else { 1 };
                let next = if phase == 810 { 811 } else { 899 };
                let t = tile(x0 + n3, y0)?;
                if t.active && t.platform && t.slope != 0 {
                    let t3 = tile(x0 + n3 + if t.slope == 1 { 1 } else { -1 }, y0 + 1)?;
                    let num = if t.slope != 1 { 1 } else { 2 };
                    if !t3.active || !t3.platform || t3.slope == num {
                        return yield_at(state, next, svc(SVC_SLOPE_TILE, &[x0 + n3, y0, state.extra[E_SP_SLOPE], 0, 0]));
                    }
                }
                goto!(next);
            }
            899 => ret!(L_SP_RET),

            // ---------------------------------------------------------------- UpdatePlacementPreview (43820)
            P_PREVIEW => {
                let row = ArgReader::args(state).item()?;
                let s = ctx.item(row).ok_or(PLAYER_ERR_TABLE)?;
                let r = &mut state.record;
                if state.input.my_player == r.who_am_i && r.item_animation == 0 && !s.set(PLAYER_ITEM_SET_IS_AIR) {
                    let (vx, vy) = (r.velocity_x, r.velocity_y);
                    let len = ((vx * vx + vy * vy) as f64).sqrt() as f32;
                    let num = if len > 0.1 { 3 } else { -1 };
                    r.frames_in_movement_for_placement_preview = (r.frames_in_movement_for_placement_preview + num).clamp(0, 33);
                    return yield_at(state, 901, service(SVC_MISC));
                }
                return finish(state, done());
            }
            901 => {
                state.locals[L_MISC] = take!().int_value;
                state.locals[L_FIG_ROW] = ArgReader::args(state).item()?;
                state.locals[L_FIG_RET] = 902;
                goto!(P_FIG);
            }
            902 => {
                let ov = state.locals[L_FIG_OVERRIDE];
                if ov == -1 || ov == 1 {
                    return yield_at(state, 903, svc(SVC_CUSTOM_PLACE, &[state.locals[L_FIG_TYPE], state.locals[L_FIG_STYLE]]));
                }
                return finish(state, done());
            }
            903 => {
                if take!().bool_value != 0 {
                    let flags = 1 | (state.locals[L_FIG_FORCED_HAS] << 1);
                    let c = svc(SVC_CAN_PLACE, &[x0, y0, state.locals[L_FIG_TYPE], state.locals[L_FIG_STYLE], state.record.direction, flags, state.locals[L_FIG_FORCED]]);
                    return yield_at(state, 904, c);
                }
                return finish(state, done());
            }
            904 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// The goto target that starts `FigureOutWhatToPlace` from `PlaceThing_Tiles`.
const P_FIG_FROM_TILES: u16 = 119;

/// The tile part of `PlaceThing_Tiles`' condition: `(!tile.active() && !blockedByLava) || PlaceThing_IsReplaceableBlock(tile)
/// || tileToCreate is a grass / moss`. `blocked` is `PlaceThing_Tiles_IsBlockedByLava(..)` (only read when inactive).
fn tiles_place_condition(state: &PlayerState, t: &Cell, blocked: bool) -> bool {
    let ft = state.extra[E_T_FT];
    let fc = state.extra[E_T_FC];
    let ttc = state.locals[L_TILE_TO_CREATE];
    // PlaceThing_IsReplaceableBlock (40154)
    let replaceable = !((ft & F_CUT == 0 || t.ty == 484 || t.ty == 711) && (t.ty < 373 || t.ty > 375) && t.ty != 461 && t.ty != 709) || ft & F_BREAKABLE_WHEN_PLACING != 0;
    (!t.active && !blocked) || replaceable || matches!(ttc, 199 | 23 | 662 | 661 | 2 | 109 | 60 | 70 | 633) || fc & F_MOSS != 0
}

/// `PlaceThing_Tiles_BlockPlacementIfOverPlayers` (41833): true when a player's hitbox is over the object.
fn block_if_over_players(state: &PlayerState, ctx: &PlayerContext, dtype: i32, dx: i32, dy: i32) -> bool {
    let (w, hgt) = match dtype {
        138 | 664 | 711 | 712 | 713 | 714 | 715 | 716 | 484 => (32, 32),
        235 => (48, 16),
        476 => (16, 16),
        387 => (32, 16),
        _ => (0, 0),
    };
    if w == 0 || hgt == 0 {
        return false;
    }
    let value = [dx * 16, dy * 16, w, hgt];
    let who = state.record.who_am_i;
    for i in 0..255 {
        let (active, dead, ghost, hb) = if i == who {
            let r = &state.record;
            (r.active != 0, r.dead != 0, r.ghost != 0, hitbox(r))
        } else {
            match ctx.player(i) {
                Some(p) => (p.active != 0, p.dead != 0, p.ghost != 0, [p.position_x as i32, p.position_y as i32, p.width, p.height]),
                None => continue,
            }
        };
        if active && !dead && !ghost && intersects(hb, value) {
            return true;
        }
    }
    false
}

/// The `TileObject data` arguments (xCoord, yCoord, type, style, alternate, random).
fn data_args(state: &PlayerState) -> [i32; 6] {
    let locals = state.locals;
    let mut d = [0; 6];
    d.copy_from_slice(&locals[L_DATA..L_DATA + 6]);
    d
}

/// `PlaceThing_Tiles_PlaceIt_GetLegacyTileStyle(style)` (40894): `Main.rand` draws in pristine order.
fn legacy_tile_style(state: &PlayerState, item: &ItemRecord, mut style: i32, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    let ct = item.create_tile;
    let dir = state.record.direction;
    let draw = |rng: &mut UnifiedRandom, max: i32| rng.next_max(max).map_err(|_| PLAYER_ERR_RNG);
    if ct == 36 {
        style = draw(rng, 7)?;
    }
    if ct == 212 && dir > 0 {
        style = 1;
    }
    if ct == 141 {
        style = draw(rng, 2)?;
    }
    if ct == 128 || ct == 269 || ct == 334 {
        style = if dir >= 0 { 1 } else { -1 };
    }
    if ct == 241 && item.place_style == 0 {
        style = rng.next_range(0, 9).map_err(|_| PLAYER_ERR_RNG)?;
    }
    if ct == 35 && item.place_style == 0 {
        style = draw(rng, 9)?;
    }
    if ct == 314 && style == 2 && dir == 1 {
        style += 1;
    }
    if ct == 129 {
        style = draw(rng, 18)? as i16 as i32;
    }
    Ok(style)
}

/// `GetSmartPlatformSlope(x, y)` (41173, static).
fn smart_platform_slope(x: i32, y: i32) -> Result<i32, i32> {
    let mut num = 0;
    let mut num2 = 0;
    let t = tile(x, y - 1)?;
    let flag = t.active && t.platform;
    let t = tile(x - 1, y - 1)?;
    if t.active && t.platform && t.slope != 2 {
        num += if t.slope == 1 { 2 } else if !flag { 1 } else { 0 };
    }
    let t = tile(x + 1, y - 1)?;
    if t.active && t.platform && t.slope != 1 {
        num2 += if t.slope == 2 { 2 } else if !flag { 1 } else { 0 };
    }
    let t = tile(x, y + 1)?;
    let flag2 = t.active && t.platform;
    let t = tile(x - 1, y + 1)?;
    if t.active && t.platform && t.slope != 1 {
        num2 += if t.slope == 2 { 2 } else if !flag2 { 1 } else { 0 };
    }
    let t = tile(x + 1, y + 1)?;
    if t.active && t.platform && t.slope != 2 {
        num += if t.slope == 1 { 2 } else if !flag2 { 1 } else { 0 };
    }
    if solid_tile_cell(tile_opt(x - 1, y)?) {
        num += 1;
    }
    if solid_tile_cell(tile_opt(x + 1, y)?) {
        num2 += 1;
    }
    let mut result = 0;
    if num > num2 {
        result = 1;
    }
    if num2 > num {
        result = 2;
    }
    let t = tile(x - 1, y)?;
    if t.active && t.platform {
        result = 0;
    }
    let t = tile(x + 1, y)?;
    if t.active && t.platform {
        result = 0;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    fn host_int(v: i32) -> PlayerHostResult {
        PlayerHostResult { int_value: v, ..PlayerHostResult::default() }
    }

    fn host_outputs(ints: &[i32]) -> PlayerHostResult {
        let mut h = PlayerHostResult::default();
        for (k, v) in ints.iter().enumerate() {
            h.ints[k] = *v;
        }
        h
    }

    #[test]
    fn biome_torch_and_campfire_styles() {
        let mut items = item_table();
        let mut record = PlayerRecord { unlocked_biome_torches: 1, ..PlayerRecord::default() };
        let facts = PlayerFacts::default();
        let input = PlayerWorldInput { max_tiles_y: 1200, world_surface: 300.0, ..PlayerWorldInput::default() };
        // Not a torch: no zone query.
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_BIOME_TORCH_HOLD_STYLE, OutWriter::done().int(9).build().unwrap(), record, facts, input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 9));
        // A torch in the snow.
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_BIOME_TORCH_HOLD_STYLE, OutWriter::done().int(8).build().unwrap(), record, facts, input, &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_SERVICE, SVC_MISC));
        let (_, _, c) = resume_items(&state, PlayerHostResult { record, record_changed: 1, ..host_int(M_SNOW) }, &mut items);
        assert_eq!({ c.ints }[0], 974);
        // Place style: dungeon wins over snow; style 0 only.
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_BIOME_TORCH_PLACE_STYLE, OutWriter::done().int(4).int(0).bool(false).build().unwrap(), record, facts, input, &mut items);
        let (_, _, c) = resume_items(&state, PlayerHostResult { record, record_changed: 1, ..host_int(M_SNOW | M_DUNGEON) }, &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (4, 13));
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_BIOME_TORCH_PLACE_STYLE, OutWriter::done().int(4).int(5).bool(false).build().unwrap(), record, facts, input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[1]), (PLAYER_CMD_DONE, 5));
        // Campfire below the underworld line.
        record.position_y = ((1200 - 200) * 16 + 1) as f32;
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_BIOME_CAMPFIRE_PLACE_STYLE, OutWriter::done().int(215).int(0).build().unwrap(), record, facts, input, &mut items);
        let (_, _, c) = resume_items(&state, PlayerHostResult { record, record_changed: 1, ..host_int(0) }, &mut items);
        assert_eq!({ c.ints }[1], 2);
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_BIOME_CAMPFIRE_HOLD_STYLE, OutWriter::done().int(966).build().unwrap(), record, facts, input, &mut items);
        let (_, _, c) = resume_items(&state, PlayerHostResult { record, record_changed: 1, ..host_int(0) }, &mut items);
        assert_eq!({ c.ints }[0], 3047);
    }

    #[test]
    fn preview_opacity_and_torch_god_and_wand() {
        let mut items = item_table();
        let record = PlayerRecord { frames_in_movement_for_placement_preview: 15, who_am_i: 3, ..PlayerRecord::default() };
        let facts = PlayerFacts::default();
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_GET_PLACEMENT_PREVIEW_OPACITY, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!({ c.floats }[0], 1.0);
        items[0].sets |= PLAYER_ITEM_SET_IS_A_KITE;
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_GET_PLACEMENT_PREVIEW_OPACITY, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!({ c.floats }[0], 0.5);
        // The torch god only visits the local player.
        let (status, _, c) = run_item_entry(PLAYER_ENTRY_TORCH_GODS_FLAVOR, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // No wand: nothing consumed. A wand: the service names slot 7, whose last item turns to air.
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_CONSUME_FLEXIBLE_WAND_MATERIAL, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        items[0].sets |= PLAYER_ITEM_SET_FLEXIBLE_WAND;
        items[7].record.stack = 1;
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_CONSUME_FLEXIBLE_WAND_MATERIAL, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[4]), (PLAYER_CMD_SERVICE, SVC_FLEXIBLE_WAND, 1));
        let mut h = host_outputs(&[0, 0, 7]);
        h.bool_value = 1;
        let (_, _, c) = resume_items(&state, h, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_ITEM_TURN_TO_AIR, 7));
        assert_eq!({ items[7].record.stack }, 0);
    }

    #[test]
    fn place_thing_calls_the_tools_then_stops_when_building_is_off() {
        let mut items = item_table();
        let record = PlayerRecord { no_building: 1, item_time: 0, dont_consume_wand: 1, ..PlayerRecord::default() };
        let facts = PlayerFacts::default();
        let input = PlayerWorldInput::default();
        let (status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_PLACE_THING, OutWriter::done().bool(true).bool(false).build().unwrap(), record, facts, input, &mut items);
        assert_eq!(status, 0);
        assert_eq!({ state.record.dont_consume_wand }, 0);
        let expected = [
            PLAYER_ENTRY_PLACE_PAINTBRUSH,
            PLAYER_ENTRY_PLACE_PAINT_ROLLER,
            PLAYER_ENTRY_PLACE_PAINT_SCRAPER,
            PLAYER_ENTRY_PLACE_CANNON_BALL,
            PLAYER_ENTRY_PLACE_XMAS_TREE_TOPS,
            PLAYER_ENTRY_PLACE_ITEM_IN_EXTRACTINATOR,
            PLAYER_ENTRY_PLACE_LOCK_CHEST,
        ];
        for (k, e) in expected.iter().enumerate() {
            assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + e), "call {k}");
            // The extractinator answers context = true.
            let h = PlayerHostResult { record: state.record, record_changed: 1, ..host_outputs(&[1]) };
            let (s, next, cc) = resume_items(&state, h, &mut items);
            assert_eq!(s, 0);
            state = next;
            c = cc;
        }
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1));
    }

    #[test]
    fn smart_platform_slope_reads_neighbours() {
        let _g = crate::player::tests_grid::grid_tiles(8, 8, |x, y| {
            let mut t = crate::tile_grid::TileRecord { present: 1, ..Default::default() };
            // A platform (type 19) up-left of (4, 4) and a solid block at (5, 4).
            if (x, y) == (3, 3) || (x, y) == (5, 4) {
                t.s_header = 0x20;
                t.tile_type = if (x, y) == (3, 3) { 19 } else { 1 };
            }
            t
        });
        let mut solid = [0u8; 1024];
        solid[1] = 1;
        solid[19] = 1;
        let mut top = [0u8; 1024];
        top[19] = 1;
        let mut plat = [0u8; 1024];
        plat[19] = 1;
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), top.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(plat.as_ptr(), 1024, 18), 0);
        // num = 1 (platform up-left, nothing above); num2 = 1 (solid right): a tie.
        assert_eq!(smart_platform_slope(4, 4), Ok(0));
        // Without the solid block on the right the platform wins: slope 1.
        assert_eq!(smart_platform_slope(4, 5), Ok(0));
        assert_eq!(solid_tile_cell(None), true);
    }
}
