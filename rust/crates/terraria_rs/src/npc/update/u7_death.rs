//! ABI 30 unit 7 `death`: death events. **Ported** (N30-008): both entries are native and admitted.
//!
//! Entries (npc/update.rs):
//! * entry 112 `DoDeathEvents(Player closestPlayer)` (i0 = closestPlayer.whoAmI)
//! * entry 113 `DoDeathEvents_BeforeLoot(Player closestPlayer)` (i0 = closestPlayer.whoAmI)
//!
//! Source: pristine NPC.cs 80164-80482 DoDeathEvents, 79882-79891 DoDeathEvents_BeforeLoot, 79912-80064
//! DropBossPotionsAndHearts / CelebrateBossDeath / CreateBrickBoxForWallOfFlesh / SummonDungeonSpirit /
//! AdvanceSlimeRain, 80483-80497 ViolentlySpawnNerdySlime. World flags (`NPC.downedX`, `Main.*`), chat broadcasts,
//! achievements, item drops and tile placement are services. GetMoonEventPointScalar / CheckProgressFrostMoon /
//! CheckProgressPumpkinMoon (79396-79685) are called by `checkDead` (unit 6), not from these entries, so they are not
//! here.
//!
//! Ids: presentation and service `npc_unit_id(7, 0..=999)` = 157000..=157999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit7Death.cs` (`PresentationUnit7` / `ServiceUnit7`). No presentation ids.
//!
//! | id     | service | what |
//! |--------|---------|------|
//! | 157100 | world   | int bits (`W_*`) of world facts read by DoDeathEvents; i1 = target (for `Main.player[target].ZoneDungeon`), i2 = type |
//! | 157101 | any npcs | bool `NPC.AnyNPCs(i1)` |
//! | 157102 | slime rain kill | `Main.slimeRainKillCount++`; if `>= i1`: `SpawnOnPlayer(i2, 50)`, count = i3 |
//! | 157103 | roll luck | int `Main.player[i1].RollLuck(i2)` |
//! | 157104 | wall dungeon | bool `Main.wallDungeon[Main.tile[i1, i2].wall]` |
//! | 157105 | new npc (hurt) | int `NewNPC(GetSpawnSource_NPCHurt(), i1, i2, i3)` |
//! | 157106 | spawn on player | `SpawnOnPlayer(i1, i2)` |
//! | 157107 | spawn boss | `SpawnBoss(i1, i2, i3, i4)` |
//! | 157108 | event cleared | `SetEventFlagCleared(ref <flag i1>, i2)` (`EF_*`; `EF_LOCAL` uses a local = i3); bool = flag after |
//! | 157109 | set static | `<static i1> = i2 != 0` (`SF_*`) |
//! | 157110 | static call | i1: 0 `WorldGen.TriggerLunarApocalypse()`, 1 `WorldGen.StartHardmode()`, 2 `Main.StopSlimeRain()`, 3 `AchievementsHelper.NotifyProgressionEvent(i2)` |
//! | 157111 | tower down | i1 = 0 solar, 1 vortex, 2 nebula, 3 stardust: `downedTowerX = true; TowerActiveX = false; UpdateLunarApocalypse(); MessageLunarApocalypse()` |
//! | 157112 | dd2 goblin | `DD2Event.AnnounceGoblinDeath(npc)` |
//! | 157113 | dd2 crystals | bool `DD2Event.ShouldDropCrystals()` |
//! | 157114 | new item | i3 times `Item.NewItem(GetItemSource_Loot(), ..., i1 type, i2 stack)`; i4 = 0 the hitbox overload, 1 the Center overload |
//! | 157115 | find first npc | int `NPC.FindFirstNPC(i1)` |
//! | 157116 | lava collision | bool `Collision.LavaCollision(position, width, height)` |
//! | 157117 | spawn wof | `NPC.SpawnWOF(new Vector2(f0, f1))` |
//! | 157118 | broadcast | `ChatHelper.BroadcastChatMessage(NetworkText.FromKey(Lang.misc[i1].Key), ChatColors.World)` |
//! | 157119 | nerdy slime | after the native NewNPC and draw: `Main.npc[i1].velocity = (f0, f1)`, netUpdate, `CheckAchievement_RealEstateAndTownSlimes`, TownSlimeTransform particle at (f2, f3) |
//! | 157120 | wof brick box | CreateBrickBoxForWallOfFlesh's tile loop, center tile (i1, i2), radius i3 |
//! | 157121 | badger hat | the EoCKilledToday / WoFKilledToday bookkeeping (private statics) for type i1, and item 5004 |
//! | 157122 | celebrate | `DoDeathEvents_CelebrateBossDeath()` (NPCDamageTracker + chat) |
//! | 157123 | were interactions | bool `GetWereThereAnyInteractions()` (reads `Main.npc[realLife]`) |
//!
//! Generic commands: SPAWN_NPC (the nerdy slime, source NPCFromNPCAI), SPAWN_PROJECTILE (tower shield 629, 614's 281),
//! NET_SEND (`SendData(7)` on a server). No CALL.
//!
//! Draws (native, pristine order): the remix King Slime `Next(200)`, the evil boss meteor `Next(2)`, the Empress
//! `NextVector2Circular(50, 50)`, the nerdy slime `NextFloatDirection()`, the boss potions `Next(5, 16)` and hearts
//! `Next(5)`. RollLuck, ShouldDropCrystals, SpawnOnPlayer and friends draw in C# inside their services.

use super::*;

/// The whole unit is ported (the route admits all its entries).
pub const ADMITTED: bool = true;

pub const S_WORLD: i32 = npc_unit_id(NPC_UNIT_DEATH, 100);
pub const S_ANY_NPCS: i32 = npc_unit_id(NPC_UNIT_DEATH, 101);
pub const S_SLIME_RAIN_KILL: i32 = npc_unit_id(NPC_UNIT_DEATH, 102);
pub const S_ROLL_LUCK: i32 = npc_unit_id(NPC_UNIT_DEATH, 103);
pub const S_WALL_DUNGEON: i32 = npc_unit_id(NPC_UNIT_DEATH, 104);
pub const S_NEW_NPC_HURT: i32 = npc_unit_id(NPC_UNIT_DEATH, 105);
pub const S_SPAWN_ON_PLAYER: i32 = npc_unit_id(NPC_UNIT_DEATH, 106);
pub const S_SPAWN_BOSS: i32 = npc_unit_id(NPC_UNIT_DEATH, 107);
pub const S_EVENT_CLEARED: i32 = npc_unit_id(NPC_UNIT_DEATH, 108);
pub const S_SET_STATIC: i32 = npc_unit_id(NPC_UNIT_DEATH, 109);
pub const S_STATIC_CALL: i32 = npc_unit_id(NPC_UNIT_DEATH, 110);
pub const S_TOWER_DOWN: i32 = npc_unit_id(NPC_UNIT_DEATH, 111);
pub const S_DD2_GOBLIN_DEATH: i32 = npc_unit_id(NPC_UNIT_DEATH, 112);
pub const S_DD2_SHOULD_DROP: i32 = npc_unit_id(NPC_UNIT_DEATH, 113);
pub const S_NEW_ITEM: i32 = npc_unit_id(NPC_UNIT_DEATH, 114);
pub const S_FIND_FIRST_NPC: i32 = npc_unit_id(NPC_UNIT_DEATH, 115);
pub const S_LAVA_COLLISION: i32 = npc_unit_id(NPC_UNIT_DEATH, 116);
pub const S_SPAWN_WOF: i32 = npc_unit_id(NPC_UNIT_DEATH, 117);
pub const S_BROADCAST: i32 = npc_unit_id(NPC_UNIT_DEATH, 118);
pub const S_NERDY_SLIME: i32 = npc_unit_id(NPC_UNIT_DEATH, 119);
pub const S_WOF_BRICK_BOX: i32 = npc_unit_id(NPC_UNIT_DEATH, 120);
pub const S_BADGER_HAT: i32 = npc_unit_id(NPC_UNIT_DEATH, 121);
pub const S_CELEBRATE: i32 = npc_unit_id(NPC_UNIT_DEATH, 122);
pub const S_WERE_INTERACTIONS: i32 = npc_unit_id(NPC_UNIT_DEATH, 123);

// S_WORLD bits.
pub const W_DOWNED_SLIME_KING: i32 = 1 << 0;
pub const W_DOWNED_PLANT: i32 = 1 << 1;
pub const W_TARGET_ZONE_DUNGEON: i32 = 1 << 2;
pub const W_READY_KING_SLIME: i32 = 1 << 3; // Main.AnyPlayerReadyToFightKingSlime()
pub const W_DD2_ONGOING: i32 = 1 << 4;
pub const W_SHIELD_SOLAR: i32 = 1 << 5; // ShieldStrengthTowerSolar > 0
pub const W_SHIELD_VORTEX: i32 = 1 << 6;
pub const W_SHIELD_NEBULA: i32 = 1 << 7;
pub const W_SHIELD_STARDUST: i32 = 1 << 8;
pub const W_DOWNED_BOSS2: i32 = 1 << 9;
pub const W_WORLD_SURFACE: i32 = 1 << 10; // Main.isThereAWorldSurface
pub const W_SKYBLOCK_LOW_TILES: i32 = 1 << 11; // WorldGen.Skyblock.lowTiles
pub const W_UNLOCKED_SLIME_BLUE: i32 = 1 << 12;
pub const W_DOWNED_MECH1: i32 = 1 << 13;
pub const W_DOWNED_MECH2: i32 = 1 << 14;
pub const W_DOWNED_MECH3: i32 = 1 << 15;
pub const W_DOWNED_CLOWN: i32 = 1 << 16;
pub const W_SLIME_RAIN_NPC: i32 = 1 << 17; // Main.slimeRainNPC[type]

// S_EVENT_CLEARED flags (NPC.downedX unless noted).
pub const EF_HALLOWEEN_KING: i32 = 0;
pub const EF_HALLOWEEN_TREE: i32 = 1;
pub const EF_CHRISTMAS_TREE: i32 = 2;
pub const EF_CHRISTMAS_ICE_QUEEN: i32 = 3;
pub const EF_CHRISTMAS_SANTANK: i32 = 4;
pub const EF_GOLEM: i32 = 5;
pub const EF_FISHRON: i32 = 6;
pub const EF_EMPRESS: i32 = 7;
pub const EF_DEERCLOPS: i32 = 8;
pub const EF_QUEEN_SLIME: i32 = 9;
pub const EF_QUEEN_BEE: i32 = 10;
pub const EF_ANCIENT_CULTIST: i32 = 11;
pub const EF_MOONLORD: i32 = 12;
pub const EF_SLIME_KING: i32 = 13;
pub const EF_MECH2: i32 = 14;
pub const EF_PLANT: i32 = 15;
pub const EF_BOSS1: i32 = 16;
pub const EF_BOSS2: i32 = 17;
pub const EF_BOSS3: i32 = 18;
pub const EF_MECH3: i32 = 19;
pub const EF_MECH1: i32 = 20;
/// The Wall of Flesh's local `eventFlag` (= `Main.hardMode` before `StartHardmode`), passed in i3.
pub const EF_LOCAL: i32 = 21;

// S_SET_STATIC targets.
pub const SF_DOWNED_CLOWN: i32 = 0;
pub const SF_DOWNED_MECH_ANY: i32 = 1;
pub const SF_LUNAR_APOCALYPSE_UP: i32 = 2;
pub const SF_UNLOCKED_SLIME_BLUE: i32 = 3;
pub const SF_SHADOW_ORB_SMASHED: i32 = 4; // WorldGen.shadowOrbSmashed
pub const SF_SPAWN_METEOR: i32 = 5; // WorldGen.spawnMeteor

// S_STATIC_CALL targets.
pub const SC_TRIGGER_LUNAR_APOCALYPSE: i32 = 0;
pub const SC_START_HARDMODE: i32 = 1;
pub const SC_STOP_SLIME_RAIN: i32 = 2;
pub const SC_NOTIFY_PROGRESSION: i32 = 3;

/// Per-entry admission: both entries are ported.
pub fn admits(entry: i32) -> bool {
    ADMITTED || entry == NPC_ENTRY_DO_DEATH_EVENTS || entry == NPC_ENTRY_DEATH_EVENTS_BEFORE_LOOT
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match state.args.kind as i32 {
        NPC_ENTRY_DO_DEATH_EVENTS => death_events(state, host, ctx, rng),
        NPC_ENTRY_DEATH_EVENTS_BEFORE_LOOT => before_loot(state, host),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Helpers.

/// The host's answer for a resume phase (consumed once; a resume phase reached without one is a bad state).
fn take(h: &mut Option<&NpcHostResult>) -> Result<NpcHostResult, i32> {
    match h.take() {
        Some(r) if r.status == 0 => Ok(*r),
        Some(_) => Err(NPC_ERR_BAD_HOST),
        None => Err(NPC_ERR_BAD_STATE),
    }
}

fn host_bool(r: &NpcHostResult) -> bool {
    r.bool_value != 0 || r.int_value != 0
}

/// Yield `c` and resume at `next`.
fn yield_cmd(state: &mut NpcAiState, next: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = next;
    state.waiting = c.kind;
    Ok(c)
}

/// Yield service `id` with `ints` in i1.. and `floats` in f0.., resuming at `next`.
fn service(state: &mut NpcAiState, next: u16, id: i32, ints: &[i32], floats: &[f32]) -> Result<NpcCommand, i32> {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    for (k, v) in ints.iter().enumerate().take(7) {
        c.ints[k + 1] = *v;
    }
    for (k, v) in floats.iter().enumerate().take(8) {
        c.floats[k] = *v;
    }
    yield_cmd(state, next, c)
}

fn finish(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = P_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(done_with(0, 0.0))
}

/// `NetMessage.SendData(7)` (all defaults).
fn send_world_data() -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_NET_SEND);
    c.ints[0] = 7;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c
}

/// `Projectile.NewProjectile(GetSpawnSource_ForProjectile(), x, y, 0f, 0f, type, damage, 0f, Main.myPlayer, ai0, ai1)`.
fn projectile(x: f32, y: f32, kind: i32, damage: i32, owner: i32, ai0: f32, ai1: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats[0] = x;
    c.floats[1] = y;
    c.floats[5] = ai0;
    c.floats[6] = ai1;
    c.ints[0] = kind;
    c.ints[1] = damage;
    c.ints[2] = owner;
    c.ints[3] = 0;
    c
}

/// `NPC.AnyInteractions()` on the record.
fn any_interactions(r: &NpcRecord, input: &NpcAiInput) -> bool {
    if input.net_mode == 0 {
        r.player_interaction(input.my_player)
    } else {
        (0..255).any(|i| r.player_interaction(i))
    }
}

/// `UnifiedRandom.NextFloat()`.
fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

/// `Utils.NextFloatDirection`: `(float)r.NextDouble() * 2f - 1f`.
fn next_float_direction(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32 * 2.0 - 1.0
}

/// `Utils.NextVector2Circular(w, h)`: `NextVector2Unit() * new Vector2(w, h) * NextFloat()`.
fn next_vector2_circular(rng: &mut UnifiedRandom, w: f32, h: f32) -> (f32, f32) {
    let angle = 0.0f32 + std::f32::consts::PI * 2.0 * next_float(rng);
    let (ux, uy) = ((angle as f64).cos() as f32, (angle as f64).sin() as f32);
    let f = next_float(rng);
    (ux * w * f, uy * h * f)
}

/// The potion of `DoDeathEvents_DropBossPotionsAndHearts`.
fn boss_potion(t: i32) -> i32 {
    if t == 113 || t == 35 || t == 668 {
        188
    } else if t == 222 {
        1134
    } else if t == 657 || (t > 113 && t < 222) || t == 636 || t == 245 || t == 262 || t == 370 || t == 395 || t == 439 {
        499
    } else if t == 398 {
        3544
    } else {
        28
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 113: DoDeathEvents_BeforeLoot (pristine 79882).

fn before_loot(state: &mut NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcCommand, i32> {
    let mut h = host;
    match state.phase {
        0 => {
            if h.is_some() {
                return Err(NPC_ERR_BAD_STATE);
            }
            let t = state.record.npc_type;
            if (t - 125) as u32 <= 1 {
                let other = if t == 125 { 126 } else { 125 };
                return service(state, 1, S_ANY_NPCS, &[other], &[]);
            }
            finish(state)
        }
        1 => {
            let r = take(&mut h)?;
            if host_bool(&r) {
                state.record.value = 0.0;
                state.record.boss = 0;
            }
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 112: DoDeathEvents (pristine 80164). One phase per step; a phase that yields resumes at a phase that takes
// the host's answer. `extra[0]` holds the S_WORLD bits, `scratch[0]` a case local.

// Prologue.
const P_WORLD_ASK: u16 = 0;
const P_WORLD_GOT: u16 = 1;
const P_SLIME_RAIN: u16 = 2;
const P_SLIME_RAIN_ANY: u16 = 3;
const P_SLIME_RAIN_DONE: u16 = 4;
const P_SPIRIT: u16 = 5;
const P_SPIRIT_LUCK: u16 = 6;
const P_SPIRIT_WALL: u16 = 7;
const P_SPIRIT_DONE: u16 = 8;
const P_REMIX: u16 = 9;
const P_REMIX_ANY: u16 = 10;
const P_REMIX_DONE: u16 = 11;
const P_SWITCH: u16 = 12;
/// Take the answer of the switch's last command and go to the boss block.
const P_CASE_END: u16 = 19;
// Switch cases.
const P_DD2_GOBLIN_DONE: u16 = 21;
const P_DD2_CRYSTALS: u16 = 22;
const P_DD2_CRYSTALS_GOT: u16 = 23;
const P_TOWER_FOUND: u16 = 25;
const P_GUIDE_LAVA_GOT: u16 = 27;
const P_SEND_7_IF_SERVER: u16 = 29;
const P_CULTIST_CLEARED: u16 = 30;
const P_MOONLORD_CLEARED: u16 = 31;
const P_MOONLORD_APOCALYPSE: u16 = 32;
const P_KS_RAIN: u16 = 33;
const P_KS_RAIN_STOPPED: u16 = 34;
const P_KS_RAIN_NOTIFIED: u16 = 35;
const P_KS_NERDY: u16 = 36;
const P_KS_NERDY_UNLOCKED: u16 = 37;
const P_KS_NERDY_SPAWNED: u16 = 38;
const P_KS_NERDY_DONE: u16 = 39;
const P_KS_CLEARED: u16 = 41;
const P_MECH_CLEARED: u16 = 42;
const P_PLANT_CLEARED: u16 = 43;
const P_EVIL_ORB: u16 = 44;
const P_EVIL_ORB_DONE: u16 = 45;
const P_EVIL_METEOR: u16 = 46;
const P_EVIL_METEOR_DONE: u16 = 47;
const P_EVIL_CLEARED: u16 = 48;
const P_WOF_BOX_DONE: u16 = 51;
const P_WOF_HARDMODE_DONE: u16 = 52;
const P_WOF_BROADCAST_DONE: u16 = 53;
const P_WOF_CLEARED: u16 = 54;
const P_EMPRESS_INTERACTIONS: u16 = 56;
const P_EMPRESS_ANY: u16 = 57;
// Boss block.
const P_BOSS: u16 = 90;
const P_BOSS_POTIONS_DONE: u16 = 91;
const P_BOSS_HEARTS_DONE: u16 = 92;
const P_BOSS_BADGER_DONE: u16 = 93;
const P_BOSS_CELEBRATE_DONE: u16 = 94;
const P_BOSS_SEND_DONE: u16 = 95;
const P_FINISH: u16 = 98;
const P_DONE: u16 = 99;

fn death_events(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let mut h = host;
    if state.phase == P_WORLD_ASK && h.is_some() {
        return Err(NPC_ERR_BAD_STATE);
    }
    let input = ctx.input;
    let closest = { state.args.ints }[0];
    let server = input.net_mode == 2;
    for _ in 0..64 {
        let world = state.extra[0];
        let r = state.record;
        let t = r.npc_type;
        let boss = r.boss != 0;
        let (cx, cy) = r.center();
        match state.phase {
            P_WORLD_ASK => return service(state, P_WORLD_GOT, S_WORLD, &[r.target, t], &[]),
            P_WORLD_GOT => {
                state.extra[0] = take(&mut h)?.int_value;
                state.phase = P_SLIME_RAIN;
            }
            // DoDeathEvents_AdvanceSlimeRain.
            P_SLIME_RAIN => {
                if input.world_flags & NPC_WORLD_SLIME_RAIN != 0 && world & W_SLIME_RAIN_NPC != 0 {
                    return service(state, P_SLIME_RAIN_ANY, S_ANY_NPCS, &[50], &[]);
                }
                state.phase = P_SPIRIT;
            }
            P_SLIME_RAIN_ANY => {
                if !host_bool(&take(&mut h)?) {
                    let mut num = 150;
                    if world & W_DOWNED_SLIME_KING != 0 {
                        num /= 2;
                    }
                    return service(state, P_SLIME_RAIN_DONE, S_SLIME_RAIN_KILL, &[num, closest, -num / 2], &[]);
                }
                state.phase = P_SPIRIT;
            }
            P_SLIME_RAIN_DONE => {
                take(&mut h)?;
                state.phase = P_SPIRIT;
            }
            // DoDeathEvents_SummonDungeonSpirit.
            P_SPIRIT => {
                let value = r.value;
                if r.life_max > 100
                    && t != 288
                    && value > 0.0
                    && r.has_player_target()
                    && input.hard_mode != 0
                    && world & W_DOWNED_PLANT != 0
                    && world & W_TARGET_ZONE_DUNGEON != 0
                {
                    let range = if input.expert_mode != 0 { 9 } else { 13 };
                    return service(state, P_SPIRIT_LUCK, S_ROLL_LUCK, &[closest, range], &[]);
                }
                state.phase = P_REMIX;
            }
            P_SPIRIT_LUCK => {
                if take(&mut h)?.int_value == 0 {
                    return service(state, P_SPIRIT_WALL, S_WALL_DUNGEON, &[cx as i32 / 16, cy as i32 / 16], &[]);
                }
                state.phase = P_REMIX;
            }
            P_SPIRIT_WALL => {
                if host_bool(&take(&mut h)?) {
                    return service(state, P_SPIRIT_DONE, S_NEW_NPC_HURT, &[cx as i32, cy as i32, 288], &[]);
                }
                state.phase = P_REMIX;
            }
            P_SPIRIT_DONE => {
                take(&mut h)?;
                state.phase = P_REMIX;
            }
            // Remix: King Slime from slimes.
            P_REMIX => {
                if input.remix_world != 0
                    && world & W_DOWNED_SLIME_KING == 0
                    && any_interactions(&r, input)
                    && world & W_READY_KING_SLIME != 0
                    && t == 1
                {
                    return service(state, P_REMIX_ANY, S_ANY_NPCS, &[50], &[]);
                }
                state.phase = P_SWITCH;
            }
            P_REMIX_ANY => {
                if !host_bool(&take(&mut h)?) && rng.next_max(200).map_err(|_| NPC_ERR_RNG)? == 0 {
                    return service(state, P_REMIX_DONE, S_SPAWN_ON_PLAYER, &[closest, 50], &[]);
                }
                state.phase = P_SWITCH;
            }
            P_REMIX_DONE => {
                take(&mut h)?;
                state.phase = P_SWITCH;
            }
            P_SWITCH => {
                // A registered hook replaces the type's case (platform step 0b, `npc::hooks`).
                if let Some(hook) = crate::npc::hooks::NPC_DEATH_HOOKS.get(t) {
                    match hook(state, ctx, world, rng)? {
                        Some(c) => return yield_cmd(state, P_CASE_END, c),
                        None => state.phase = P_BOSS,
                    }
                    continue;
                }
                if let Some(c) = switch(state, t, boss, world, input, (cx, cy))? {
                    return Ok(c);
                }
            }
            P_CASE_END => {
                take(&mut h)?;
                state.phase = P_BOSS;
            }
            // 552-554 / 555-578: Old One's Army.
            P_DD2_GOBLIN_DONE => {
                take(&mut h)?;
                state.phase = P_DD2_CRYSTALS;
            }
            P_DD2_CRYSTALS => return service(state, P_DD2_CRYSTALS_GOT, S_DD2_SHOULD_DROP, &[], &[]),
            P_DD2_CRYSTALS_GOT => {
                if host_bool(&take(&mut h)?) {
                    return service(state, P_CASE_END, S_NEW_ITEM, &[3822, 1, 1, 1], &[]);
                }
                state.phase = P_BOSS;
            }
            // Pillar enemies: the shield projectile aims at FindFirstNPC(tower).
            P_TOWER_FOUND => {
                let first = take(&mut h)?.int_value;
                return yield_cmd(state, P_CASE_END, projectile(cx, cy, 629, 0, input.my_player, first as f32, 0.0));
            }
            // 22: the Guide in lava.
            P_GUIDE_LAVA_GOT => {
                if host_bool(&take(&mut h)?) {
                    return service(state, P_CASE_END, S_SPAWN_WOF, &[], &[r.position_x, r.position_y]);
                }
                state.phase = P_BOSS;
            }
            P_SEND_7_IF_SERVER => {
                take(&mut h)?;
                if server {
                    return yield_cmd(state, P_CASE_END, send_world_data());
                }
                state.phase = P_BOSS;
            }
            P_CULTIST_CLEARED => {
                take(&mut h)?;
                return service(state, P_CASE_END, S_STATIC_CALL, &[SC_TRIGGER_LUNAR_APOCALYPSE], &[]);
            }
            P_MOONLORD_CLEARED => {
                take(&mut h)?;
                return service(state, P_MOONLORD_APOCALYPSE, S_SET_STATIC, &[SF_LUNAR_APOCALYPSE_UP, 0], &[]);
            }
            P_MOONLORD_APOCALYPSE => {
                take(&mut h)?;
                if input.get_good_world != 0 {
                    return service(state, P_CASE_END, S_STATIC_CALL, &[SC_NOTIFY_PROGRESSION, 30], &[]);
                }
                state.phase = P_BOSS;
            }
            // 50: King Slime.
            P_KS_RAIN => {
                if input.world_flags & NPC_WORLD_SLIME_RAIN != 0 {
                    return service(state, P_KS_RAIN_STOPPED, S_STATIC_CALL, &[SC_STOP_SLIME_RAIN], &[]);
                }
                state.phase = P_KS_NERDY;
            }
            P_KS_RAIN_STOPPED => {
                take(&mut h)?;
                return service(state, P_KS_RAIN_NOTIFIED, S_STATIC_CALL, &[SC_NOTIFY_PROGRESSION, 16], &[]);
            }
            P_KS_RAIN_NOTIFIED => {
                take(&mut h)?;
                state.phase = P_KS_NERDY;
            }
            P_KS_NERDY => {
                if input.net_mode != 1 && world & W_UNLOCKED_SLIME_BLUE == 0 {
                    return service(state, P_KS_NERDY_UNLOCKED, S_SET_STATIC, &[SF_UNLOCKED_SLIME_BLUE, 1], &[]);
                }
                state.phase = P_KS_CLEARED;
            }
            P_KS_NERDY_UNLOCKED => {
                take(&mut h)?;
                // ViolentlySpawnNerdySlime: NewNPC(GetSpawnSourceForNPCFromNPCAI(), (int)Center.X - 10, (int)Center.Y, 670).
                let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
                c.ints[0] = cx as i32 - 10;
                c.ints[1] = cy as i32;
                c.ints[2] = 670;
                c.ints[3] = 0;
                c.ints[4] = 255;
                c.ints[5] = 0;
                return yield_cmd(state, P_KS_NERDY_SPAWNED, c);
            }
            P_KS_NERDY_SPAWNED => {
                let index = take(&mut h)?.int_value;
                let vx = next_float_direction(rng) * 3.0;
                return service(state, P_KS_NERDY_DONE, S_NERDY_SLIME, &[index], &[vx, -10.0, cx, cy]);
            }
            P_KS_NERDY_DONE => {
                take(&mut h)?;
                state.phase = P_KS_CLEARED;
            }
            P_KS_CLEARED => return service(state, P_SEND_7_IF_SERVER, S_EVENT_CLEARED, &[EF_SLIME_KING, 11], &[]),
            P_MECH_CLEARED => {
                take(&mut h)?;
                return service(state, P_CASE_END, S_SET_STATIC, &[SF_DOWNED_MECH_ANY, 1], &[]);
            }
            P_PLANT_CLEARED => {
                take(&mut h)?;
                if state.scratch[0] == 0 {
                    return service(state, P_CASE_END, S_BROADCAST, &[33], &[]);
                }
                state.phase = P_BOSS;
            }
            // 13-15 / 266: the evil bosses.
            P_EVIL_ORB => {
                if world & W_SKYBLOCK_LOW_TILES != 0 {
                    return service(state, P_EVIL_ORB_DONE, S_SET_STATIC, &[SF_SHADOW_ORB_SMASHED, 1], &[]);
                }
                state.phase = P_EVIL_METEOR;
            }
            P_EVIL_ORB_DONE => {
                take(&mut h)?;
                state.phase = P_EVIL_METEOR;
            }
            P_EVIL_METEOR => {
                if world & W_WORLD_SURFACE != 0 && (world & W_DOWNED_BOSS2 == 0 || rng.next_max(2).map_err(|_| NPC_ERR_RNG)? == 0) {
                    return service(state, P_EVIL_METEOR_DONE, S_SET_STATIC, &[SF_SPAWN_METEOR, 1], &[]);
                }
                state.phase = P_EVIL_CLEARED;
            }
            P_EVIL_METEOR_DONE => {
                take(&mut h)?;
                state.phase = P_EVIL_CLEARED;
            }
            P_EVIL_CLEARED => return service(state, P_CASE_END, S_EVENT_CLEARED, &[EF_BOSS2, 14], &[]),
            // 113: the Wall of Flesh.
            P_WOF_BOX_DONE => {
                take(&mut h)?;
                state.scratch[0] = input.hard_mode as i32; // bool eventFlag = Main.hardMode;
                return service(state, P_WOF_HARDMODE_DONE, S_STATIC_CALL, &[SC_START_HARDMODE], &[]);
            }
            P_WOF_HARDMODE_DONE => {
                take(&mut h)?;
                let mechs = W_DOWNED_MECH1 | W_DOWNED_MECH2 | W_DOWNED_MECH3;
                if world & mechs == mechs && state.scratch[0] == 0 {
                    return service(state, P_WOF_BROADCAST_DONE, S_BROADCAST, &[32], &[]);
                }
                state.phase = P_WOF_CLEARED;
            }
            P_WOF_BROADCAST_DONE => {
                take(&mut h)?;
                state.phase = P_WOF_CLEARED;
            }
            P_WOF_CLEARED => {
                let local = state.scratch[0];
                return service(state, P_CASE_END, S_EVENT_CLEARED, &[EF_LOCAL, 19, local], &[]);
            }
            // 661: the Empress from the Prismatic Lacewing.
            P_EMPRESS_INTERACTIONS => {
                if host_bool(&take(&mut h)?) {
                    return service(state, P_EMPRESS_ANY, S_ANY_NPCS, &[636], &[]);
                }
                state.phase = P_BOSS;
            }
            P_EMPRESS_ANY => {
                if !host_bool(&take(&mut h)?) {
                    let (bx, by) = (cx + 0.0, cy + -200.0);
                    let (dx, dy) = next_vector2_circular(rng, 50.0, 50.0);
                    let (vx, vy) = (bx + dx, by + dy);
                    return service(state, P_CASE_END, S_SPAWN_BOSS, &[vx as i32, vy as i32, 636, closest], &[]);
                }
                state.phase = P_BOSS;
            }
            // if (boss): DropBossPotionsAndHearts, CelebrateBossDeath, SendData(7).
            P_BOSS => {
                if !boss {
                    state.phase = P_FINISH;
                    continue;
                }
                let stack = rng.next_range(5, 16).map_err(|_| NPC_ERR_RNG)?;
                return service(state, P_BOSS_POTIONS_DONE, S_NEW_ITEM, &[boss_potion(t), stack, 1, 0], &[]);
            }
            P_BOSS_POTIONS_DONE => {
                take(&mut h)?;
                let hearts = rng.next_max(5).map_err(|_| NPC_ERR_RNG)? + 5;
                return service(state, P_BOSS_HEARTS_DONE, S_NEW_ITEM, &[58, 1, hearts, 0], &[]);
            }
            P_BOSS_HEARTS_DONE => {
                take(&mut h)?;
                return service(state, P_BOSS_BADGER_DONE, S_BADGER_HAT, &[t], &[]);
            }
            P_BOSS_BADGER_DONE => {
                take(&mut h)?;
                return service(state, P_BOSS_CELEBRATE_DONE, S_CELEBRATE, &[], &[]);
            }
            P_BOSS_CELEBRATE_DONE => {
                take(&mut h)?;
                if server {
                    return yield_cmd(state, P_BOSS_SEND_DONE, send_world_data());
                }
                state.phase = P_FINISH;
            }
            P_BOSS_SEND_DONE => {
                take(&mut h)?;
                state.phase = P_FINISH;
            }
            P_FINISH => return finish(state),
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
    Err(NPC_ERR_BAD_STATE)
}

/// The `switch (type)` of DoDeathEvents: yields the case's first command, or goes on to the boss block.
fn switch(state: &mut NpcAiState, t: i32, boss: bool, world: i32, input: &NpcAiInput, center: (f32, f32)) -> Result<Option<NpcCommand>, i32> {
    let (cx, cy) = center;
    let r = state.record;
    let pumpkin = input.world_flags & NPC_WORLD_PUMPKIN_MOON != 0;
    let snow = input.world_flags & NPC_WORLD_SNOW_MOON != 0;
    let cleared = |state: &mut NpcAiState, next: u16, flag: i32, event: i32| service(state, next, S_EVENT_CLEARED, &[flag, event], &[]).map(Some);
    match t {
        216 => {
            let (px, py, target) = (r.position_x, r.position_y, r.target);
            return service(state, P_CASE_END, S_SPAWN_BOSS, &[px as i32, py as i32, 662, target], &[]).map(Some);
        }
        327 if pumpkin => return cleared(state, P_CASE_END, EF_HALLOWEEN_KING, 5),
        325 if pumpkin => return cleared(state, P_CASE_END, EF_HALLOWEEN_TREE, 4),
        344 if snow => return cleared(state, P_CASE_END, EF_CHRISTMAS_TREE, 21),
        345 if snow => return cleared(state, P_CASE_END, EF_CHRISTMAS_ICE_QUEEN, 20),
        346 if snow => return cleared(state, P_CASE_END, EF_CHRISTMAS_SANTANK, 22),
        552..=554 => {
            if world & W_DD2_ONGOING != 0 {
                return service(state, P_DD2_GOBLIN_DONE, S_DD2_GOBLIN_DEATH, &[], &[]).map(Some);
            }
        }
        555..=565 | 568..=578 => {
            state.phase = P_DD2_CRYSTALS;
            return Ok(None);
        }
        412..=419 | 518 | 425..=427 | 429 | 420 | 421 | 423 | 424 | 402 | 405 | 407 | 409 | 411 => {
            let (shield, tower) = match t {
                412..=419 | 518 => (W_SHIELD_SOLAR, 517),
                425..=427 | 429 => (W_SHIELD_VORTEX, 422),
                420 | 421 | 423 | 424 => (W_SHIELD_NEBULA, 507),
                _ => (W_SHIELD_STARDUST, 493),
            };
            if world & shield != 0 {
                return service(state, P_TOWER_FOUND, S_FIND_FIRST_NPC, &[tower], &[]).map(Some);
            }
        }
        517 => return service(state, P_CASE_END, S_TOWER_DOWN, &[0], &[]).map(Some),
        422 => return service(state, P_CASE_END, S_TOWER_DOWN, &[1], &[]).map(Some),
        507 => return service(state, P_CASE_END, S_TOWER_DOWN, &[2], &[]).map(Some),
        493 => return service(state, P_CASE_END, S_TOWER_DOWN, &[3], &[]).map(Some),
        245 => return cleared(state, P_CASE_END, EF_GOLEM, 6),
        370 => return cleared(state, P_CASE_END, EF_FISHRON, 7),
        636 => return cleared(state, P_CASE_END, EF_EMPRESS, 23),
        668 => return cleared(state, P_CASE_END, EF_DEERCLOPS, 25),
        657 => return cleared(state, P_CASE_END, EF_QUEEN_SLIME, 24),
        22 => {
            return service(state, P_GUIDE_LAVA_GOT, S_LAVA_COLLISION, &[], &[]).map(Some);
        }
        614 => {
            let damage = if r.spawned_from_statue != 0 { 0 } else { 175 };
            let ai1 = (r.release_owner as i32 + 1) as f32;
            return yield_cmd(state, P_CASE_END, projectile(cx, cy, 281, damage, input.my_player, -2.0, ai1)).map(Some);
        }
        109 => {
            if world & W_DOWNED_CLOWN == 0 {
                return service(state, P_SEND_7_IF_SERVER, S_SET_STATIC, &[SF_DOWNED_CLOWN, 1], &[]).map(Some);
            }
        }
        222 => return cleared(state, P_SEND_7_IF_SERVER, EF_QUEEN_BEE, 8),
        439 => return cleared(state, P_CULTIST_CLEARED, EF_ANCIENT_CULTIST, 9),
        398 => return cleared(state, P_MOONLORD_CLEARED, EF_MOONLORD, 10),
        50 => {
            state.phase = P_KS_RAIN;
            return Ok(None);
        }
        125 | 126 if boss => return cleared(state, P_MECH_CLEARED, EF_MECH2, 17),
        262 => {
            state.scratch[0] = (world & W_DOWNED_PLANT != 0) as i32; // bool flag = downedPlantBoss;
            return cleared(state, P_PLANT_CLEARED, EF_PLANT, 12);
        }
        4 => return cleared(state, P_CASE_END, EF_BOSS1, 13),
        13..=15 | 266 if boss => {
            state.phase = P_EVIL_ORB;
            return Ok(None);
        }
        35 if boss => return cleared(state, P_CASE_END, EF_BOSS3, 15),
        127 if boss => return cleared(state, P_MECH_CLEARED, EF_MECH3, 18),
        134 if boss => return cleared(state, P_MECH_CLEARED, EF_MECH1, 16),
        113 => {
            if input.net_mode != 1 {
                // CreateBrickBoxForWallOfFlesh's bounds; the tile loop is the service.
                let (px, py, w, hgt) = (r.position_x, r.position_y, r.width, r.height);
                let num = (px + (w / 2) as f32) as i32 / 16;
                let num2 = (py + (hgt / 2) as f32) as i32 / 16;
                let num3 = w / 2 / 16 + 1;
                return service(state, P_WOF_BOX_DONE, S_WOF_BRICK_BOX, &[num, num2, num3], &[]).map(Some);
            }
        }
        661 => {
            if input.net_mode != 1 {
                return service(state, P_EMPRESS_INTERACTIONS, S_WERE_INTERACTIONS, &[], &[]).map(Some);
            }
        }
        _ => {}
    }
    state.phase = P_BOSS;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run an entry to DONE, answering every command with `answer(command) -> (int_value, bool)`. Returns the
    /// commands (DONE last) and the final state.
    fn drive(entry: i32, closest: i32, record: NpcRecord, input: NpcAiInput, answer: impl Fn(&NpcCommand) -> i32) -> (Vec<NpcCommand>, NpcAiState) {
        let mut args = NpcCommand::default();
        args.ints[0] = closest;
        let (status, mut state, mut command) = super::super::tests::run_entry(entry, args, record, input);
        assert_eq!(status, 0);
        let (ps, ns) = (vec![NpcPlayer::default(); PLAYER_SLOTS], vec![NpcPeer::default(); NPC_SLOTS]);
        let mut seen = vec![command];
        while command.kind != NPC_CMD_DONE {
            assert!(seen.len() < 64, "runaway");
            let v = answer(&command);
            let host = NpcHostResult { int_value: v, bool_value: (v != 0) as u8, rng: state.rng, record: state.record, record_changed: 1, ..NpcHostResult::default() };
            let mut next = NpcAiState::default();
            let status = trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut next, &mut command);
            assert_eq!(status, 0, "after {:?}", seen.last().map(|c| { c.ints }));
            state = next;
            seen.push(command);
        }
        (seen, state)
    }

    fn service_ids(cs: &[NpcCommand]) -> Vec<i32> {
        cs.iter()
            .map(|c| {
                let (kind, ints) = (c.kind, c.ints);
                if kind == NPC_CMD_SERVICE { ints[0] } else { -(kind as i32) }
            })
            .collect()
    }

    fn npc(t: i32, boss: bool) -> NpcRecord {
        NpcRecord { active: 1, npc_type: t, boss: boss as u8, position_x: 320.0, position_y: 480.0, width: 40, height: 60, life_max: 200, value: 10.0, target: 0, ..NpcRecord::default() }
    }

    #[test]
    fn admitted() {
        assert!(admits(NPC_ENTRY_DO_DEATH_EVENTS) && admits(NPC_ENTRY_DEATH_EVENTS_BEFORE_LOOT));
        assert!(npc_update_admitted(NPC_ENTRY_DO_DEATH_EVENTS));
    }

    #[test]
    fn before_loot_twins() {
        let (cs, state) = drive(NPC_ENTRY_DEATH_EVENTS_BEFORE_LOOT, 0, npc(125, true), NpcAiInput::default(), |_| 1);
        assert_eq!(({ cs[0].ints }[0], { cs[0].ints }[1]), (S_ANY_NPCS, 126));
        assert_eq!((state.record.boss, { state.record.value }), (0, 0.0));
        let (_, state) = drive(NPC_ENTRY_DEATH_EVENTS_BEFORE_LOOT, 0, npc(126, true), NpcAiInput::default(), |_| 0);
        assert_eq!(state.record.boss, 1);
        let (cs, _) = drive(NPC_ENTRY_DEATH_EVENTS_BEFORE_LOOT, 0, npc(1, false), NpcAiInput::default(), |_| 1);
        assert_eq!(cs.len(), 1);
    }

    fn death_hook(state: &mut NpcAiState, _: &NpcContext, world: i32, _: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
        state.record.ext = 1 + world as u32;
        let mut c = NpcCommand::new(NPC_CMD_SERVICE);
        c.ints[0] = S_SPAWN_ON_PLAYER;
        Ok(Some(c))
    }

    #[test]
    fn a_death_hook_replaces_the_case() {
        crate::npc::hooks::register_npc_death_hook(7001, death_hook);
        let (cs, state) = drive(NPC_ENTRY_DO_DEATH_EVENTS, 0, npc(7001, false), NpcAiInput::default(), |_| 0);
        assert_eq!(service_ids(&cs), vec![S_WORLD, S_SPAWN_ON_PLAYER, 0]);
        assert_eq!({ state.record.ext }, 1);
    }

    #[test]
    fn plain_slime_only_asks_the_world() {
        let (cs, _) = drive(NPC_ENTRY_DO_DEATH_EVENTS, 0, npc(1, false), NpcAiInput::default(), |_| 0);
        assert_eq!(service_ids(&cs), vec![S_WORLD, 0]);
    }

    #[test]
    fn eye_of_cthulhu_drops_and_celebrates_with_pristine_draws() {
        let input = NpcAiInput { net_mode: 2, ..NpcAiInput::default() };
        let (cs, _) = drive(NPC_ENTRY_DO_DEATH_EVENTS, 3, npc(4, true), input, |_| 0);
        let n = -(NPC_CMD_NET_SEND as i32);
        assert_eq!(service_ids(&cs), vec![S_WORLD, S_EVENT_CLEARED, S_NEW_ITEM, S_NEW_ITEM, S_BADGER_HAT, S_CELEBRATE, n, 0]);
        let mut managed = UnifiedRandom::from_state(NpcRng::default().inext, NpcRng::default().seed_array).unwrap();
        let stack = managed.next_range(5, 16).unwrap();
        let hearts = managed.next_max(5).unwrap() + 5;
        assert_eq!(&{ cs[2].ints }[1..5], &[28, stack, 1, 0]);
        assert_eq!(&{ cs[3].ints }[1..5], &[58, 1, hearts, 0]);
        assert_eq!(&{ cs[1].ints }[1..3], &[EF_BOSS1, 13]);
    }

    #[test]
    fn king_slime_spawns_the_nerdy_slime() {
        let input = NpcAiInput { net_mode: 2, world_flags: NPC_WORLD_SLIME_RAIN, ..NpcAiInput::default() };
        let (cs, _) = drive(NPC_ENTRY_DO_DEATH_EVENTS, 0, npc(50, true), input, |c| if c.kind == NPC_CMD_SPAWN_NPC { 17 } else { 0 });
        let ids = service_ids(&cs);
        let spawn = -(NPC_CMD_SPAWN_NPC as i32);
        let send = -(NPC_CMD_NET_SEND as i32);
        assert_eq!(&ids[..10], &[S_WORLD, S_STATIC_CALL, S_STATIC_CALL, S_SET_STATIC, spawn, S_NERDY_SLIME, S_EVENT_CLEARED, send, S_NEW_ITEM, S_NEW_ITEM]);
        assert_eq!(({ cs[4].ints }[0], { cs[4].ints }[2], { cs[4].ints }[4]), (330, 670, 255));
        assert_eq!({ cs[5].ints }[1], 17);
        assert_eq!({ cs[5].floats }[1], -10.0);
    }

    #[test]
    fn every_case_finishes_under_both_answers() {
        let types = [
            1, 4, 13, 14, 15, 22, 35, 50, 109, 113, 125, 126, 127, 134, 216, 222, 245, 262, 266, 325, 327, 344, 345, 346, 370, 398, 402, 412, 420,
            422, 425, 439, 493, 507, 517, 518, 552, 555, 578, 614, 636, 657, 661, 668,
        ];
        for t in types {
            for boss in [false, true] {
                for (yes, flags) in [(0, 0u32), (1, u32::MAX)] {
                    for net in [0, 1, 2] {
                        let input = NpcAiInput { net_mode: net, world_flags: flags, remix_world: 1, hard_mode: 1, expert_mode: 1, ..NpcAiInput::default() };
                        let mut r = npc(t, boss);
                        r.set_player_interaction(0, true);
                        let (cs, _) = drive(NPC_ENTRY_DO_DEATH_EVENTS, 0, r, input, |c| if c.ints[0] == S_WORLD { if yes == 1 { -1 } else { 0 } } else { yes });
                        assert_eq!({ cs.last().unwrap().kind }, NPC_CMD_DONE, "type {t}");
                    }
                }
            }
        }
    }

    #[test]
    fn empress_spawn_point_uses_next_vector2_circular() {
        let (cs, _) = drive(NPC_ENTRY_DO_DEATH_EVENTS, 2, npc(661, false), NpcAiInput::default(), |c| if c.ints[0] == S_WERE_INTERACTIONS { 1 } else { 0 });
        let last = cs[cs.len() - 2];
        assert_eq!(({ last.ints }[0], { last.ints }[3], { last.ints }[4]), (S_SPAWN_BOSS, 636, 2));
        let mut managed = UnifiedRandom::from_state(NpcRng::default().inext, NpcRng::default().seed_array).unwrap();
        let (dx, dy) = next_vector2_circular(&mut managed, 50.0, 50.0);
        assert_eq!(({ last.ints }[1], { last.ints }[2]), ((340.0 + dx) as i32, (510.0 - 200.0 + dy) as i32));
    }
}
