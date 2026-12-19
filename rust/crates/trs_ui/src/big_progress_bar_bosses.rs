//! The per-boss bars of `GameContent/UI/BigProgressBar/` (plan 70, 8g10b1 and 8g10b2), one struct per C# class, routed by net id
//! as vanilla's `BigProgressBarSystem._bossBarsByNpcNetId` does (see [`crate::big_progress_bar::bar_slot_for_net_id`]).
//!
//! 8g10b1: `BrainOfCthuluBigProgressBar` (54), `DeerclopsBigProgressBar` (43), `EaterOfWorldsProgressBar` (69),
//! `GolemHeadProgressBar` (71), `TwinsBigProgressBar` (47).
//!
//! 8g10b2: `LunarPillarBigProgessBar` (56, abstract) with its four subclasses (`SolarFlarePillarBigProgressBar`,
//! `VortexPillarBigProgressBar`, `NebulaPillarBigProgressBar`, `StardustPillarBigProgressBar`, 19 each),
//! `MartianSaucerBigProgressBar` (82), `MoonLordProgressBar` (92) and `PirateShipBigProgressBar` (77).
//!
//! Each bar's `ValidateAndCollectNecessaryInfo` and `Draw` follow its C# file. Two shapes of C# appear here:
//! - a bar that takes the NPC at `info.npcIndexToAimAt`, and when that NPC is inactive, looks for another piece of its family
//!   (`TryFindingAnother...`). The reference values (spawn params) of the stale NPC are kept, as in C#.
//! - a bar that sums life over its family and takes the max from reference dummies (`SetDefaults` of each piece).
//!
//! Caller inputs (none is read from the game): the NPC rows with their spawn key ([`crate::big_progress_bar::BossNpcInput`]),
//! and [`crate::big_progress_bar::BossWorld`]: the world counts (`NPC.GetBrainOfCthuluCreepersCount`,
//! `NPC.GetEaterOfWorldsSegmentsCount`, `NPC.IsDeerclopsHostile`) and the reference `lifeMax` of a type under a spawn key.
//!
//! Client-kept state: each bar object's [`BigProgressBarCache`] (and `head_index` where C# has `_headIndex`), kept by the
//! [`crate::big_progress_bar::BigProgressBarSystem`] as vanilla keeps them on the static bar instances. The sim never reads them.

use terraria_rs::content_sets::npc::BOSS_HEAD_TEXTURES;

use crate::big_progress_bar::{
    boss_head_texture_index, fancy_bar_records, BarDraw, BarDrawInput, BigProgressBarCache, BigProgressBarInfo, BossNpcInput,
    BossWorld, IBigProgressBar,
};

/// `info.npcIndexToAimAt` as an index into `npcs`. Vanilla refuses `< 0` and `> Main.maxNPCs` (an index equal to the array
/// length would throw there); the port refuses every index past the array (named gap in plan 70).
fn valid_index(info: &BigProgressBarInfo, npcs: &[BossNpcInput]) -> Option<usize> {
    let idx = info.npc_index_to_aim_at;
    if idx < 0 || idx as usize >= npcs.len() {
        None
    } else {
        Some(idx as usize)
    }
}

/// The first active NPC for which `pred` holds (`for i in 0..maxNPCs` with the `TryFindingAnother...` test).
fn first_active(npcs: &[BossNpcInput], pred: impl Fn(&BossNpcInput) -> bool) -> Option<usize> {
    npcs.iter().position(|n| n.active && pred(n))
}

/// `BrainOfCthuluBigProgressBar` (54 lines): the brain's life plus its creepers' life; the max is the brain's max plus
/// `creeper lifeMax * creepers count`. It never reads the head rule: the head is the content set's value for type 266.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BrainOfCthuluBar {
    pub cache: BigProgressBarCache,
}

/// `NPCID` of the brain's creeper (`267`).
pub const CREEPER: i32 = 267;

impl IBigProgressBar for BrainOfCthuluBar {
    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool {
        let Some(idx) = valid_index(info, npcs) else {
            return false;
        };
        let aimed = npcs[idx];
        if !aimed.active {
            return false;
        }
        // `_creeperForReference.SetDefaults(267, aimed.GetMatchingSpawnParams())`, then `lifeMax * GetBrainOfCthuluCreepersCount()`.
        let creepers_max = (world.reference_life_max)(CREEPER, aimed.spawn).wrapping_mul(world.brain_creepers);
        let mut creeper_life = 0f32;
        for m in npcs {
            if m.active && m.npc_type == CREEPER {
                creeper_life += m.life as f32;
            }
        }
        let current = aimed.life as f32 + creeper_life;
        let max = aimed.life_max.wrapping_add(creepers_max);
        self.cache.set_life(current, max as f32);
        true
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        fancy_bar_records(input, self.cache.life_current, self.cache.life_max, None, measure)
    }

    fn head_index(&self) -> i32 {
        BOSS_HEAD_TEXTURES.get(266)
    }
}

/// `DeerclopsBigProgressBar` (43 lines): the aimed NPC's life and max, when its head index is not `-1`, the deerclops is hostile.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeerclopsBar {
    pub cache: BigProgressBarCache,
    /// `_headIndex` (the `NpcHeadBoss` index, from `GetBossHeadTextureIndex`).
    pub head_index: i32,
}

impl IBigProgressBar for DeerclopsBar {
    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool {
        let Some(idx) = valid_index(info, npcs) else {
            return false;
        };
        let aimed = npcs[idx];
        if !aimed.active {
            return false;
        }
        let head = boss_head_texture_index(&aimed);
        if head == -1 {
            return false;
        }
        if !world.deerclops_hostile {
            return false;
        }
        self.cache.set_life(aimed.life as f32, aimed.life_max as f32);
        self.head_index = head;
        true
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        fancy_bar_records(input, self.cache.life_current, self.cache.life_max, None, measure)
    }

    fn head_index(&self) -> i32 {
        self.head_index
    }
}

/// `EaterOfWorldsProgressBar` (69 lines): the life of every worm segment (types 13 to 15) against `segments + 2` reference
/// segments. When the aimed NPC is inactive it moves to the first active worm piece; the spawn params stay those of the NPC
/// the index named before the move (C# keeps the `aimed` local).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EaterOfWorldsBar {
    pub cache: BigProgressBarCache,
}

fn is_eow(npc_type: i32) -> bool {
    (13..=15).contains(&npc_type)
}

impl IBigProgressBar for EaterOfWorldsBar {
    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool {
        let Some(idx) = valid_index(info, npcs) else {
            return false;
        };
        let aimed = npcs[idx];
        if !aimed.active {
            match first_active(npcs, |m| is_eow(m.npc_type)) {
                Some(found) => info.npc_index_to_aim_at = found as i32,
                None => return false,
            }
        }
        // `GetEaterOfWorldsSegmentsCount() + 2`, times the segment's reference lifeMax (`SetDefaults(14, ...)`).
        let segments = world.eow_segments.wrapping_add(2);
        let max = (world.reference_life_max)(14, aimed.spawn).wrapping_mul(segments);
        let mut life = 0i32;
        for m in npcs {
            if m.active && is_eow(m.npc_type) {
                life = life.wrapping_add(m.life);
            }
        }
        self.cache.set_life(life as f32, max as f32);
        true
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        fancy_bar_records(input, self.cache.life_current, self.cache.life_max, None, measure)
    }

    fn head_index(&self) -> i32 {
        BOSS_HEAD_TEXTURES.get(13)
    }
}

/// `GolemHeadProgressBar` (71 lines): the life of the golem's head (245) and its fist (246) against the reference lifeMax of
/// both. When the aimed NPC is inactive it moves to the first active golem piece; the spawn params are of the stale NPC.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GolemHeadBar {
    pub cache: BigProgressBarCache,
}

fn is_golem(npc_type: i32) -> bool {
    npc_type == 245 || npc_type == 246
}

impl IBigProgressBar for GolemHeadBar {
    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool {
        let Some(idx) = valid_index(info, npcs) else {
            return false;
        };
        let aimed = npcs[idx];
        if !aimed.active {
            match first_active(npcs, |m| is_golem(m.npc_type)) {
                Some(found) => info.npc_index_to_aim_at = found as i32,
                None => return false,
            }
        }
        let max = (world.reference_life_max)(245, aimed.spawn).wrapping_add((world.reference_life_max)(246, aimed.spawn));
        let mut life = 0f32;
        for m in npcs {
            if m.active && is_golem(m.npc_type) {
                life += m.life as f32;
            }
        }
        self.cache.set_life(life, max as f32);
        true
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        fancy_bar_records(input, self.cache.life_current, self.cache.life_max, None, measure)
    }

    fn head_index(&self) -> i32 {
        BOSS_HEAD_TEXTURES.get(246)
    }
}

/// `TwinsBigProgressBar` (47 lines): the aimed twin's life and max plus the first active other twin (125 for 126, 126 for 125).
/// The head is the aimed twin's `GetBossHeadTextureIndex()` (stored, as `_headIndex`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TwinsBar {
    pub cache: BigProgressBarCache,
    /// `_headIndex`.
    pub head_index: i32,
}

impl IBigProgressBar for TwinsBar {
    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], _world: &BossWorld<'_>) -> bool {
        let Some(idx) = valid_index(info, npcs) else {
            return false;
        };
        let aimed = npcs[idx];
        if !aimed.active {
            return false;
        }
        let other = if aimed.npc_type == 126 { 125 } else { 126 };
        let mut max = aimed.life_max;
        let mut life = aimed.life;
        // The first active other twin only (the C# loop breaks after it).
        if let Some(m) = npcs.iter().find(|m| m.active && m.npc_type == other) {
            max = max.wrapping_add(m.life_max);
            life = life.wrapping_add(m.life);
        }
        self.cache.set_life(life as f32, max as f32);
        self.head_index = boss_head_texture_index(&aimed);
        true
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        fancy_bar_records(input, self.cache.life_current, self.cache.life_max, None, measure)
    }

    fn head_index(&self) -> i32 {
        self.head_index
    }
}

/// The four lunar pillars: `SolarFlarePillarBigProgressBar` (19), `VortexPillarBigProgressBar` (19), `NebulaPillarBigProgressBar` (19),
/// `StardustPillarBigProgressBar` (19), each on the abstract `LunarPillarBigProgessBar` (56). The subclasses differ only in the
/// shield they read (`NPC.ShieldStrengthTower{Kind}`) and the zone they need (`Main.LocalPlayer.ZoneTower{Kind}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillarKind {
    Solar,
    Vortex,
    Nebula,
    Stardust,
}

impl PillarKind {
    /// `NPC.ShieldStrengthTower{Kind}` (a C# `int`).
    pub fn shield(self, world: &BossWorld<'_>) -> i32 {
        match self {
            PillarKind::Solar => world.shield_solar,
            PillarKind::Vortex => world.shield_vortex,
            PillarKind::Nebula => world.shield_nebula,
            PillarKind::Stardust => world.shield_stardust,
        }
    }

    /// `Main.LocalPlayer.ZoneTower{Kind}`: the local player is in the tower's combat area.
    pub fn zone(self, world: &BossWorld<'_>) -> bool {
        match self {
            PillarKind::Solar => world.zone_solar,
            PillarKind::Vortex => world.zone_vortex,
            PillarKind::Nebula => world.zone_nebula,
            PillarKind::Stardust => world.zone_stardust,
        }
    }
}

/// A lunar pillar bar (one of the four subclasses, by `kind`): its cache (life, and the shield over `ShieldStrengthTowerMax`)
/// and `_headIndex`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LunarPillarBar {
    pub kind: PillarKind,
    pub cache: BigProgressBarCache,
    /// `_headIndex`.
    pub head_index: i32,
}

impl LunarPillarBar {
    pub fn new(kind: PillarKind) -> Self {
        LunarPillarBar { kind, cache: BigProgressBarCache::default(), head_index: 0 }
    }
}

impl IBigProgressBar for LunarPillarBar {
    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool {
        let Some(idx) = valid_index(info, npcs) else {
            return false;
        };
        let aimed = npcs[idx];
        if !aimed.active {
            return false;
        }
        let head = boss_head_texture_index(&aimed);
        if head == -1 {
            return false;
        }
        if !self.kind.zone(world) {
            return false;
        }
        // `nPC.ai[2] == 1f`: the pillar is in its hidden state.
        if aimed.ai[2] == 1.0 {
            return false;
        }
        // Vanilla's `Utils.Clamp(life / lifeMax, 0, 1)` and `MathHelper.Clamp(shield)` lines are discarded (`_ = ...`): not ported.
        self.cache.set_life(aimed.life as f32, aimed.life_max as f32);
        self.cache.set_shield(self.kind.shield(world) as f32, world.shield_tower_max as f32);
        self.head_index = head;
        true
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        // The shield overload of `DrawFancyBar`.
        fancy_bar_records(
            input,
            self.cache.life_current,
            self.cache.life_max,
            Some((self.cache.shield_current, self.cache.shield_max)),
            measure,
        )
    }

    fn head_index(&self) -> i32 {
        self.head_index
    }
}

/// `MartianSaucerBigProgressBar` (82 lines): the three saucer pieces (393, 394, 395) against their reference max. The first
/// piece (395) counts only in expert mode, in the life and in the max. When the aimed piece is not 395 (or inactive) it moves
/// to the first active 395; the max then uses that piece's spawn params.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MartianSaucerBar {
    pub cache: BigProgressBarCache,
}

fn is_martian_piece(npc_type: i32) -> bool {
    matches!(npc_type, 393 | 394 | 395)
}

impl IBigProgressBar for MartianSaucerBar {
    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool {
        let Some(idx) = valid_index(info, npcs) else {
            return false;
        };
        let mut aimed = npcs[idx];
        if !aimed.active || aimed.npc_type != 395 {
            match first_active(npcs, |m| m.npc_type == 395) {
                Some(found) => {
                    info.npc_index_to_aim_at = found as i32;
                    aimed = npcs[found];
                }
                None => return false,
            }
        }
        let mut max = 0i32;
        if world.expert_mode {
            max = max.wrapping_add((world.reference_life_max)(395, aimed.spawn));
        }
        max = max.wrapping_add((world.reference_life_max)(394, aimed.spawn).wrapping_mul(2));
        max = max.wrapping_add((world.reference_life_max)(393, aimed.spawn).wrapping_mul(2));
        let mut life = 0f32;
        for m in npcs {
            if m.active && is_martian_piece(m.npc_type) && (world.expert_mode || m.npc_type != 395) {
                life += m.life as f32;
            }
        }
        self.cache.set_life(life, max as f32);
        true
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        fancy_bar_records(input, self.cache.life_current, self.cache.life_max, None, measure)
    }

    fn head_index(&self) -> i32 {
        BOSS_HEAD_TEXTURES.get(395)
    }
}

/// `MoonLordProgressBar` (92 lines): the three moon lord pieces (396, 397, 398) that are not in a bad AI state, against the
/// reference max of 398 + 396 + 397 + 397 (the C# reference dummy's last type is 397, added twice). When the aimed NPC is
/// inactive or in a bad AI, it moves to the first active good piece. The spawn params stay those of the NPC the index named
/// before the move (C# does not refresh `nPC` here).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoonLordBar {
    pub cache: BigProgressBarCache,
}

fn is_moon_piece(npc_type: i32) -> bool {
    matches!(npc_type, 396 | 397 | 398)
}

/// `MoonLordProgressBar.IsInBadAI` (C# 81-93, as written): the core's `ai[0]` 2 or -1, the core's `localAI[3]` 0, or `ai[0]`
/// -2 or -3 for any piece.
fn is_in_bad_ai(npc: &BossNpcInput) -> bool {
    if npc.npc_type == 398 && (npc.ai[0] == 2.0 || npc.ai[0] == -1.0) {
        return true;
    }
    if npc.npc_type == 398 && npc.local_ai[3] == 0.0 {
        return true;
    }
    npc.ai[0] == -2.0 || npc.ai[0] == -3.0
}

impl IBigProgressBar for MoonLordBar {
    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool {
        let Some(idx) = valid_index(info, npcs) else {
            return false;
        };
        let aimed = npcs[idx];
        if !aimed.active || is_in_bad_ai(&aimed) {
            match first_active(npcs, |m| is_moon_piece(m.npc_type) && !is_in_bad_ai(m)) {
                Some(found) => info.npc_index_to_aim_at = found as i32,
                None => return false,
            }
        }
        let r = world.reference_life_max;
        let max = r(398, aimed.spawn).wrapping_add(r(396, aimed.spawn)).wrapping_add(r(397, aimed.spawn)).wrapping_add(r(397, aimed.spawn));
        let mut life = 0f32;
        for m in npcs {
            if m.active && is_moon_piece(m.npc_type) && !is_in_bad_ai(m) {
                life += m.life as f32;
            }
        }
        self.cache.set_life(life, max as f32);
        true
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        fancy_bar_records(input, self.cache.life_current, self.cache.life_max, None, measure)
    }

    fn head_index(&self) -> i32 {
        BOSS_HEAD_TEXTURES.get(396)
    }
}

/// `PirateShipBigProgressBar` (77 lines): the pirate ship (491) and its four cannon pieces (492) listed in the ship's `ai[0..4]`
/// (the index, when it is in the NPC array, and the piece is active). The max is four cannon reference max values. When the
/// aimed NPC is not an active 491 it moves to the first active 491, and the max uses that ship's spawn params.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PirateShipBar {
    pub cache: BigProgressBarCache,
}

impl IBigProgressBar for PirateShipBar {
    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool {
        let Some(idx) = valid_index(info, npcs) else {
            return false;
        };
        let mut aimed = npcs[idx];
        if !aimed.active || aimed.npc_type != 491 {
            match first_active(npcs, |m| m.npc_type == 491) {
                Some(found) => {
                    info.npc_index_to_aim_at = found as i32;
                    aimed = npcs[found];
                }
                None => return false,
            }
        }
        let max = (world.reference_life_max)(492, aimed.spawn).wrapping_mul(4);
        let mut life = 0f32;
        for slot in 0..4 {
            // `(int)nPC.ai[i]`, then `Main.npc.IndexInRange` (0 <= index < length).
            let k = aimed.ai[slot] as i32;
            if k >= 0 && (k as usize) < npcs.len() {
                let m = npcs[k as usize];
                if m.active && m.npc_type == 492 {
                    life += m.life as f32;
                }
            }
        }
        self.cache.set_life(life, max as f32);
        true
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        fancy_bar_records(input, self.cache.life_current, self.cache.life_max, None, measure)
    }

    fn head_index(&self) -> i32 {
        BOSS_HEAD_TEXTURES.get(491)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::big_progress_bar::{BarTex, SpawnKey};

    fn measure6(text: &str) -> [f32; 2] {
        [6.0 * text.chars().count() as f32, 10.0]
    }

    fn input() -> BarDrawInput {
        BarDrawInput { screen_width: 1280, screen_height: 720, show_text: false, boss_bar_size: [512, 132], head_index: 0, icon_size: [40, 40] }
    }

    fn spawn() -> SpawnKey {
        SpawnKey { scale: 1.0, players: 1, difficulty: 1.0 }
    }

    fn npc(npc_type: i32, life: i32, life_max: i32, active: bool) -> BossNpcInput {
        BossNpcInput {
            active,
            net_id: npc_type,
            npc_type,
            life,
            life_max,
            ai: [0.0; 4],
            local_ai: [0.0; 4],
            alpha: 0,
            hitbox: [0, 0, 1, 1],
            center: [0.0, 0.0],
            spawn: spawn(),
        }
    }

    /// Reference lifeMax of the fixture: 267 (creeper) 50, 14 (segment) 100, 245 100, 246 200.
    fn reference(t: i32, _s: SpawnKey) -> i32 {
        match t {
            267 => 50,
            14 => 100,
            245 => 100,
            246 => 200,
            _ => 0,
        }
    }

    fn world(reference: &dyn Fn(i32, SpawnKey) -> i32) -> BossWorld<'_> {
        BossWorld {
            expert_mode: false,
            brain_creepers: 0,
            eow_segments: 0,
            deerclops_hostile: false,
            shield_solar: 0,
            shield_nebula: 0,
            shield_vortex: 0,
            shield_stardust: 0,
            shield_tower_max: 0,
            zone_solar: false,
            zone_nebula: false,
            zone_vortex: false,
            zone_stardust: false,
            reference_life_max: reference,
        }
    }

    #[test]
    fn twins_sum_the_aimed_twin_and_the_first_other_twin() {
        let npcs = vec![npc(125, 30, 200, true), npc(126, 50, 100, true), npc(125, 7, 9, true)];
        let w = world(&reference);
        let mut bar = TwinsBar::default();
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 1, ..Default::default() };
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!(bar.cache.life_current, 80.0, "50 + the first other twin's 30");
        assert_eq!(bar.cache.life_max, 300.0, "100 + 200; the second 125 is not added");
        assert_eq!(bar.head_index, 20, "type 126's head from the content set");
        let recs = bar.draw_records(&info, &BarDrawInput { head_index: 20, icon_size: [60, 60], ..input() }, &measure6);
        assert_eq!(recs.len(), 5);
        match &recs[4] {
            BarDraw::Sprite { tex, .. } => assert_eq!(*tex, BarTex::Head(20)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn twins_without_the_other_twin_use_the_aimed_twin_alone_and_an_inactive_aim_is_refused() {
        let npcs = vec![npc(126, 50, 100, true)];
        let w = world(&reference);
        let mut bar = TwinsBar::default();
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!((bar.cache.life_current, bar.cache.life_max), (50.0, 100.0));
        let inactive = vec![npc(126, 50, 100, false)];
        info.npc_index_to_aim_at = 0;
        assert!(!TwinsBar::default().validate_and_collect_necessary_info(&mut info, &inactive, &w));
    }

    #[test]
    fn eater_of_worlds_moves_to_the_first_active_piece_and_uses_segments_plus_two() {
        // Index 0 is an inactive segment (13); the first active worm piece is index 1 (type 14).
        let npcs = vec![npc(13, 999, 999, false), npc(14, 10, 100, true), npc(15, 5, 100, true)];
        let mut w = world(&reference);
        w.eow_segments = 3;
        let mut bar = EaterOfWorldsBar::default();
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!(info.npc_index_to_aim_at, 1, "moved to the first active piece");
        assert_eq!(bar.cache.life_current, 15.0, "the active pieces' life sum (10 + 5)");
        assert_eq!(bar.cache.life_max, 500.0, "100 * (3 + 2)");
        assert_eq!(bar.head_index(), 2, "NPCID.Sets.BossHeadTextures[13]");
        let mut none = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(!EaterOfWorldsBar::default().validate_and_collect_necessary_info(&mut none, &[npc(13, 1, 1, false)], &w));
    }

    #[test]
    fn golem_sums_both_pieces_against_both_reference_max_values() {
        let npcs = vec![npc(246, 60, 200, true), npc(245, 50, 100, true)];
        let w = world(&reference);
        let mut bar = GolemHeadBar::default();
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!((bar.cache.life_current, bar.cache.life_max), (110.0, 300.0));
        assert_eq!(bar.head_index(), 5, "NPCID.Sets.BossHeadTextures[246]");
    }

    #[test]
    fn brain_adds_the_creepers_life_and_their_reference_max() {
        let npcs = vec![npc(266, 300, 400, true), npc(267, 20, 50, true), npc(267, 99, 50, false)];
        let mut w = world(&reference);
        w.brain_creepers = 2;
        let mut bar = BrainOfCthuluBar::default();
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!((bar.cache.life_current, bar.cache.life_max), (320.0, 500.0), "300 + 20 and 400 + 2 * 50");
        assert_eq!(bar.head_index(), 23, "NPCID.Sets.BossHeadTextures[266]");
        let recs = bar.draw_records(&info, &input(), &measure6);
        assert_eq!(recs.len(), 5);
    }

    #[test]
    fn deerclops_needs_a_hostile_deerclops_and_a_head() {
        let npcs = vec![npc(668, 100, 200, true)];
        let mut w = world(&reference);
        let mut bar = DeerclopsBar::default();
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(!bar.validate_and_collect_necessary_info(&mut info, &npcs, &w), "not hostile: refused");
        w.deerclops_hostile = true;
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!((bar.cache.life_current, bar.cache.life_max), (100.0, 200.0));
        assert_eq!(bar.head_index, 39, "the head from the content set (668 -> 39)");
    }
}

#[cfg(test)]
mod tests_8g10b2 {
    use super::*;
    use crate::big_progress_bar::{BarTex, SpawnKey};

    fn measure6(text: &str) -> [f32; 2] {
        [6.0 * text.chars().count() as f32, 10.0]
    }

    fn input() -> BarDrawInput {
        BarDrawInput { screen_width: 1280, screen_height: 720, show_text: false, boss_bar_size: [512, 132], head_index: 0, icon_size: [40, 40] }
    }

    fn npc(npc_type: i32, life: i32, life_max: i32, active: bool) -> BossNpcInput {
        BossNpcInput {
            active,
            net_id: npc_type,
            npc_type,
            life,
            life_max,
            ai: [0.0; 4],
            local_ai: [0.0; 4],
            alpha: 0,
            hitbox: [0, 0, 1, 1],
            center: [0.0, 0.0],
            spawn: SpawnKey { scale: 1.0, players: 1, difficulty: 1.0 },
        }
    }

    /// Reference lifeMax of the fixture (the values are the test's own, not the game's).
    fn reference(t: i32, _s: SpawnKey) -> i32 {
        match t {
            393 => 30,
            394 => 40,
            395 => 100,
            396 => 50,
            397 => 20,
            398 => 100,
            492 => 25,
            _ => 0,
        }
    }

    fn world(reference: &dyn Fn(i32, SpawnKey) -> i32) -> BossWorld<'_> {
        BossWorld {
            expert_mode: false,
            brain_creepers: 0,
            eow_segments: 0,
            deerclops_hostile: false,
            shield_solar: 0,
            shield_nebula: 0,
            shield_vortex: 0,
            shield_stardust: 0,
            shield_tower_max: 0,
            zone_solar: false,
            zone_nebula: false,
            zone_vortex: false,
            zone_stardust: false,
            reference_life_max: reference,
        }
    }

    #[test]
    fn pillar_needs_its_zone_a_visible_head_and_fills_the_shield() {
        let npcs = vec![npc(517, 50, 100, true)];
        let mut w = world(&reference);
        w.shield_solar = 25;
        w.shield_tower_max = 50;
        let mut bar = LunarPillarBar::new(PillarKind::Solar);
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(!bar.validate_and_collect_necessary_info(&mut info, &npcs, &w), "outside the combat zone");
        w.zone_solar = true;
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!((bar.cache.life_current, bar.cache.life_max), (50.0, 100.0));
        assert_eq!((bar.cache.shield_current, bar.cache.shield_max), (25.0, 50.0));
        assert_eq!(bar.head_index(), 27, "NPCID.Sets.BossHeadTextures[517]");
        let recs = bar.draw_records(&info, &BarDrawInput { head_index: 27, ..input() }, &measure6);
        assert_eq!(recs.len(), 7, "the shield overload without text");
        match &recs[6] {
            BarDraw::Sprite { tex, position, .. } => {
                assert_eq!(*tex, BarTex::Head(27));
                assert_eq!(*position, [404.0, 675.0]);
            }
            other => panic!("{other:?}"),
        }
        let mut hidden = npcs.clone();
        hidden[0].ai[2] = 1.0;
        assert!(!bar.validate_and_collect_necessary_info(&mut info, &hidden, &w), "ai[2] == 1 hides the pillar");
    }

    #[test]
    fn pillars_read_their_own_shield_and_zone() {
        let mut w = world(&reference);
        w.shield_vortex = 7;
        w.zone_vortex = true;
        assert_eq!(PillarKind::Vortex.shield(&w), 7);
        assert!(PillarKind::Vortex.zone(&w));
        assert_eq!(PillarKind::Nebula.shield(&w), 0);
        assert!(!PillarKind::Nebula.zone(&w));
    }

    #[test]
    fn martian_saucer_counts_the_first_piece_only_in_expert_mode() {
        let npcs = vec![npc(395, 70, 100, true), npc(394, 10, 40, true), npc(393, 5, 30, true)];
        let mut w = world(&reference);
        let mut bar = MartianSaucerBar::default();
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!((bar.cache.life_current, bar.cache.life_max), (15.0, 140.0), "10 + 5 and 40 * 2 + 30 * 2");
        assert_eq!(bar.head_index(), 9, "NPCID.Sets.BossHeadTextures[395]");
        w.expert_mode = true;
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!((bar.cache.life_current, bar.cache.life_max), (85.0, 240.0), "with the first piece: 100 + 140");
        // An inactive aim moves to the first active first piece (395) and that NPC's spawn params are used.
        let moved = vec![npc(395, 70, 100, false), npc(395, 60, 100, true)];
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(bar.validate_and_collect_necessary_info(&mut info, &moved, &w));
        assert_eq!(info.npc_index_to_aim_at, 1);
    }

    #[test]
    fn moon_lord_drops_bad_ai_pieces_and_sums_the_rest() {
        let mut npcs = vec![npc(396, 30, 50, true), npc(397, 20, 20, true), npc(398, 40, 100, true)];
        npcs[2].ai[0] = 2.0;
        let w = world(&reference);
        let mut bar = MoonLordBar::default();
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!((bar.cache.life_current, bar.cache.life_max), (50.0, 190.0), "the core in bad AI is left out: 30 + 20; 100 + 50 + 20 + 20");
        assert_eq!(bar.head_index(), 8, "NPCID.Sets.BossHeadTextures[396]");
        // The core with localAI[3] == 0 is a bad AI too.
        npcs[2].ai[0] = 0.0;
        npcs[2].local_ai[3] = 0.0;
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!(bar.cache.life_current, 50.0);
        // An aim on a bad piece moves to the first good one (index 0 here).
        let mut aim = BigProgressBarInfo { npc_index_to_aim_at: 2, ..Default::default() };
        npcs[2].ai[0] = -2.0;
        assert!(bar.validate_and_collect_necessary_info(&mut aim, &npcs, &w));
        assert_eq!(aim.npc_index_to_aim_at, 0);
    }

    #[test]
    fn pirate_ship_sums_the_cannons_listed_in_its_ai_that_are_active() {
        let mut npcs = vec![npc(491, 500, 1000, true), npc(492, 10, 25, true), npc(492, 20, 25, true), npc(492, 99, 25, false)];
        npcs[0].ai = [1.0, 2.0, 3.0, -1.0];
        let w = world(&reference);
        let mut bar = PirateShipBar::default();
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!((bar.cache.life_current, bar.cache.life_max), (30.0, 100.0), "10 + 20 + 0 (inactive); 25 * 4");
        assert_eq!(bar.head_index(), 26, "NPCID.Sets.BossHeadTextures[491]");
        // An index past the array is ignored.
        npcs[0].ai[3] = 7.0;
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!(bar.cache.life_current, 30.0);
        // No active ship: nothing to track.
        npcs[0].active = false;
        let mut none = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(!bar.validate_and_collect_necessary_info(&mut none, &npcs, &w));
    }

    #[test]
    fn martian_bar_draws_the_fancy_bar_without_a_shield() {
        let npcs = vec![npc(395, 70, 100, true)];
        let w = world(&reference);
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        let mut bar = MartianSaucerBar::default();
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &w));
        assert_eq!(bar.draw_records(&info, &input(), &measure6).len(), 5);
    }
}
