//! Plan 72, 10b-9g1: making an NPC, native. `NPC.NewNPC` (pristine NPC.cs 81739-81788), `GetAvailableNPCSlot` (81790-81821),
//! `IsSpawnSlotInUse` (81823-81830), `GiveTownUniqueDataToNPCsThatNeedIt` (81832-81850) and `NPC.ReleaseNPC` (81088-81155).
//!
//! The decisions (the For-the-Worthy swap with its draw, the slot search, the release cases) are here. The managed game stays behind
//! [`NewNpcEnv`]: `Main.rand`, the NPC sets, the slot reads, and the writes made in place (`NewNPCInstanceInSlot`, `SetDefaults`, the
//! name and the variation of a town NPC, `Bottom`, `WetCollision`, the fields, the boss announcement, `OnSpawn(source)` with the caller's
//! entity source, `TargetClosest`, `SendData(71)`).

pub mod ffi;

/// The host side.
pub trait NewNpcEnv {
    fn rand_next(&mut self, max: i32) -> i32;
    /// `NPCID.FromNetId(t)`.
    fn from_net_id(&mut self, t: i32) -> i32;
    /// (`NPCID.Sets.SearchSpawnSlotsInReverse[t]`, `NPCID.Sets.CannotSpawnInSlot0[t]`).
    fn slot_sets(&mut self, t: i32) -> (bool, bool);
    /// `Main.npc[i].active`.
    fn slot_active(&mut self, i: i32) -> bool;
    /// `NPC.spawnSlotProtected[i]`.
    fn slot_protected(&mut self, i: i32) -> i32;
    /// `Main.npc[i].CanBeReplacedByOtherNPCs`.
    fn slot_replaceable(&mut self, i: i32) -> bool;
    /// `spawnSlotProtected[slot] = 2; NewNPCInstanceInSlot(slot, 0)`.
    fn begin_slot(&mut self, slot: i32);
    /// `Main.npc[slot].SetDefaults(t)`.
    fn set_defaults(&mut self, slot: i32, t: i32);
    /// `Main.npc[slot].isLikeATownNPC`.
    fn is_like_town_npc(&mut self, slot: i32) -> bool;
    /// `Main.npc[slot].GivenName = NPC.getNewNPCName(t)`.
    fn give_new_name(&mut self, slot: i32, t: i32);
    /// `TownNPCProfiles.Instance.GetProfile(t, out profile)`; when found, `townNpcVariationIndex = profile.RollVariation()` and
    /// `GivenName = profile.GetNameForVariant(npc)`. True when the profile exists.
    fn roll_profile(&mut self, slot: i32, t: i32) -> bool;
    /// `NPC.ShimmeredTownNPCs[t]`.
    fn shimmered_town_npc(&mut self, t: i32) -> bool;
    /// `Main.npc[slot].townNpcVariationIndex = v`.
    fn set_variation(&mut self, slot: i32, v: i32);
    /// `Main.npc[slot].needsUniqueInfoUpdate = true`.
    fn set_needs_unique_info(&mut self, slot: i32);
    /// `Main.npc[slot].Bottom = new Vector2(x, y)`.
    fn set_bottom(&mut self, slot: i32, x: i32, y: i32);
    /// `Main.npc[slot].active = true`.
    fn set_active(&mut self, slot: i32);
    fn set_time_left(&mut self, slot: i32, v: i32);
    /// `Main.npc[slot].noTileCollide`.
    fn no_tile_collide(&mut self, slot: i32) -> bool;
    /// `Main.npc[slot].wet = Collision.WetCollision(position, width, height)`.
    fn set_wet_from_collision(&mut self, slot: i32);
    fn set_ai(&mut self, slot: i32, k: i32, v: f32);
    /// `Main.npc[slot].target = t; targetSetFrame = Main.EverLastingTicker`.
    fn set_target(&mut self, slot: i32, t: i32);
    /// `Main.npc[slot].spawnNeedsSyncing = true`.
    fn set_spawn_needs_syncing(&mut self, slot: i32);
    /// `ChatHelper.BroadcastChatMessage(NetworkText.FromKey("Announcement.HasAwoken", npc.GetTypeNetName()), ChatColors.BossOrEvent)`.
    fn announce_awoken(&mut self, slot: i32);
    /// `Main.npc[slot].OnSpawn(source)` with the current entity source.
    fn on_spawn(&mut self, slot: i32);
    // ReleaseNPC
    /// `NetMessage.SendData(71, -1, -1, null, x, y, t, style)`.
    fn send_release(&mut self, x: i32, y: i32, t: i32, style: i32);
    /// `Main.npcCatchable[t]`.
    fn catchable(&mut self, t: i32) -> bool;
    /// `NPC.CanReleaseNPCs(who)`.
    fn can_release(&mut self, who: i32) -> bool;
    /// The current entity source becomes `NPC.GetSpawnSource_NPCRelease(who)`.
    fn use_release_source(&mut self, who: i32);
    /// `Main.npc[i].releaseOwner = (short)who`.
    fn set_release_owner(&mut self, i: i32, who: i32);
    fn target_closest(&mut self, i: i32);
    fn net_update(&mut self, i: i32);
    /// `Main.player[who].direction`.
    fn player_direction(&mut self, who: i32) -> i32;
    /// `SpawnedFromStatue = true; CanBeReplacedByOtherNPCs = true`.
    fn set_from_statue(&mut self, i: i32);
    /// `direction = spriteDirection = d`.
    fn set_direction(&mut self, i: i32, d: i32);
}

/// Flag bits of [`NewNpcCtx::flags`].
pub mod flag {
    /// `Main.getGoodWorld`.
    pub const GOOD_WORLD: u32 = 1;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NewNpcCtx {
    pub flags: u32,
    pub net_mode: i32,
    /// `Main.maxNPCs`.
    pub max_npcs: i32,
    pub my_player: i32,
    /// `NPCID.Count`.
    pub npc_count: i32,
    /// `NPC.activeTime`.
    pub active_time: i32,
}

/// The arguments of `NewNPC` after the entity source.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NewNpcArgs {
    pub x: i32,
    pub y: i32,
    pub ty: i32,
    pub start: i32,
    pub ai: [f32; 4],
    pub target: i32,
}

impl NewNpcArgs {
    pub fn at(x: i32, y: i32, ty: i32) -> Self {
        NewNpcArgs { x, y, ty, start: 0, ai: [0.0; 4], target: 255 }
    }
}

/// `NPC.IsSpawnSlotInUse(slot)`.
fn is_spawn_slot_in_use(env: &mut impl NewNpcEnv, slot: i32) -> bool {
    if !env.slot_active(slot) {
        return env.slot_protected(slot) > 0;
    }
    true
}

/// `NPC.GetAvailableNPCSlot(Type, startIndex)`.
pub fn available_npc_slot(c: &NewNpcCtx, env: &mut impl NewNpcEnv, ty: i32, start: i32) -> i32 {
    let t0 = env.from_net_id(ty);
    let (reverse, not_slot0) = env.slot_sets(t0);
    let mut start = start;
    if start == 0 && not_slot0 {
        start = 1;
    }
    let mut t = c.max_npcs;
    let mut step = 1;
    if reverse {
        t -= 1;
        std::mem::swap(&mut start, &mut t);
        step = -1;
    }
    let mut i = start;
    while i != t {
        if !is_spawn_slot_in_use(env, i) {
            return i;
        }
        i += step;
    }
    let mut j = start;
    while j != t {
        if env.slot_replaceable(j) {
            return j;
        }
        j += step;
    }
    -1
}

/// `NPC.GiveTownUniqueDataToNPCsThatNeedIt(Type, nextNPC)`.
fn give_town_unique_data(env: &mut impl NewNpcEnv, ty: i32, slot: i32) {
    if env.is_like_town_npc(slot) {
        env.give_new_name(slot, ty);
        env.roll_profile(slot, ty);
        if env.shimmered_town_npc(ty) {
            env.set_variation(slot, 1);
        }
        env.set_needs_unique_info(slot);
    }
}

/// `NPC.NewNPC(source, X, Y, Type, Start, ai0, ai1, ai2, ai3, Target)`: the slot, or `Main.maxNPCs` when none is free. The source is the
/// host's current one.
pub fn new_npc(c: &NewNpcCtx, env: &mut impl NewNpcEnv, a: &NewNpcArgs) -> i32 {
    let mut ty = a.ty;
    if c.flags & flag::GOOD_WORLD != 0 && env.rand_next(3) != 0 {
        if ty == 46 {
            ty = 614;
        }
        if ty == 62 {
            ty = 66;
        }
    }
    let slot = available_npc_slot(c, env, ty, a.start);
    if slot >= 0 {
        env.begin_slot(slot);
        env.set_defaults(slot, ty);
        give_town_unique_data(env, ty, slot);
        env.set_bottom(slot, a.x, a.y);
        env.set_active(slot);
        env.set_time_left(slot, (c.active_time as f64 * 1.25) as i32);
        if !env.no_tile_collide(slot) {
            env.set_wet_from_collision(slot);
        }
        for k in 0..4 {
            env.set_ai(slot, k, a.ai[k as usize]);
        }
        env.set_target(slot, a.target);
        if c.net_mode == 2 {
            env.set_spawn_needs_syncing(slot);
        }
        if ty == 50 {
            env.announce_awoken(slot);
        }
        env.on_spawn(slot);
        return slot;
    }
    c.max_npcs
}

/// `NPC.ReleaseNPC(x, y, Type, Style, who)`.
pub fn release_npc(c: &NewNpcCtx, env: &mut impl NewNpcEnv, x: i32, y: i32, ty: i32, style: i32, who: i32) -> i32 {
    let mut num = -1;
    if c.net_mode == 1 {
        env.send_release(x, y, ty, style);
    } else if ty >= 0 && ty < c.npc_count && (env.catchable(ty) || who == c.my_player) && env.can_release(who) {
        let mut style = style;
        match ty {
            583..=585 => {
                env.use_release_source(who);
                num = new_npc(c, env, &NewNpcArgs::at(x, y, ty));
                env.set_release_owner(num, who);
                env.set_ai(num, 2, 2.0);
                env.target_closest(num);
                env.set_ai(num, 3, 0.0);
                env.net_update(num);
            }
            356 => {
                env.use_release_source(who);
                num = new_npc(c, env, &NewNpcArgs::at(x, y, ty));
                env.set_ai(num, 2, style as f32);
                env.set_release_owner(num, who);
            }
            148 => {
                let t = ty + env.rand_next(2);
                env.use_release_source(who);
                num = new_npc(c, env, &NewNpcArgs::at(x, y, t));
                env.set_release_owner(num, who);
            }
            614 => {
                env.use_release_source(who);
                num = new_npc(c, env, &NewNpcArgs::at(x, y, ty));
                env.set_release_owner(num, who);
                let mut num2 = env.player_direction(who);
                if style > 2 {
                    style -= 2;
                    env.set_from_statue(num);
                }
                if style == 1 {
                    num2 = 1;
                }
                if style == 2 {
                    num2 = -1;
                }
                env.set_direction(num, num2);
                env.net_update(num);
            }
            _ => {
                env.use_release_source(who);
                num = new_npc(c, env, &NewNpcArgs::at(x, y, ty));
                env.set_release_owner(num, who);
            }
        }
    }
    num
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Env {
        active: Vec<bool>,
        protected: Vec<i32>,
        replaceable: Vec<bool>,
        reverse: bool,
        not0: bool,
        log: Vec<String>,
        rand: Vec<i32>,
        town: bool,
    }
    impl NewNpcEnv for Env {
        fn rand_next(&mut self, max: i32) -> i32 {
            let v = if self.rand.is_empty() { 0 } else { self.rand.remove(0) };
            self.log.push(format!("rand {max}={v}"));
            v
        }
        fn from_net_id(&mut self, t: i32) -> i32 {
            t.max(0)
        }
        fn slot_sets(&mut self, _: i32) -> (bool, bool) {
            (self.reverse, self.not0)
        }
        fn slot_active(&mut self, i: i32) -> bool {
            self.active[i as usize]
        }
        fn slot_protected(&mut self, i: i32) -> i32 {
            self.protected[i as usize]
        }
        fn slot_replaceable(&mut self, i: i32) -> bool {
            self.replaceable[i as usize]
        }
        fn begin_slot(&mut self, s: i32) {
            self.log.push(format!("begin {s}"));
        }
        fn set_defaults(&mut self, s: i32, t: i32) {
            self.log.push(format!("defaults {s} {t}"));
        }
        fn is_like_town_npc(&mut self, _: i32) -> bool {
            self.town
        }
        fn give_new_name(&mut self, s: i32, _: i32) {
            self.log.push(format!("name {s}"));
        }
        fn roll_profile(&mut self, s: i32, _: i32) -> bool {
            self.log.push(format!("profile {s}"));
            true
        }
        fn shimmered_town_npc(&mut self, _: i32) -> bool {
            true
        }
        fn set_variation(&mut self, s: i32, v: i32) {
            self.log.push(format!("variation {s} {v}"));
        }
        fn set_needs_unique_info(&mut self, s: i32) {
            self.log.push(format!("unique {s}"));
        }
        fn set_bottom(&mut self, s: i32, x: i32, y: i32) {
            self.log.push(format!("bottom {s} {x},{y}"));
        }
        fn set_active(&mut self, _: i32) {}
        fn set_time_left(&mut self, s: i32, v: i32) {
            self.log.push(format!("time {s} {v}"));
        }
        fn no_tile_collide(&mut self, _: i32) -> bool {
            false
        }
        fn set_wet_from_collision(&mut self, _: i32) {}
        fn set_ai(&mut self, _: i32, _: i32, _: f32) {}
        fn set_target(&mut self, _: i32, _: i32) {}
        fn set_spawn_needs_syncing(&mut self, s: i32) {
            self.log.push(format!("sync {s}"));
        }
        fn announce_awoken(&mut self, s: i32) {
            self.log.push(format!("awoken {s}"));
        }
        fn on_spawn(&mut self, s: i32) {
            self.log.push(format!("onspawn {s}"));
        }
        fn send_release(&mut self, _: i32, _: i32, _: i32, _: i32) {
            self.log.push("send71".into());
        }
        fn catchable(&mut self, _: i32) -> bool {
            true
        }
        fn can_release(&mut self, _: i32) -> bool {
            true
        }
        fn use_release_source(&mut self, w: i32) {
            self.log.push(format!("source {w}"));
        }
        fn set_release_owner(&mut self, i: i32, w: i32) {
            self.log.push(format!("owner {i} {w}"));
        }
        fn target_closest(&mut self, _: i32) {}
        fn net_update(&mut self, _: i32) {}
        fn player_direction(&mut self, _: i32) -> i32 {
            -1
        }
        fn set_from_statue(&mut self, i: i32) {
            self.log.push(format!("statue {i}"));
        }
        fn set_direction(&mut self, i: i32, d: i32) {
            self.log.push(format!("dir {i} {d}"));
        }
    }

    fn env(n: usize) -> Env {
        Env { active: vec![false; n], protected: vec![0; n], replaceable: vec![false; n], ..Env::default() }
    }
    fn ctx() -> NewNpcCtx {
        NewNpcCtx { max_npcs: 8, net_mode: 2, npc_count: 700, my_player: 255, active_time: 750, flags: 0 }
    }

    #[test]
    fn slot_search_forward_reverse_and_replaceable() {
        let mut e = env(8);
        e.active[0] = true;
        e.protected[1] = 1;
        assert_eq!(available_npc_slot(&ctx(), &mut e, 1, 0), 2);
        e.reverse = true;
        assert_eq!(available_npc_slot(&ctx(), &mut e, 1, 0), 7);
        let mut e = env(8);
        e.active = vec![true; 8];
        e.replaceable[5] = true;
        assert_eq!(available_npc_slot(&ctx(), &mut e, 1, 0), 5);
        e.replaceable[5] = false;
        assert_eq!(available_npc_slot(&ctx(), &mut e, 1, 0), -1);
        let mut e = env(8);
        e.not0 = true;
        assert_eq!(available_npc_slot(&ctx(), &mut e, 1, 0), 1);
    }

    #[test]
    fn new_npc_order_and_good_world_swap() {
        let mut e = env(8);
        e.rand = vec![1];
        e.town = true;
        let mut c = ctx();
        c.flags = flag::GOOD_WORLD;
        let slot = new_npc(&c, &mut e, &NewNpcArgs::at(160, 320, 46));
        assert_eq!(slot, 0);
        assert_eq!(e.log, vec!["rand 3=1", "begin 0", "defaults 0 614", "name 0", "profile 0", "variation 0 1", "unique 0", "bottom 0 160,320", "time 0 937", "sync 0", "onspawn 0"]);
        let mut e = env(8);
        e.active = vec![true; 8];
        assert_eq!(new_npc(&ctx(), &mut e, &NewNpcArgs::at(0, 0, 50)), 8);
    }

    #[test]
    fn release_statue_bird() {
        let mut e = env(8);
        let n = release_npc(&ctx(), &mut e, 10, 20, 614, 4, 0);
        assert_eq!(n, 0);
        assert!(e.log.contains(&"statue 0".to_string()));
        assert_eq!(e.log.last().unwrap(), "dir 0 -1");
        let mut c = ctx();
        c.net_mode = 1;
        let mut e = env(8);
        assert_eq!(release_npc(&c, &mut e, 10, 20, 614, 4, 0), -1);
        assert_eq!(e.log, vec!["send71"]);
    }
}
