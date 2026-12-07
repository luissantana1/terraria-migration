//! `EmoteBubble.PickNPCEmote` (GameContent/UI/EmoteBubble.cs 295-510 and the `Probe*` methods 510-1066; plan 69, 7c part 4,
//! step 1): the world-driven candidate list and the final pick, ported from vanilla's pristine source (read only).
//!
//! The world, the nearest player, the anchored NPC and the other anchor are inputs ([`EmoteContext`]). The random gates
//! (`Main.rand.Next(k) == 0` and `NextFloat() <= x`) go through [`EmoteGate`], so a check can force an outcome; the real
//! caller passes the presentation stream. Order of draws, short-circuits and the first-match order of
//! `ProbeExceptions` are vanilla's, including its dead duplicate branch (type 19 with a type-22 neighbour).
//!
//! The FaceEmote table is copied from `terraria_rs::content_sets::npc::FACE_EMOTE` (generated from pristine `NPCID.cs`);
//! it is a dependency-free copy so this crate needs no change to its dependencies.

use trs_world::rng::UnifiedRandom;

/// `NPCID.Count` (the type range the FaceEmote scan walks).
pub const NPC_COUNT: i32 = 697;

/// `NPCID.Sets.FaceEmote` (sparse, sorted by type; every other type is 0).
const FACE_EMOTE: [(i32, i32); 28] = [
    (17, 101), (18, 102), (19, 103), (20, 104), (22, 105), (37, 106), (38, 107), (54, 108), (107, 109), (108, 110),
    (124, 111), (142, 112), (160, 113), (178, 114), (207, 115), (208, 116), (209, 117), (227, 118), (228, 119), (229, 120),
    (353, 121), (368, 122), (369, 123), (441, 125), (453, 124), (588, 140), (633, 141), (663, 145),
];

/// `NPCID.Sets.FaceEmote[type]`.
pub fn face_emote(npc_type: i32) -> i32 {
    FACE_EMOTE.binary_search_by_key(&npc_type, |r| r.0).map(|k| FACE_EMOTE[k].1).unwrap_or(0)
}

/// The random gates of `PickNPCEmote` (`Main.rand`). `next_max` is `Next(max)`, `next_float` is `NextFloat()`.
pub trait EmoteGate {
    fn next_max(&mut self, max: i32) -> i32;
    fn next_float(&mut self) -> f32;
}

impl EmoteGate for UnifiedRandom {
    fn next_max(&mut self, max: i32) -> i32 {
        UnifiedRandom::next_max(self, max)
    }
    fn next_float(&mut self) -> f32 {
        UnifiedRandom::next_float(self)
    }
}

/// The nearest player (`Player.FindClosest(npc.Center, 0, 0)`) and what the probes read from it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmotePlayer {
    /// `position` (top-left, pixels).
    pub position: [f32; 2],
    /// `Center`.
    pub center: [f32; 2],
    pub zone_snow: bool,
    pub zone_hallow: bool,
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub zone_jungle: bool,
    pub zone_desert: bool,
    pub on_fire: bool,
    pub on_fire2: bool,
    pub poisoned: bool,
    /// `inventory[selectedItem].type`.
    pub selected_item_type: i32,
    pub stat_life: i32,
    /// `statLifeMax2`.
    pub stat_life_max2: i32,
}

/// The anchored NPC (`(NPC)anchor.entity`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmoteNpc {
    pub npc_type: i32,
    /// `Center`.
    pub center: [f32; 2],
    /// `position.Y` (the top edge; the town-slime check of ExceptionS 369 reads it).
    pub position_y: f32,
    pub on_fire: bool,
    pub poisoned: bool,
}

/// The `Main`, `WorldGen` and `NPC` flags and numbers the probes read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmoteWorld {
    pub day_time: bool,
    /// `Main.time` (ticks since the day or night began).
    pub time: f64,
    pub blood_moon: bool,
    pub eclipse: bool,
    pub hard_mode: bool,
    pub pumpkin_moon: bool,
    pub snow_moon: bool,
    pub expert_mode: bool,
    /// `WorldGen.crimson`.
    pub crimson: bool,
    /// `WorldGen.spawnMeteor`.
    pub spawn_meteor: bool,
    /// `BirthdayParty.PartyIsUp`.
    pub party_is_up: bool,
    /// `DD2Event.Ongoing`.
    pub dd2_ongoing: bool,
    /// `DD2Event.DownedInvasionAnyDifficulty`.
    pub dd2_downed_any: bool,
    /// `Main.cloudBGActive`.
    pub cloud_bg_active: f32,
    /// `Main.cloudAlpha`.
    pub cloud_alpha: f32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    /// `Main.worldSurface` (a double in vanilla).
    pub world_surface: f64,
    /// `Main.rockLayer` (a double in vanilla).
    pub rock_layer: f64,
    pub downed_boss1: bool,
    pub downed_boss2: bool,
    pub downed_boss3: bool,
    pub downed_queen_bee: bool,
    pub downed_mech_boss_any: bool,
    pub downed_mech_boss1: bool,
    pub downed_mech_boss2: bool,
    pub downed_mech_boss3: bool,
    pub downed_plant_boss: bool,
    pub downed_golem_boss: bool,
    pub downed_ancient_cultist: bool,
    pub downed_moonlord: bool,
    pub downed_goblins: bool,
    pub downed_frost: bool,
    pub downed_pirates: bool,
    pub downed_martians: bool,
    pub downed_halloween_king: bool,
    pub downed_halloween_tree: bool,
    pub downed_christmas_ice_queen: bool,
    pub downed_christmas_santank: bool,
    pub downed_christmas_tree: bool,
    pub downed_empress_of_light: bool,
    pub downed_queen_slime: bool,
    pub downed_deerclops: bool,
}

/// Everything `PickNPCEmote` reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmoteContext {
    pub player: EmotePlayer,
    pub npc: EmoteNpc,
    /// `other.entity`'s type when the other anchor is an NPC (`other != null` in vanilla); `None` for no other anchor.
    pub other_type: Option<i32>,
    pub world: EmoteWorld,
    /// The types of every active NPC slot, one entry per slot (`Main.npc[i].active`), for the FaceEmote scan.
    pub active_npc_types: Vec<i32>,
    /// Whether an active NPC is a boss (`Main.npc[i].active && boss`, any slot).
    pub boss_active: bool,
}

/// `ProbeCombat`: the list while a boss is alive.
fn probe_combat(list: &mut Vec<i32>) {
    list.extend_from_slice(&[16, 1, 2, 91, 93, 84, 84]);
}

fn probe_weather(list: &mut Vec<i32>, ctx: &EmoteContext) {
    let w = &ctx.world;
    let p = &ctx.player;
    if w.cloud_bg_active > 0.0 {
        list.push(96);
    }
    if w.cloud_alpha > 0.0 {
        if !w.day_time {
            list.push(5);
        }
        list.push(4);
        if p.zone_snow {
            list.push(98);
        }
        if p.position[0] < 4000.0
            || (p.position[0] > (w.max_tiles_x * 16 - 4000) as f32 && (f64::from(p.position[1])) < w.world_surface / 16.0)
        {
            list.push(97);
        }
    } else {
        list.push(95);
    }
    if p.zone_hallow {
        list.push(6);
    }
}

fn probe_events<G: EmoteGate>(list: &mut Vec<i32>, ctx: &EmoteContext, gate: &mut G) {
    let w = &ctx.world;
    if w.party_is_up && gate.next_max(3) == 0 {
        // Utils.SelectRandom(Main.rand, 127, 128, 129, 126)
        list.push([127, 128, 129, 126][gate.next_max(4) as usize]);
    }
    if w.blood_moon || (!w.day_time && gate.next_max(4) == 0) {
        list.push(18);
    }
    if w.eclipse || (w.hard_mode && gate.next_max(4) == 0) {
        list.push(19);
    }
    if (!w.day_time || w.spawn_meteor) && w.downed_boss2 {
        list.push(99);
    }
    if w.pumpkin_moon || ((w.downed_halloween_king || w.downed_halloween_tree) && !w.day_time) {
        list.push(20);
    }
    if w.snow_moon || ((w.downed_christmas_ice_queen || w.downed_christmas_santank || w.downed_christmas_tree) && !w.day_time) {
        list.push(21);
    }
    if w.dd2_ongoing || w.dd2_downed_any {
        list.push(133);
    }
}

fn probe_debuffs<G: EmoteGate>(list: &mut Vec<i32>, ctx: &EmoteContext, gate: &mut G) {
    let p = &ctx.player;
    if p.center[1] > (ctx.world.max_tiles_y * 16 - 3200) as f32 || p.on_fire || ctx.npc.on_fire || p.on_fire2 {
        list.push(9);
    }
    if gate.next_max(2) == 0 {
        list.push(11);
    }
    if p.poisoned || ctx.npc.poisoned || p.zone_jungle {
        list.push(8);
    }
    if p.selected_item_type == 215 || gate.next_max(3) == 0 {
        list.push(10);
    }
}

fn probe_items(list: &mut Vec<i32>, ctx: &EmoteContext) {
    list.extend_from_slice(&[7, 73, 74, 75, 78, 90]);
    if ctx.player.stat_life < ctx.player.stat_life_max2 / 2 {
        list.push(84);
    }
}

/// `ProbeTownNPCs`: the FaceEmote of every other type with an active NPC, in type order.
fn probe_town_npcs(list: &mut Vec<i32>, ctx: &EmoteContext) {
    let mut count = vec![0i32; NPC_COUNT as usize];
    for &t in &ctx.active_npc_types {
        if (0..NPC_COUNT).contains(&t) {
            count[t as usize] += 1;
        }
    }
    let own = ctx.npc.npc_type;
    for k in 0..NPC_COUNT {
        let fe = face_emote(k);
        if fe > 0 && count[k as usize] > 0 && k != own {
            list.push(fe);
        }
    }
}

fn probe_biomes(list: &mut Vec<i32>, ctx: &EmoteContext) {
    let p = &ctx.player;
    let w = &ctx.world;
    let py16 = f64::from(p.position[1] / 16.0);
    if py16 < w.world_surface * 0.45 {
        list.push(22);
    } else if py16 > w.rock_layer + f64::from(w.max_tiles_y / 2) - 100.0 {
        list.push(31);
    } else if py16 > w.rock_layer {
        list.push(30);
    } else if p.zone_hallow {
        list.push(27);
    } else if p.zone_corrupt {
        list.push(26);
    } else if p.zone_crimson {
        list.push(25);
    } else if p.zone_jungle {
        list.push(24);
    } else if p.zone_snow {
        list.push(32);
    } else if py16 < w.world_surface && (p.position[0] < 4000.0 || p.position[0] > (16 * (w.max_tiles_x - 250)) as f32) {
        list.push(29);
    } else if p.zone_desert {
        list.push(28);
    } else {
        list.push(23);
    }
}

fn probe_critters<G: EmoteGate>(list: &mut Vec<i32>, ctx: &EmoteContext, gate: &mut G) {
    let w = &ctx.world;
    let center = ctx.npc.center;
    let mut num = 1.0f32;
    let mut num2 = 1.0f32;
    if f64::from(center[1]) < w.rock_layer * 16.0 {
        num2 = 0.2;
    } else {
        num = 0.2;
    }
    if gate.next_float() <= num {
        if w.day_time {
            list.extend_from_slice(&[13, 12, 68, 62, 63, 69, 70]);
        }
        if !w.day_time || (w.day_time && (w.time < 5400.0 || w.time > 48600.0)) {
            list.push(61);
        }
        if w.downed_goblins {
            list.push(64);
        }
        if w.downed_frost {
            list.push(66);
        }
        if w.downed_pirates {
            list.push(65);
        }
        if w.downed_martians {
            list.push(71);
        }
        if w.crimson {
            list.push(67);
        }
    }
    if gate.next_float() <= num2 {
        list.push(72);
        list.push(69);
    }
}

fn probe_emotions<G: EmoteGate>(list: &mut Vec<i32>, ctx: &EmoteContext, gate: &mut G) {
    list.extend_from_slice(&[0, 1, 2, 3, 15, 16, 17, 87, 91, 136, 134, 135, 137, 138, 139]);
    if ctx.world.blood_moon && !ctx.world.day_time {
        // Utils.SelectRandom(Main.rand, 16, 1, 138)
        let item = [16, 1, 138][gate.next_max(3) as usize];
        list.extend_from_slice(&[item, item, item]);
    }
}

/// `ProbeBosses`: the tier from the downed bosses, then the tiers' lists (each optional tier also draws `Next(maxValue)`).
fn probe_bosses<G: EmoteGate>(list: &mut Vec<i32>, ctx: &EmoteContext, gate: &mut G) {
    let w = &ctx.world;
    let mut num = 0;
    if (!w.downed_boss1 && !w.day_time) || w.downed_boss1 {
        num = 1;
    }
    if w.downed_boss2 {
        num = 2;
    }
    if w.downed_queen_bee || w.downed_boss3 {
        num = 3;
    }
    if w.hard_mode {
        num = 4;
    }
    if w.downed_mech_boss_any {
        num = 5;
    }
    if w.downed_plant_boss {
        num = 6;
    }
    if w.downed_golem_boss {
        num = 7;
    }
    if w.downed_ancient_cultist {
        num = 8;
    }
    let mut max_value = 10;
    if w.downed_moonlord {
        max_value = 1;
    }
    if (num >= 1 && num <= 2) || (num >= 1 && gate.next_max(max_value) == 0) {
        list.push(39);
        list.push(if w.crimson { 41 } else { 40 });
        list.push(51);
    }
    if (num >= 2 && num <= 3) || (num >= 2 && gate.next_max(max_value) == 0) {
        list.push(43);
        list.push(42);
    }
    if (num >= 4 && num <= 5) || (num >= 4 && gate.next_max(max_value) == 0) {
        list.extend_from_slice(&[44, 47, 45, 46]);
    }
    if (num >= 5 && num <= 6) || (num >= 5 && gate.next_max(max_value) == 0) {
        if !w.downed_mech_boss1 {
            list.push(47);
        }
        if !w.downed_mech_boss2 {
            list.push(45);
        }
        if !w.downed_mech_boss3 {
            list.push(46);
        }
        list.push(48);
    }
    if num == 6 || (num >= 6 && gate.next_max(max_value) == 0) {
        list.extend_from_slice(&[48, 49, 50]);
    }
    if num == 7 || (num >= 7 && gate.next_max(max_value) == 0) {
        list.extend_from_slice(&[49, 50, 52]);
    }
    if num == 8 || (num >= 8 && gate.next_max(max_value) == 0) {
        list.extend_from_slice(&[52, 53]);
    }
    if w.downed_pirates && w.expert_mode {
        list.push(59);
    }
    if w.downed_martians {
        list.push(60);
    }
    if w.downed_christmas_ice_queen {
        list.push(57);
    }
    if w.downed_christmas_santank {
        list.push(58);
    }
    if w.downed_christmas_tree {
        list.push(56);
    }
    if w.downed_halloween_king {
        list.push(55);
    }
    if w.downed_halloween_tree {
        list.push(54);
    }
    if w.downed_empress_of_light {
        list.push(143);
    }
    if w.downed_queen_slime {
        list.push(144);
    }
    if w.downed_deerclops {
        list.push(150);
    }
}

fn contains(list: &[i32], v: i32) -> bool {
    list.contains(&v)
}

/// `List<T>.Remove`: the first occurrence only.
fn remove_first(list: &mut Vec<i32>, v: i32) {
    if let Some(k) = list.iter().position(|&x| x == v) {
        list.remove(k);
    }
}

/// `ProbeExceptions`: the type's own candidates. The first matching branch of each chain runs; the `124` block is a
/// separate `if` (vanilla's structure), and its `107` neighbour returns early.
fn probe_exceptions(list: &mut Vec<i32>, ctx: &EmoteContext) {
    let w = &ctx.world;
    let other = ctx.other_type;
    let nt = ctx.npc.npc_type;
    if nt == 17 {
        list.extend_from_slice(&[80, 85, 85, 85, 85]);
    } else if nt == 18 {
        list.extend_from_slice(&[73, 73, 84, 75]);
    } else if nt == 19 {
        if other == Some(22) {
            list.extend_from_slice(&[1, 1, 93, 92]);
        } else if other == Some(22) {
            // Vanilla's duplicate condition: unreachable, kept so the branch order matches the source.
            list.extend_from_slice(&[1, 1, 93, 92]);
        } else {
            list.extend_from_slice(&[82, 82, 85, 85, 77, 93]);
        }
    } else if nt == 20 {
        if contains(list, 121) {
            list.push(121);
            list.push(121);
        }
        list.push(14);
        list.push(14);
    } else if nt == 22 {
        if !w.blood_moon {
            if other == Some(19) {
                list.extend_from_slice(&[1, 1, 93, 92]);
            } else {
                list.push(79);
            }
        }
        if !w.day_time {
            list.extend_from_slice(&[16, 16, 16]);
        }
    } else if nt == 37 {
        list.extend_from_slice(&[43, 43, 43, 72, 72]);
    } else if nt == 38 {
        if w.blood_moon {
            list.extend_from_slice(&[77, 77, 77, 81]);
        } else {
            list.extend_from_slice(&[77, 77, 81, 81, 81, 90, 90]);
        }
    } else if nt == 54 {
        if w.blood_moon {
            list.extend_from_slice(&[43, 72, 1]);
        } else {
            if contains(list, 111) {
                list.push(111);
            }
            list.push(17);
        }
    } else if nt == 107 {
        if other == Some(124) {
            remove_first(list, 111);
            list.extend_from_slice(&[0, 0, 0, 17, 17, 86, 88, 88]);
        } else {
            if contains(list, 111) {
                list.extend_from_slice(&[111, 111, 111]);
            }
            list.extend_from_slice(&[91, 92, 91, 92]);
        }
    } else if nt == 108 {
        list.extend_from_slice(&[100, 89, 11]);
    }

    if nt == 124 {
        if other == Some(107) {
            remove_first(list, 111);
            list.extend_from_slice(&[0, 0, 0, 17, 17, 88, 88]);
            return;
        }
        if contains(list, 109) {
            list.extend_from_slice(&[109, 109, 109]);
        }
        if contains(list, 108) {
            remove_first(list, 108);
            if w.hard_mode {
                list.extend_from_slice(&[108, 108]);
            } else {
                list.extend_from_slice(&[106, 106]);
            }
        }
        list.push(43);
        list.push(2);
    } else if nt == 142 {
        list.extend_from_slice(&[32, 66, 17, 15, 15]);
    } else if nt == 160 {
        list.extend_from_slice(&[10, 89, 94, 8]);
    } else if nt == 178 {
        list.extend_from_slice(&[83, 83]);
    } else if nt == 207 {
        list.extend_from_slice(&[28, 95, 93]);
    } else if nt == 208 {
        list.extend_from_slice(&[94, 17, 3, 77]);
    } else if nt == 209 {
        list.extend_from_slice(&[48, 83, 5, 5]);
    } else if nt == 227 {
        list.extend_from_slice(&[63, 68]);
    } else if nt == 228 {
        list.extend_from_slice(&[24, 24, 95, 8]);
    } else if nt == 229 {
        list.extend_from_slice(&[93, 9, 65, 120, 59]);
    } else if nt == 353 {
        if contains(list, 104) {
            list.extend_from_slice(&[104, 104]);
        }
        if contains(list, 111) {
            list.extend_from_slice(&[111, 111]);
        }
        list.push(67);
    } else if nt == 368 {
        list.extend_from_slice(&[85, 7, 79]);
    } else if nt == 369 {
        if !w.blood_moon {
            list.extend_from_slice(&[70, 70, 76, 76, 79, 79]);
            if f64::from(ctx.npc.position_y) < w.world_surface {
                list.push(29);
            }
        }
    } else if nt == 453 {
        list.extend_from_slice(&[72, 69, 87, 3]);
    } else if nt == 441 {
        list.extend_from_slice(&[100, 100, 1, 1, 1, 87]);
    }
}

/// The candidate list of `PickNPCEmote`, in vanilla's order, with the gates drawn in vanilla's order.
pub fn candidates<G: EmoteGate>(ctx: &EmoteContext, gate: &mut G) -> Vec<i32> {
    let mut list = Vec::new();
    if !ctx.boss_active {
        if gate.next_max(3) == 0 {
            probe_town_npcs(&mut list, ctx);
        }
        if gate.next_max(3) == 0 {
            probe_emotions(&mut list, ctx, gate);
        }
        if gate.next_max(3) == 0 {
            probe_biomes(&mut list, ctx);
        }
        if gate.next_max(2) == 0 {
            probe_critters(&mut list, ctx, gate);
        }
        if gate.next_max(2) == 0 {
            probe_items(&mut list, ctx);
        }
        if gate.next_max(5) == 0 {
            probe_bosses(&mut list, ctx, gate);
        }
        if gate.next_max(2) == 0 {
            probe_debuffs(&mut list, ctx, gate);
        }
        if gate.next_max(2) == 0 {
            probe_events(&mut list, ctx, gate);
        }
        if gate.next_max(2) == 0 {
            probe_weather(&mut list, ctx);
        }
        probe_exceptions(&mut list, ctx);
    } else {
        probe_combat(&mut list);
    }
    list
}

/// `PickNPCEmote`: the candidates, then `list[Main.rand.Next(list.Count)]` when the list is not empty. `None` leaves
/// vanilla's `emote` as it was (0 for a new bubble).
pub fn pick_npc_emote<G: EmoteGate>(ctx: &EmoteContext, gate: &mut G) -> Option<i32> {
    let list = candidates(ctx, gate);
    if list.is_empty() {
        None
    } else {
        Some(list[gate.next_max(list.len() as i32) as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gate that answers every `Next(max)` with `value` (clamped) and every `NextFloat` with `f`.
    struct Fixed {
        value: i32,
        f: f32,
    }
    impl EmoteGate for Fixed {
        fn next_max(&mut self, max: i32) -> i32 {
            self.value.min(max - 1)
        }
        fn next_float(&mut self) -> f32 {
            self.f
        }
    }

    fn base() -> EmoteContext {
        let mut c = EmoteContext::default();
        c.world.max_tiles_x = 4200;
        c.world.max_tiles_y = 1200;
        c.world.world_surface = 300.0;
        c.world.rock_layer = 400.0;
        c.world.day_time = true;
        c.player.position = [2000.0, 100.0 * 16.0];
        c.player.center = [2000.0, 100.0 * 16.0];
        c.player.stat_life = 100;
        c.player.stat_life_max2 = 400;
        c.npc.npc_type = 22;
        c.npc.center = [2000.0, 100.0 * 16.0];
        c.npc.position_y = 1600.0;
        c
    }

    #[test]
    fn face_emote_table_matches_the_generated_set() {
        assert_eq!(face_emote(17), 101);
        assert_eq!(face_emote(663), 145);
        assert_eq!(face_emote(1), 0);
        assert_eq!(FACE_EMOTE.len(), 28);
    }

    #[test]
    fn combat_list_while_a_boss_is_alive() {
        let mut c = base();
        c.boss_active = true;
        let mut g = Fixed { value: 0, f: 0.0 };
        assert_eq!(candidates(&c, &mut g), vec![16, 1, 2, 91, 93, 84, 84]);
    }

    #[test]
    fn all_gates_pass_lists_the_biome_and_the_gated_lists() {
        // Next(k) = 0 and NextFloat = 0: every gate passes. y 1600 px is tile row 100, above worldSurface * 0.45 = 135: 22.
        let c = base();
        let mut g = Fixed { value: 0, f: 0.0 };
        let list = candidates(&c, &mut g);
        assert!(list.contains(&22), "the surface biome for a player at tile row 100");
        assert!(list.contains(&7), "items are listed when the gate passes");
        assert!(list.contains(&0) && list.contains(&139), "the emotions gate passes");
    }

    #[test]
    fn no_gate_passes_leaves_only_the_ungated_lists() {
        let c = base();
        let mut g = Fixed { value: 2, f: 0.99 };
        let list = candidates(&c, &mut g);
        assert!(!list.contains(&7), "items gate closed");
        assert!(!list.contains(&0), "the emotions gate (Next(3)) is closed");
        assert!(list.contains(&79), "the Guide with no neighbour, not a blood moon: 79 from ProbeExceptions");
        assert!(!list.contains(&18), "no blood moon and a day");
    }

    #[test]
    fn pick_is_list_indexed_by_one_draw() {
        let c = base();
        let mut g = Fixed { value: 0, f: 0.0 };
        let list = candidates(&c, &mut g);
        let mut g2 = Fixed { value: 0, f: 0.0 };
        assert_eq!(pick_npc_emote(&c, &mut g2), Some(list[0]));
    }

    #[test]
    fn type_107_with_124_removes_one_111_and_returns_for_124_with_107() {
        let mut c = base();
        c.npc.npc_type = 107;
        c.other_type = Some(124);
        let mut list = vec![111, 111];
        probe_exceptions(&mut list, &c);
        assert_eq!(list.iter().filter(|&&x| x == 111).count(), 1, "Remove drops one occurrence");
        assert_eq!(list.last(), Some(&88));
    }
}
