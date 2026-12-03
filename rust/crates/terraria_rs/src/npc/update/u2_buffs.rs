//! ABI 30 unit 2 `buffs`: buff flags, soul drain, expiry, blood-moon conversion, DOTs and life regen (N30-003).
//! Ported; every entry is admitted.
//!
//! Entries (npc/update.rs):
//! * entry 32 `UpdateNPC_BuffFlagsReset()`
//! * entry 33 `UpdateNPC_BuffSetFlags(bool lowerBuffTime)`
//! * entry 34 `UpdateNPC_SoulDrainDebuff()`
//! * entry 35 `UpdateNPC_BuffClearExpiredBuffs()`
//! * entry 36 `UpdateNPC_BloodMoonTransformations()`
//! * entry 37 `UpdateNPC_BuffApplyDOTs()`
//! * entry 38 `CheckLifeRegen()`
//!
//! Source: pristine NPC.cs 93454-93496 BuffFlagsReset, 93268-93453 BuffSetFlags, 92255-92284 SoulDrainDebuff,
//! 93193-93213 BuffClearExpiredBuffs, 93214-93267 BloodMoonTransformations + AttemptToConvertNPCToEvil,
//! 92895-93192 BuffApplyDOTs + DOTTally (59-140) + GetDryadsBaneDamagePerSecond + GetHurtByDebuff, 93803-93830
//! CheckLifeRegen; helper 91259 DelBuff (native, its netcode is a NET_SEND). `UpdateNPC_BuffApplyVFX` (92444-92848)
//! stays managed presentation. `ApplyEelWhipDoT` (93146) has no caller in pristine and is not ported.
//!
//! Ids: presentation and service `npc_unit_id(2, 0..=999)` = 152000..=152999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit2Buffs.cs` (`PresentationUnit2` / `ServiceUnit2`).
//!
//! | id     | kind         | what |
//! |--------|--------------|------|
//! | 152000 | service      | soul drain: bool = `Main.player[i1]` holds item 3006; when it does and i2 = 1 (i1 is `Main.myPlayer`), `soulDrain++` |
//! | 152001 | presentation | soul drain dust 235 at (f0, f1), velocity 0, scale `Main.rand.Next(70, 85) * 0.01f`, fadeIn i1 |
//! | 152002 | service      | int = active projectiles of type i1 with ai[0] == 1 and ai[1] == i2 (DOTTally.AddStackedProjecitle) |
//! | 152003 | service      | Dryad's Bane facts: int = bits (0 downedBoss1, 1 downedBoss2, 2 downedBoss3, 3 downedQueenBee, 4 downedQueenSlime, 5..7 downedMechBoss1..3, 8 downedPlantBoss, 9 downedGolemBoss, 10 downedAncientCultist, 11 downedEmpressOfLight, 12 downedFishron, 13 Main.infectedSeed), float = `TownNPCDamageMultiplier.Sample(Main.Difficulty)` |
//! | 152004 | service      | `NPCDamageTracker.AddDamage(npc, 255, i1)` |
//! | 152005 | presentation | `CombatText.NewText(new Rectangle(i1, i2, i3, i4), CombatText.LifeRegenNegative, i5, false, true)` |
//! | 152006 | service      | GetHurtByDebuff on another NPC (realLife): `Main.npc[i1]` loses i2 unless immortal, the combat text at this NPC, then the life = 1 + StrikeNPCNoInteraction(9999) death check |
//! | 152007 | service      | `Transform(WorldGen.crimson ? i2 : i1)` (AttemptToConvertNPCToEvil) |
//! | 152008 | presentation | `ParticleOrchestrator.RequestParticleSpawn(true, SporeCloud, position (f0, f1), movement (f2, f3))` |
//!
//! Phases: every entry starts at phase 0 and ends with DONE at [`PH_DONE`]. SetFlags 1 = after DelBuff's SendData 54
//! (loop index in scratch[0]), 2 = after the CALL TryRemovingWaterPerishableEffects. SoulDrain 1 = after the holder
//! service, 2 = after the dust (player index in scratch[0]). ClearExpired / BloodMoon 1 = after the SendData /
//! Transform service. ApplyDOTs 10 = after a tally service (step in scratch[0], the tally in extra[0..5]), 20 = after
//! the damage tracker, 21 = after the combat text, 22 = after the strike or the other-NPC service (`num` in
//! scratch[1], the hurt amount in scratch[2]), 30 = after the spore cloud.

use super::*;

/// The whole unit is ported (the route admits all its entries).
pub const ADMITTED: bool = true;

pub const S_SOUL_DRAIN_HOLDER: i32 = npc_unit_id(NPC_UNIT_BUFFS, 0);
pub const P_SOUL_DRAIN_DUST: i32 = npc_unit_id(NPC_UNIT_BUFFS, 1);
pub const S_STACKED_PROJECTILES: i32 = npc_unit_id(NPC_UNIT_BUFFS, 2);
pub const S_DRYADS_BANE_FACTS: i32 = npc_unit_id(NPC_UNIT_BUFFS, 3);
pub const S_DAMAGE_TRACKER: i32 = npc_unit_id(NPC_UNIT_BUFFS, 4);
pub const P_DEBUFF_COMBAT_TEXT: i32 = npc_unit_id(NPC_UNIT_BUFFS, 5);
pub const S_HURT_OTHER_BY_DEBUFF: i32 = npc_unit_id(NPC_UNIT_BUFFS, 6);
pub const S_TRANSFORM_TO_EVIL: i32 = npc_unit_id(NPC_UNIT_BUFFS, 7);
pub const P_SPORE_CLOUD: i32 = npc_unit_id(NPC_UNIT_BUFFS, 8);

pub const PH_DONE: u16 = 99;

/// Per-entry admission: a finished entry may be admitted before the rest of the unit.
pub fn admits(entry: i32) -> bool {
    ADMITTED && (NPC_ENTRY_BUFF_FLAGS_RESET..=NPC_ENTRY_CHECK_LIFE_REGEN).contains(&entry)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match state.args.kind as i32 {
        NPC_ENTRY_BUFF_FLAGS_RESET => flags_reset(state, host),
        NPC_ENTRY_BUFF_SET_FLAGS => set_flags(state, host),
        NPC_ENTRY_SOUL_DRAIN => soul_drain(state, host, ctx, rng),
        NPC_ENTRY_BUFF_CLEAR_EXPIRED => clear_expired(state, host),
        NPC_ENTRY_BLOOD_MOON => blood_moon(state, host),
        NPC_ENTRY_BUFF_APPLY_DOTS => apply_dots(state, host, rng),
        NPC_ENTRY_CHECK_LIFE_REGEN => check_life_regen(state, host),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Shared helpers.

fn finish(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(done_with(0, 0.0))
}

fn yield_cmd(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn with_id(kind: u16, id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    c.ints[0] = id;
    c
}

/// `NetMessage.SendData(54, -1, -1, null, whoAmI)` (the buff list of this NPC).
fn send_buffs(who: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_NET_SEND);
    c.ints[0] = 54;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = who;
    c
}

/// `DelBuff(buffIndex)` without its netcode (the caller sends 54 when pristine does).
fn del_buff(r: &mut NpcRecord, index: usize) {
    let (mut ty, mut tm) = (r.buff_type, r.buff_time);
    if index >= NPC_BUFF_SLOTS {
        return;
    }
    tm[index] = 0;
    ty[index] = 0;
    for i in 0..NPC_BUFF_SLOTS - 1 {
        if tm[i] == 0 || ty[i] == 0 {
            for j in i + 1..NPC_BUFF_SLOTS {
                tm[j - 1] = tm[j];
                ty[j - 1] = ty[j];
                tm[j] = 0;
                ty[j] = 0;
            }
        }
    }
    r.buff_type = ty;
    r.buff_time = tm;
}

fn ai1(r: &NpcRecord) -> f32 {
    let ai = r.ai;
    ai[1]
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 32: UpdateNPC_BuffFlagsReset (93454).

fn flags_reset(state: &mut NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcCommand, i32> {
    if state.phase != 0 || host.is_some() {
        return Err(NPC_ERR_BAD_STATE);
    }
    let r = &mut state.record;
    r.life_regen = 0;
    r.soul_drain = 0;
    r.poisoned = 0;
    r.accelerate_poisons = 0;
    r.venom = 0;
    r.chlorophyte_spore = 0;
    r.potent_acid = 0;
    r.tipsy = 0;
    r.bleeding = 0;
    r.hemorrhage = 0;
    r.shadow_flame = 0;
    r.on_fire = 0;
    r.midas = 0;
    r.ichor = 0;
    r.broken_armor = 0;
    r.on_frost_burn = 0;
    r.on_frost_burn2 = 0;
    r.on_fire2 = 0;
    r.on_fire3 = 0;
    r.confused = 0;
    r.love_struck = 0;
    r.dryad_ward = 0;
    r.stinky = 0;
    r.dripping = 0;
    r.dripping_slime = 0;
    r.dripping_sparkle_slime = 0;
    r.daybreak = 0;
    r.javelined = 0;
    r.tentacle_spiked = 0;
    r.blood_butchered = 0;
    r.celled = 0;
    r.dryad_bane = 0;
    r.betsys_curse = 0;
    r.oiled = 0;
    r.marked_by_scythe_whip = 0;
    r.marked_by_eel_whip = 0;
    r.blue_lightning = 0;
    r.red_lightning = 0;
    r.shimmering = 0;
    finish(state)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 33: UpdateNPC_BuffSetFlags(lowerBuffTime) (93268).

fn set_flags(state: &mut NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => state.scratch[0] = 0,
        // After DelBuff's SendData 54: the loop goes on with the next index (pristine does not revisit i).
        (1, Some(_)) => state.scratch[0] += 1,
        (2, Some(_)) => return finish(state),
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let lower = state.args.ints[0] != 0;
    let net_mode = state.input.net_mode;
    while (0..NPC_BUFF_SLOTS as i32).contains(&{ state.scratch[0] }) {
        let i = state.scratch[0] as usize;
        let r = &mut state.record;
        let mut tm = r.buff_time;
        let b = { r.buff_type }[i];
        if b <= 0 || tm[i] <= 0 {
            state.scratch[0] += 1;
            continue;
        }
        // A registered hook replaces the type's case (platform step 0b, `npc::hooks`).
        if let Some(h) = crate::npc::hooks::NPC_BUFF_HOOKS.get(b) {
            if lower {
                tm[i] -= 1;
            }
            r.buff_time = tm;
            let input = state.input;
            if let Some(c) = h(&mut state.record, i, &input)? {
                return yield_cmd(state, 1, c);
            }
            state.scratch[0] += 1;
            continue;
        }
        if b == 398 {
            r.accelerate_poisons = 1;
        }
        if lower {
            tm[i] -= 1;
        }
        match b {
            20 => r.poisoned = 1,
            25 => r.tipsy = 1,
            30 => r.bleeding = 1,
            375 => r.hemorrhage = 1,
            70 => r.venom = 1,
            397 => r.chlorophyte_spore = 1,
            395 => r.potent_acid = 1,
            24 => {
                if r.npc_type == 1 && ai1(r) == 9.0 {
                    tm[i] = 60;
                }
                r.on_fire = 1;
            }
            72 => r.midas = 1,
            69 => r.ichor = 1,
            36 => r.broken_armor = 1,
            31 => r.confused = 1,
            39 => r.on_fire2 = 1,
            44 => {
                if r.npc_type == 1 && ai1(r) == 9.0 {
                    tm[i] = 60;
                }
                r.on_frost_burn = 1;
            }
            103 => r.dripping = 1,
            137 => r.dripping_slime = 1,
            320 => r.dripping_sparkle_slime = 1,
            119 => r.love_struck = 1,
            120 => r.stinky = 1,
            151 => r.soul_drain = 1,
            153 => r.shadow_flame = 1,
            165 => r.dryad_ward = 1,
            169 => r.javelined = 1,
            337 => r.tentacle_spiked = 1,
            344 => r.blood_butchered = 1,
            183 => r.celled = 1,
            186 => r.dryad_bane = 1,
            189 => r.daybreak = 1,
            203 => r.betsys_curse = 1,
            204 => r.oiled = 1,
            310 => r.marked_by_scythe_whip = 1,
            362 => r.marked_by_eel_whip = 1,
            399 => r.blue_lightning = 1,
            400 => r.red_lightning = 1,
            323 => r.on_fire3 = 1,
            324 => r.on_frost_burn2 = 1,
            _ => {}
        }
        r.buff_time = tm;
        if b == 353 {
            if r.buff_immune(353) {
                del_buff(r, i);
                if net_mode == 2 {
                    let who = r.who_am_i;
                    return yield_cmd(state, 1, send_buffs(who));
                }
            } else {
                r.shimmering = 1;
            }
        }
        state.scratch[0] += 1;
    }
    if state.record.dripping != 0 {
        let mut c = call(NPC_CALL_REMOVE_WATER_PERISHABLE);
        c.ints[1] = 0;
        return yield_cmd(state, 2, c);
    }
    finish(state)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 34: UpdateNPC_SoulDrainDebuff (92255).

fn soul_drain(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            if state.record.soul_drain == 0 {
                return finish(state);
            }
            state.scratch[0] = 0;
        }
        (1, Some(h)) => {
            if h.bool_value != 0 {
                let i = state.scratch[0];
                if rng.next_max(3).map_err(|_| NPC_ERR_RNG)? != 0 {
                    let r = &state.record;
                    let (mut cx, mut cy) = r.center();
                    cx += rng.next_range(-100, 100).map_err(|_| NPC_ERR_RNG)? as f32 * 0.05f32;
                    cy += rng.next_range(-100, 100).map_err(|_| NPC_ERR_RNG)? as f32 * 0.05f32;
                    cx += r.velocity_x;
                    cy += r.velocity_y;
                    let mut c = with_id(NPC_CMD_PRESENTATION, P_SOUL_DRAIN_DUST);
                    c.ints[1] = i + 1;
                    c.floats[0] = cx;
                    c.floats[1] = cy;
                    return yield_cmd(state, 2, c);
                }
            }
            state.scratch[0] += 1;
        }
        (2, Some(_)) => state.scratch[0] += 1,
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    while (0..PLAYER_SLOTS as i32).contains(&{ state.scratch[0] }) {
        let i = state.scratch[0];
        let p = ctx.player(i).ok_or(NPC_ERR_TABLE)?;
        if p.active != 0 && p.dead == 0 {
            let (cx, cy) = state.record.center();
            let dx = cx - p.position_x;
            let dy = cy - p.position_y;
            let len = ((dx * dx + dy * dy) as f64).sqrt() as f32;
            // The held item (inventory[selectedItem].type == 3006) is the service; itemAnimation is in the table.
            if len < 1100.0f32 && p.item_animation > 0 {
                let mut c = with_id(NPC_CMD_SERVICE, S_SOUL_DRAIN_HOLDER);
                c.ints[1] = i;
                c.ints[2] = (i == ctx.input.my_player) as i32;
                return yield_cmd(state, 1, c);
            }
        }
        state.scratch[0] += 1;
    }
    finish(state)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 35: UpdateNPC_BuffClearExpiredBuffs (93193).

fn clear_expired(state: &mut NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {}
        (1, Some(_)) => return finish(state),
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let net_mode = state.input.net_mode;
    if net_mode == 1 {
        return finish(state);
    }
    let r = &mut state.record;
    let mut flag = false;
    for i in 0..NPC_BUFF_SLOTS {
        if { r.buff_type }[i] > 0 && { r.buff_time }[i] <= 0 {
            del_buff(r, i);
            flag = true;
        }
    }
    if flag && net_mode == 2 {
        let who = r.who_am_i;
        return yield_cmd(state, 1, send_buffs(who));
    }
    finish(state)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 36: UpdateNPC_BloodMoonTransformations (93214) + AttemptToConvertNPCToEvil.

fn blood_moon(state: &mut NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {}
        (1, Some(_)) => {
            if state.scratch[0] != 0 {
                state.record.value = 0.0;
            }
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    if state.input.net_mode == 1 || state.input.blood_moon == 0 {
        return finish(state);
    }
    let flag = state.record.value == 0.0;
    let target = match state.record.npc_type {
        46 | 303 | 337 | 443 | 540 => Some((47, 464)),
        55 | 230 | 592 | 593 => Some((57, 465)),
        148 | 149 => Some((168, 470)),
        _ => None,
    };
    if let Some((corruption, crimson)) = target {
        state.scratch[0] = flag as i32;
        let mut c = with_id(NPC_CMD_SERVICE, S_TRANSFORM_TO_EVIL);
        c.ints[1] = corruption;
        c.ints[2] = crimson;
        return yield_cmd(state, 1, c);
    }
    if flag {
        state.record.value = 0.0;
    }
    finish(state)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 37: UpdateNPC_BuffApplyDOTs (92895).

/// `NPC.DOTTally`, kept in extra[0..5] across the tally services.
#[derive(Clone, Copy, Default)]
struct Tally {
    loss: i32,
    boostable: i32,
    expected: i32,
    block: bool,
    super_regen: i32,
}

impl Tally {
    fn load(s: &NpcAiState) -> Self {
        let e = s.extra;
        Self { loss: e[0], boostable: e[1], expected: e[2], block: e[3] != 0, super_regen: e[4] }
    }
    fn store(self, s: &mut NpcAiState) {
        let mut e = s.extra;
        e[0] = self.loss;
        e[1] = self.boostable;
        e[2] = self.expected;
        e[3] = self.block as i32;
        e[4] = self.super_regen;
        s.extra = e;
    }
    fn add(&mut self, regen_loss: i32, expected: i32) {
        self.block = true;
        self.loss = self.loss.wrapping_add(regen_loss);
        if self.expected < expected {
            self.expected = expected;
        }
    }
    fn support(&mut self, r: &NpcRecord, regen_loss: i32) {
        if r.accelerate_poisons != 0 {
            self.boostable = self.boostable.wrapping_add(regen_loss);
        }
    }
    /// AddPoison and AddBloodLoss.
    fn poison(&mut self, r: &NpcRecord, regen_loss: i32, expected: i32) {
        self.support(r, regen_loss);
        self.add(regen_loss, expected);
    }
    fn flamable(&mut self, r: &NpcRecord, mut regen_loss: i32, expected: i32) {
        if r.dripping_slime != 0 {
            regen_loss *= 2;
        }
        if r.npc_type == 1 && ai1(r) == 9.0 {
            regen_loss += 16;
        }
        self.support(r, regen_loss);
        self.add(regen_loss, expected);
    }
    /// AddStackedProjecitle with the projectile count from the host.
    fn stacked(&mut self, count: i32, damage_per_second: i32, divider: i32) {
        let num = if count == 0 { 1 } else { count };
        let expected = num.wrapping_mul(damage_per_second) / divider;
        self.add(num.wrapping_mul(2).wrapping_mul(damage_per_second), expected);
    }
}

/// The stacked-projectile tally steps: (step, projectile type, damage per second, expected divider).
const STACKED: [(i32, i32, i32, i32); 5] = [(1, 598, 3, 1), (2, 971, 3, 1), (4, 975, 4, 1), (5, 636, 100, 4), (6, 614, 20, 1)];
const STEP_DRYADS_BANE: i32 = 7;

fn stacked_flag(r: &NpcRecord, step: i32) -> bool {
    match step {
        1 => r.javelined != 0,
        2 => r.tentacle_spiked != 0,
        4 => r.blood_butchered != 0,
        5 => r.daybreak != 0,
        6 => r.celled != 0,
        _ => false,
    }
}

fn apply_dots(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            if state.record.dont_take_damage != 0 {
                return dots_spore(state, rng);
            }
            Tally::default().store(state);
            state.scratch[1] = -1;
            dots_tally(state, 0, rng)
        }
        (10, Some(h)) => {
            let step = state.scratch[0];
            let mut t = Tally::load(state);
            if step == STEP_DRYADS_BANE {
                let dps = dryads_bane_damage_per_second(&state.input, h.int_value, h.float_value);
                t.add(dps.wrapping_mul(2), dps / 3);
            } else {
                let &(_, _, dps, div) = STACKED.iter().find(|s| s.0 == step).ok_or(NPC_ERR_BAD_STATE)?;
                t.stacked(h.int_value, dps, div);
            }
            t.store(state);
            dots_tally(state, step + 1, rng)
        }
        (20, Some(_)) => hurt_apply(state, rng),
        (21, Some(_)) => {
            let r = &mut state.record;
            if r.life <= 0 && r.immortal == 0 {
                r.life = 1;
                if state.input.net_mode != 1 {
                    let mut c = NpcCommand::new(NPC_CMD_STRIKE_NPC);
                    c.ints[0] = r.who_am_i;
                    c.ints[1] = 9999;
                    c.ints[2] = 0;
                    c.ints[3] = 1;
                    c.floats[0] = 0.0;
                    return yield_cmd(state, 22, c);
                }
            }
            dots_hurt_loop(state, rng)
        }
        (22, Some(_)) => dots_hurt_loop(state, rng),
        (30, Some(_)) => finish(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// `GetDryadsBaneDamagePerSecond` from the host's facts (bits as in the 152003 row, the difficulty multiplier).
fn dryads_bane_damage_per_second(input: &NpcAiInput, bits: i32, multiplier: f32) -> i32 {
    let has = |b: i32| bits & (1 << b) != 0;
    let mut num = 4i32;
    let mut num2 = 1.0f32;
    if has(0) {
        num2 += 0.1f32;
    }
    if has(1) {
        num2 += 0.1f32;
    }
    if has(2) {
        num2 += 0.1f32;
    }
    if has(3) {
        num2 += 0.1f32;
    }
    if input.hard_mode != 0 {
        num2 += 0.4f32;
    }
    for b in 4..=12 {
        if has(b) {
            num2 += 0.15f32;
        }
    }
    if has(13) {
        num *= 2;
    }
    // GetAttackDamage_ForTownNPC((float)num * num2)
    (num as f32 * num2 * multiplier) as i32
}

/// Run the tally from `step`; a step that needs the host yields (phase 10, step in scratch[0]).
fn dots_tally(state: &mut NpcAiState, mut step: i32, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    loop {
        let r = state.record;
        let mut t = Tally::load(state);
        match step {
            0 => {
                if r.poisoned != 0 {
                    t.poison(&r, 12, 0);
                }
                if r.bleeding != 0 {
                    t.poison(&r, 24, 4);
                }
                if r.hemorrhage != 0 {
                    t.poison(&r, 200, 40);
                }
                if r.on_fire != 0 && (r.npc_type != 1 || ai1(&r) != 8.0 || state.input.get_good_world == 0) {
                    t.flamable(&r, 8, 0);
                }
                if r.on_fire3 != 0 {
                    t.flamable(&r, 30, 5);
                }
                if r.on_frost_burn != 0 {
                    t.flamable(&r, 16, 2);
                }
                if r.on_frost_burn2 != 0 {
                    t.flamable(&r, 50, 10);
                }
                if r.on_fire2 != 0 {
                    t.flamable(&r, 48, 10);
                }
                if r.venom != 0 {
                    t.poison(&r, 60, 15);
                }
                if r.potent_acid != 0 {
                    t.poison(&r, 180, 60);
                }
                if r.chlorophyte_spore != 0 {
                    t.poison(&r, 180, 60);
                }
                if r.shadow_flame != 0 {
                    t.flamable(&r, 30, 5);
                }
                if r.oiled != 0
                    && (r.on_fire != 0 || r.on_fire2 != 0 || r.on_fire3 != 0 || r.on_frost_burn != 0 || r.on_frost_burn2 != 0 || r.shadow_flame != 0)
                {
                    t.add(50, 10);
                }
            }
            1 | 2 | 4 | 5 | 6 => {
                if stacked_flag(&r, step) {
                    let &(_, proj, _, _) = STACKED.iter().find(|s| s.0 == step).ok_or(NPC_ERR_BAD_STATE)?;
                    state.scratch[0] = step;
                    let mut c = with_id(NPC_CMD_SERVICE, S_STACKED_PROJECTILES);
                    c.ints[1] = proj;
                    c.ints[2] = r.who_am_i;
                    return yield_cmd(state, 10, c);
                }
            }
            3 => {
                if r.marked_by_eel_whip != 0 {
                    t.add(100, 50);
                }
            }
            STEP_DRYADS_BANE => {
                if r.dryad_bane != 0 {
                    state.scratch[0] = step;
                    return yield_cmd(state, 10, with_id(NPC_CMD_SERVICE, S_DRYADS_BANE_FACTS));
                }
            }
            8 => {
                if r.soul_drain != 0 && r.real_life == -1 {
                    t.add(50, 5);
                }
                if r.npc_type == 59 && ai1(&r) == 174.0 && r.lava_wet != 0 {
                    t.super_regen += 32;
                }
                if r.npc_type == 1 {
                    let a = ai1(&r);
                    if a == 29.0 {
                        t.super_regen += 16;
                    } else if a == 364.0 || a == 1104.0 || a == 365.0 || a == 1105.0 || a == 366.0 || a == 1106.0 {
                        t.super_regen += 24;
                    }
                }
                t.store(state);
                return dots_after_tally(state, t, rng);
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
        t.store(state);
        step += 1;
    }
}

fn dots_after_tally(state: &mut NpcAiState, t: Tally, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let r = &mut state.record;
    let mut num = -1i32;
    if t.block && r.life_regen > 0 {
        r.life_regen = 0;
    }
    let mut num2 = t.loss;
    if r.accelerate_poisons != 0 {
        let boostable = t.boostable;
        let num3 = t.loss.wrapping_sub(boostable);
        let num4 = 2.0f32;
        num2 = num3.wrapping_add((boostable as f32 * num4) as i32);
    }
    r.life_regen = r.life_regen.wrapping_sub(num2);
    r.life_regen = r.life_regen.wrapping_add(t.super_regen);
    if t.expected != 0 {
        num = t.expected;
    }
    r.life_regen_count = r.life_regen_count.wrapping_add(r.life_regen);
    if num == -1 {
        let num5 = r.life_regen_count / -120;
        if num5 > 1 {
            num = num5;
        }
    }
    while r.life_regen_count >= 120 {
        r.life_regen_count -= 120;
        if r.immortal == 0 {
            if r.life < r.life_max {
                r.life += 1;
            }
            if r.life > r.life_max {
                r.life = r.life_max;
            }
        }
    }
    state.scratch[1] = num;
    dots_hurt_loop(state, rng)
}

/// The two `GetHurtByDebuff` loops: `while (lifeRegenCount <= -120 * n) { lifeRegenCount += 120 * n;
/// GetHurtByDebuff(n); }` with n = num when num > 0, else 1.
fn dots_hurt_loop(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let num = state.scratch[1];
    let amount = if num > 0 { num } else { 1 };
    let step = 120i32.wrapping_mul(amount);
    let r = &mut state.record;
    if r.life_regen_count <= step.wrapping_neg() {
        r.life_regen_count = r.life_regen_count.wrapping_add(step);
        state.scratch[2] = amount;
        if state.input.net_mode != 1 {
            // NPCDamageTracker.AddDamage(this, 255, amount)
            let mut c = with_id(NPC_CMD_SERVICE, S_DAMAGE_TRACKER);
            c.ints[1] = amount;
            return yield_cmd(state, 20, c);
        }
        return hurt_apply(state, rng);
    }
    dots_spore(state, rng)
}

/// `GetHurtByDebuff(amount)` after the damage tracker.
fn hurt_apply(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = rng;
    let amount = state.scratch[2];
    let r = &mut state.record;
    let who = r.who_am_i;
    let num = if r.real_life >= 0 { r.real_life } else { who };
    if num != who {
        let mut c = with_id(NPC_CMD_SERVICE, S_HURT_OTHER_BY_DEBUFF);
        c.ints[1] = num;
        c.ints[2] = amount;
        return yield_cmd(state, 22, c);
    }
    if r.immortal == 0 {
        r.life = r.life.wrapping_sub(amount);
    }
    let mut c = with_id(NPC_CMD_PRESENTATION, P_DEBUFF_COMBAT_TEXT);
    c.ints[1] = r.position_x as i32;
    c.ints[2] = r.position_y as i32;
    c.ints[3] = r.width;
    c.ints[4] = r.height;
    c.ints[5] = amount;
    yield_cmd(state, 21, c)
}

/// The chlorophyte spore cloud (outside the `!dontTakeDamage` block).
fn dots_spore(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if state.record.chlorophyte_spore != 0 && rng.next_max(60).map_err(|_| NPC_ERR_RNG)? == 0 {
        let r = &state.record;
        // getRect().Inflate(-2, -2)
        let (x, y, w, h) = ((r.position_x as i32).wrapping_add(2), (r.position_y as i32).wrapping_add(2), r.width - 4, r.height - 4);
        let px = x as f32 + rng.next_double() as f32 * w as f32;
        let py = y as f32 + rng.next_double() as f32 * h as f32;
        let (mut vx, mut vy) = (r.velocity_x * 0.5f32, r.velocity_y * 0.5f32);
        if ((vx * vx + vy * vy) as f64).sqrt() as f32 > 5.0f32 {
            // SafeNormalize(Vector2.Zero) * 5f: a vector longer than 5 is neither zero nor NaN.
            let (nx, ny) = xna_normalize(vx, vy);
            vx = nx * 5.0f32;
            vy = ny * 5.0f32;
        }
        let mut c = with_id(NPC_CMD_PRESENTATION, P_SPORE_CLOUD);
        c.floats[0] = px;
        c.floats[1] = py;
        c.floats[2] = vx;
        c.floats[3] = vy;
        return yield_cmd(state, 30, c);
    }
    finish(state)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entry 38: CheckLifeRegen (93803).

fn check_life_regen(state: &mut NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcCommand, i32> {
    if state.phase != 0 || host.is_some() {
        return Err(NPC_ERR_BAD_STATE);
    }
    let r = &mut state.record;
    if r.life < r.life_max {
        let mut num = 1;
        if r.dryad_ward != 0 {
            num += 10;
        }
        match r.npc_type {
            22 => num += 5,
            209 => num += 9,
            _ => {}
        }
        r.friendly_regen = r.friendly_regen.wrapping_add(num);
        if r.friendly_regen > 180 {
            r.friendly_regen = 0;
            r.life += 1;
            // NetUpdateLowPriority()
            r.net_update_pending_full_spam_cooldown = 1;
        }
    }
    finish(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(entry: i32, args: NpcCommand, r: NpcRecord, input: NpcAiInput) -> (i32, NpcAiState, NpcCommand) {
        super::super::tests::run_entry(entry, args, r, input)
    }

    fn resume(state: &NpcAiState, host: NpcHostResult) -> (i32, NpcAiState, NpcCommand) {
        let (ps, ns) = (vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS], vec![NpcPeer::default(); NPC_SLOTS]);
        let host = NpcHostResult { rng: state.rng, record: state.record, record_changed: 1, ..host };
        let (mut out, mut c) = (NpcAiState::default(), NpcCommand::default());
        let status = trs_npc_update_resume(state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut out, &mut c);
        (status, out, c)
    }

    fn buffs(list: &[(i32, i32)]) -> NpcRecord {
        let mut r = NpcRecord { active: 1, life: 100, life_max: 200, real_life: -1, who_am_i: 7, width: 20, height: 30, ..NpcRecord::default() };
        let (mut ty, mut tm) = (r.buff_type, r.buff_time);
        for (k, &(b, t)) in list.iter().enumerate() {
            ty[k] = b;
            tm[k] = t;
        }
        r.buff_type = ty;
        r.buff_time = tm;
        r
    }

    /// Test buff hook: sets `ext` to the slot's time and, on an odd time, yields the self-test CALL.
    fn ext_hook(r: &mut NpcRecord, slot: usize, _: &NpcAiInput) -> Result<Option<NpcCommand>, i32> {
        let t = { r.buff_time }[slot];
        r.ext = t as u32;
        Ok((t % 2 == 1).then(|| call(NPC_CALL_REMOVE_WATER_PERISHABLE)))
    }

    #[test]
    fn a_buff_hook_replaces_the_flag_case() {
        crate::npc::hooks::register_npc_buff_hook(2001, ext_hook);
        let r = buffs(&[(2001, 4), (20, 5)]);
        let mut args = NpcCommand::default();
        args.ints[0] = 1;
        let (status, state, c) = run(NPC_ENTRY_BUFF_SET_FLAGS, args, r, NpcAiInput::default());
        assert_eq!(status, 0);
        // The hook ran with the lowered time (3, odd: its CALL), and the next slot waits for the answer.
        assert_eq!(({ c.kind }, { state.record.ext }), (NPC_CMD_CALL, 3));
        assert_eq!({ state.record.poisoned }, 0);
        let (status, state, c) = resume(&state, NpcHostResult::default());
        assert_eq!((status, { c.kind }), (0, NPC_CMD_DONE));
        assert_eq!(({ state.record.poisoned }, { state.record.buff_time }[1]), (1, 4));
    }

    #[test]
    fn admits_every_entry_of_the_unit() {
        for e in 32..=38 {
            assert!(admits(e));
        }
        assert!(!admits(39));
    }

    #[test]
    fn flags_reset_clears_and_set_flags_sets() {
        let mut r = buffs(&[(20, 5), (24, 3), (353, 9), (103, 2)]);
        r.on_fire3 = 1;
        r.life_regen = 9;
        let (status, state, c) = run(NPC_ENTRY_BUFF_FLAGS_RESET, NpcCommand::default(), r, NpcAiInput::default());
        assert_eq!((status, { c.kind }), (0, NPC_CMD_DONE));
        assert_eq!(({ state.record.on_fire3 }, { state.record.life_regen }), (0, 0));

        let mut args = NpcCommand::default();
        args.ints[0] = 1;
        let (status, state, c) = run(NPC_ENTRY_BUFF_SET_FLAGS, args, r, NpcAiInput::default());
        assert_eq!(status, 0);
        let s = state.record;
        assert_eq!(({ s.poisoned }, { s.on_fire }, { s.shimmering }, { s.dripping }), (1, 1, 1, 1));
        assert_eq!(&{ s.buff_time }[..4], &[4, 2, 8, 1]);
        // Dripping: CALL TryRemovingWaterPerishableEffects(false), then done.
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (NPC_CMD_CALL, NPC_CALL_REMOVE_WATER_PERISHABLE, 0));
        let (status, _, c) = resume(&state, NpcHostResult::default());
        assert_eq!((status, { c.kind }), (0, NPC_CMD_DONE));
    }

    #[test]
    fn set_flags_deletes_shimmer_when_immune_and_syncs_on_server() {
        let mut r = buffs(&[(353, 9), (20, 5)]);
        r.set_buff_immune(353, true);
        let input = NpcAiInput { net_mode: 2, ..NpcAiInput::default() };
        let mut args = NpcCommand::default();
        args.ints[0] = 1;
        let (status, state, c) = run(NPC_ENTRY_BUFF_SET_FLAGS, args, r, input);
        assert_eq!(status, 0);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[3]), (NPC_CMD_NET_SEND, 54, 7));
        assert_eq!(&{ state.record.buff_type }[..2], &[20, 0]);
        let (status, state, c) = resume(&state, NpcHostResult::default());
        assert_eq!((status, { c.kind }), (0, NPC_CMD_DONE));
        // Pristine skips the shifted entry (the loop does not revisit index 0).
        assert_eq!({ state.record.poisoned }, 0);
    }

    #[test]
    fn clear_expired_compacts_and_blood_moon_transforms() {
        let r = buffs(&[(20, 0), (24, 5), (30, 0), (31, 2)]);
        let (status, state, c) = run(NPC_ENTRY_BUFF_CLEAR_EXPIRED, NpcCommand::default(), r, NpcAiInput { net_mode: 2, ..NpcAiInput::default() });
        assert_eq!((status, { c.kind }), (0, NPC_CMD_NET_SEND));
        assert_eq!(&{ state.record.buff_type }[..3], &[24, 31, 0]);

        let r = NpcRecord { npc_type: 55, value: 0.0, ..NpcRecord::default() };
        let (status, state, c) = run(NPC_ENTRY_BLOOD_MOON, NpcCommand::default(), r, NpcAiInput { blood_moon: 1, ..NpcAiInput::default() });
        assert_eq!(status, 0);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (NPC_CMD_SERVICE, S_TRANSFORM_TO_EVIL, 57, 465));
        let mut after = state;
        after.record.value = 50.0;
        let (status, state, c) = resume(&after, NpcHostResult::default());
        assert_eq!((status, { c.kind }, { state.record.value }), (0, NPC_CMD_DONE, 0.0));
    }

    #[test]
    fn dots_poison_hurts_through_combat_text() {
        let mut r = buffs(&[]);
        r.poisoned = 1;
        r.life_regen_count = -130;
        let (status, state, c) = run(NPC_ENTRY_BUFF_APPLY_DOTS, NpcCommand::default(), r, NpcAiInput::default());
        assert_eq!(status, 0);
        assert_eq!({ state.record.life_regen }, -12);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (NPC_CMD_SERVICE, S_DAMAGE_TRACKER, 1));
        let (status, state, c) = resume(&state, NpcHostResult::default());
        assert_eq!(status, 0);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[5]), (NPC_CMD_PRESENTATION, P_DEBUFF_COMBAT_TEXT, 1));
        assert_eq!({ state.record.life }, 99);
        let (status, state, c) = resume(&state, NpcHostResult::default());
        assert_eq!((status, { c.kind }), (0, NPC_CMD_DONE));
        assert_eq!({ state.record.life_regen_count }, -142 + 120);
    }

    #[test]
    fn dots_stacked_projectiles_and_dryads_bane_ask_the_host() {
        let mut r = buffs(&[]);
        r.daybreak = 1;
        r.dryad_bane = 1;
        let (status, state, c) = run(NPC_ENTRY_BUFF_APPLY_DOTS, NpcCommand::default(), r, NpcAiInput { net_mode: 1, ..NpcAiInput::default() });
        assert_eq!(status, 0);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (NPC_CMD_SERVICE, S_STACKED_PROJECTILES, 636, 7));
        let (status, state, c) = resume(&state, NpcHostResult { int_value: 2, ..NpcHostResult::default() });
        assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_SERVICE, S_DRYADS_BANE_FACTS));
        let (status2, state, c) = resume(&state, NpcHostResult { int_value: 0, float_value: 1.0, ..NpcHostResult::default() });
        assert_eq!((status, status2), (0, 0));
        // daybreak: 2 * 2 * 100 = 400; dryad's bane 4/s: 8. Expected = max(2*100/4, 4/3) = 50; count 0 - 408 > -120*50.
        assert_eq!(({ state.record.life_regen }, { c.kind }), (-408, NPC_CMD_DONE));
    }

    #[test]
    fn life_regen_ticks() {
        let mut r = buffs(&[]);
        r.friendly_regen = 180;
        r.npc_type = 22;
        let (status, state, _) = run(NPC_ENTRY_CHECK_LIFE_REGEN, NpcCommand::default(), r, NpcAiInput::default());
        assert_eq!(status, 0);
        assert_eq!(({ state.record.life }, { state.record.friendly_regen }, { state.record.net_update_pending_full_spam_cooldown }), (101, 0, 1));
    }

    #[test]
    fn soul_drain_without_players_finishes() {
        let mut r = buffs(&[]);
        r.soul_drain = 1;
        let (status, _, c) = run(NPC_ENTRY_SOUL_DRAIN, NpcCommand::default(), r, NpcAiInput::default());
        assert_eq!((status, { c.kind }), (0, NPC_CMD_DONE));
    }
}
