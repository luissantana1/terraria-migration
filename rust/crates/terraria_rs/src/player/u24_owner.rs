//! ABI 33 unit 24 `owner`. **Ported** (all five entries admitted).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_OWNER_ONLY_CODE` (384): `ItemCheck_OwnerOnlyCode(ref ItemCheckContext context, Item sItem, int weaponDamage, Rectangle heldItemFrame)`
//! * `PLAYER_ENTRY_APPLY_PET_BUFFS` (385): `ItemCheck_ApplyPetBuffs(Item sItem)`
//! * `PLAYER_ENTRY_FREE_UP_PETS_AND_MINIONS` (386): `FreeUpPetsAndMinions(Item sItem)`
//! * `PLAYER_ENTRY_USE_BOSS_SPAWNERS` (387): `ItemCheck_UseBossSpawners(int onWhichPlayer, Item sItem)`
//! * `PLAYER_ENTRY_USE_EVENT_ITEMS` (388): `ItemCheck_UseEventItems(Item sItem)`
//!
//! Source (pristine Player.cs, ~1191 lines): ItemCheck_OwnerOnlyCode 43871-44139, ItemCheck_UseBossSpawners 44179-44347, ItemCheck_UseEventItems 44349-44483, ItemCheck_UseDemonHeart 45663-45671, ItemCheck_UseMinecartPowerUp 45673-45685, ItemCheck_UseArtisanLoaf 45687-45695, ItemCheck_UseTorchGodsFavor 45697-45714, ItemCheck_UseManaCrystal 45745-45759, ItemCheck_UseLifeFruit 45761-45775, ItemCheck_UseLifeCrystal 45777-45791, ItemCheck_UseCombatBook 45793-45821, ItemCheck_UsePetLicenses 45823-45837, ItemCheck_UsePeddlersSatchel 45839-45854, ItemCheck_UseShimmerPermanentItems 45856-45894, ItemCheck_UsePlayerSoundOverrideAccessory 45896-45907, LicenseOrExchangePet 45909-45916, FreeUpPetsAndMinions 52421-52571, ItemCheck_ApplyPetBuffs 53820-54073.
//!
//! Ids: presentation and service `player_unit_id(24, 0..=999)` = 224000..=224999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit24Owner.cs` (`PresentationUnit24` / `ServiceUnit24`).
//!
//! How it is split:
//! * `ItemCheck_OwnerOnlyCode` is one phase machine. Every callee that is another unit's entry is an entry CALL
//!   (`ItemCheck_Shoot`, the alt-feature uses, wiring, lawn mower, buckets, drones, mining, teleport rod, `PlaceThing`,
//!   `ReleaseCritter`, `ItemCheck_GetMeleeHitbox`, `CatchCritters`, `UpdateMeleeHitCooldowns`, the melee hits, hammush,
//!   `ApplyRangeCompensation`, `ChangeDir`); presentation that stays managed is a reflected CALL (instruments, melee
//!   hitbox particles, use visuals, `HealEffect`, `ManaEffect`); `beeType` / `beeDamage` / `beeKB` / `AnyoneToSpectate`
//!   are reflected CALLs; this unit's own `UseEventItems` / `UseBossSpawners` are entry CALLs too (they run native in a
//!   nested pump). The consumables (`ItemCheck_UseLifeCrystal` .. `UsePlayerSoundOverrideAccessory`,
//!   `LicenseOrExchangePet`) are ported inline.
//! * World statics, UI and achievements are services of this unit (table in the C# file).
//! * `FreeUpPetsAndMinions` scans and kills projectiles through services (the projectile rows carry no `minion` /
//!   `minionSlots`); the sacrifice list lives host-side (`List<int>` as in pristine, built by a service with
//!   pristine's insertion loop) and native code drives its edits and the kill loop.

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(entry, PLAYER_ENTRY_OWNER_ONLY_CODE | PLAYER_ENTRY_APPLY_PET_BUFFS | PLAYER_ENTRY_FREE_UP_PETS_AND_MINIONS | PLAYER_ENTRY_USE_BOSS_SPAWNERS | PLAYER_ENTRY_USE_EVENT_ITEMS)
}

// ---------------------------------------------------------------------------------------------------------------------
// Ids (C# PlayerUnit24Owner.cs).

/// Presentation: a `SoundID.Item<i1>` style (173, 198); i2 = 1: at (i3, i4).
pub const PRES_ITEM_SOUND: i32 = player_unit_id(24, 0);
/// Presentation: `ParticleOrchestrator.RequestParticleSpawn(false, PlayerVoiceOverrideSound, {PositionInWorld = (f0, f1),
/// UniqueInfoPiece = i1}, whoAmI)`.
pub const PRES_VOICE_OVERRIDE: i32 = player_unit_id(24, 1);

/// bool: `selectedItemState.HasBufferedChange`.
pub const SVC_HAS_BUFFERED_CHANGE: i32 = player_unit_id(24, 100);
/// `StartChanneling()` (`_channelShotCache` is private and not in the record).
pub const SVC_START_CHANNELING: i32 = player_unit_id(24, 101);
/// int: the count of active projectiles owned by this player with type i1.
pub const SVC_COUNT_OWNED_OF_TYPE: i32 = player_unit_id(24, 102);
/// `AchievementsHelper.HandleSpecialEvent(this, i1)`.
pub const SVC_ACHIEVEMENT_SPECIAL: i32 = player_unit_id(24, 103);
/// `QuickSpawnItem(GetItemSource_OpenItem(i1), i2)`.
pub const SVC_QUICK_SPAWN_ITEM: i32 = player_unit_id(24, 104);
/// `new NPC().SetDefaults(i1)` registered as a bestiary kill.
pub const SVC_BESTIARY_KILL: i32 = player_unit_id(24, 105);
/// bool: a world static (i1 = `WQ_*`, i2 = argument).
pub const SVC_WORLD_QUERY: i32 = player_unit_id(24, 106);
/// The world-state action of item type i1 (combat books, satchel, invasions, moons, eclipse, blood moon, doom).
pub const SVC_WORLD_ACTION: i32 = player_unit_id(24, 107);
/// bool: `!petBoughtFlag || NPC.AnyNPCs(npcType)` for pet license item i1.
pub const SVC_PET_LICENSE_QUERY: i32 = player_unit_id(24, 108);
/// `NPC.UnlockOrExchangePet(ref flag, npcType, key, netMessageData)` for pet license item i1.
pub const SVC_PET_LICENSE_UNLOCK: i32 = player_unit_id(24, 109);
/// `Main.LocalGolfState.ResetGolfBall()`.
pub const SVC_RESET_GOLF_BALL: i32 = player_unit_id(24, 110);
/// The `makeNPC` cursor icon (`!Main.GamepadDisableCursorItemIcon && IsInTileInteractionRange(..)` → icon) for row i1.
pub const SVC_MAKE_NPC_CURSOR_ICON: i32 = player_unit_id(24, 111);
/// bool: `boneGloveItem != null && !boneGloveItem.IsAir`.
pub const SVC_BONE_GLOVE_READY: i32 = player_unit_id(24, 112);
/// `Projectile.NewProjectile(GetProjectileSource_Accessory(boneGloveItem), f0, f1, f2, f3, 532, 25, 5f, whoAmI)`.
pub const SVC_BONE_GLOVE_SPAWN: i32 = player_unit_id(24, 113);
/// `Main.projectile[i1].melee = true`.
pub const SVC_SET_PROJECTILE_MELEE: i32 = player_unit_id(24, 114);
// 224115 (formerly `ItemCheck_CutTiles(.., cutExtraTiles: true)`) is free: item special CALL 147 takes the flag.
/// `IngameUIWindows.CloseAll(); PlaySound(Item197); SpectateNextPlayer(1, includeSelf: false)`.
pub const SVC_SPECTATE: i32 = player_unit_id(24, 116);
/// `ChatHelper.DisplayMessage(SpectateSinglePlayer / SpectateNoTargets by netMode)`.
pub const SVC_SPECTATE_NONE_MESSAGE: i32 = player_unit_id(24, 117);
/// int: `zone1` (a `BitsByte`, not in the record).
pub const SVC_ZONE1: i32 = player_unit_id(24, 118);
/// bool: `item(i1).Variant == ItemVariants.DisabledBossSummonVariant`.
pub const SVC_VARIANT_DISABLED_SUMMON: i32 = player_unit_id(24, 119);
/// `NPC.SpawnOnPlayer(i1, i2)`.
pub const SVC_SPAWN_ON_PLAYER: i32 = player_unit_id(24, 120);
/// bool: `NPC.SpawnMechQueen(i1)`.
pub const SVC_SPAWN_MECH_QUEEN: i32 = player_unit_id(24, 121);
/// `WorldGen.spawnEye = false`.
pub const SVC_SPAWN_EYE_OFF: i32 = player_unit_id(24, 122);
/// The first projectile index j >= i1 with `active && owner == whoAmI` (and `minion` when i2 = 1): int_value = j or -1,
/// ints[0] = its type.
pub const SVC_NEXT_OWNED_PROJECTILE: i32 = player_unit_id(24, 130);
/// `Main.projectile[i1].Kill()`.
pub const SVC_KILL_PROJECTILE: i32 = player_unit_id(24, 131);
/// bool: `ProjectileID.Sets.MinionSacrificable[i1]`.
pub const SVC_MINION_SACRIFICABLE: i32 = player_unit_id(24, 132);
/// Build the sacrifice list host-side (pristine's insertion loop): int_value = Count, float_value = the slot sum `num`.
pub const SVC_MINION_LIST_BUILD: i32 = player_unit_id(24, 133);
/// int_value = list[i1], ints[0] = its (live) type, floats[0] = its (live) `minionSlots`.
pub const SVC_MINION_LIST_GET: i32 = player_unit_id(24, 134);
/// List edit: i1 = 0 `RemoveAt(i2)`, 2 `Clear()`; int_value = Count.
pub const SVC_MINION_LIST_EDIT: i32 = player_unit_id(24, 135);
/// bool: `Main.projectile[(int)Main.projectile[i1].localAI[1]].type == 628`.
pub const SVC_STARDUST_TAIL_LINKED: i32 = player_unit_id(24, 136);
/// `list.Add(i1)` then the tail connector's previous link (`TryGetActive(StardustDragon)`: `list.Add(proj.whoAmI)`, else
/// the pristine `Invariant.Assert`); int_value = Count.
pub const SVC_STARDUST_ADD_TAIL: i32 = player_unit_id(24, 137);
/// The stardust-dragon relink of `Main.projectile[i1]` before it is killed (pristine 52519-52535).
pub const SVC_STARDUST_RELINK: i32 = player_unit_id(24, 138);

/// `SVC_WORLD_QUERY` keys.
pub const WQ_COMBAT_BOOK_USED: i32 = 1;
pub const WQ_COMBAT_BOOK_TWO_USED: i32 = 2;
pub const WQ_PEDDLERS_SATCHEL_USED: i32 = 3;
pub const WQ_RUNNING_COLLECTORS_EDITION: i32 = 4;
/// `NPC.downedGolemBoss && Main.hardMode && !NPC.AnyDanger() && !NPC.AnyoneNearCultists()`.
pub const WQ_CAN_SUMMON_LUNATIC_DOOM: i32 = 5;
/// `Main.CanStartInvasion(i2, ignoreDelay: true)`.
pub const WQ_CAN_START_INVASION: i32 = 6;

// ---------------------------------------------------------------------------------------------------------------------

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let f: StepFn = match state.args.kind as i32 {
        PLAYER_ENTRY_OWNER_ONLY_CODE => owner_only_code,
        PLAYER_ENTRY_APPLY_PET_BUFFS => apply_pet_buffs,
        PLAYER_ENTRY_FREE_UP_PETS_AND_MINIONS => free_up_pets_and_minions,
        PLAYER_ENTRY_USE_BOSS_SPAWNERS => use_boss_spawners,
        PLAYER_ENTRY_USE_EVENT_ITEMS => use_event_items,
        _ => return Err(PLAYER_ERR_NOT_ADMITTED),
    };
    drive(state, host, ctx, rng, f)
}

enum Step {
    /// Continue at a phase now (no host answer for it).
    Go(u16),
    /// Yield a command and resume at a phase.
    Yield(u16, PlayerCommand),
    /// Finish the entry.
    Done(PlayerCommand),
}

type StepFn = fn(&mut PlayerState, Option<&PlayerHostResult>, &PlayerContext, &mut UnifiedRandom) -> Result<Step, i32>;

fn drive(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom, f: StepFn) -> Result<PlayerCommand, i32> {
    let mut host = host;
    for _ in 0..256 {
        match f(state, host, ctx, rng)? {
            Step::Go(p) => {
                state.phase = p;
                host = None;
            }
            Step::Yield(p, c) => return yield_at(state, p, c),
            Step::Done(c) => return finish(state, c),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

fn want(h: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    h.ok_or(PLAYER_ERR_BAD_HOST)
}

fn item_row(ctx: &PlayerContext, row: i32) -> Result<PlayerItemRow, i32> {
    ctx.item(row).ok_or(PLAYER_ERR_TABLE)
}

fn svc(id: i32, args: &[i32]) -> PlayerCommand {
    let mut c = service(id);
    for (k, v) in args.iter().enumerate().take(7) {
        c.ints[k + 1] = *v;
    }
    c
}

/// `NetMessage.SendData(msg, -1, -1, null, number, n2)`.
fn net_send(msg: i32, number: i32, n2: f32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c.floats[0] = n2;
    c
}

/// `SoundEngine.PlaySound(type, x, y, style)` (legacy id).
fn sound_legacy(type_: i32, x: i32, y: i32, style: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = type_;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = style;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

/// `SoundEngine.PlaySound(15, (int)position.X, (int)position.Y, 0)` (the boss and event roar).
fn roar(r: &PlayerRecord) -> PlayerCommand {
    sound_legacy(15, r.position_x as i32, r.position_y as i32, 0)
}

fn done_unit() -> Step {
    Step::Done(done())
}

/// `Vector2.Normalize` (NaN for zero, as in FNA).
fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inverse, y * inverse)
}

/// `Main.MouseWorld` (the local player's gravity flips it).
fn mouse_world(state: &PlayerState, ctx: &PlayerContext) -> (f32, f32) {
    let i = ctx.input;
    let (mx, my, sx, sy, sh) = (i.mouse_x, i.mouse_y, i.screen_position_x, i.screen_position_y, i.screen_height);
    let x = mx as f32 + sx;
    let mut y = my as f32 + sy;
    let me = i.my_player;
    let grav = if me == state.record.who_am_i { state.record.grav_dir } else { ctx.player(me).map(|p| p.grav_dir).unwrap_or(1.0) };
    if grav == -1.0 {
        y = sy + sh as f32 - my as f32;
    }
    (x, y)
}

/// `Player.MountedCenter`.
fn mounted_center(state: &PlayerState) -> (f32, f32) {
    let r = &state.record;
    let base_height = (r.height - state.facts.height_offset_boost()) as f32;
    (r.position_x + (r.width / 2) as f32, r.position_y + base_height / 2.0 + state.facts.height_offset_hitbox_center())
}

fn is_my_player(state: &PlayerState, ctx: &PlayerContext) -> bool {
    ctx.input.my_player == state.record.who_am_i
}

/// `Main.IsItDay()`.
fn is_it_day(ctx: &PlayerContext) -> bool {
    !ctx.input.has(PLAYER_WORLD_REMIX) && ctx.input.has(PLAYER_WORLD_DAY_TIME)
}

fn call_item(entry: i32, row: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call_entry(entry).item(row).build()
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_OwnerOnlyCode (pristine 43871).

// Locals: scratch[0] context.SkipItemConsumption, [1] flag, [2] flag2, [3] flag3, [4] flag4, [5] type (sItem.type at
// the start); extra[0..4] the bee item rectangle, extra[4] beeType, extra[5] beeDamage, extra[8..12] itemRectangle2;
// scratch_f[0..2] center / bee velocity, scratch_f[3] knockBack, scratch_f[4..6] vector3.
const O_CONTEXT: usize = 0;
const O_FLAG: usize = 1;
const O_FLAG2: usize = 2;
const O_FLAG3: usize = 3;
const O_FLAG4: usize = 4;
const O_TYPE: usize = 5;

struct OwnerArgs {
    row: i32,
    weapon_damage: i32,
    frame: [i32; 4],
}

fn owner_args(state: &PlayerState) -> Result<OwnerArgs, i32> {
    let mut a = ArgReader::args(state);
    let _context = a.bool()?;
    let row = a.item()?;
    let weapon_damage = a.int()?;
    let frame = a.rect()?;
    Ok(OwnerArgs { row, weapon_damage, frame })
}

fn extra_rect(state: &PlayerState, at: usize) -> [i32; 4] {
    let e = state.extra;
    [e[at], e[at + 1], e[at + 2], e[at + 3]]
}

fn set_extra_rect(state: &mut PlayerState, at: usize, r: [i32; 4]) {
    let mut e = state.extra;
    e[at..at + 4].copy_from_slice(&r);
    state.extra = e;
}

fn owner_only_code(state: &mut PlayerState, h: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<Step, i32> {
    let a = owner_args(state)?;
    let row = a.row;
    let who = state.record.who_am_i;
    let me = ctx.input.my_player == who;
    match state.phase {
        0 => {
            let context = ArgReader::args(state).bool()?;
            state.scratch[O_CONTEXT] = context as i32;
            state.scratch[O_FLAG] = 1;
            let s = item_row(ctx, row)?.record;
            // `selectedItemState.HasBufferedChange && sItem.useTime > itemAnimation` (both reads are pure).
            if s.use_time > state.record.item_animation {
                return Ok(Step::Yield(1, svc(SVC_HAS_BUFFERED_CHANGE, &[])));
            }
            Ok(Step::Go(2))
        }
        1 => {
            if want(h)?.bool_value != 0 {
                state.scratch[O_FLAG] = 0;
            }
            Ok(Step::Go(2))
        }
        2 => {
            let srow = item_row(ctx, row)?;
            let s = srow.record;
            let t = s.type_;
            state.scratch[O_TYPE] = t;
            let mut flag = state.scratch[O_FLAG] != 0;
            let started = item_use::item_animation_just_started(&state.record);
            let r = &mut state.record;
            if matches!(t, 65 | 676 | 723 | 724 | 757 | 674 | 675 | 989 | 1226) && !started {
                flag = false;
            }
            if t == 5097 && started {
                r.batbat_can_heal = 1;
            }
            if t == 5094 && started {
                r.spawn_tentacle_spikes = 1;
            }
            if t == 795 && started {
                r.spawn_blood_butcherer = 1;
            }
            if t == 121 && started {
                r.spawn_volcano_explosion = 1;
            }
            if t == 155 && started {
                r.spawn_muramasa_cut = 1;
            }
            if r.item_animation > 0 {
                let mut use_time = r.item_time_max;
                if use_time == 0 {
                    use_time = s.use_time;
                }
                let (anim, anim_max) = (r.item_animation, r.item_animation_max);
                if t == 3852 {
                    if anim < anim_max - use_time * 4 {
                        flag = false;
                    }
                    if r.alt_function_use == 2 && !started {
                        flag = false;
                    }
                }
                if (t == 4956 || t == 5669) && anim < anim_max - use_time * 3 {
                    flag = false;
                }
                if t == 4952 && anim < anim_max - use_time * 4 {
                    flag = false;
                }
                if t == 4953 && anim < anim_max - use_time * 5 {
                    flag = false;
                }
                if t == 6152 && anim < anim_max - use_time * 4 {
                    flag = false;
                }
            }
            if t == 5451 && r.owned_projectile_count(1020) > 0 {
                flag = false;
            }
            if t == 5738 && r.owned_projectile_count(1105) > 0 {
                flag = false;
            }
            if srow.set(PLAYER_ITEM_SET_SHOOTS_ON_USE_RELEASE) && r.control_use_item != 0 {
                flag = false;
            }
            let flag2 = srow.set(PLAYER_ITEM_SET_PLACE_TILE_ON_ALT_USE);
            let mut flag3 = false;
            if (r.alt_function_use == 2) & flag2 {
                flag3 = true;
            }
            state.scratch[O_FLAG] = flag as i32;
            state.scratch[O_FLAG2] = flag2 as i32;
            if state.record.alt_function_use == 2 && srow.set(PLAYER_ITEM_SET_IS_A_KITE) && s.hold_style != 0 {
                state.scratch[O_FLAG3] = 0;
                // StartChanneling(): channel = true; _channelShotCache = default (private, not in the record).
                state.record.channel = 1;
                return Ok(Step::Yield(3, svc(SVC_START_CHANNELING, &[])));
            }
            state.scratch[O_FLAG3] = flag3 as i32;
            Ok(Step::Go(3))
        }
        3 => {
            let flag = state.scratch[O_FLAG] != 0;
            Ok(Step::Yield(4, OutWriter::call_entry(PLAYER_ENTRY_TURRET_ALT_FEATURE_USE).item(row).bool(flag).build()?))
        }
        4 => {
            let flag = state.scratch[O_FLAG] != 0;
            Ok(Step::Yield(5, OutWriter::call_entry(PLAYER_ENTRY_MINION_ALT_FEATURE_USE).item(row).bool(flag).build()?))
        }
        5 => {
            let r = &state.record;
            let flag4 = (r.item_animation > 0 && item_use::item_time_is_zero(r)) & (state.scratch[O_FLAG] != 0);
            state.scratch[O_FLAG4] = flag4 as i32;
            if state.scratch[O_TYPE] == 1156 && r.channel != 0 {
                let held_shoot = item_row(ctx, held_row(state))?.record.shoot;
                return Ok(Step::Yield(6, svc(SVC_COUNT_OWNED_OF_TYPE, &[held_shoot])));
            }
            Ok(Step::Go(7))
        }
        6 => {
            if want(h)?.int_value < 3 {
                state.scratch[O_FLAG4] = 1;
            }
            Ok(Step::Go(7))
        }
        7 => {
            let s = item_row(ctx, row)?.record;
            if s.shoots_every_use != 0 {
                state.scratch[O_FLAG4] = item_use::item_animation_just_started(&state.record) as i32;
            }
            if state.scratch[O_FLAG3] != 0 {
                state.scratch[O_FLAG4] = 0;
            }
            if (s.shoot > 0) & (state.scratch[O_FLAG4] != 0) {
                return Ok(Step::Yield(8, OutWriter::call_entry(PLAYER_ENTRY_SHOOT).int(who).item(row).int(a.weapon_damage).bool(true).build()?));
            }
            Ok(Step::Go(8))
        }
        8 => Ok(Step::Yield(9, call_item(PLAYER_ENTRY_USE_WIRING_TOOLS, row)?)),
        9 => Ok(Step::Yield(10, call_item(PLAYER_ENTRY_USE_LAWN_MOWER, row)?)),
        10 => Ok(Step::Yield(11, OutWriter::call(PLAYER_CALL_PLAY_INSTRUMENTS).item(row).build()?)),
        11 => Ok(Step::Yield(12, call_item(PLAYER_ENTRY_USE_BUCKETS, row)?)),
        12 => {
            let s = item_row(ctx, row)?.record;
            let r = &mut state.record;
            if r.channel == 0 {
                r.tool_time = r.item_time;
            } else {
                r.tool_time -= 1;
                if r.tool_time < 0 {
                    r.tool_time = s.use_time - 1;
                }
            }
            if r.cannon_cooldown > 0 {
                r.cannon_cooldown -= 1;
            }
            Ok(Step::Yield(13, call_item(PLAYER_ENTRY_TRY_DESTROYING_DRONES, row)?))
        }
        13 => Ok(Step::Yield(14, call_item(PLAYER_ENTRY_USE_MINING_TOOLS, row)?)),
        14 => Ok(Step::Yield(20, call_item(PLAYER_ENTRY_USE_TELEPORT_ROD, row)?)),
        // ItemCheck_UseLifeCrystal (45777).
        20 => {
            let s = item_row(ctx, row)?.record;
            let r = &mut state.record;
            if s.type_ == 29 && r.item_animation > 0 && r.stat_life_max < 400 && item_use::item_time_is_zero(r) {
                item_use::apply_item_time(r, &s);
                r.stat_life_max += 20;
                r.stat_life_max2 += 20;
                r.stat_life += 20;
                if me {
                    return Ok(Step::Yield(21, super::u63_small::heal_effect(20)));
                }
                return Ok(Step::Go(21));
            }
            Ok(Step::Go(23))
        }
        21 => Ok(Step::Yield(23, svc(SVC_ACHIEVEMENT_SPECIAL, &[0]))),
        // ItemCheck_UseLifeFruit (45761).
        23 => {
            let s = item_row(ctx, row)?.record;
            let r = &mut state.record;
            if s.type_ == 1291 && r.item_animation > 0 && r.stat_life_max >= 400 && r.stat_life_max < 500 && item_use::item_time_is_zero(r) {
                item_use::apply_item_time(r, &s);
                r.stat_life_max += 5;
                r.stat_life_max2 += 5;
                r.stat_life += 5;
                if me {
                    return Ok(Step::Yield(24, super::u63_small::heal_effect(5)));
                }
                return Ok(Step::Go(24));
            }
            Ok(Step::Go(26))
        }
        24 => Ok(Step::Yield(26, svc(SVC_ACHIEVEMENT_SPECIAL, &[2]))),
        // ItemCheck_UseManaCrystal (45745).
        26 => {
            let s = item_row(ctx, row)?.record;
            let r = &mut state.record;
            if s.type_ == 109 && r.item_animation > 0 && r.stat_mana_max < 200 && item_use::item_time_is_zero(r) {
                item_use::apply_item_time(r, &s);
                r.stat_mana_max += 20;
                r.stat_mana_max2 += 20;
                r.stat_mana += 20;
                if me {
                    return Ok(Step::Yield(27, OutWriter::call(PLAYER_CALL_MANA_EFFECT).int(20).build()?));
                }
                return Ok(Step::Go(27));
            }
            Ok(Step::Go(29))
        }
        27 => Ok(Step::Yield(29, svc(SVC_ACHIEVEMENT_SPECIAL, &[1]))),
        // ItemCheck_UseDemonHeart (45663).
        29 => {
            let s = item_row(ctx, row)?.record;
            let expert = ctx.input.has(PLAYER_WORLD_EXPERT);
            let r = &mut state.record;
            if s.type_ == 3335 && r.item_animation > 0 && r.extra_accessory == 0 && expert && item_use::item_time_is_zero(r) {
                item_use::apply_item_time(r, &s);
                r.extra_accessory = 1;
                return Ok(Step::Yield(31, net_send(4, who, 0.0)));
            }
            Ok(Step::Go(31))
        }
        // ItemCheck_UseMinecartPowerUp (45673).
        31 => {
            let s = item_row(ctx, row)?.record;
            let r = &mut state.record;
            if s.type_ == 5289 && r.item_animation > 0 && item_use::item_time_is_zero(r) {
                item_use::apply_item_time(r, &s);
                if r.unlocked_super_cart == 0 {
                    r.unlocked_super_cart = 1;
                    return Ok(Step::Yield(32, net_send(4, who, 0.0)));
                }
                return Ok(Step::Go(32));
            }
            Ok(Step::Go(34))
        }
        32 => Ok(Step::Yield(34, svc(SVC_QUICK_SPAWN_ITEM, &[5289, 3353]))),
        // ItemCheck_UseTorchGodsFavor (45697).
        34 => {
            let s = item_row(ctx, row)?.record;
            let r = &mut state.record;
            if s.type_ == 5043 && r.item_animation > 0 && r.unlocked_biome_torches == 0 && item_use::item_time_is_zero(r) {
                item_use::apply_item_time(r, &s);
                r.unlocked_biome_torches = 1;
                // UsingBiomeTorches = true: builderAccStatus[11] = 0.
                let mut b = r.builder_acc_status;
                b[11] = 0;
                r.builder_acc_status = b;
                return Ok(Step::Yield(35, svc(SVC_ACHIEVEMENT_SPECIAL, &[24])));
            }
            Ok(Step::Go(39))
        }
        35 => {
            if ctx.input.net_mode == 0 {
                return Ok(Step::Yield(36, svc(SVC_BESTIARY_KILL, &[664])));
            }
            Ok(Step::Go(36))
        }
        36 => Ok(Step::Yield(37, net_send(4, who, 0.0))),
        37 => Ok(Step::Yield(39, net_send(51, who, 5.0))),
        // ItemCheck_UseArtisanLoaf (45687).
        39 => {
            let s = item_row(ctx, row)?.record;
            let r = &mut state.record;
            if s.type_ == 5326 && r.item_animation > 0 && r.ate_artisan_bread == 0 && item_use::item_time_is_zero(r) {
                item_use::apply_item_time(r, &s);
                r.ate_artisan_bread = 1;
                return Ok(Step::Yield(41, net_send(4, who, 0.0)));
            }
            Ok(Step::Go(41))
        }
        41 => Ok(Step::Yield(42, call_item(PLAYER_ENTRY_USE_EVENT_ITEMS, row)?)),
        42 => Ok(Step::Yield(43, OutWriter::call_entry(PLAYER_ENTRY_USE_BOSS_SPAWNERS).int(who).item(row).build()?)),
        // ItemCheck_UseCombatBook (45793): the two books are distinct types, so at most one block runs.
        43 => {
            let s = item_row(ctx, row)?.record;
            let r = &state.record;
            if (s.type_ == 4382 || s.type_ == 5336) && r.item_animation > 0 && item_use::item_time_is_zero(r) {
                let key = if s.type_ == 4382 { WQ_COMBAT_BOOK_USED } else { WQ_COMBAT_BOOK_TWO_USED };
                return Ok(Step::Yield(44, svc(SVC_WORLD_QUERY, &[key])));
            }
            Ok(Step::Go(49))
        }
        44 => {
            if want(h)?.bool_value != 0 {
                return Ok(Step::Go(49));
            }
            let s = item_row(ctx, row)?.record;
            item_use::apply_item_time(&mut state.record, &s);
            if ctx.input.net_mode == 0 {
                return Ok(Step::Yield(49, svc(SVC_WORLD_ACTION, &[s.type_])));
            }
            Ok(Step::Yield(49, net_send(61, who, if s.type_ == 4382 { -11.0 } else { -17.0 })))
        }
        // ItemCheck_UsePeddlersSatchel (45839).
        49 => {
            let s = item_row(ctx, row)?.record;
            let r = &state.record;
            if s.type_ == 5343 && r.item_animation > 0 && item_use::item_time_is_zero(r) {
                return Ok(Step::Yield(50, svc(SVC_WORLD_QUERY, &[WQ_PEDDLERS_SATCHEL_USED])));
            }
            Ok(Step::Go(52))
        }
        50 => {
            if want(h)?.bool_value != 0 {
                return Ok(Step::Go(52));
            }
            let s = item_row(ctx, row)?.record;
            item_use::apply_item_time(&mut state.record, &s);
            if ctx.input.net_mode == 0 {
                return Ok(Step::Yield(52, svc(SVC_WORLD_ACTION, &[5343])));
            }
            Ok(Step::Yield(52, net_send(61, who, -18.0)))
        }
        // ItemCheck_UsePetLicenses (45823) + LicenseOrExchangePet (45909): the three licenses are distinct types.
        52 => {
            let s = item_row(ctx, row)?.record;
            let r = &state.record;
            if matches!(s.type_, 4829 | 4830 | 4910) && r.item_animation > 0 && item_use::item_time_is_zero(r) {
                return Ok(Step::Yield(53, svc(SVC_PET_LICENSE_QUERY, &[s.type_])));
            }
            Ok(Step::Go(61))
        }
        53 => {
            if want(h)?.bool_value == 0 {
                return Ok(Step::Go(61));
            }
            let s = item_row(ctx, row)?.record;
            item_use::apply_item_time(&mut state.record, &s);
            Ok(Step::Yield(61, svc(SVC_PET_LICENSE_UNLOCK, &[s.type_])))
        }
        // ItemCheck_UseShimmerPermanentItems (45856): six distinct types.
        61 => {
            let s = item_row(ctx, row)?.record;
            let r = &mut state.record;
            let used = match s.type_ {
                5337 => Some(r.used_aegis_crystal),
                5338 => Some(r.used_aegis_fruit),
                5339 => Some(r.used_arcane_crystal),
                5340 => Some(r.used_galaxy_pearl),
                5341 => Some(r.used_gummy_worm),
                5342 => Some(r.used_ambrosia),
                _ => None,
            };
            if let Some(used) = used {
                if r.item_animation > 0 && used == 0 && item_use::item_time_is_zero(r) {
                    item_use::apply_item_time(r, &s);
                    match s.type_ {
                        5337 => r.used_aegis_crystal = 1,
                        5338 => r.used_aegis_fruit = 1,
                        5339 => r.used_arcane_crystal = 1,
                        5340 => r.used_galaxy_pearl = 1,
                        5341 => r.used_gummy_worm = 1,
                        _ => r.used_ambrosia = 1,
                    }
                    return Ok(Step::Yield(68, net_send(4, who, 0.0)));
                }
            }
            Ok(Step::Go(68))
        }
        // ItemCheck_UsePlayerSoundOverrideAccessory (45896).
        68 => {
            let s = item_row(ctx, row)?.record;
            let r = &mut state.record;
            if item_use::item_time_is_zero(r) && r.item_animation != 0 && s.voice_slot != 0 {
                item_use::apply_item_time(r, &s);
                let (cx, cy) = r.center();
                let mut c = presentation(PRES_VOICE_OVERRIDE);
                c.ints[1] = s.voice_slot as i32;
                c.ints[2] = who;
                c.floats[0] = cx;
                c.floats[1] = cy;
                return Ok(Step::Yield(70, c));
            }
            Ok(Step::Go(70))
        }
        70 => {
            let s = item_row(ctx, row)?.record;
            if s.type_ == 4095 && state.record.item_animation == 2 {
                return Ok(Step::Yield(72, svc(SVC_RESET_GOLF_BALL, &[])));
            }
            Ok(Step::Go(72))
        }
        72 => {
            let do_placement_action = state.scratch[O_FLAG3] != 0 || state.scratch[O_FLAG2] == 0;
            let context = state.scratch[O_CONTEXT] != 0;
            Ok(Step::Yield(73, OutWriter::call_entry(PLAYER_ENTRY_PLACE_THING).bool(do_placement_action).bool(context).build()?))
        }
        73 => {
            state.scratch[O_CONTEXT] = ArgReader::outputs(want(h)?).bool()? as i32;
            let s = item_row(ctx, row)?.record;
            if s.make_npc > 0 {
                return Ok(Step::Yield(74, svc(SVC_MAKE_NPC_CURSOR_ICON, &[row])));
            }
            Ok(Step::Go(76))
        }
        74 => {
            let r = &state.record;
            if item_use::item_time_is_zero(r) && r.item_animation > 0 && r.control_use_item != 0 && r.alt_function_use == 0 {
                return Ok(Step::Yield(76, call_item(PLAYER_ENTRY_RELEASE_CRITTER, row)?));
            }
            Ok(Step::Go(76))
        }
        // The bone glove (`boneGloveItem` is a reference field: a service answers null / IsAir).
        76 => {
            let s = item_row(ctx, row)?.record;
            let r = &state.record;
            if r.bone_glove_timer == 0 && r.item_animation > 0 && s.damage > 0 {
                return Ok(Step::Yield(77, svc(SVC_BONE_GLOVE_READY, &[])));
            }
            Ok(Step::Go(80))
        }
        77 => {
            if want(h)?.bool_value == 0 {
                return Ok(Step::Go(80));
            }
            state.record.bone_glove_timer = 60;
            let center = state.record.center();
            state.scratch_f[0] = center.0;
            state.scratch_f[1] = center.1;
            let mouse = mouse_world(state, ctx);
            Ok(Step::Yield(78, OutWriter::call_entry(PLAYER_ENTRY_APPLY_RANGE_COMPENSATION).float(0.2).vec2(center).vec2(mouse).build()?))
        }
        78 => {
            let (tx, ty) = ArgReader::outputs(want(h)?).vec2()?;
            let (cx, cy) = (state.scratch_f[0], state.scratch_f[1]);
            // DirectionTo reads Center again (unchanged since).
            let (ex, ey) = state.record.center();
            let (nx, ny) = normalize(tx - ex, ty - ey);
            let mut c = service(SVC_BONE_GLOVE_SPAWN);
            c.floats[0] = cx;
            c.floats[1] = cy;
            c.floats[2] = nx * 10.0;
            c.floats[3] = ny * 10.0;
            Ok(Step::Yield(80, c))
        }
        // The bee sword (type 1124).
        80 => {
            let s = item_row(ctx, row)?.record;
            if s.type_ == 1124 && state.record.item_animation > 0 {
                return Ok(Step::Yield(81, OutWriter::call_entry(PLAYER_ENTRY_GET_MELEE_HITBOX).item(row).rect(a.frame).build()?));
            }
            Ok(Step::Go(88))
        }
        81 => {
            let mut out = ArgReader::outputs(want(h)?);
            let _dont_attack = out.bool()?;
            let rect = out.rect()?;
            set_extra_rect(state, 0, rect);
            if rng.next_max(30).map_err(|_| PLAYER_ERR_RNG)? == 0 {
                let (cx, cy) = state.record.center();
                let (mx, my) = mouse_world(state, ctx);
                let (nx, ny) = normalize(mx - cx, my - cy);
                state.scratch_f[0] = nx * 6.0;
                state.scratch_f[1] = ny * 6.0;
                return Ok(Step::Yield(82, OutWriter::call(PLAYER_CALL_BEE_TYPE).build()?));
            }
            Ok(Step::Go(88))
        }
        82 => {
            state.extra[4] = want(h)?.int_value;
            Ok(Step::Yield(83, OutWriter::call(PLAYER_CALL_BEE_DAMAGE).int(5).build()?))
        }
        83 => {
            state.extra[5] = want(h)?.int_value;
            Ok(Step::Yield(84, OutWriter::call(PLAYER_CALL_BEE_KB).float(0.0).build()?))
        }
        84 => {
            let kb = want(h)?.float_value;
            let rect = extra_rect(state, 0);
            let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
            c.floats[0] = (rect[0] + rect[2] / 2) as f32;
            c.floats[1] = (rect[1] + rect[3] / 2) as f32;
            c.floats[2] = state.scratch_f[0];
            c.floats[3] = state.scratch_f[1];
            c.floats[4] = kb;
            c.ints[0] = state.extra[4];
            c.ints[1] = state.extra[5];
            c.ints[2] = who;
            c.ints[3] = PROJ_SOURCE_ITEM;
            c.ints[4] = row;
            Ok(Step::Yield(85, c))
        }
        85 => {
            let index = want(h)?.int_value;
            Ok(Step::Yield(88, svc(SVC_SET_PROJECTILE_MELEE, &[index])))
        }
        88 => {
            let s = item_row(ctx, row)?.record;
            if s.type_ > 0 && state.record.item_animation > 0 {
                return Ok(Step::Yield(90, OutWriter::call(PLAYER_CALL_MELEE_HITBOX_PARTICLES).item(row).rect(a.frame).build()?));
            }
            Ok(Step::Go(90))
        }
        // The melee swing.
        90 => {
            let s = item_row(ctx, row)?.record;
            let t = s.type_;
            if ((s.damage >= 0 && t > 0 && s.no_melee == 0) || t == 1991 || t == 3183 || t == 4821) && state.record.item_animation > 0 {
                return Ok(Step::Yield(91, OutWriter::call_entry(PLAYER_ENTRY_GET_MELEE_HITBOX).item(row).rect(a.frame).build()?));
            }
            Ok(Step::Go(100))
        }
        91 => {
            let mut out = ArgReader::outputs(want(h)?);
            let dont_attack = out.bool()?;
            let rect = out.rect()?;
            set_extra_rect(state, 8, rect);
            if dont_attack {
                return Ok(Step::Go(100));
            }
            Ok(Step::Yield(92, OutWriter::call(PLAYER_CALL_EMIT_USE_VISUALS).item(row).rect(rect).build()?))
        }
        92 => {
            let t = item_row(ctx, row)?.record.type_;
            if me && (t == 1991 || t == 3183 || t == 4821) {
                return Ok(Step::Yield(93, OutWriter::call_entry(PLAYER_ENTRY_CATCH_CRITTERS).item(row).rect(extra_rect(state, 8)).build()?));
            }
            Ok(Step::Go(93))
        }
        93 => {
            let t = item_row(ctx, row)?.record.type_;
            if t == 3183 || t == 4821 {
                let r = extra_rect(state, 8);
                return Ok(Step::Yield(94, OutWriter::call(PLAYER_CALL_CUT_TILES_FOR_ITEM).item(row).rect(r).bool(true).build()?));
            }
            Ok(Step::Go(94))
        }
        94 => {
            if item_row(ctx, row)?.record.damage > 0 {
                return Ok(Step::Yield(95, OutWriter::call_entry(PLAYER_ENTRY_UPDATE_MELEE_HIT_COOLDOWNS).build()?));
            }
            Ok(Step::Go(100))
        }
        95 => {
            let s = item_row(ctx, row)?.record;
            let r = &state.record;
            let mut knock_back = s.knock_back;
            let mut num4 = 1.0f32;
            if r.kb_glove != 0 {
                num4 += 1.0;
            }
            if r.kb_buff != 0 {
                num4 += 0.5;
            }
            knock_back *= num4;
            if item_row(ctx, held_row(state))?.record.type_ == 3106 {
                knock_back += knock_back * (1.0 - r.stealth);
            }
            state.scratch_f[3] = knock_back;
            Ok(Step::Yield(96, OutWriter::call(PLAYER_CALL_CUT_TILES_FOR_ITEM).item(row).rect(extra_rect(state, 8)).build()?))
        }
        96 => Ok(Step::Yield(97, OutWriter::call_entry(PLAYER_ENTRY_MELEE_HIT_NPCS).item(row).rect(extra_rect(state, 8)).int(a.weapon_damage).float(state.scratch_f[3]).build()?)),
        97 => Ok(Step::Yield(98, OutWriter::call_entry(PLAYER_ENTRY_MELEE_HIT_PVP).item(row).rect(extra_rect(state, 8)).int(a.weapon_damage).float(state.scratch_f[3]).build()?)),
        98 => Ok(Step::Yield(100, OutWriter::call_entry(PLAYER_ENTRY_EMIT_HAMMUSH_PROJECTILES).int(who).item(row).rect(extra_rect(state, 8)).int(a.weapon_damage).build()?)),
        // Type 5464 turns the player toward the mouse on the first frame.
        100 => {
            let s = item_row(ctx, row)?.record;
            let r = &state.record;
            if s.type_ == 5464 && r.item_animation == r.item_animation_max - 1 {
                let (mx, my) = mouse_world(state, ctx);
                let (cx, cy) = mounted_center(state);
                let (vx, vy) = (mx - cx, my - cy);
                state.scratch_f[4] = vx;
                state.scratch_f[5] = vy;
                return Ok(Step::Yield(101, OutWriter::call_entry(PLAYER_ENTRY_CHANGE_DIR).int(if vx > 0.0 { 1 } else { -1 }).build()?));
            }
            Ok(Step::Go(104))
        }
        101 => {
            let d = state.record.direction as f32;
            let (x, y) = (state.scratch_f[4] * d, state.scratch_f[5] * d);
            state.record.item_rotation = (y as f64).atan2(x as f64) as f32;
            Ok(Step::Yield(102, net_send(13, who, 0.0)))
        }
        102 => Ok(Step::Yield(104, net_send(41, who, 0.0))),
        // Type 5644 (spectate).
        104 => {
            let s = item_row(ctx, row)?.record;
            if s.type_ != 5644 || !item_use::item_animation_just_started(&state.record) {
                return Ok(Step::Go(107));
            }
            Ok(Step::Yield(105, OutWriter::call(PLAYER_CALL_ANYONE_TO_SPECTATE).build()?))
        }
        105 => {
            if want(h)?.bool_value != 0 {
                return Ok(Step::Yield(107, svc(SVC_SPECTATE, &[])));
            }
            let mut c = presentation(PRES_ITEM_SOUND);
            c.ints[1] = 198;
            Ok(Step::Yield(106, c))
        }
        106 => Ok(Step::Yield(107, svc(SVC_SPECTATE_NONE_MESSAGE, &[]))),
        107 => Ok(Step::Done(OutWriter::done().bool(state.scratch[O_CONTEXT] != 0).build()?)),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_UseBossSpawners (pristine 44179).

// scratch[0] / [1]: the NPC types to spawn (0 none), scratch[2]: clear WorldGen.spawnEye afterwards.
fn use_boss_spawners(state: &mut PlayerState, h: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<Step, i32> {
    let mut a = ArgReader::args(state);
    let on_which_player = a.int()?;
    let row = a.item()?;
    let who = state.record.who_am_i;
    match state.phase {
        0 => {
            let s = item_row(ctx, row)?.record;
            let r = &state.record;
            if !item_use::item_time_is_zero(r) || r.item_animation <= 0 || !matches!(s.type_, 43 | 70 | 544 | 556 | 557 | 560 | 1133 | 1331 | 4988 | 5120 | 5334) {
                return Ok(done_unit());
            }
            Ok(Step::Yield(1, call_item(PLAYER_ENTRY_SUMMON_ITEM_CHECK, row)?))
        }
        1 => {
            if want(h)?.bool_value == 0 {
                return Ok(done_unit());
            }
            let s = item_row(ctx, row)?.record;
            state.scratch[0] = 0;
            state.scratch[1] = 0;
            state.scratch[2] = 0;
            match s.type_ {
                560 => spawner_roar(state, &s, 50, 0, false),
                43 => {
                    if is_it_day(ctx) {
                        return Ok(done_unit());
                    }
                    spawner_roar(state, &s, 4, 0, true)
                }
                70 | 1331 | 4988 | 5120 => Ok(Step::Yield(2, svc(SVC_ZONE1, &[]))),
                544 | 556 | 557 => {
                    if is_it_day(ctx) {
                        return Ok(done_unit());
                    }
                    Ok(Step::Yield(3, svc(SVC_VARIANT_DISABLED_SUMMON, &[row])))
                }
                5334 => Ok(Step::Yield(4, svc(SVC_SPAWN_MECH_QUEEN, &[who]))),
                1133 => {
                    item_use::apply_item_time(&mut state.record, &s);
                    state.scratch[0] = 222;
                    let mut c = presentation(PRES_ITEM_SOUND);
                    c.ints[1] = 173;
                    c.ints[2] = 1;
                    c.ints[3] = state.record.position_x as i32;
                    c.ints[4] = state.record.position_y as i32;
                    Ok(Step::Yield(10, c))
                }
                _ => Ok(done_unit()),
            }
        }
        // Zone check: ZoneCorrupt zone1[1], ZoneHallow [2], ZoneSnow [5], ZoneCrimson [6].
        2 => {
            let zone1 = want(h)?.int_value;
            let s = item_row(ctx, row)?.record;
            let (bit, npc) = match s.type_ {
                70 => (1, 13),
                1331 => (6, 266),
                4988 => (2, 657),
                _ => (5, 668),
            };
            if zone1 & (1 << bit) == 0 {
                return Ok(done_unit());
            }
            spawner_roar(state, &s, npc, 0, false)
        }
        3 => {
            if want(h)?.bool_value != 0 {
                return Ok(done_unit());
            }
            let s = item_row(ctx, row)?.record;
            match s.type_ {
                544 => spawner_roar(state, &s, 125, 126, false),
                556 => spawner_roar(state, &s, 134, 0, false),
                _ => spawner_roar(state, &s, 127, 0, false),
            }
        }
        4 => {
            if want(h)?.bool_value == 0 {
                return Ok(done_unit());
            }
            let s = item_row(ctx, row)?.record;
            item_use::apply_item_time(&mut state.record, &s);
            Ok(Step::Yield(13, roar(&state.record)))
        }
        10 | 11 => {
            let npc = state.scratch[(state.phase - 10) as usize];
            if npc == 0 {
                return Ok(Step::Go(12));
            }
            let c = if ctx.input.net_mode != 1 { svc(SVC_SPAWN_ON_PLAYER, &[on_which_player, npc]) } else { net_send(61, who, npc as f32) };
            Ok(Step::Yield(state.phase + 1, c))
        }
        12 => {
            if state.scratch[2] != 0 {
                return Ok(Step::Yield(13, svc(SVC_SPAWN_EYE_OFF, &[])));
            }
            Ok(Step::Go(13))
        }
        13 => Ok(done_unit()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `ApplyItemTime(sItem); PlaySound(15, ..)`, then spawn `first` (and `second`) on the player (phases 10..=12).
fn spawner_roar(state: &mut PlayerState, s: &ItemRecord, first: i32, second: i32, spawn_eye_off: bool) -> Result<Step, i32> {
    item_use::apply_item_time(&mut state.record, s);
    state.scratch[0] = first;
    state.scratch[1] = second;
    state.scratch[2] = spawn_eye_off as i32;
    Ok(Step::Yield(10, roar(&state.record)))
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_UseEventItems (pristine 44349). Every block tests `sItem.type` against a different id, so at most one runs.

/// (item type, the NetMessage 61 code, invasion type for `CanStartInvasion` or 0, local when `netMode != 1` (true) or
/// `netMode == 0` (false), sound before `ApplyItemTime`).
fn event_item(t: i32) -> Option<(f32, i32, bool, bool)> {
    match t {
        361 => Some((-1.0, 1, true, false)),
        602 => Some((-2.0, 2, true, false)),
        1315 => Some((-3.0, 3, true, false)),
        1844 => Some((-4.0, 0, true, false)),
        2767 => Some((-6.0, 0, false, true)),
        4271 => Some((-10.0, 0, false, true)),
        3601 => Some((-8.0, 0, false, true)),
        1958 => Some((-5.0, 0, true, false)),
        _ => None,
    }
}

fn use_event_items(state: &mut PlayerState, h: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<Step, i32> {
    let row = ArgReader::args(state).item()?;
    let who = state.record.who_am_i;
    let s = item_row(ctx, row)?.record;
    let Some((net_code, invasion, local_unless_client, sound_first)) = event_item(s.type_) else {
        return Ok(done_unit());
    };
    let i = ctx.input;
    match state.phase {
        0 => {
            let r = &state.record;
            if !item_use::item_time_is_zero(r) || r.item_animation <= 0 {
                return Ok(done_unit());
            }
            if invasion != 0 {
                return Ok(Step::Yield(1, svc(SVC_WORLD_QUERY, &[WQ_CAN_START_INVASION, invasion])));
            }
            let ok = match s.type_ {
                1844 | 1958 => !i.has(PLAYER_WORLD_DAY_TIME) && !i.has(PLAYER_WORLD_PUMPKIN_MOON) && !i.has(PLAYER_WORLD_SNOW_MOON) && !i.has(PLAYER_WORLD_DD2_ONGOING),
                2767 => i.has(PLAYER_WORLD_DAY_TIME) && !i.has(PLAYER_WORLD_ECLIPSE),
                4271 => !i.has(PLAYER_WORLD_DAY_TIME) && !i.has(PLAYER_WORLD_BLOOD_MOON),
                _ => return Ok(Step::Yield(1, svc(SVC_WORLD_QUERY, &[WQ_CAN_SUMMON_LUNATIC_DOOM]))),
            };
            if !ok {
                return Ok(done_unit());
            }
            Ok(Step::Go(2))
        }
        1 => {
            if want(h)?.bool_value == 0 {
                return Ok(done_unit());
            }
            Ok(Step::Go(2))
        }
        // The block: ApplyItemTime and the roar (in pristine's order for each item).
        2 => {
            if sound_first {
                return Ok(Step::Yield(3, roar(&state.record)));
            }
            item_use::apply_item_time(&mut state.record, &s);
            Ok(Step::Yield(4, roar(&state.record)))
        }
        3 => {
            item_use::apply_item_time(&mut state.record, &s);
            Ok(Step::Go(4))
        }
        4 => {
            let local = if local_unless_client { i.net_mode != 1 } else { i.net_mode == 0 };
            let c = if local { svc(SVC_WORLD_ACTION, &[s.type_]) } else { net_send(61, who, net_code) };
            Ok(Step::Yield(5, c))
        }
        5 => Ok(done_unit()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_ApplyPetBuffs (pristine 53820). Every branch tests a different `sItem.type`, so at most one runs.

/// The item types whose branch is `AddBuff(sItem.buffType, 3600)` (603 also needs the collector's edition).
fn adds_own_buff(t: i32) -> bool {
    matches!(
        t,
        669 | 115 | 3060 | 3628 | 3062 | 3577 | 753 | 994 | 1169 | 1170 | 1171 | 1172 | 1180 | 1181 | 1182 | 1183 | 1242 | 1157 | 1309 | 1311 | 1837 | 1312 | 1798 | 1799 | 1802 | 1810 | 1927 | 1959 | 2364 | 2365 | 3043 | 2420
            // switch 1
            | 2535 | 2551 | 2584 | 2587 | 2621 | 2749 | 3249 | 3474 | 3531 | 4269 | 4273 | 4281 | 4607 | 4758 | 5005 | 5069 | 5114 | 5456 | 5663 | 5664 | 6148 | 6149 | 6161 | 6164
            // switch 2
            | 3855 | 3856 | 3857 | 4365 | 4366 | 4425 | 4550 | 4551 | 4603 | 4604 | 4605 | 4701 | 4735 | 4736 | 4737 | 4777 | 4797 | 4798 | 4799 | 4800 | 4801 | 4802 | 4803
            | 4804 | 4805 | 4806 | 4807 | 4808 | 4809 | 4810 | 4811 | 4812 | 4813 | 4814 | 4815 | 4816 | 4817 | 4960 | 5088 | 5089 | 5090 | 5091 | 5098 | 5131 | 5276 | 5297 | 5332
            | 5333 | 5400 | 5466 | 5513 | 5517 | 5523 | 5654
    )
}

fn add_buff(t: i32, time: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_ADD_BUFF).int(t).int(time).int(0).build()
}

// scratch[0] = the drawn buff (425), scratch[1] = the DelBuff loop index.
fn apply_pet_buffs(state: &mut PlayerState, h: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<Step, i32> {
    let row = ArgReader::args(state).item()?;
    match state.phase {
        0 => {
            if !is_my_player(state, ctx) {
                return Ok(done_unit());
            }
            let s = item_row(ctx, row)?.record;
            if s.type_ == 603 {
                return Ok(Step::Yield(1, svc(SVC_WORLD_QUERY, &[WQ_RUNNING_COLLECTORS_EDITION])));
            }
            if s.type_ == 425 {
                let mut num = rng.next_max(3).map_err(|_| PLAYER_ERR_RNG)?;
                if num == 0 {
                    num = 27;
                }
                if num == 1 {
                    num = 101;
                }
                if num == 2 {
                    num = 102;
                }
                state.scratch[0] = num;
                state.scratch[1] = 0;
                return Ok(Step::Go(10));
            }
            if adds_own_buff(s.type_) {
                return Ok(Step::Yield(2, add_buff(s.buff_type, 3600)?));
            }
            Ok(done_unit())
        }
        1 => {
            if want(h)?.bool_value == 0 {
                return Ok(done_unit());
            }
            let s = item_row(ctx, row)?.record;
            Ok(Step::Yield(2, add_buff(s.buff_type, 3600)?))
        }
        2 => Ok(done_unit()),
        // for (i = 0; i < maxBuffs; i++) if (buffType[i] is 27, 101 or 102) { DelBuff(i); i--; }
        10 => {
            let mut i = state.scratch[1];
            while i < PLAYER_BUFF_SLOTS as i32 {
                let b = state.record.buff_type_at(i);
                if b == 27 || b == 101 || b == 102 {
                    state.scratch[1] = i;
                    return Ok(Step::Yield(10, OutWriter::call(PLAYER_CALL_DEL_BUFF).int(i).build()?));
                }
                i += 1;
            }
            Ok(Step::Yield(2, add_buff(state.scratch[0], 3600)?))
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// FreeUpPetsAndMinions (pristine 52421).

// scratch[0] scan start, [1] flag (shoot == 1094), [2] num4, [3] num5, [4] m / n, [5] list.Count, [7] the list entry
// in hand; scratch_f[0] num, [1] num2, [2] num3.
fn free_up_pets_and_minions(state: &mut PlayerState, h: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<Step, i32> {
    let row = ArgReader::args(state).item()?;
    let s = item_row(ctx, row)?;
    let shoot = s.record.shoot;
    match state.phase {
        0 => {
            if shoot == 1093 || shoot == 1112 {
                state.scratch[0] = 0;
                return Ok(Step::Go(10));
            }
            Ok(Step::Go(20))
        }
        // Kill the owned 1093 / 1112 minions.
        10 => Ok(Step::Yield(11, svc(SVC_NEXT_OWNED_PROJECTILE, &[state.scratch[0], 1]))),
        11 => {
            let host = want(h)?;
            let j = host.int_value;
            if j < 0 {
                return Ok(Step::Go(20));
            }
            state.scratch[0] = j + 1;
            let t = host.ints[0];
            if t == 1093 || t == 1112 {
                return Ok(Step::Yield(10, svc(SVC_KILL_PROJECTILE, &[j])));
            }
            Ok(Step::Go(10))
        }
        20 => {
            if shoot == 1094 || shoot == 1113 {
                state.scratch[1] = (shoot == 1094) as i32;
                state.scratch[0] = 0;
                return Ok(Step::Go(21));
            }
            Ok(Step::Go(30))
        }
        21 => Ok(Step::Yield(22, svc(SVC_NEXT_OWNED_PROJECTILE, &[state.scratch[0], 1]))),
        22 => {
            let host = want(h)?;
            let j = host.int_value;
            if j < 0 {
                return Ok(Step::Go(30));
            }
            state.scratch[0] = j + 1;
            let t = host.ints[0];
            let flag = state.scratch[1] != 0;
            if (flag && t == 1113) || (!flag && t == 1094) {
                return Ok(Step::Yield(21, svc(SVC_KILL_PROJECTILE, &[j])));
            }
            Ok(Step::Go(21))
        }
        30 => Ok(Step::Yield(31, svc(SVC_MINION_SACRIFICABLE, &[shoot]))),
        31 => {
            if want(h)?.bool_value == 0 {
                state.scratch[0] = 0;
                return Ok(Step::Go(60));
            }
            Ok(Step::Yield(32, svc(SVC_MINION_LIST_BUILD, &[])))
        }
        32 => {
            let host = want(h)?;
            state.scratch[5] = host.int_value;
            state.scratch_f[0] = host.float_value;
            state.scratch_f[1] = s.staff_minion_slots as f32;
            state.scratch_f[2] = 0.0;
            state.scratch[2] = 388;
            state.scratch[3] = -1;
            state.scratch[4] = 0;
            Ok(Step::Go(33))
        }
        // for (m = 0; m < list.Count; m++): drop 626 and 627 (a 627 linked to the tail 628 is remembered as num5).
        33 => {
            if state.scratch[4] >= state.scratch[5] {
                return Ok(Step::Go(40));
            }
            Ok(Step::Yield(34, svc(SVC_MINION_LIST_GET, &[state.scratch[4]])))
        }
        34 => {
            let host = want(h)?;
            let (index, t) = (host.int_value, host.ints[0]);
            state.scratch[7] = index;
            if t == 626 {
                return Ok(Step::Yield(35, svc(SVC_MINION_LIST_EDIT, &[0, state.scratch[4]])));
            }
            if t == 627 {
                return Ok(Step::Yield(36, svc(SVC_STARDUST_TAIL_LINKED, &[index])));
            }
            state.scratch[4] += 1;
            Ok(Step::Go(33))
        }
        // RemoveAt(m); m-- (the next pass looks at the same m).
        35 => {
            state.scratch[5] = want(h)?.int_value;
            Ok(Step::Go(33))
        }
        36 => {
            if want(h)?.bool_value != 0 {
                state.scratch[3] = state.scratch[7];
            }
            Ok(Step::Yield(35, svc(SVC_MINION_LIST_EDIT, &[0, state.scratch[4]])))
        }
        40 => {
            if state.scratch[3] != -1 {
                return Ok(Step::Yield(41, svc(SVC_STARDUST_ADD_TAIL, &[state.scratch[3]])));
            }
            Ok(Step::Go(42))
        }
        41 => {
            state.scratch[5] = want(h)?.int_value;
            Ok(Step::Go(42))
        }
        42 => {
            state.scratch[4] = 0;
            Ok(Step::Go(50))
        }
        // for (n = 0; n < list.Count; n++): kill until the slots fit.
        50 => {
            let n = state.scratch[4];
            if n >= state.scratch[5] {
                return Ok(Step::Go(58));
            }
            let (num, num2, num3) = (state.scratch_f[0], state.scratch_f[1], state.scratch_f[2]);
            if !(num - num3 > state.record.max_minions as f32 - num2) {
                return Ok(Step::Go(58));
            }
            Ok(Step::Yield(51, svc(SVC_MINION_LIST_GET, &[n])))
        }
        51 => {
            let host = want(h)?;
            let (index, type2, slots) = (host.int_value, host.ints[0], host.floats[0]);
            let num4 = state.scratch[2];
            if type2 == num4 || type2 == 625 || type2 == 628 || type2 == 623 {
                state.scratch[4] += 1;
                return Ok(Step::Go(50));
            }
            if type2 == 388 && num4 == 387 {
                state.scratch[2] = 388;
            }
            if type2 == 387 && num4 == 388 {
                state.scratch[2] = 387;
            }
            state.scratch_f[2] += slots;
            state.scratch[7] = index;
            if type2 == 626 || type2 == 627 {
                return Ok(Step::Yield(52, svc(SVC_STARDUST_RELINK, &[index])));
            }
            Ok(Step::Go(52))
        }
        52 => Ok(Step::Yield(53, svc(SVC_KILL_PROJECTILE, &[state.scratch[7]]))),
        53 => {
            state.scratch[4] += 1;
            Ok(Step::Go(50))
        }
        58 => Ok(Step::Yield(59, svc(SVC_MINION_LIST_EDIT, &[2, 0]))),
        59 => {
            if state.scratch_f[0] + state.scratch_f[1] >= 9.0 {
                return Ok(Step::Yield(99, svc(SVC_ACHIEVEMENT_SPECIAL, &[6])));
            }
            Ok(done_unit())
        }
        // Not sacrificable: kill this item's own projectiles (a projectile killed once is inactive; a second Kill()
        // in pristine returns at once, so one kill per match is the same).
        60 => Ok(Step::Yield(61, svc(SVC_NEXT_OWNED_PROJECTILE, &[state.scratch[0], 0]))),
        61 => {
            let host = want(h)?;
            let j = host.int_value;
            if j < 0 {
                return Ok(done_unit());
            }
            state.scratch[0] = j + 1;
            let t = host.ints[0];
            let kill = t == shoot || (shoot == 72 && (t == 86 || t == 87)) || (s.record.type_ == 5131 && (t == 881 || t == 934));
            if kill {
                return Ok(Step::Yield(60, svc(SVC_KILL_PROJECTILE, &[j])));
            }
            Ok(Step::Go(60))
        }
        99 => Ok(done_unit()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    fn answer() -> PlayerHostResult {
        PlayerHostResult::default()
    }

    fn with_record(record: PlayerRecord) -> PlayerHostResult {
        PlayerHostResult { record, record_changed: 1, ..PlayerHostResult::default() }
    }

    fn owner_args(row: i32) -> PlayerCommand {
        OutWriter::done().bool(false).item(row).int(10).rect([0, 0, 20, 20]).build().unwrap()
    }

    /// Run an OwnerOnlyCode call to DONE, answering every command with `answer` (record kept), and collect the
    /// command kinds and ids.
    fn run_owner(record: PlayerRecord, input: PlayerWorldInput, items: &mut Vec<PlayerItemRow>, answer: impl Fn(&PlayerCommand, &PlayerState) -> PlayerHostResult) -> (Box<PlayerState>, Vec<(u16, i32)>, PlayerCommand) {
        let (status, mut state, mut c) = run_item_entry(PLAYER_ENTRY_OWNER_ONLY_CODE, owner_args(0), record, PlayerFacts::default(), input, items);
        assert_eq!(status, 0);
        let mut seen = vec![];
        for _ in 0..200 {
            if { c.kind } == PLAYER_CMD_DONE {
                return (state, seen, c);
            }
            seen.push((c.kind, { c.ints }[0]));
            let mut host = answer(&c, &state);
            host.record = state.record;
            host.record_changed = 1;
            let (status, next, command) = resume_items(&state, host, items);
            assert_eq!(status, 0, "after {:?}", seen.last());
            state = next;
            c = command;
        }
        panic!("no DONE");
    }

    #[test]
    fn owner_only_code_life_crystal_runs_the_whole_chain() {
        let mut items = item_table();
        items[0].record.type_ = 29;
        items[0].record.use_time = 30;
        items[0].sets = 0;
        let record = PlayerRecord { item_animation: 20, item_animation_max: 30, stat_life_max: 100, stat_life_max2: 100, stat_life: 100, ..PlayerRecord::default() };
        let input = PlayerWorldInput::default(); // my_player 0 == who_am_i 0
        let (state, seen, done) = run_owner(record, input, &mut items, |_, _| answer());
        assert_eq!(({ state.record.stat_life_max }, { state.record.stat_life }, { state.record.item_time }), (120, 120, 30));
        let calls: Vec<i32> = seen.iter().filter(|k| k.0 == PLAYER_CMD_CALL).map(|k| k.1).collect();
        let entry = |e: i32| PLAYER_CALL_ENTRY_BASE + e;
        // The alt-feature uses, then the tool chain, the heal effect, the event / boss items, PlaceThing, the melee swing.
        assert_eq!(&calls[..2], &[entry(PLAYER_ENTRY_TURRET_ALT_FEATURE_USE), entry(PLAYER_ENTRY_MINION_ALT_FEATURE_USE)]);
        let pos = |id: i32| calls.iter().position(|&c| c == id).unwrap_or_else(|| panic!("CALL {id} missing"));
        assert!(pos(entry(PLAYER_ENTRY_USE_WIRING_TOOLS)) < pos(PLAYER_CALL_PLAY_INSTRUMENTS));
        let spos = |k: (u16, i32)| seen.iter().position(|x| *x == k).unwrap_or_else(|| panic!("{k:?} missing"));
        let heal = spos((PLAYER_CMD_PRESENTATION, super::super::u63_small::PRES_HEAL_EFFECT));
        assert!(spos((PLAYER_CMD_CALL, entry(PLAYER_ENTRY_USE_TELEPORT_ROD))) < heal);
        assert!(heal < spos((PLAYER_CMD_CALL, entry(PLAYER_ENTRY_USE_EVENT_ITEMS))));
        assert!(pos(entry(PLAYER_ENTRY_USE_BOSS_SPAWNERS)) < pos(entry(PLAYER_ENTRY_PLACE_THING)));
        assert!(seen.contains(&(PLAYER_CMD_SERVICE, SVC_ACHIEVEMENT_SPECIAL)));
        // Damage 0 and not noMelee: the hitbox and use visuals run, the hits do not (damage is not > 0).
        assert!(calls.contains(&entry(PLAYER_ENTRY_GET_MELEE_HITBOX)) && !calls.contains(&entry(PLAYER_ENTRY_MELEE_HIT_NPCS)));
        assert!(!calls.contains(&entry(PLAYER_ENTRY_SHOOT)), "no shoot projectile");
        assert_eq!({ done.ints }[0], 0, "context out");
    }

    #[test]
    fn owner_only_code_melee_hits_and_shoot() {
        let mut items = item_table();
        items[0].record.type_ = 3106;
        items[0].record.damage = 12;
        items[0].record.shoot = 14;
        items[0].record.knock_back = 4.0;
        items[0].record.use_time = 10;
        items[0].sets = 0;
        let record = PlayerRecord { item_animation: 10, item_animation_max: 11, kb_glove: 1, stealth: 0.5, ..PlayerRecord::default() };
        let (state, seen, done) = run_owner(record, PlayerWorldInput::default(), &mut items, |c, _| {
            let mut h = answer();
            if { c.ints }[0] == PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_PLACE_THING {
                h.ints[0] = 1; // context.SkipItemConsumption = true
            }
            if { c.ints }[0] == PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_GET_MELEE_HITBOX {
                h.ints = [0, 5, 6, 7, 8, 0, 0, 0];
            }
            h
        });
        assert!(seen.contains(&(PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_SHOOT)), "item time 0, animating: shoot");
        assert!(seen.contains(&(PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_MELEE_HIT_NPCS)));
        assert!(seen.contains(&(PLAYER_CMD_CALL, PLAYER_CALL_CUT_TILES_FOR_ITEM)));
        // knockBack 4 * 2 (glove) = 8, + 8 * (1 - 0.5) for the held 3106 = 12.
        assert_eq!({ state.scratch_f }[3], 12.0);
        assert_eq!(({ state.record.tool_time }), 0);
        assert_eq!({ done.ints }[0], 1, "PlaceThing's context comes back out");
    }

    #[test]
    fn boss_spawner_roars_and_spawns_two_twins() {
        let mut items = item_table();
        items[0].record.type_ = 544;
        items[0].record.use_time = 20;
        let record = PlayerRecord { item_animation: 5, ..PlayerRecord::default() };
        let input = PlayerWorldInput::default(); // night, single player
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_USE_BOSS_SPAWNERS, OutWriter::done().int(0).item(0).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_SUMMON_ITEM_CHECK));
        let (_, state, c) = resume_items(&state, with_record(state.record), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE), "SummonItemCheck said no");
        let _ = state;
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_USE_BOSS_SPAWNERS, OutWriter::done().int(0).item(0).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        let (_, state, c) = resume_items(&state, PlayerHostResult { bool_value: 1, ..with_record(state.record) }, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[1]), (PLAYER_CMD_SERVICE, 0), "variant query of row 0");
        let (_, state, c) = resume_items(&state, with_record(state.record), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { state.record.item_time }), (PLAYER_CMD_SOUND, 15, 20));
        let (_, state, c) = resume_items(&state, with_record(state.record), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[2]), (PLAYER_CMD_SERVICE, SVC_SPAWN_ON_PLAYER, 125));
        let (_, state, c) = resume_items(&state, with_record(state.record), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[2]), (SVC_SPAWN_ON_PLAYER, 126));
        let (_, _, c) = resume_items(&state, with_record(state.record), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn event_items_send_on_clients_and_pet_buffs_draw() {
        let mut items = item_table();
        items[0].record.type_ = 4271; // Bloody Tear: sound first, then item time
        items[0].record.use_time = 9;
        let record = PlayerRecord { item_animation: 5, ..PlayerRecord::default() };
        let input = PlayerWorldInput { net_mode: 1, ..PlayerWorldInput::default() };
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_USE_EVENT_ITEMS, OutWriter::done().item(0).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!(({ c.kind }, { state.record.item_time }), (PLAYER_CMD_SOUND, 0));
        let (_, state, c) = resume_items(&state, with_record(state.record), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.floats }[0], { state.record.item_time }), (PLAYER_CMD_NET_SEND, 61, -10.0, 9));
        // Pet buffs: 425 draws natively, deletes the old fairy buffs and adds the drawn one.
        items[0].record.type_ = 425;
        let mut buffs = [0; 44];
        buffs[3] = 101;
        let record = PlayerRecord { buff_type: buffs, ..PlayerRecord::default() };
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_APPLY_PET_BUFFS, OutWriter::done().item(0).build().unwrap(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (PLAYER_CALL_DEL_BUFF, 3));
        let mut after = state.record;
        after.buff_type = [0; 44];
        let (_, _, c) = resume_items(&state, with_record(after), &mut items);
        assert_eq!({ c.ints }[0], PLAYER_CALL_ADD_BUFF);
        assert!([27, 101, 102].contains(&{ c.ints }[1]));
    }

    #[test]
    fn free_up_kills_own_projectiles_of_the_shoot_type() {
        let mut items = item_table();
        items[0].record.shoot = 72;
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_FREE_UP_PETS_AND_MINIONS, OutWriter::done().item(0).build().unwrap(), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (SVC_MINION_SACRIFICABLE, 72));
        let (_, state, c) = resume_items(&state, with_record(state.record), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2]), (SVC_NEXT_OWNED_PROJECTILE, 0, 0));
        let mut found = with_record(state.record);
        found.int_value = 7;
        found.ints[0] = 86;
        let (_, state, c) = resume_items(&state, found, &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (SVC_KILL_PROJECTILE, 7));
        let (_, state, c) = resume_items(&state, with_record(state.record), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (SVC_NEXT_OWNED_PROJECTILE, 8));
        let mut none = with_record(state.record);
        none.int_value = -1;
        let (_, _, c) = resume_items(&state, none, &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }
}
