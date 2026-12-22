//! ABI 33 unit 13 `use`. **Ported**: every entry (admitted).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_ITEM_CHECK_WRAPPED` (208): `ItemCheckWrapped(int i)`
//! * `PLAYER_ENTRY_ITEM_CHECK` (209): `ItemCheck()`
//! * `PLAYER_ENTRY_HANDLE_MOUNT` (210): `ItemCheck_HandleMount()`
//! * `PLAYER_ENTRY_AUTO_REUSE_LOGIC` (211): `ItemCheck_AutoReuseLogic(Item sItem)`
//! * `PLAYER_ENTRY_HACK_HOLD_STYLES` (212): `ItemCheck_HackHoldStyles(Item sItem)`
//! * `PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE` (213): `TryAllowingItemReuse(Item sItem)`
//! * `PLAYER_ENTRY_APPLY_REUSE_DELAY` (214): `ApplyReuseDelay()`
//! * `PLAYER_ENTRY_START_ACTUAL_USE` (215): `ItemCheck_StartActualUse(Item sItem)`
//! * `PLAYER_ENTRY_ANIMATE_AND_GET_ITEM_FRAME` (216): `AnimatePlayerAndGetItemFrame(float mountOffset, Item sItem) -> Rectangle`
//! * `PLAYER_ENTRY_MANAGE_RIGHT_CLICK_FEATURES` (217): `ItemCheck_ManageRightClickFeatures()` (+ `..._ShieldRaise`)
//! * `PLAYER_ENTRY_TRY_TOGGLING_SHIELD` (218): `TryTogglingShield(bool shouldGuard)`
//! * `PLAYER_ENTRY_CHANGE_DIR` (219): `ChangeDir(int dir)`
//! * `PLAYER_ENTRY_START_CHANNELING_ITEM` (220): `StartChanneling(Item item)` (`StartChanneling()` is a helper here)
//! * `PLAYER_ENTRY_TRY_UPDATE_CHANNEL` (221): `TryUpdateChannel(Projectile projectile)`
//! * `PLAYER_ENTRY_TRY_CANCEL_CHANNEL` (222): `TryCancelChannel(Projectile projectile)`
//! * `PLAYER_ENTRY_TRY_USING_FOXSPARKS_ABILITY` (223): `TryUsingFoxsparksAbility(bool normalFoxparks) -> bool`
//!
//! Source (pristine Player.cs, ~1288 lines): ItemCheckWrapped 32104-32147, ItemCheck 43007-43763, ItemCheck_HandleMount 53651-53679, ItemCheck_AutoReuseLogic 53605-53631, ItemCheck_HackHoldStyles 53570-53603, TryAllowingItemReuse 53633-53649, ApplyReuseDelay 53563-53568, ItemCheck_StartActualUse 52377-52419, AnimatePlayerAndGetItemFrame 43790-43805, TryUsingFoxsparksAbility 43765-43788, ItemCheck_ManageRightClickFeatures 31831-32009, ItemCheck_ManageRightClickFeatures_ShieldRaise 32011-32045, TryTogglingShield 32047-32070, ChangeDir 42498-42523, StartChanneling 53681-53685, StartChanneling 53687-53697, TryUpdateChannel 53699-53702, TryCancelChannel 53704-53710.
//!
//! Ids: presentation and service `player_unit_id(13, 0..=999)` = 213000..=213999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit13Use.cs` (`PresentationUnit13` / `ServiceUnit13`).
//!
//! Notes:
//! * Every other entry the family calls is CALLed (its unit runs it native once admitted). Pure entries of this unit
//!   called from another of its entries are inlined (`ApplyReuseDelay`, `TryAllowingItemReuse`, `TryTogglingShield`,
//!   `StartChanneling`), as is unit 16's helper `ApplyAttackCooldown(int)`.
//! * `item` in `ItemCheck` is loose row 59, where the host pins the object `inventory[selectedItem]` held at the start
//!   (PlayerBridge.RunNative), re-read after every command: if a CALL replaces the slot with a new object
//!   (`PlaceThing_LockChest`), `item` stays the detached old object, as in pristine. Without that row (the Rust tests),
//!   the held inventory row.
//! * `_channelShotCache` (a private nested struct, outside the record) is read and written through services 213113 /
//!   213114; the channel logic (`Matches`, `TryTracking`) is native.
//! * Input and UI statics (`PlayerInput`, `Main.mouseRightRelease`, `CaptureManager`, `selectedItemState`, ...) are read
//!   by the query service 213100, which evaluates only the bits asked for (pristine's short-circuits).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_APPLY_REUSE_DELAY | PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE)
}

// Presentation ids (213000..).
/// `ItemCheck_ManageRightClickFeatures_ShieldRaise`: the ten parry-ready dusts (after its sound).
pub const U13_P_SHIELD_DUST: i32 = player_unit_id(13, 0);
/// Magic Mirror dust: i1 = 0 the sparkle, 1 the 70 dusts before the recall, 2 the 70 after it.
pub const U13_P_MIRROR_DUST: i32 = player_unit_id(13, 1);
/// Conch dust (one `NewDustPerfect` at `Bottom + vector`): i1 = 0 Magic Conch (water dust), 1 Demon Conch (dust 35).
pub const U13_P_CONCH_DUST: i32 = player_unit_id(13, 2);
/// Shellphone sparkle (after the native `Next(2)`: draws `Next(4)`, `NextVector2FromRectangle`, `NextFloat`).
pub const U13_P_SHELLPHONE_DUST: i32 = player_unit_id(13, 3);
/// Recall / Return potion: i1 = 0 `Item3` sound + 10 dusts, 1 `HeldItem.UseSound` + 70 dusts, 2 the 70 after.
pub const U13_P_RECALL_FX: i32 = player_unit_id(13, 4);
/// Genderchange potion dust pair: f0 = the progress `num13`.
pub const U13_P_GENDER_DUST: i32 = player_unit_id(13, 5);
/// `SoundEngine.PlaySound(item(i1).UseSound, Center, item.useSoundPitch)`.
pub const U13_P_USE_SOUND: i32 = player_unit_id(13, 6);

// Service ids (213100..).
/// Input / UI facts: i1 = mask of `Q_*` bits to evaluate; int_value = the true ones.
pub const U13_S_QUERY: i32 = player_unit_id(13, 100);
/// `PlayerInput.TryEndingFastUse()`.
pub const U13_S_FAST_USE_END: i32 = player_unit_id(13, 101);
/// `ProjectileID.Sets` facts of projectile type i1: int_value = `PS_*` bits.
pub const U13_S_PROJ_SETS: i32 = player_unit_id(13, 102);
/// `item(i1).TryGetPrefixStatMultipliersForItem(item.prefix, ..., out crt, ...)`: int_value = crt.
pub const U13_S_PREFIX_CRIT: i32 = player_unit_id(13, 103);
/// `LockOnHelper.SetUP()` (i1 = 0) / `SetDOWN()` (i1 = 1).
pub const U13_S_LOCK_ON: i32 = player_unit_id(13, 104);
/// `Spawn(PlayerSpawnContext.RecallFromItem)` (ABI 35 owns Spawn).
pub const U13_S_SPAWN_RECALL: i32 = player_unit_id(13, 105);
/// `Male = !Male` (the property maps `skinVariant` through `PlayerVariantID.Sets`).
pub const U13_S_MALE_TOGGLE: i32 = player_unit_id(13, 106);
/// `AchievementsHelper.HandleSpecialEvent(this, i1)`.
pub const U13_S_ACHIEVEMENT: i32 = player_unit_id(13, 107);
/// bool_value = `item(i1).UseSound != null`.
pub const U13_S_HAS_USE_SOUND: i32 = player_unit_id(13, 108);
/// `Item.GetDrawHitbox(item.type, this)` for item(i1), or `lastVisualizedSelectedItem` when i1 = -1: ints[0..4]; then
/// `compositeFrontArm.enabled = compositeBackArm.enabled = false`.
pub const U13_S_DRAW_HITBOX: i32 = player_unit_id(13, 109);
/// `ItemCheck_ApplyUseStyle` (i1 = 1) / `ItemCheck_ApplyHoldStyle` (i1 = 0) `(f0, lastVisualizedSelectedItem,
/// Rectangle(i2..i5))`: the clone is no item-table row, so the host calls the hooked method with it.
pub const U13_S_STYLE_LAST_VISUALIZED: i32 = player_unit_id(13, 110);
/// bool_value = an active projectile owned by this player is a `bobber` (not in the projectile rows).
pub const U13_S_ANY_BOBBER: i32 = player_unit_id(13, 111);
/// Foxsparks: `Main.projectile[i1]` ai/localAI reset, netUpdate, and the attack sound when its soundDelay allows.
pub const U13_S_FOXSPARKS: i32 = player_unit_id(13, 112);
/// `_channelShotCache`: ints[0] = ProjectileTypeExpected, ints[1] = ProjectileIndexExpected; for i1 >= 0 also
/// `Main.projectile[i1]`: ints[2] = type, ints[3] = aiStyle, ints[4] = whoAmI, floats[0] = ai[0].
pub const U13_S_CHANNEL_READ: i32 = player_unit_id(13, 113);
/// `_channelShotCache = new ChannelCancelKey { ProjectileTypeExpected = i1, ProjectileIndexExpected = i2 }`.
pub const U13_S_CHANNEL_WRITE: i32 = player_unit_id(13, 114);
/// `item(i1).ChangeItemType(i2)` (SetDefaults + Prefix, keeps stack and favorited).
pub const U13_S_CHANGE_ITEM_TYPE: i32 = player_unit_id(13, 115);
/// `Main.mouseRightRelease = false`.
pub const U13_S_MOUSE_RIGHT_RELEASE_OFF: i32 = player_unit_id(13, 116);
/// `Main.cameraX = Main.cameraX + f0 - (float)i1` (ChangeDir on a pulley).
pub const U13_S_CAMERA_X: i32 = player_unit_id(13, 117);
/// `compositeBackArm.rotation *= -1f; compositeFrontArm.rotation *= -1f`.
pub const U13_S_FLIP_ARMS: i32 = player_unit_id(13, 118);
/// `mount.UseAbility(this, Vector2.Zero, toggleOn: true)`.
pub const U13_S_MOUNT_USE_ABILITY: i32 = player_unit_id(13, 119);

// U13_S_QUERY bits.
pub const Q_FAST_USE: i32 = 1 << 0; // PlayerInput.ShouldFastUseItem
pub const Q_BUFFERED: i32 = 1 << 1; // selectedItemState.HasBufferedChange
pub const Q_PENDING_INV: i32 = 1 << 2; // Main.LocalPlayerHasPendingInventoryActions()
pub const Q_CAPTURE: i32 = 1 << 3; // CaptureManager.Instance.Active
pub const Q_MOUSE_RIGHT_RELEASE: i32 = 1 << 4; // Main.mouseRightRelease
pub const Q_HOVERING: i32 = 1 << 5; // Main.HoveringAnInteractable
pub const Q_JUST_PRESSED_RIGHT: i32 = 1 << 6; // PlayerInput.Triggers.JustPressed.MouseRight
pub const Q_USING_GAMEPAD: i32 = 1 << 7; // PlayerInput.UsingGamepad
pub const Q_SMART_CURSOR: i32 = 1 << 8; // Main.SmartCursorIsUsed
pub const Q_THUMBSTICK_IDLE: i32 = 1 << 9; // PlayerInput.GamepadThumbstickRight.Length() < 0.05f
pub const Q_SMART_SELECT_POINTER: i32 = 1 << 10; // PlayerInput.smartSelectPointer.ShouldBeUsed()
pub const Q_MOUNT_DISMOUNTS_ON_USE: i32 = 1 << 11; // mount.Active && Mount.DismountsOnItemUse(mount.Type)
pub const Q_DISMOUNT_ON_ITEM_USE: i32 = 1 << 12; // mount.DismountOnItemUse

// U13_S_PROJ_SETS bits.
pub const PS_WHIP: i32 = 1 << 0; // ProjectileID.Sets.IsAWhip
pub const PS_MINION_TARGETING: i32 = 1 << 1; // ProjectileID.Sets.MinionTargetingFeature
pub const PS_LIGHT_PET: i32 = 1 << 2; // ProjectileID.Sets.LightPet
pub const PS_PROJ_PET: i32 = 1 << 3; // Main.projPet
pub const PS_TURRET: i32 = 1 << 4; // ProjectileID.Sets.TurretFeature
pub const PS_OUT_OF_RANGE: i32 = 1 << 5; // type < 0 or >= ProjectileID.Count (no other bit set)

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_ITEM_CHECK_WRAPPED => item_check_wrapped(state, host),
        PLAYER_ENTRY_ITEM_CHECK => item_check(state, host, ctx, rng),
        PLAYER_ENTRY_HANDLE_MOUNT => handle_mount(state, host),
        PLAYER_ENTRY_AUTO_REUSE_LOGIC => auto_reuse_logic(state, host, ctx),
        PLAYER_ENTRY_HACK_HOLD_STYLES => hack_hold_styles(state, host, ctx),
        PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE => try_allowing_item_reuse(state, ctx),
        PLAYER_ENTRY_APPLY_REUSE_DELAY => apply_reuse_delay(state),
        PLAYER_ENTRY_START_ACTUAL_USE => start_actual_use(state, host, ctx),
        PLAYER_ENTRY_ANIMATE_AND_GET_ITEM_FRAME => animate_and_get_item_frame(state, host),
        PLAYER_ENTRY_MANAGE_RIGHT_CLICK_FEATURES => manage_right_click(state, host, ctx),
        PLAYER_ENTRY_TRY_TOGGLING_SHIELD => {
            let should_guard = ArgReader::args(state).bool()?;
            try_toggling_shield(&mut state.record, should_guard);
            finish(state, done())
        }
        PLAYER_ENTRY_CHANGE_DIR => change_dir(state, host, ctx),
        PLAYER_ENTRY_START_CHANNELING_ITEM => start_channeling_item(state, host, ctx),
        PLAYER_ENTRY_TRY_UPDATE_CHANNEL => try_update_channel(state, host),
        PLAYER_ENTRY_TRY_CANCEL_CHANNEL => try_cancel_channel(state, host),
        PLAYER_ENTRY_TRY_USING_FOXSPARKS_ABILITY => try_using_foxsparks(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Helpers.

fn need(h: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    h.ok_or(PLAYER_ERR_BAD_STATE)
}

fn row_item(ctx: &PlayerContext, row: i32) -> Result<PlayerItemRow, i32> {
    ctx.item(row).ok_or(PLAYER_ERR_TABLE)
}

fn is_my(state: &PlayerState) -> bool {
    state.input.my_player == state.record.who_am_i
}

pub(super) fn query(mask: i32) -> PlayerCommand {
    let mut c = service(U13_S_QUERY);
    c.ints[1] = mask;
    c
}

fn svc1(id: i32, a: i32) -> PlayerCommand {
    let mut c = service(id);
    c.ints[1] = a;
    c
}

fn pres1(id: i32, a: i32) -> PlayerCommand {
    let mut c = presentation(id);
    c.ints[1] = a;
    c
}

fn call1(id: i32, a: i32) -> PlayerCommand {
    let mut c = call(id);
    c.ints[1] = a;
    c
}

/// `AddBuff(type, time)` (fromNetPvP false).
fn add_buff(t: i32, time: i32) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_ADD_BUFF);
    c.ints[1] = t;
    c.ints[2] = time;
    c.ints[3] = 0;
    c
}

/// `NetMessage.SendData(msg, -1, -1, null, number)`.
fn net_send(msg: i32, number: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c
}

/// `SoundEngine.PlaySound(type, x, y)` (style 1, volume 1, pitch 0).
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

fn shoot_call(who: i32, row: i32, damage: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call_entry(PLAYER_ENTRY_SHOOT).int(who).item(row).int(damage).bool(false).build()
}

/// `item.stack--` when positive (Recall / Return / Teleportation / Genderchange potions).
fn decrement_stack(state: &mut PlayerState, ctx: &PlayerContext, row: i32) -> Result<(), i32> {
    let mut rec = row_item(ctx, row)?.record;
    if rec.stack > 0 {
        rec.stack -= 1;
        set_item(state, ctx, row, rec)?;
    }
    Ok(())
}

/// `ApplyItemTime(item)` on the row's current record.
fn apply_time(state: &mut PlayerState, ctx: &PlayerContext, row: i32) -> Result<(), i32> {
    let rec = row_item(ctx, row)?.record;
    item_use::apply_item_time(&mut state.record, &rec);
    Ok(())
}

/// `Utils.Clamp(value, min, max)`.
fn clamp(value: i32, min: i32, max: i32) -> i32 {
    if value > max {
        max
    } else if value < min {
        min
    } else {
        value
    }
}

/// `ApplyAttackCooldown(int frames)` (pristine 44884, a unit 16 helper).
fn apply_attack_cooldown(r: &mut PlayerRecord, frames: i32) {
    if r.attack_cd < frames {
        r.attack_cd = frames;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Small entries.

/// `ApplyReuseDelay()` (pristine 53563).
fn apply_reuse_delay_on(r: &mut PlayerRecord) {
    r.item_animation = r.reuse_delay;
    r.item_time = r.reuse_delay;
    r.reuse_delay = 0;
}

fn apply_reuse_delay(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    apply_reuse_delay_on(&mut state.record);
    finish(state, done())
}

/// `TryAllowingItemReuse(Item sItem)` body (pristine 53633).
fn try_allowing_item_reuse_on(r: &mut PlayerRecord, item: &PlayerItemRow) {
    let s = item.record;
    let mut flag = false;
    if r.auto_reuse_glove != 0 {
        flag |= s.melee != 0 && s.type_ != 3030;
        flag |= s.summon != 0 && item.set(PLAYER_ITEM_SET_SUMMONER_WEAPON_SCALES_WITH_ATTACK_SPEED);
    }
    if (r.stress_ball != 0 || r.auto_reuse_all_weapons != 0) && s.damage > 0 && (s.channel == 0 || r.channel == 0) {
        flag = true;
    }
    if flag {
        r.release_use_item = 1;
    }
}

fn try_allowing_item_reuse(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let item = row_item(ctx, row)?;
    try_allowing_item_reuse_on(&mut state.record, &item);
    finish(state, done())
}

/// `TryTogglingShield(bool shouldGuard)` (pristine 32047).
fn try_toggling_shield(r: &mut PlayerRecord, should_guard: bool) {
    if should_guard == (r.shield_raised != 0) {
        return;
    }
    r.shield_raised = should_guard as u8;
    if should_guard {
        if r.shield_parry_cooldown == 0 {
            r.shield_parry_time_left = 1;
        }
        r.item_animation = 0;
        r.item_time = 0;
        r.reuse_delay = 0;
    } else {
        r.shield_parry_cooldown = 15;
        r.shield_parry_time_left = 0;
        apply_attack_cooldown(r, 20);
    }
}

/// `ItemCheck_HandleMount()` (pristine 53651).
fn handle_mount(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            if !state.facts.mount_active() {
                return finish(state, done());
            }
            if is_my(state) && state.record.grav_dir == -1.0 {
                return yield_at(state, 1, call(PLAYER_CALL_MOUNT_TRY_DISMOUNT));
            }
            if state.facts.mount_type != 8 {
                return finish(state, done());
            }
            state.record.no_items = 1;
            if state.record.control_use_item != 0 || state.record.control_use_tile != 0 {
                // StartChanneling(): channel = true; _channelShotCache = default.
                state.record.channel = 1;
                let mut c = service(U13_S_CHANNEL_WRITE);
                c.ints[1] = 0;
                c.ints[2] = 0;
                return yield_at(state, 2, c);
            }
            finish(state, done())
        }
        (1, Some(_)) => finish(state, done()),
        (2, Some(_)) => {
            if state.record.release_use_item != 0 && state.record.release_use_tile != 0 {
                return yield_at(state, 3, service(U13_S_MOUNT_USE_ABILITY));
            }
            handle_mount_tail(state)
        }
        (3, Some(_)) => handle_mount_tail(state),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn handle_mount_tail(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    state.record.release_use_item = 0;
    state.record.release_use_tile = 0;
    finish(state, done())
}

/// `ItemCheck_AutoReuseLogic(Item sItem)` (pristine 53605).
fn auto_reuse_logic(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let item = row_item(ctx, row)?;
    let s = item.record;
    match (state.phase, host) {
        (0, None) => {
            if item.set(PLAYER_ITEM_SET_IS_AIR) {
                return finish(state, done());
            }
            // HasBufferedChange only matters when (shoot <= 0 || ItemTimeIsZero).
            if s.shoot <= 0 || item_use::item_time_is_zero(&state.record) {
                return yield_at(state, 1, query(Q_BUFFERED));
            }
            auto_reuse_body(state, &item)
        }
        (1, Some(h)) => {
            if h.int_value & Q_BUFFERED != 0 {
                return finish(state, done());
            }
            auto_reuse_body(state, &item)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn auto_reuse_body(state: &mut PlayerState, item: &PlayerItemRow) -> Result<PlayerCommand, i32> {
    let s = item.record;
    let my = is_my(state);
    let r = &mut state.record;
    if s.auto_reuse != 0 && r.no_items == 0 {
        r.release_use_item = 1;
        if r.item_animation == 1 && s.stack > 0 {
            if s.shoot > 0 && !my && r.control_use_item != 0 && s.use_style == 5 && s.reuse_delay == 0 && r.last_item_use_attempt_success != 0 {
                item_use::apply_item_animation(r, item);
            } else {
                r.item_animation = 0;
                if item.set(PLAYER_ITEM_SET_SHOOTS_ON_USE_RELEASE) {
                    r.control_use_item = 1;
                }
            }
        }
    }
    try_allowing_item_reuse_on(r, item);
    finish(state, done())
}

/// `ItemCheck_HackHoldStyles(Item sItem)` (pristine 53570). scratch[0] = row, scratch[1] = the next projectile.
fn hack_hold_styles(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut host = host;
    loop {
        let h = host.take();
        match state.phase {
            0 => {
                let row = ArgReader::args(state).item()?;
                state.scratch[0] = row;
                let item = row_item(ctx, row)?;
                if item.record.fishing_pole > 0 {
                    let mut rec = item.record;
                    rec.hold_style = 0;
                    set_item(state, ctx, row, rec)?;
                    if item_use::item_time_is_zero(&state.record) && state.record.item_animation == 0 {
                        return yield_at(state, 1, service(U13_S_ANY_BOBBER));
                    }
                }
                state.phase = 2;
            }
            1 => {
                if need(h)?.bool_value != 0 {
                    let row = state.scratch[0];
                    let mut rec = row_item(ctx, row)?.record;
                    rec.hold_style = 1;
                    set_item(state, ctx, row, rec)?;
                }
                state.phase = 2;
            }
            2 => {
                let row = state.scratch[0];
                let item = row_item(ctx, row)?;
                if !item.set(PLAYER_ITEM_SET_IS_A_KITE) {
                    return finish(state, done());
                }
                let mut rec = item.record;
                rec.hold_style = 0;
                set_item(state, ctx, row, rec)?;
                if !item_use::item_time_is_zero(&state.record) || state.record.item_animation != 0 {
                    return finish(state, done());
                }
                state.scratch[1] = 0;
                state.phase = 3;
            }
            3 => {
                let row = state.scratch[0];
                let item = row_item(ctx, row)?;
                let who = state.record.who_am_i;
                let mut j = state.scratch[1];
                while j < PROJECTILE_SLOTS as i32 {
                    let p = ctx.projectile(j).ok_or(PLAYER_ERR_TABLE)?;
                    if p.active != 0 && p.owner == who && p.projectile_type == item.record.shoot {
                        let mut rec = item.record;
                        rec.hold_style = 1;
                        set_item(state, ctx, row, rec)?;
                        let dir = if !(p.center().0 - state.record.center().0 < 0.0) { 1 } else { -1 };
                        state.scratch[1] = j + 1;
                        return yield_at(state, 3, OutWriter::call_entry(PLAYER_ENTRY_CHANGE_DIR).int(dir).build()?);
                    }
                    j += 1;
                }
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `ItemCheck_StartActualUse(Item sItem)` (pristine 52377).
fn start_actual_use(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let mut host = host;
    loop {
        let h = host.take();
        match state.phase {
            0 => {
                let s = row_item(ctx, row)?.record;
                let r = &mut state.record;
                let flag = s.type_ == 4711;
                if (s.pick > 0 || s.axe > 0 || s.hammer > 0) | flag {
                    r.tool_time = 1;
                }
                if r.grappling_at(0) > -1 {
                    r.pulley = 0;
                    r.pulley_dir = 1;
                    if r.control_right != 0 {
                        r.direction = 1;
                    } else if r.control_left != 0 {
                        r.direction = -1;
                    }
                }
                // StartChanneling(sItem).
                if s.channel != 0 {
                    r.channel = 1;
                    let mut c = service(U13_S_CHANNEL_WRITE);
                    c.ints[1] = s.shoot;
                    c.ints[2] = 0;
                    return yield_at(state, 1, c);
                }
                state.phase = 1;
            }
            1 => {
                state.record.attack_cd = 0;
                return yield_at(state, 2, OutWriter::call_entry(PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS).build()?);
            }
            2 => {
                let item = row_item(ctx, row)?;
                item_use::apply_item_animation(&mut state.record, &item);
                if item.set(PLAYER_ITEM_SET_SKIPS_INITIAL_USE_SOUND) {
                    return finish(state, done());
                }
                return yield_at(state, 3, svc1(U13_S_HAS_USE_SOUND, row));
            }
            3 => {
                if need(h)?.bool_value == 0 {
                    return finish(state, done());
                }
                let item = row_item(ctx, row)?;
                let s = item.record;
                let mut flag3 = s.use_style == 5 || s.use_style == 13 || s.shoot > 0;
                if item.set(PLAYER_ITEM_SET_NET_USE_SOUND_SYNC_HAS_VALUE) {
                    flag3 = item.set(PLAYER_ITEM_SET_NET_USE_SOUND_SYNC);
                }
                state.scratch[0] = flag3 as i32;
                let my = is_my(state);
                if (my && state.input.net_mode == 1) & flag3 {
                    return yield_at(state, 4, net_send(152, state.record.who_am_i));
                }
                state.phase = 4;
            }
            4 => {
                let flag3 = state.scratch[0] != 0;
                if is_my(state) || !flag3 {
                    return yield_at(state, 5, pres1(U13_P_USE_SOUND, row));
                }
                return finish(state, done());
            }
            5 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `AnimatePlayerAndGetItemFrame(float mountOffset, Item sItem) -> Rectangle` (pristine 43790).
fn animate_and_get_item_frame(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let mount_offset = a.float()?;
    let row = a.item()?;
    match (state.phase, host) {
        (0, None) => {
            // item = itemAnimation > 0 ? lastVisualizedSelectedItem : sItem.
            let which = if state.record.item_animation > 0 { -1 } else { row };
            state.scratch[0] = which;
            yield_at(state, 1, svc1(U13_S_DRAW_HITBOX, which))
        }
        (1, Some(h)) => {
            let rect = [h.ints[0], h.ints[1], h.ints[2], h.ints[3]];
            let mut extra = state.extra;
            extra[..4].copy_from_slice(&rect);
            state.extra = extra;
            if state.scratch[0] < 0 {
                let mut c = service(U13_S_STYLE_LAST_VISUALIZED);
                c.ints[1] = 1;
                let mut ints = c.ints;
                ints[2..6].copy_from_slice(&rect);
                c.ints = ints;
                c.floats[0] = mount_offset;
                return yield_at(state, 2, c);
            }
            yield_at(state, 2, OutWriter::call_entry(PLAYER_ENTRY_APPLY_HOLD_STYLE).float(mount_offset).item(row).rect(rect).build()?)
        }
        (2, Some(_)) => {
            let rect = [state.extra[0], state.extra[1], state.extra[2], state.extra[3]];
            finish(state, OutWriter::done().rect(rect).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `ChangeDir(int dir)` (pristine 42498).
fn change_dir(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let dir = ArgReader::args(state).int()?;
    match (state.phase, host) {
        (0, None) => {
            if dir == state.record.direction {
                return finish(state, done());
            }
            let r = state.record;
            if r.pulley != 0 && r.pulley_dir == 2 {
                let num = (r.position_x + (r.width / 2) as f32) as i32 / 16 * 16 + 8 - r.width / 2;
                if solid_collision(num as f32, r.position_y, r.width, r.height, false, ctx.input)? {
                    return finish(state, done());
                }
                if is_my(state) {
                    let mut c = service(U13_S_CAMERA_X);
                    c.floats[0] = r.position_x;
                    c.ints[1] = num;
                    state.scratch[0] = num;
                    return yield_at(state, 1, c);
                }
                change_dir_pulley(state, num);
            }
            change_dir_tail(state, dir)
        }
        (1, Some(_)) => {
            let num = state.scratch[0];
            change_dir_pulley(state, num);
            change_dir_tail(state, dir)
        }
        (2, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn change_dir_pulley(state: &mut PlayerState, num: i32) {
    state.record.pulley_dir = 1;
    state.record.position_x = num as f32;
}

fn change_dir_tail(state: &mut PlayerState, dir: i32) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    r.direction = dir;
    // compositeBackArm / compositeFrontArm rotations (not in the record) flip in the service below.
    r.item_rotation *= -1.0;
    let mounted_center_x = r.position_x + (r.width / 2) as f32;
    r.item_location_x = mounted_center_x + (mounted_center_x - r.item_location_x);
    yield_at(state, 2, service(U13_S_FLIP_ARMS))
}

/// `StartChanneling(Item item)` (pristine 53687).
fn start_channeling_item(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let row = ArgReader::args(state).item()?;
            let s = row_item(ctx, row)?.record;
            if s.channel != 0 {
                state.record.channel = 1;
                let mut c = service(U13_S_CHANNEL_WRITE);
                c.ints[1] = s.shoot;
                c.ints[2] = 0;
                return yield_at(state, 1, c);
            }
            finish(state, done())
        }
        (1, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `TryUpdateChannel(Projectile projectile)` (pristine 53699): `_channelShotCache.TryTracking(projectile)`.
fn try_update_channel(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let p = ArgReader::args(state).int()?;
            if p < 0 {
                return Err(PLAYER_ERR_TABLE); // null: pristine throws; the managed body does the same
            }
            yield_at(state, 1, svc1(U13_S_CHANNEL_READ, p))
        }
        (1, Some(h)) => {
            let (expected_type, proj_type, proj_index) = (h.ints[0], h.ints[2], h.ints[4]);
            if expected_type == proj_type {
                let mut c = service(U13_S_CHANNEL_WRITE);
                c.ints[1] = expected_type;
                c.ints[2] = proj_index;
                return yield_at(state, 2, c);
            }
            finish(state, done())
        }
        (2, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `TryCancelChannel(Projectile projectile)` (pristine 53704): `_channelShotCache.Matches(projectile)`.
fn try_cancel_channel(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let p = ArgReader::args(state).int()?;
            if p < 0 {
                return Err(PLAYER_ERR_TABLE);
            }
            yield_at(state, 1, svc1(U13_S_CHANNEL_READ, p))
        }
        (1, Some(h)) => {
            let (expected_type, expected_index) = (h.ints[0], h.ints[1]);
            let (proj_type, ai_style, proj_index, ai0) = (h.ints[2], h.ints[3], h.ints[4], h.floats[0]);
            let matches = if ai_style == 99 && ai0 == -3.0 { true } else { expected_type == proj_type && expected_index == proj_index };
            if matches {
                state.record.channel = 0;
            }
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `TryUsingFoxsparksAbility(bool normalFoxparks) -> bool` (pristine 43765). The projectile writes and the sound are
/// service 213112 (run after the player changes; neither reads the other).
fn try_using_foxsparks(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let normal = ArgReader::args(state).bool()?;
            let who = state.record.who_am_i;
            for i in 0..PROJECTILE_SLOTS as i32 {
                let p = ctx.projectile(i).ok_or(PLAYER_ERR_TABLE)?;
                if p.active != 0 && p.owner == who && ((normal && p.projectile_type == 1094) || (!normal && p.projectile_type == 1113)) {
                    state.record.channel = 1;
                    item_use::set_dummy_item_time(&mut state.record, 2);
                    return yield_at(state, 1, svc1(U13_S_FOXSPARKS, i));
                }
            }
            finish(state, OutWriter::done().bool(false).build()?)
        }
        (1, Some(_)) => finish(state, OutWriter::done().bool(true).build()?),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheckWrapped (pristine 32104). scratch[0] = num, scratch[1] = num2.

fn item_check_wrapped(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let mut host = host;
    loop {
        let h = host.take();
        match state.phase {
            0 => {
                let r = &state.record;
                let mut mask = Q_SMART_SELECT_POINTER | Q_SMART_CURSOR;
                if r.control_left == 0 && r.control_right == 0 && r.control_up == 0 && r.control_down == 0 {
                    mask |= Q_USING_GAMEPAD | Q_THUMBSTICK_IDLE;
                }
                state.scratch[2] = mask;
                return yield_at(state, 1, query(mask));
            }
            1 => {
                let bits = need(h)?.int_value;
                let mask = state.scratch[2];
                let num = mask & Q_USING_GAMEPAD != 0 && bits & Q_USING_GAMEPAD != 0 && bits & Q_SMART_CURSOR != 0 && bits & Q_THUMBSTICK_IDLE != 0;
                state.scratch[0] = num as i32;
                state.scratch[3] = bits;
                if num {
                    return yield_at(state, 2, OutWriter::call(PLAYER_CALL_FORCE_FORWARD_CURSOR).bool(true).build()?);
                }
                state.phase = 3;
            }
            2 => {
                // Main.SmartCursorIsUsed is read again after ForceForwardCursor.
                return yield_at(state, 3, query(Q_SMART_SELECT_POINTER | Q_SMART_CURSOR));
            }
            3 => {
                let bits = match h {
                    Some(h) => h.int_value,
                    None => state.scratch[3],
                };
                let num2 = bits & Q_SMART_SELECT_POINTER != 0 && bits & Q_SMART_CURSOR == 0;
                state.scratch[1] = num2 as i32;
                if num2 {
                    return yield_at(state, 4, OutWriter::call(PLAYER_CALL_FORCE_SMART_SELECT_CURSOR).bool(true).build()?);
                }
                state.phase = 4;
            }
            4 => return yield_at(state, 5, svc1(U13_S_LOCK_ON, 0)),
            5 => return yield_at(state, 6, OutWriter::call_entry(PLAYER_ENTRY_ITEM_CHECK).build()?),
            6 => return yield_at(state, 7, svc1(U13_S_LOCK_ON, 1)),
            7 => {
                if state.scratch[1] != 0 {
                    return yield_at(state, 8, OutWriter::call(PLAYER_CALL_FORCE_SMART_SELECT_CURSOR).bool(false).build()?);
                }
                state.phase = 8;
            }
            8 => {
                if state.scratch[0] != 0 {
                    return yield_at(state, 9, OutWriter::call(PLAYER_CALL_FORCE_FORWARD_CURSOR).bool(false).build()?);
                }
                state.phase = 9;
            }
            9 => {
                if state.record.item_animation == 0 {
                    return yield_at(state, 10, call1(PLAYER_CALL_CLONE_TO_LAST_VISUALIZED, held_row(state)));
                }
                return finish(state, done());
            }
            10 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_ManageRightClickFeatures (pristine 31831) + ..._ShieldRaise (32011).
// scratch[0] = flag, scratch[1] = flag2, scratch[2] = query bits, scratch[3] = num, scratch[4] = sound type.

fn manage_right_click(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut host = host;
    loop {
        let h = host.take();
        let row = held_row(state);
        match state.phase {
            0 => {
                let r = &state.record;
                let prefix = state.facts.selected_item != 58 && r.control_use_tile != 0 && is_my(state) && r.tile_interaction_happened == 0 && r.release_use_item != 0 && r.control_use_item == 0 && r.mouse_interface == 0;
                let mut mask = Q_MOUSE_RIGHT_RELEASE | Q_JUST_PRESSED_RIGHT;
                if prefix {
                    mask |= Q_CAPTURE | Q_HOVERING | Q_PENDING_INV;
                }
                if state.facts.mount_active() {
                    mask |= Q_MOUNT_DISMOUNTS_ON_USE;
                }
                state.scratch[0] = prefix as i32;
                return yield_at(state, 1, query(mask));
            }
            1 => {
                let bits = need(h)?.int_value;
                state.scratch[2] = bits;
                let release = bits & Q_MOUSE_RIGHT_RELEASE != 0;
                let flag = state.scratch[0] != 0 && bits & Q_CAPTURE == 0 && (!release || bits & Q_HOVERING == 0) && bits & Q_PENDING_INV == 0;
                let item = row_item(ctx, row)?;
                let mut flag2 = flag;
                if !item.set(PLAYER_ITEM_SET_ALLOW_REPEATED_RIGHT_CLICK) && !release {
                    flag2 = false;
                }
                state.scratch[0] = flag as i32;
                state.scratch[1] = flag2 as i32;
                let r = &state.record;
                if flag2 && r.alt_function_use == 0 && r.item_time == 0 && r.item_animation == 0 {
                    let (num, t) = right_click_cycle(item.record.type_);
                    if num != -1 {
                        state.record.release_use_tile = 0;
                        state.scratch[3] = num;
                        state.scratch[4] = t;
                        return yield_at(state, 2, service(U13_S_MOUSE_RIGHT_RELEASE_OFF));
                    }
                }
                state.phase = 5;
            }
            2 => return yield_at(state, 3, sound(state.scratch[4], -1, -1)),
            3 => {
                let mut c = service(U13_S_CHANGE_ITEM_TYPE);
                c.ints[1] = row;
                c.ints[2] = state.scratch[3];
                return yield_at(state, 5, c);
            }
            5 => {
                let flag2 = state.scratch[1] != 0;
                let item = row_item(ctx, row)?;
                let s = item.record;
                let r = &mut state.record;
                for t in [3384, 3858, 4673, 5667, 6174] {
                    if flag2 && r.alt_function_use == 0 && s.type_ == t {
                        r.alt_function_use = 1;
                        r.control_use_item = 1;
                    }
                }
                if flag2 && r.alt_function_use == 0 && s.type_ == 3852 && r.item_animation == 0 {
                    r.alt_function_use = 1;
                    r.control_use_item = 1;
                }
                if flag2 && r.alt_function_use == 0 && s.shoot > 0 {
                    return yield_at(state, 6, svc1(U13_S_PROJ_SETS, s.shoot));
                }
                state.phase = 6;
            }
            6 => {
                let flag2 = state.scratch[1] != 0;
                let item = row_item(ctx, row)?;
                let s = item.record;
                if let Some(h) = h {
                    let bits = h.int_value;
                    if bits & PS_OUT_OF_RANGE != 0 {
                        return Err(PLAYER_ERR_TABLE); // pristine indexes the set and throws
                    }
                    let r = &mut state.record;
                    if flag2 && r.alt_function_use == 0 && s.shoot > 0 && bits & PS_TURRET != 0 {
                        r.alt_function_use = 1;
                        r.control_use_item = 1;
                    }
                    if flag2 && r.alt_function_use == 0 && s.shoot > 0 && bits & PS_MINION_TARGETING != 0 {
                        r.alt_function_use = 1;
                        r.control_use_item = 1;
                    }
                }
                let r = &mut state.record;
                if flag2 && r.alt_function_use == 0 && s.shoot > 0 && item.set(PLAYER_ITEM_SET_IS_A_KITE) && (s.hold_style == 1 || item.set(PLAYER_ITEM_SET_PLACE_TILE_ON_ALT_USE)) {
                    r.alt_function_use = 1;
                    r.control_use_item = 1;
                }
                if flag2 && r.alt_function_use == 0 && s.make_npc > 0 && r.item_animation == 0 && item.set(PLAYER_ITEM_SET_PLACE_TILE_ON_ALT_USE) {
                    r.alt_function_use = 1;
                    r.control_use_item = 1;
                }
                if r.control_use_item == 0 && r.alt_function_use == 1 {
                    r.alt_function_use = 0;
                }
                // TryingToUseItem() is false for any other player without reading anything else.
                if is_my(state) {
                    return yield_at(state, 7, OutWriter::call(PLAYER_CALL_TRYING_TO_USE_ITEM).build()?);
                }
                state.phase = 10;
            }
            7 => {
                let trying = need(h)?.bool_value != 0;
                let held = row_item(ctx, row)?.record;
                if trying && state.facts.mount_active() && state.scratch[2] & Q_MOUNT_DISMOUNTS_ON_USE != 0 && held.mount_type != state.facts.mount_type {
                    return yield_at(state, 8, call(PLAYER_CALL_MOUNT_TRY_EARLY_DISMOUNT));
                }
                state.phase = 10;
            }
            8 => {
                if state.facts.mount_active() {
                    state.record.control_use_item = 0;
                }
                state.phase = 10;
            }
            10 => {
                // ItemCheck_ManageRightClickFeatures_ShieldRaise(flag).
                let mut mouse_right = state.scratch[2] & Q_JUST_PRESSED_RIGHT != 0;
                let mut general = state.scratch[0] != 0;
                let held = row_item(ctx, row)?.record;
                let my = is_my(state);
                let mount_active = state.facts.mount_active();
                let r = &mut state.record;
                if !my {
                    mouse_right = r.shield_raised != 0;
                    general = r.shield_raised != 0;
                }
                let mut should_guard = false;
                let flag = held.type_ == 3823 || held.type_ == 4760;
                if (general & flag) && r.has_raisable_shield != 0 && !mount_active && ((r.item_animation == 0) | mouse_right) {
                    should_guard = true;
                }
                state.scratch[0] = should_guard as i32;
                if r.shield_parry_cooldown > 0 {
                    r.shield_parry_cooldown -= 1;
                    if r.shield_parry_cooldown == 0 {
                        let (cx, cy) = r.center();
                        return yield_at(state, 11, sound(25, cx as i32, cy as i32));
                    }
                }
                state.phase = 12;
            }
            11 => return yield_at(state, 12, presentation(U13_P_SHIELD_DUST)),
            12 => {
                let r = &mut state.record;
                if r.shield_parry_time_left > 0 {
                    r.shield_parry_time_left += 1;
                    if r.shield_parry_time_left > 20 {
                        r.shield_parry_time_left = 0;
                    }
                }
                let should_guard = state.scratch[0] != 0;
                try_toggling_shield(r, should_guard);
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// The right-click item cycles of `ItemCheck_ManageRightClickFeatures`: (new type or -1, legacy sound type).
fn right_click_cycle(t: i32) -> (i32, i32) {
    match t {
        5324 => (5329, 22),
        5329 => (5330, 22),
        5330 => (5324, 22),
        4346 => (5391, 22),
        5391 => (4346, 22),
        5325 => (4131, 7),
        4131 => (5325, 7),
        6190 => (6195, 7),
        6195 => (6190, 7),
        5323 => (5455, 7),
        5455 => (5323, 7),
        4767 => (5453, 7),
        5453 => (4767, 7),
        5309 => (5454, 7),
        5454 => (5309, 7),
        5358 => (5360, 22),
        5360 => (5361, 22),
        5361 => (5359, 22),
        5359 => (5358, 22),
        5437 => (5358, 22),
        6168 => (6169, 22),
        6169 => (6193, 22),
        6193 => (6194, 22),
        6194 => (6168, 22),
        2611 => (5526, 7),
        5526 => (2611, 7),
        _ => (-1, 7),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck (pristine 43007). Locals across yields: scratch[0] = the held item's row, scratch[1] = weaponDamage,
// scratch[2] = IC_F_* flags, scratch[3] = loop counter / flag7, scratch[4] = the snake-band sItem row, scratch[5] = the
// ProjectileID.Sets bits of item.shoot, scratch[6] / scratch[7] = immune / immuneTime saved across Spawn,
// scratch_f[0] = heightOffsetHitboxCenter (mountOffset), extra[0..4] = heldItemFrame.

const IC_F_FAST: i32 = 1 << 0; // flag (fast use)
const IC_F_SKIP_CONSUME: i32 = 1 << 1; // context.SkipItemConsumption
const IC_F_FLAG2: i32 = 1 << 2; // the use started
const IC_F_FLAG3: i32 = 1 << 3; // minion alt feature
const IC_F_FLAG4: i32 = 1 << 4; // Foxsparks ability used
const IC_F_FLAG5: i32 = 1 << 5; // keep channelling

const IC_START: u16 = 0;
const IC_QUERY: u16 = 1;
const IC_BAIT: u16 = 2;
const IC_AMMO_ICON: u16 = 3;
const IC_MOUNT: u16 = 4;
const IC_DAMAGE: u16 = 5;
const IC_AUTO: u16 = 6;
const IC_HACK: u16 = 7;
const IC_CLAMP: u16 = 8;
const IC_REVOLVER: u16 = 9;
const IC_REVOLVER_CRIT: u16 = 10;
const IC_GEM: u16 = 11;
const IC_GEM_SHOOT: u16 = 12;
const IC_SNAKE: u16 = 13;
const IC_SNAKE_SETS: u16 = 14;
const IC_SNAKE_SCAN: u16 = 15;
const IC_SNAKE_DAMAGE: u16 = 16;
const IC_SNAKE_SHOOT: u16 = 17;
const IC_USE: u16 = 20;
const IC_USE_QUERY: u16 = 21;
const IC_TRY_START: u16 = 22;
const IC_POTION: u16 = 23;
const IC_MANA_BUFF: u16 = 24;
const IC_PET_SETS: u16 = 25;
const IC_PET_BUFFS: u16 = 26;
const IC_MOUNT_SET: u16 = 27;
const IC_FOX: u16 = 28;
const IC_FOX_DONE: u16 = 29;
const IC_ACTUAL: u16 = 30;
const IC_FLAG5: u16 = 31;
const IC_FLAG5_QUERY: u16 = 32;
const IC_ANIM_DEC: u16 = 33;
const IC_PENDING: u16 = 34;
const IC_AIR: u16 = 35;
const IC_AIR_DONE: u16 = 36;
const IC_TIME: u16 = 37;
const IC_FRAME: u16 = 38;
const IC_FRAME_DONE: u16 = 39;
const IC_FOOD: u16 = 40;
const IC_DRINK: u16 = 41;
const IC_OWNER: u16 = 42;
const IC_OWNER_DONE: u16 = 43;
const IC_EFFECTS: u16 = 44;
const IC_HAIR: u16 = 45;
const IC_HEAL: u16 = 46;
const IC_HEAL_DONE: u16 = 47;
const IC_BUFF: u16 = 48;
const IC_BUFF_DONE: u16 = 49;
const IC_678: u16 = 50;
const IC_678_GOOD: u16 = 51;
const IC_678_NORMAL: u16 = 52;
const IC_MIRROR: u16 = 55;
const IC_MIRROR_TIME: u16 = 56;
const IC_MIRROR_HOOKS: u16 = 57;
const IC_MIRROR_SPAWN: u16 = 58;
const IC_MIRROR_AFTER: u16 = 59;
const IC_CONCH: u16 = 60;
const IC_CONCH_DUST: u16 = 61;
const IC_DEMON: u16 = 62;
const IC_DEMON_DUST: u16 = 63;
const IC_SHELL: u16 = 64;
const IC_SHELL_TIME: u16 = 65;
const IC_RECALL: u16 = 66;
const IC_RECALL_HOOKS: u16 = 67;
const IC_RECALL_SPAWN: u16 = 68;
const IC_RECALL_AFTER: u16 = 69;
const IC_RECALL_STACK: u16 = 70;
const IC_RETURN: u16 = 71;
const IC_RETURN_TP: u16 = 72;
const IC_RETURN_AFTER: u16 = 73;
const IC_RETURN_STACK: u16 = 74;
const IC_TELE: u16 = 75;
const IC_TELE_STACK: u16 = 76;
const IC_GENDER: u16 = 77;
const IC_GENDER_VOICE: u16 = 78;
const IC_GENDER_STACK: u16 = 79;
const IC_LAST_VIS: u16 = 80;
const IC_LAST_VIS_CMP: u16 = 81;
const IC_WAND: u16 = 82;
const IC_CONSUME: u16 = 83;
const IC_CONSUME_DONE: u16 = 84;
const IC_MOUSE: u16 = 85;
const IC_ELSE_OWNER: u16 = 86;
const IC_ELSE_OWNER_Q: u16 = 87;
const IC_ELSE_OWNER_DONE: u16 = 88;
const IC_TAIL: u16 = 89;
const IC_END: u16 = 90;

/// The buffs of item 678 (the Red Potion) in `getGoodWorld`: `Main.rand.Next(18)` picks one.
const RED_POTION_GOOD_BUFFS: [i32; 18] = [16, 111, 114, 8, 105, 17, 116, 5, 113, 7, 6, 104, 115, 2, 9, 3, 117, 1];
/// The buffs of item 678 otherwise.
const RED_POTION_BUFFS: [i32; 11] = [20, 22, 23, 24, 30, 31, 32, 33, 35, 36, 68];

fn flags(state: &PlayerState, f: i32) -> bool {
    state.scratch[2] & f != 0
}

fn set_flag(state: &mut PlayerState, f: i32, value: bool) {
    if value {
        state.scratch[2] |= f;
    } else {
        state.scratch[2] &= !f;
    }
}

fn draw(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| PLAYER_ERR_RNG)
}

fn item_check(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut host = host;
    loop {
        let h = host.take();
        let row = state.scratch[0];
        let my = is_my(state);
        let who = state.record.who_am_i;
        match state.phase {
            IC_START => {
                state.record.pending_item_reuse = 0;
                let r = &mut state.record;
                if r.frozen != 0 || r.webbed != 0 || r.stoned != 0 {
                    r.channel = 0;
                    r.item_animation_max = 0;
                    r.item_animation = 0;
                    return finish(state, done());
                }
                state.scratch_f[0] = state.facts.height_offset_hitbox_center();
                // `Item item = inventory[selectedItem]`: the host pins that object as loose row 59 (PlayerBridge.RunNative),
                // so `item` stays the original object if a CALL replaces the slot; without it, the held row.
                let row = if ctx.item(PLAYER_ITEM_ROW_LOOSE_0).is_some() { PLAYER_ITEM_ROW_LOOSE_0 } else { held_row(state) };
                row_item(ctx, row)?;
                state.scratch[0] = row;
                state.scratch[2] = 0;
                if my {
                    return yield_at(state, IC_QUERY, query(Q_FAST_USE));
                }
                state.phase = IC_MOUNT;
            }
            IC_QUERY => {
                if need(h)?.int_value & Q_FAST_USE != 0 {
                    state.record.control_use_item = 1;
                    set_flag(state, IC_F_FAST, true);
                }
                let s = row_item(ctx, row)?.record;
                if state.record.cursor_item_icon_enabled == 0 && s.stack > 0 && s.fishing_pole > 0 {
                    return yield_at(state, IC_BAIT, OutWriter::call_entry(PLAYER_ENTRY_FISHING_GET_BAIT).build()?);
                }
                state.phase = IC_AMMO_ICON;
            }
            IC_BAIT => {
                let mut o = ArgReader::outputs(need(h)?);
                let _bait_power = o.int()?;
                let bait_type = o.int()?;
                if bait_type > 0 {
                    let r = &mut state.record;
                    r.cursor_item_icon_enabled = 1;
                    r.cursor_item_icon_id = bait_type;
                    r.cursor_item_icon_push = 6;
                }
                state.phase = IC_AMMO_ICON;
            }
            IC_AMMO_ICON => {
                let s = row_item(ctx, row)?.record;
                if state.record.cursor_item_icon_enabled == 0 && s.stack > 0 && (s.type_ == 779 || s.type_ == 5134) {
                    for k in (54..58).chain(0..54) {
                        if k == 0 && state.record.cursor_item_icon_enabled != 0 {
                            break;
                        }
                        let it = row_item(ctx, k)?.record;
                        if it.ammo == s.use_ammo && it.stack > 0 {
                            let r = &mut state.record;
                            r.cursor_item_icon_enabled = 1;
                            r.cursor_item_icon_id = it.type_;
                            r.cursor_item_icon_push = 10;
                            break;
                        }
                    }
                }
                state.phase = IC_MOUNT;
            }
            IC_MOUNT => return yield_at(state, IC_DAMAGE, OutWriter::call_entry(PLAYER_ENTRY_HANDLE_MOUNT).build()?),
            IC_DAMAGE => return yield_at(state, IC_AUTO, OutWriter::call_entry(PLAYER_ENTRY_GET_WEAPON_DAMAGE).item(row).build()?),
            IC_AUTO => {
                state.scratch[1] = ArgReader::outputs(need(h)?).int()?;
                return yield_at(state, IC_HACK, OutWriter::call_entry(PLAYER_ENTRY_AUTO_REUSE_LOGIC).item(row).build()?);
            }
            IC_HACK => return yield_at(state, IC_CLAMP, OutWriter::call_entry(PLAYER_ENTRY_HACK_HOLD_STYLES).item(row).build()?),
            IC_CLAMP => {
                let r = &mut state.record;
                if r.item_animation < 0 {
                    r.item_animation = 0;
                }
                if r.item_time < 0 {
                    r.item_time = 0;
                }
                if r.item_animation == 0 {
                    r.item_animation_max = 0;
                }
                if r.item_animation == 0 && r.reuse_delay > 0 {
                    apply_reuse_delay_on(r);
                }
                return yield_at(state, IC_REVOLVER, OutWriter::call_entry(PLAYER_ENTRY_UPDATE_PLACEMENT_PREVIEW).item(row).build()?);
            }
            IC_REVOLVER => {
                let s = row_item(ctx, row)?.record;
                let r = &mut state.record;
                if r.item_animation == 0 && r.alt_function_use == 2 {
                    r.alt_function_use = 0;
                }
                if s.type_ == 2269 {
                    if r.item_animation > 0 && r.control_use_item == 0 {
                        r.item_animation -= 1;
                        r.item_time -= 1;
                        if r.item_animation <= 0 {
                            r.item_animation = 0;
                        }
                        if r.item_time < 0 {
                            r.item_time = 0;
                        }
                        r.revolver_crit_chance_bonus += 1;
                    } else if draw(rng, 3)? == 0 {
                        r.revolver_crit_chance_bonus -= 2;
                    }
                    return yield_at(state, IC_REVOLVER_CRIT, svc1(U13_S_PREFIX_CRIT, row));
                }
                if draw(rng, 3)? == 0 {
                    r.revolver_crit_chance_bonus -= 2;
                }
                state.phase = IC_GEM;
            }
            IC_REVOLVER_CRIT => {
                let crt = need(h)?.int_value;
                let s = row_item(ctx, row)?.record;
                let r = &mut state.record;
                r.revolver_crit_chance_bonus = clamp(s.crit + r.revolver_crit_chance_bonus, crt, 20 + crt) - s.crit;
                state.phase = IC_GEM;
            }
            IC_GEM => {
                if my {
                    let s = row_item(ctx, row)?.record;
                    let t = s.type_;
                    if (t.wrapping_sub(739) as u32) <= 5 || t == 3377 {
                        return yield_at(state, IC_GEM_SHOOT, OutWriter::call_entry(PLAYER_ENTRY_PACK_GEM_STAFF_FEATURES).int(s.shoot).build()?);
                    }
                }
                state.phase = IC_SNAKE;
            }
            IC_GEM_SHOOT => {
                let ai_state = ArgReader::outputs(need(h)?).float()?;
                let r = &state.record;
                // new Projectile.GemStaffFeatures(aiState).ArPenSpread: bit 5 of the float's bits.
                if ai_state.to_bits() & (1 << 5) != 0 && r.item_animation == r.item_animation_max / 2 && r.item_animation > 0 {
                    return yield_at(state, IC_SNAKE, shoot_call(who, row, state.scratch[1])?);
                }
                state.phase = IC_SNAKE;
            }
            IC_SNAKE => {
                if my && state.record.acc_snake_band != 0 {
                    let s = row_item(ctx, row)?.record;
                    let r = &state.record;
                    if r.repeat_whip_swings % 3 == 0 && r.item_animation == (r.item_animation_max as f32 * 0.5) as i32 && r.item_animation > 0 && s.shoot > 0 {
                        return yield_at(state, IC_SNAKE_SETS, svc1(U13_S_PROJ_SETS, s.shoot));
                    }
                }
                state.phase = IC_USE;
            }
            IC_SNAKE_SETS => {
                let bits = need(h)?.int_value;
                if bits & PS_OUT_OF_RANGE != 0 {
                    return Err(PLAYER_ERR_TABLE);
                }
                if bits & PS_WHIP == 0 {
                    state.phase = IC_USE;
                    continue;
                }
                state.scratch[4] = row;
                if state.record.max_tag_effects > 1 {
                    state.scratch[3] = state.facts.selected_item + 1;
                    state.phase = IC_SNAKE_SCAN;
                } else {
                    state.phase = IC_SNAKE_DAMAGE;
                }
            }
            IC_SNAKE_SCAN => {
                if let Some(h) = h {
                    let bits = h.int_value;
                    if bits & PS_OUT_OF_RANGE != 0 {
                        return Err(PLAYER_ERR_TABLE);
                    }
                    if bits & PS_WHIP != 0 {
                        state.scratch[4] = state.scratch[3];
                        state.phase = IC_SNAKE_DAMAGE;
                        continue;
                    }
                    state.scratch[3] += 1;
                }
                let mut k = state.scratch[3];
                while k < 50 {
                    let it = row_item(ctx, k)?;
                    if !it.set(PLAYER_ITEM_SET_IS_AIR) && it.record.shoot >= 0 {
                        state.scratch[3] = k;
                        return yield_at(state, IC_SNAKE_SCAN, svc1(U13_S_PROJ_SETS, it.record.shoot));
                    }
                    k += 1;
                }
                state.phase = IC_SNAKE_DAMAGE;
            }
            IC_SNAKE_DAMAGE => return yield_at(state, IC_SNAKE_SHOOT, OutWriter::call_entry(PLAYER_ENTRY_GET_WEAPON_DAMAGE).item(state.scratch[4]).build()?),
            IC_SNAKE_SHOOT => {
                let damage = ArgReader::outputs(need(h)?).int()?;
                return yield_at(state, IC_USE, shoot_call(who, state.scratch[4], damage)?);
            }
            IC_USE => {
                let s = row_item(ctx, row)?.record;
                let r = &state.record;
                if r.control_use_item != 0 && r.release_use_item != 0 && r.item_animation == 0 && s.use_style != 0 {
                    return yield_at(state, IC_USE_QUERY, query(Q_BUFFERED));
                }
                state.phase = IC_FLAG5;
            }
            IC_USE_QUERY => {
                if need(h)?.int_value & Q_BUFFERED != 0 {
                    state.phase = IC_FLAG5;
                    continue;
                }
                let s = row_item(ctx, row)?.record;
                let r = &mut state.record;
                if r.alt_function_use == 1 {
                    r.alt_function_use = 2;
                }
                if s.shoot == 0 {
                    r.item_rotation = 0.0;
                }
                return yield_at(state, IC_TRY_START, OutWriter::call_entry(PLAYER_ENTRY_TRY_START_USE).item(row).bool(false).build()?);
            }
            IC_TRY_START => {
                let mut flag2 = ArgReader::outputs(need(h)?).bool()?;
                if my {
                    if flag2 != (state.record.last_item_use_attempt_success != 0) {
                        state.record.last_item_use_attempt_success = flag2 as u8;
                        set_flag(state, IC_F_FLAG2, flag2);
                        return yield_at(state, IC_POTION, net_send(13, who));
                    }
                } else {
                    flag2 &= state.record.last_item_use_attempt_success != 0;
                }
                set_flag(state, IC_F_FLAG2, flag2);
                state.phase = IC_POTION;
            }
            IC_POTION => {
                let s = row_item(ctx, row)?.record;
                if (s.potion != 0) & flags(state, IC_F_FLAG2) {
                    return yield_at(state, IC_MANA_BUFF, OutWriter::call_entry(PLAYER_ENTRY_APPLY_POTION_DELAY).item(row).build()?);
                }
                state.phase = IC_MANA_BUFF;
            }
            IC_MANA_BUFF => {
                let s = row_item(ctx, row)?.record;
                if ((s.mana > 0) & flags(state, IC_F_FLAG2)) && my && s.buff_type != 0 && s.buff_time != 0 {
                    return yield_at(state, IC_PET_SETS, add_buff(s.buff_type, s.buff_time));
                }
                state.phase = IC_PET_SETS;
            }
            IC_PET_SETS => {
                let s = row_item(ctx, row)?.record;
                if s.shoot > 0 {
                    return yield_at(state, IC_PET_BUFFS, svc1(U13_S_PROJ_SETS, s.shoot));
                }
                state.scratch[5] = 0;
                state.phase = IC_PET_BUFFS;
            }
            IC_PET_BUFFS => {
                if let Some(h) = h {
                    if h.int_value & PS_OUT_OF_RANGE != 0 {
                        return Err(PLAYER_ERR_TABLE);
                    }
                    state.scratch[5] = h.int_value;
                }
                let s = row_item(ctx, row)?.record;
                if s.shoot <= 0 || state.scratch[5] & PS_MINION_TARGETING == 0 || state.record.alt_function_use != 2 {
                    return yield_at(state, IC_MOUNT_SET, OutWriter::call_entry(PLAYER_ENTRY_APPLY_PET_BUFFS).item(row).build()?);
                }
                state.phase = IC_MOUNT_SET;
            }
            IC_MOUNT_SET => {
                let s = row_item(ctx, row)?.record;
                if (my && state.record.grav_dir == 1.0 && s.mount_type != -1) & flags(state, IC_F_FLAG2) {
                    return yield_at(state, IC_FOX, call1(PLAYER_CALL_MOUNT_SET_MOUNT, s.mount_type));
                }
                state.phase = IC_FOX;
            }
            IC_FOX => {
                let s = row_item(ctx, row)?.record;
                let flag3 = s.shoot > 0 && state.scratch[5] & PS_MINION_TARGETING != 0 && state.record.alt_function_use == 2;
                set_flag(state, IC_F_FLAG3, flag3);
                set_flag(state, IC_F_FLAG4, false);
                if (!flag3 & flags(state, IC_F_FLAG2)) && my && (s.shoot == 1094 || s.shoot == 1113) {
                    return yield_at(state, IC_FOX_DONE, OutWriter::call_entry(PLAYER_ENTRY_TRY_USING_FOXSPARKS_ABILITY).bool(s.shoot == 1094).build()?);
                }
                state.phase = IC_FOX_DONE;
            }
            IC_FOX_DONE => {
                if let Some(h) = h {
                    let used = ArgReader::outputs(h).bool()?;
                    set_flag(state, IC_F_FLAG4, used);
                }
                let s = row_item(ctx, row)?.record;
                let (flag3, flag4, flag2) = (flags(state, IC_F_FLAG3), flags(state, IC_F_FLAG4), flags(state, IC_F_FLAG2));
                let sets = state.scratch[5];
                // item.shoot < ProjectileID.Count: the sets service answers PS_OUT_OF_RANGE (no pet bits) past it.
                if ((!flag4 && !flag3) & flag2) && my && s.shoot >= 0 && sets & PS_OUT_OF_RANGE == 0 && (sets & (PS_LIGHT_PET | PS_PROJ_PET) != 0) {
                    return yield_at(state, IC_ACTUAL, OutWriter::call_entry(PLAYER_ENTRY_FREE_UP_PETS_AND_MINIONS).item(row).build()?);
                }
                state.phase = IC_ACTUAL;
            }
            IC_ACTUAL => {
                if !flags(state, IC_F_FLAG4) & flags(state, IC_F_FLAG2) {
                    return yield_at(state, IC_FLAG5, OutWriter::call_entry(PLAYER_ENTRY_START_ACTUAL_USE).item(row).build()?);
                }
                state.phase = IC_FLAG5;
            }
            IC_FLAG5 => {
                let item = row_item(ctx, row)?;
                let r = &state.record;
                let mut flag5 = r.control_use_item != 0;
                if state.facts.mount_active() && state.facts.mount_type == 8 {
                    flag5 = r.control_use_item != 0 || r.control_use_tile != 0;
                }
                if item.set(PLAYER_ITEM_SET_IS_A_KITE) {
                    flag5 = r.control_use_tile != 0;
                }
                set_flag(state, IC_F_FLAG5, flag5);
                let mask = if my { Q_PENDING_INV | Q_BUFFERED } else { Q_BUFFERED };
                return yield_at(state, IC_FLAG5_QUERY, query(mask));
            }
            IC_FLAG5_QUERY => {
                let bits = need(h)?.int_value;
                let mut flag5 = flags(state, IC_F_FLAG5);
                if my && bits & Q_PENDING_INV != 0 {
                    flag5 = false;
                }
                if bits & Q_BUFFERED != 0 {
                    flag5 = false;
                }
                if !flag5 {
                    state.record.channel = 0;
                }
                if state.record.item_animation > 0 {
                    let s = row_item(ctx, row)?.record;
                    if s.mana > 0 {
                        return yield_at(state, IC_ANIM_DEC, OutWriter::call_entry(PLAYER_ENTRY_APPLY_MANA_REGEN_DELAY).item(row).build()?);
                    }
                    state.phase = IC_ANIM_DEC;
                } else {
                    state.phase = IC_AIR;
                }
            }
            IC_ANIM_DEC => {
                state.record.item_animation -= 1;
                if state.record.item_animation == 0 && my {
                    return yield_at(state, IC_PENDING, service(U13_S_FAST_USE_END));
                }
                state.phase = IC_PENDING;
            }
            IC_PENDING => {
                let r = &mut state.record;
                if r.item_animation == 0 && r.reuse_delay == 0 && r.control_use_item != 0 && r.release_use_item != 0 {
                    r.pending_item_reuse = 1;
                }
                state.phase = IC_AIR;
            }
            IC_AIR => {
                let item = row_item(ctx, row)?;
                if state.record.item_animation == 0 && item.set(PLAYER_ITEM_SET_IS_AIR) && item.record.type_ != 0 {
                    return yield_at(state, IC_AIR_DONE, call1(PLAYER_CALL_ITEM_TURN_TO_AIR, row));
                }
                state.phase = IC_TIME;
            }
            IC_AIR_DONE => {
                state.record.pending_item_reuse = 0;
                state.phase = IC_TIME;
            }
            IC_TIME => {
                let s = row_item(ctx, row)?.record;
                let r = &mut state.record;
                r.release_use_item = (r.control_use_item == 0) as u8;
                if r.chlorophyte_blade_counter > 0 {
                    r.chlorophyte_blade_counter -= 1;
                }
                if r.item_time > 0 {
                    r.item_time -= 1;
                    if r.item_time == 0 && my && r.just_dropped_an_item == 0 && r.is_allowed_to_hold_items != 0 && (s.type_ == 65 || s.type_ == 724 || s.type_ == 989) {
                        return yield_at(state, IC_FRAME, OutWriter::call(PLAYER_CALL_EMIT_MAX_MANA_EFFECT).build()?);
                    }
                }
                state.phase = IC_FRAME;
            }
            IC_FRAME => {
                let c = OutWriter::call_entry(PLAYER_ENTRY_ANIMATE_AND_GET_ITEM_FRAME).float(state.scratch_f[0]).item(row).build()?;
                return yield_at(state, IC_FRAME_DONE, c);
            }
            IC_FRAME_DONE => {
                let rect = ArgReader::outputs(need(h)?).rect()?;
                let mut extra = state.extra;
                extra[..4].copy_from_slice(&rect);
                state.extra = extra;
                let r = &state.record;
                if r.just_dropped_an_item == 0 && r.is_allowed_to_hold_items != 0 {
                    return yield_at(state, IC_FOOD, OutWriter::call(PLAYER_CALL_EMIT_HELD_ITEM_LIGHT).item(row).build()?);
                }
                state.phase = IC_ELSE_OWNER;
            }
            IC_FOOD => return yield_at(state, IC_DRINK, OutWriter::call(PLAYER_CALL_EMIT_FOOD_PARTICLES).item(row).build()?),
            IC_DRINK => return yield_at(state, IC_OWNER, OutWriter::call(PLAYER_CALL_EMIT_DRINK_PARTICLES).item(row).build()?),
            IC_OWNER => {
                if my {
                    return yield_at(state, IC_OWNER_DONE, owner_only_call(state, row)?);
                }
                state.phase = IC_EFFECTS;
            }
            IC_OWNER_DONE => {
                let skip = ArgReader::outputs(need(h)?).bool()?;
                set_flag(state, IC_F_SKIP_CONSUME, skip);
                state.phase = IC_EFFECTS;
            }
            IC_EFFECTS => {
                // A registered hook replaces the use effects for its item type (platform step 0b, `player::hooks`).
                if !super::hooks::USE_HOOKS.is_empty() {
                    let t = row_item(ctx, row)?.record.type_;
                    if let Some(hook) = super::hooks::USE_HOOKS.get(t) {
                        super::hooks::save_frame(state);
                        match super::hooks::start(t, hook, state, ctx, rng)? {
                            Some(c) => return Ok(c),
                            None => {
                                super::hooks::restore_frame(state);
                                state.phase = IC_LAST_VIS;
                                continue;
                            }
                        }
                    }
                }
                let r = &state.record;
                state.phase = if item_use::item_time_is_zero(r) && r.item_animation > 0 { IC_HAIR } else { IC_MIRROR };
            }
            super::hooks::HOOK_PHASE..=super::hooks::HOOK_PHASE_END => {
                let hook = super::hooks::USE_HOOKS.get(super::hooks::key(state)).ok_or(PLAYER_ERR_BAD_STATE)?;
                if let Some(c) = super::hooks::step(hook, state, h, ctx, rng)? {
                    return Ok(c);
                }
                super::hooks::restore_frame(state);
                state.phase = IC_LAST_VIS;
            }
            IC_HAIR => {
                let s = row_item(ctx, row)?.record;
                if s.hair_dye >= 0 {
                    item_use::apply_item_time(&mut state.record, &s);
                    if my {
                        state.record.hair_dye = s.hair_dye as u8;
                        return yield_at(state, IC_HEAL, net_send(4, who));
                    }
                }
                state.phase = IC_HEAL;
            }
            IC_HEAL => {
                let s = row_item(ctx, row)?.record;
                if s.heal_life > 0 || s.heal_mana > 0 {
                    return yield_at(state, IC_HEAL_DONE, OutWriter::call_entry(PLAYER_ENTRY_APPLY_LIFE_AND_OR_MANA).item(row).build()?);
                }
                state.phase = IC_BUFF;
            }
            IC_HEAL_DONE => {
                apply_time(state, ctx, row)?;
                let s = row_item(ctx, row)?.record;
                if my && s.type_ == 126 && state.record.breath == 0 {
                    return yield_at(state, IC_BUFF, svc1(U13_S_ACHIEVEMENT, 25));
                }
                state.phase = IC_BUFF;
            }
            IC_BUFF => {
                let s = row_item(ctx, row)?.record;
                if s.buff_type > 0 {
                    if my && s.buff_type != 90 && s.buff_type != 27 {
                        return yield_at(state, IC_BUFF_DONE, add_buff(s.buff_type, s.buff_time));
                    }
                    apply_time(state, ctx, row)?;
                }
                state.phase = IC_678;
            }
            IC_BUFF_DONE => {
                apply_time(state, ctx, row)?;
                state.phase = IC_678;
            }
            IC_678 => {
                let s = row_item(ctx, row)?.record;
                state.phase = IC_MIRROR;
                if s.type_ == 678 {
                    apply_time(state, ctx, row)?;
                    if my {
                        state.scratch[3] = 0;
                        state.phase = if state.input.has(PLAYER_WORLD_GET_GOOD) { IC_678_GOOD } else { IC_678_NORMAL };
                    }
                }
            }
            IC_678_GOOD => {
                let k = state.scratch[3];
                if k < 3 {
                    let pick = draw(rng, 18)?;
                    let t = RED_POTION_GOOD_BUFFS.get(pick as usize).copied().unwrap_or(0);
                    state.scratch[3] = k + 1;
                    return yield_at(state, IC_678_GOOD, add_buff(t, 108000));
                }
                state.phase = IC_MIRROR;
            }
            IC_678_NORMAL => {
                let k = state.scratch[3];
                if let Some(&t) = RED_POTION_BUFFS.get(k as usize) {
                    state.scratch[3] = k + 1;
                    return yield_at(state, IC_678_NORMAL, add_buff(t, 216000));
                }
                state.phase = IC_MIRROR;
            }
            IC_MIRROR => {
                let s = row_item(ctx, row)?.record;
                if (s.type_ == 50 || s.type_ == 3124 || s.type_ == 3199 || s.type_ == 5358) && state.record.item_animation > 0 {
                    if draw(rng, 2)? == 0 {
                        return yield_at(state, IC_MIRROR_TIME, pres1(U13_P_MIRROR_DUST, 0));
                    }
                    state.phase = IC_MIRROR_TIME;
                } else {
                    state.phase = IC_CONCH;
                }
            }
            IC_MIRROR_TIME => {
                let s = row_item(ctx, row)?.record;
                if item_use::item_time_is_zero(&state.record) {
                    item_use::apply_item_time(&mut state.record, &s);
                } else if state.record.item_time == s.use_time / 2 {
                    return yield_at(state, IC_MIRROR_HOOKS, pres1(U13_P_MIRROR_DUST, 1));
                }
                state.phase = IC_CONCH;
            }
            IC_MIRROR_HOOKS => return yield_at(state, IC_MIRROR_SPAWN, OutWriter::call(PLAYER_CALL_REMOVE_ALL_GRAPPLING_HOOKS).build()?),
            IC_MIRROR_SPAWN => return yield_at(state, IC_MIRROR_AFTER, service(U13_S_SPAWN_RECALL)),
            IC_MIRROR_AFTER => return yield_at(state, IC_CONCH, pres1(U13_P_MIRROR_DUST, 2)),
            IC_CONCH | IC_DEMON => {
                let demon = state.phase == IC_DEMON;
                let s = row_item(ctx, row)?.record;
                let hit = if demon { s.type_ == 4819 || s.type_ == 5361 } else { s.type_ == 4263 || s.type_ == 5360 };
                if hit && state.record.item_animation > 0 {
                    state.scratch[3] = 0;
                    state.phase = if demon { IC_DEMON_DUST } else { IC_CONCH_DUST };
                } else {
                    state.phase = if demon { IC_SHELL } else { IC_DEMON };
                }
            }
            IC_CONCH_DUST | IC_DEMON_DUST => {
                let demon = state.phase == IC_DEMON_DUST;
                let next = if demon { IC_SHELL } else { IC_DEMON };
                while state.scratch[3] < 2 {
                    state.scratch[3] += 1;
                    if draw(rng, 3)? == 0 {
                        let phase = state.phase;
                        return yield_at(state, phase, pres1(U13_P_CONCH_DUST, demon as i32));
                    }
                }
                let s = row_item(ctx, row)?.record;
                state.phase = next;
                if item_use::item_time_is_zero(&state.record) {
                    item_use::apply_item_time(&mut state.record, &s);
                } else if state.record.item_time == s.use_time / 2 {
                    if state.input.net_mode == 0 {
                        let id = if demon { PLAYER_CALL_DEMON_CONCH } else { PLAYER_CALL_MAGIC_CONCH };
                        return yield_at(state, next, OutWriter::call(id).build()?);
                    } else if state.input.net_mode == 1 && my {
                        return yield_at(state, next, net_send(73, if demon { 2 } else { 1 }));
                    }
                }
            }
            IC_SHELL => {
                let s = row_item(ctx, row)?.record;
                if s.type_ == 5359 && state.record.item_animation > 0 {
                    if draw(rng, 2)? == 0 {
                        return yield_at(state, IC_SHELL_TIME, presentation(U13_P_SHELLPHONE_DUST));
                    }
                    state.phase = IC_SHELL_TIME;
                } else {
                    state.phase = IC_RECALL;
                }
            }
            IC_SHELL_TIME => {
                let s = row_item(ctx, row)?.record;
                state.phase = IC_RECALL;
                if item_use::item_time_is_zero(&state.record) {
                    item_use::apply_item_time(&mut state.record, &s);
                } else if state.record.item_time == s.use_time / 2 {
                    if state.input.net_mode == 0 {
                        return yield_at(state, IC_RECALL, OutWriter::call(PLAYER_CALL_SHELLPHONE_SPAWN).build()?);
                    } else if state.input.net_mode == 1 && my {
                        return yield_at(state, IC_RECALL, net_send(73, 3));
                    }
                }
            }
            IC_RECALL | IC_RETURN => {
                let ret = state.phase == IC_RETURN;
                let next = if ret { IC_TELE } else { IC_RETURN };
                let s = row_item(ctx, row)?.record;
                let t = if ret { 4870 } else { 2350 };
                state.phase = next;
                if s.type_ == t && state.record.item_animation > 0 {
                    if item_use::item_time_is_zero(&state.record) {
                        item_use::apply_item_time(&mut state.record, &s);
                        return yield_at(state, next, pres1(U13_P_RECALL_FX, 0));
                    } else if state.record.item_time == 20 {
                        return yield_at(state, if ret { IC_RETURN_TP } else { IC_RECALL_HOOKS }, pres1(U13_P_RECALL_FX, 1));
                    }
                }
            }
            IC_RECALL_HOOKS => return yield_at(state, IC_RECALL_SPAWN, OutWriter::call(PLAYER_CALL_REMOVE_ALL_GRAPPLING_HOOKS).build()?),
            IC_RECALL_SPAWN => {
                state.scratch[6] = state.record.immune as i32;
                state.scratch[7] = state.record.immune_time;
                return yield_at(state, IC_RECALL_AFTER, service(U13_S_SPAWN_RECALL));
            }
            IC_RECALL_AFTER => {
                state.record.immune = state.scratch[6] as u8;
                state.record.immune_time = state.scratch[7];
                return yield_at(state, IC_RECALL_STACK, pres1(U13_P_RECALL_FX, 2));
            }
            IC_RECALL_STACK | IC_RETURN_STACK => {
                decrement_stack(state, ctx, row)?;
                state.phase = if state.phase == IC_RETURN_STACK { IC_TELE } else { IC_RETURN };
            }
            IC_RETURN_TP => {
                if my {
                    return yield_at(state, IC_RETURN_AFTER, OutWriter::call(PLAYER_CALL_POTION_OF_RETURN).build()?);
                }
                state.phase = IC_RETURN_AFTER;
            }
            IC_RETURN_AFTER => return yield_at(state, IC_RETURN_STACK, pres1(U13_P_RECALL_FX, 2)),
            IC_TELE => {
                let s = row_item(ctx, row)?.record;
                state.phase = IC_GENDER;
                if s.type_ == 2351 && state.record.item_animation > 0 {
                    if item_use::item_time_is_zero(&state.record) {
                        item_use::apply_item_time(&mut state.record, &s);
                    } else if state.record.item_time == 2 {
                        state.phase = IC_TELE_STACK;
                        if state.input.net_mode == 0 {
                            return yield_at(state, IC_TELE_STACK, OutWriter::call(PLAYER_CALL_TELEPORTATION_POTION).build()?);
                        } else if state.input.net_mode == 1 && my {
                            return yield_at(state, IC_TELE_STACK, net_send(73, 0));
                        }
                    }
                }
            }
            IC_TELE_STACK => {
                decrement_stack(state, ctx, row)?;
                state.phase = IC_GENDER;
            }
            IC_GENDER => {
                let s = row_item(ctx, row)?.record;
                state.phase = IC_LAST_VIS;
                if s.type_ == 2756 && state.record.item_animation > 0 {
                    if item_use::item_time_is_zero(&state.record) {
                        item_use::apply_item_time(&mut state.record, &s);
                    } else if state.record.item_time == 2 {
                        if my {
                            return yield_at(state, IC_GENDER_VOICE, service(U13_S_MALE_TOGGLE));
                        }
                        state.phase = IC_GENDER_STACK;
                    } else {
                        let mut num13 = s.use_time as f32;
                        num13 = (num13 - state.record.item_time as f32) / num13;
                        let mut c = presentation(U13_P_GENDER_DUST);
                        c.floats[0] = num13;
                        return yield_at(state, IC_LAST_VIS, c);
                    }
                }
            }
            IC_GENDER_VOICE => {
                let r = &mut state.record;
                match r.voice_variant {
                    1 => r.voice_variant = 2,
                    2 => r.voice_variant = 1,
                    _ => {}
                }
                if state.input.net_mode == 1 {
                    return yield_at(state, IC_GENDER_STACK, net_send(4, who));
                }
                state.phase = IC_GENDER_STACK;
            }
            IC_GENDER_STACK => {
                decrement_stack(state, ctx, row)?;
                state.phase = IC_LAST_VIS;
            }
            IC_LAST_VIS => {
                if !my {
                    return yield_at(state, IC_WAND, call1(PLAYER_CALL_CLONE_TO_LAST_VISUALIZED, row));
                }
                let item = row_item(ctx, row)?;
                let r = &state.record;
                if r.item_time_max != 0 && r.item_time == r.item_time_max {
                    return yield_at(state, IC_WAND, call1(PLAYER_CALL_CLONE_TO_LAST_VISUALIZED, row));
                }
                if !item.set(PLAYER_ITEM_SET_IS_AIR) {
                    return yield_at(state, IC_LAST_VIS_CMP, call1(PLAYER_CALL_IS_NOT_SAME_AS_LAST_VISUALIZED, row));
                }
                state.phase = IC_WAND;
            }
            IC_LAST_VIS_CMP => {
                if need(h)?.bool_value != 0 {
                    return yield_at(state, IC_WAND, call1(PLAYER_CALL_CLONE_TO_LAST_VISUALIZED, row));
                }
                state.phase = IC_WAND;
            }
            IC_WAND => {
                if !my {
                    state.phase = IC_TAIL;
                    continue;
                }
                let s = row_item(ctx, row)?.record;
                let r = &state.record;
                state.phase = IC_CONSUME;
                if r.dont_consume_wand == 0 && r.item_time_max != 0 && r.item_time == r.item_time_max && s.tile_wand > 0 {
                    for k in 0..58 {
                        let mut it = row_item(ctx, k)?.record;
                        if s.tile_wand == it.type_ && it.stack > 0 {
                            it.stack -= 1;
                            set_item(state, ctx, k, it)?;
                            if it.stack <= 0 {
                                return yield_at(state, IC_CONSUME, call1(PLAYER_CALL_INVENTORY_NEW_ITEM, k));
                            }
                            break;
                        }
                    }
                }
            }
            IC_CONSUME => {
                let item = row_item(ctx, row)?;
                let s = item.record;
                let r = &state.record;
                if r.item_time_max != 0 && r.item_time == r.item_time_max && s.consumable != 0 && !flags(state, IC_F_SKIP_CONSUME) {
                    let mut flag7 = true;
                    if s.ranged != 0 {
                        if r.huntress_ammo_cost90 != 0 && draw(rng, 10)? == 0 {
                            flag7 = false;
                        }
                        if r.chloro_ammo_cost80 != 0 && draw(rng, 5)? == 0 {
                            flag7 = false;
                        }
                        if r.ammo_cost80 != 0 && draw(rng, 5)? == 0 {
                            flag7 = false;
                        }
                        if r.ammo_cost75 != 0 && draw(rng, 4)? == 0 {
                            flag7 = false;
                        }
                    }
                    if item.set(PLAYER_ITEM_SET_IS_A_COIN) {
                        flag7 = true;
                    }
                    state.scratch[3] = flag7 as i32;
                    // `CanConsumeConsumableItem(item)` is `return true` (entry 981): inline, no CALL 538 (plan 72 10b-8 nested driver, group 4).
                    state.phase = IC_CONSUME_DONE;
                    continue;
                }
                state.phase = IC_MOUSE;
            }
            IC_CONSUME_DONE => {
                let mut flag7 = state.scratch[3] != 0;
                // The answer of CanConsumeConsumableItem is true; a host answer (the old CALL) is still honoured when present.
                if h.is_some_and(|x| x.bool_value == 0) {
                    flag7 = false;
                }
                let item = row_item(ctx, row)?;
                if item.set(PLAYER_ITEM_SET_FORCE_CONSUMPTION_HAS_VALUE) {
                    flag7 = item.set(PLAYER_ITEM_SET_FORCE_CONSUMPTION_VALUE);
                }
                if flag7 {
                    let mut rec = item.record;
                    if rec.stack > 0 {
                        rec.stack -= 1;
                        set_item(state, ctx, row, rec)?;
                    }
                    if rec.stack <= 0 {
                        state.record.item_time = state.record.item_animation;
                    }
                }
                state.phase = IC_MOUSE;
            }
            IC_MOUSE => {
                if state.facts.selected_item == 58 && state.record.item_animation > 0 {
                    return yield_at(state, IC_TAIL, call(PLAYER_CALL_MOUSE_ITEM_FROM_SELECTED));
                }
                state.phase = IC_TAIL;
            }
            IC_ELSE_OWNER => {
                if my && state.record.just_dropped_an_item == 0 {
                    return yield_at(state, IC_ELSE_OWNER_Q, query(Q_DISMOUNT_ON_ITEM_USE));
                }
                state.phase = IC_TAIL;
            }
            IC_ELSE_OWNER_Q => {
                if need(h)?.int_value & Q_DISMOUNT_ON_ITEM_USE != 0 {
                    return yield_at(state, IC_ELSE_OWNER_DONE, owner_only_call(state, row)?);
                }
                state.phase = IC_TAIL;
            }
            IC_ELSE_OWNER_DONE => {
                let skip = ArgReader::outputs(need(h)?).bool()?;
                set_flag(state, IC_F_SKIP_CONSUME, skip);
                state.phase = IC_TAIL;
            }
            IC_TAIL => {
                if state.record.item_animation == 0 {
                    state.record.just_dropped_an_item = 0;
                }
                if my & flags(state, IC_F_FAST) {
                    return yield_at(state, IC_END, service(U13_S_FAST_USE_END));
                }
                return finish(state, done());
            }
            IC_END => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `ItemCheck_OwnerOnlyCode(ref context, item, weaponDamage, heldItemFrame)` (entry 384, unit 24).
fn owner_only_call(state: &PlayerState, row: i32) -> Result<PlayerCommand, i32> {
    let rect = [state.extra[0], state.extra[1], state.extra[2], state.extra[3]];
    OutWriter::call_entry(PLAYER_ENTRY_OWNER_ONLY_CODE).bool(state.scratch[2] & IC_F_SKIP_CONSUME != 0).item(row).int(state.scratch[1]).rect(rect).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    fn answer(int_value: i32, ints: [i32; 8]) -> PlayerHostResult {
        PlayerHostResult { int_value, bool_value: (int_value != 0) as u8, ints, ..PlayerHostResult::default() }
    }

    #[test]
    fn reuse_delay_and_reuse_permission() {
        let mut items = item_table();
        let mut record = PlayerRecord { reuse_delay: 7, ..PlayerRecord::default() };
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_APPLY_REUSE_DELAY, PlayerCommand::default(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!(({ state.record.item_animation }, { state.record.item_time }, { state.record.reuse_delay }), (7, 7, 0));
        // A melee weapon with the glove allows reuse; the Valkyrie Yoyo (3030) does not.
        items[3].record.melee = 1;
        items[3].record.type_ = 3029;
        record.auto_reuse_glove = 1;
        let args = OutWriter::done().item(3).build().unwrap();
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!({ state.record.release_use_item }, 1);
        items[3].record.type_ = 3030;
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!({ state.record.release_use_item }, 0);
        // A row that maps no item is a table error (the host runs the entry managed).
        let args = OutWriter::done().item(PLAYER_ITEM_ROW_LOOSE_0).build().unwrap();
        let (status, _, _) = run_item_entry(PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(status, PLAYER_ERR_TABLE);
        assert!(admits(PLAYER_ENTRY_APPLY_REUSE_DELAY) && admits(PLAYER_ENTRY_ITEM_CHECK));
    }

    #[test]
    fn change_dir_flips_item_and_arms() {
        let mut items = item_table();
        let record = PlayerRecord { direction: 1, width: 20, position_x: 100.0, item_location_x: 105.0, item_rotation: 0.5, ..PlayerRecord::default() };
        let args = OutWriter::done().int(-1).build().unwrap();
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_CHANGE_DIR, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_SERVICE, U13_S_FLIP_ARMS));
        assert_eq!(({ state.record.direction }, { state.record.item_rotation }, { state.record.item_location_x }), (-1, -0.5, 115.0));
        let (status, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // Same direction: nothing.
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_CHANGE_DIR, OutWriter::done().int(1).build().unwrap(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn shield_toggle_and_channel_cache() {
        let mut items = item_table();
        let record = PlayerRecord { item_animation: 5, attack_cd: 3, ..PlayerRecord::default() };
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_TRY_TOGGLING_SHIELD, OutWriter::done().bool(true).build().unwrap(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ state.record.shield_raised }, { state.record.shield_parry_time_left }, { state.record.item_animation }), (1, 1, 0));
        let raised = state.record;
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_TRY_TOGGLING_SHIELD, OutWriter::done().bool(false).build().unwrap(), raised, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ state.record.shield_raised }, { state.record.shield_parry_cooldown }, { state.record.attack_cd }), (0, 15, 20));
        // TryCancelChannel: the cache expects projectile 7 of type 20.
        let record = PlayerRecord { channel: 1, ..PlayerRecord::default() };
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_TRY_CANCEL_CHANNEL, OutWriter::done().int(7).build().unwrap(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!((status, { c.ints }[0], { c.ints }[1]), (0, U13_S_CHANNEL_READ, 7));
        let (_, done_state, _) = resume_items(&state, answer(0, [20, 7, 20, 0, 7, 0, 0, 0]), &mut items);
        assert_eq!({ done_state.record.channel }, 0);
        let (_, done_state, _) = resume_items(&state, answer(0, [20, 6, 20, 0, 7, 0, 0, 0]), &mut items);
        assert_eq!({ done_state.record.channel }, 1);
        let (status, _, _) = run_item_entry(PLAYER_ENTRY_TRY_UPDATE_CHANNEL, OutWriter::done().int(-1).build().unwrap(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(status, PLAYER_ERR_TABLE);
    }

    #[test]
    fn start_actual_use_sequence() {
        let mut items = item_table();
        items[2].record.pick = 35;
        items[2].record.use_animation = 20;
        items[2].record.channel = 1;
        items[2].record.shoot = 12;
        items[2].sets = 0;
        let mut record = PlayerRecord { who_am_i: 0, ..PlayerRecord::default() };
        record.grappling = [-1; 20];
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_START_ACTUAL_USE, OutWriter::done().item(2).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!((status, { c.ints }[0], { c.ints }[1]), (0, U13_S_CHANNEL_WRITE, 12));
        assert_eq!(({ state.record.tool_time }, { state.record.channel }), (1, 1));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.ints }[0], PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS);
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.ints }[0], { state.record.item_animation }), (U13_S_HAS_USE_SOUND, 20));
        let (_, state, c) = resume_items(&state, answer(1, [0; 8]), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_PRESENTATION, U13_P_USE_SOUND));
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    /// Drive ItemCheck for a remote player answering every command with defaults (record unchanged); it must finish.
    #[test]
    fn item_check_runs_to_done() {
        let mut items = item_table();
        items[0].record.type_ = 4;
        items[0].record.use_style = 1;
        items[0].record.use_time = 20;
        items[0].sets = 0;
        let record = PlayerRecord { who_am_i: 0, item_animation: 3, item_animation_max: 10, is_allowed_to_hold_items: 1, ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let (mut status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_ITEM_CHECK, PlayerCommand::default(), record, PlayerFacts::default(), input, &mut items);
        let mut kinds = Vec::new();
        let mut steps = 0;
        while status == 0 && c.kind != PLAYER_CMD_DONE {
            kinds.push(({ c.kind }, { c.ints }[0]));
            let (s, next, cmd) = resume_items(&state, PlayerHostResult::default(), &mut items);
            status = s;
            state = next;
            c = cmd;
            steps += 1;
            assert!(steps < 100);
        }
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!(kinds[0], (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_HANDLE_MOUNT));
        assert!(kinds.contains(&(PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_ANIMATE_AND_GET_ITEM_FRAME)));
        assert!(kinds.contains(&(PLAYER_CMD_CALL, PLAYER_CALL_EMIT_HELD_ITEM_LIGHT)));
        assert!(!kinds.contains(&(PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_OWNER_ONLY_CODE)), "owner-only code is skipped for a remote player");
        assert_eq!({ state.record.item_animation }, 2);
        // A CCed player stops at once.
        let frozen = PlayerRecord { frozen: 1, channel: 1, item_animation: 4, ..record };
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_ITEM_CHECK, PlayerCommand::default(), frozen, PlayerFacts::default(), input, &mut items);
        assert_eq!(({ c.kind }, { state.record.channel }, { state.record.item_animation }), (PLAYER_CMD_DONE, 0, 0));
    }

    #[test]
    fn right_click_cycles_an_item() {
        let mut items = item_table();
        items[0].record.type_ = 5324;
        items[0].sets = 0;
        let record = PlayerRecord { who_am_i: 0, control_use_tile: 1, release_use_item: 1, ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_MANAGE_RIGHT_CLICK_FEATURES, PlayerCommand::default(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!({ c.ints }[0], U13_S_QUERY);
        let (_, state, c) = resume_items(&state, answer(Q_MOUSE_RIGHT_RELEASE, [0; 8]), &mut items);
        assert_eq!({ c.ints }[0], U13_S_MOUSE_RIGHT_RELEASE_OFF);
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_SOUND, 22));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2]), (U13_S_CHANGE_ITEM_TYPE, 0, 5329));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.ints }[0], PLAYER_CALL_TRYING_TO_USE_ITEM);
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        assert_eq!({ state.record.release_use_tile }, 0);
    }
}
