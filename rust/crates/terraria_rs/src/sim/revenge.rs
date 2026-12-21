//! Plan 72, 10b-7: `CoinLossRevengeSystem` (pristine GameContent/CoinLossRevengeSystem.cs) natively. The marker list, the game
//! time and the marker id counter live here; the rules (caching, expiry, validity, the respawn check) are ported statement for
//! statement. What belongs to other systems is a host operation ([`op`]): the NPC's invasion group, the despawn-discouragement
//! test, the NPC spawn itself and the network sends.

use std::sync::{Mutex, OnceLock};

/// One marker (`RevengeMarker`'s fields), also the record the host reads for a spawn or a send.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RevengeMarker {
    pub location_x: f32,
    pub location_y: f32,
    pub npc_hp_percent: f32,
    pub base_value: f32,
    pub npc_net_id: i32,
    pub npc_type: i32,
    pub npc_ai_style: i32,
    pub coins_value: i32,
    pub expiration_time: i32,
    pub unique_id: i32,
    pub spawned_from_statue: i32,
    pub force_expire: i32,
    pub attempted_respawn: i32,
}

/// The world values the rules read, packed by the host per call.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RevengeWorld {
    pub left_world: f32,
    pub right_world: f32,
    pub top_world: f32,
    pub bottom_world: f32,
    pub net_mode: i32,
    pub ded_serv: i32,
    pub invasion_type: i32,
    pub dd2_ongoing: i32,
    pub pumpkin_moon: i32,
    pub snow_moon: i32,
    pub eclipse: i32,
    pub day_time: i32,
}

/// An NPC as `CacheEnemy` reads it. `net_id` is already mapped through `NPCID.Sets.RespawnEnemyID` by the host.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RevengeNpc {
    pub position_x: f32,
    pub position_y: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub life_percent: f32,
    pub value: f32,
    pub width: i32,
    pub height: i32,
    pub boss: i32,
    pub real_life: i32,
    pub who_am_i: i32,
    pub rarity: i32,
    pub extra_value: i32,
    pub net_id: i32,
    pub npc_type: i32,
    pub ai_style: i32,
    pub spawned_from_statue: i32,
}

/// A living player for `CheckRespawns`: the slot and `player.Center`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RevengePlayer {
    pub index: i32,
    pub center_x: f32,
    pub center_y: f32,
}

/// The host operations.
pub mod op {
    pub const INVASION_GROUP: i32 = 1; // NPC.GetNPCInvasionGroup(a)
    pub const DISCOURAGED: i32 = 2; // marker.WouldNPCBeDiscouraged(Main.player[a])
    pub const SPAWN_ENEMY: i32 = 3; // marker.SpawnEnemy()
    pub const SEND_DESTROY: i32 = 4; // NetMessage.SendData(127, -1, -1, null, a)
    pub const SEND_MARKER: i32 = 5; // NetMessage.SendCoinLossRevengeMarker(marker, a) (a = -1: everyone)
}

pub trait RevengeHost {
    fn op(&mut self, op: i32, a: i32, marker: &RevengeMarker) -> i32;
}

/// `Item.buyPrice(0, 0, 10)`: `CoinLossRevengeSystem.MinimumCoinsForCaching`.
pub const MINIMUM_COINS_FOR_CACHING: i32 = 1000;
const COMP_COPPER: f32 = 1.0;
const COMP_SILVER: f32 = 100.0;
const COMP_GOLD: f32 = 10000.0;
const COMP_PLAT: i32 = 1_000_000;
const ENEMY_BOX: (f32, f32) = (2160.0, 1440.0);
const PLAYER_BOX_OUTER: (f32, f32) = (2608.0, 1840.0);

#[derive(Debug, Default)]
pub struct RevengeStore {
    pub markers: Vec<RevengeMarker>,
    pub game_time: i32,
    /// `RevengeMarker._uniqueIDCounter`: a static, so `Reset` does not clear it.
    pub unique_id_counter: i32,
}

/// `MathHelper.Lerp`.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Utils.GetLerpValue(from, to, t)` (unclamped).
fn get_lerp_value(from: f32, to: f32, t: f32) -> f32 {
    (t - from) / (to - from)
}

/// `RevengeMarker.CalculateExpirationTime`, vanilla's arithmetic (the platinum branch lerps over silver..gold, as vanilla does).
pub fn expiration_time(game_cache_time: i32, coin_value: i32) -> i32 {
    let c = coin_value as f32;
    let mut num = if (coin_value as f32) < COMP_SILVER {
        lerp(0.0, 3600.0, get_lerp_value(COMP_COPPER, COMP_SILVER, c)) as i32
    } else if (coin_value as f32) < COMP_GOLD {
        lerp(36000.0, 108000.0, get_lerp_value(COMP_SILVER, COMP_GOLD, c)) as i32
    } else if coin_value >= COMP_PLAT {
        432000
    } else {
        lerp(108000.0, 216000.0, get_lerp_value(COMP_SILVER, COMP_GOLD, c)) as i32
    };
    num += 18000;
    game_cache_time + num
}

/// `Utils.CenteredRectangle(center, size)`: (x, y, w, h).
fn centered(cx: f32, cy: f32, size: (f32, f32)) -> (i32, i32, i32, i32) {
    ((cx - size.0 / 2.0) as i32, (cy - size.1 / 2.0) as i32, size.0 as i32, size.1 as i32)
}

/// XNA's `Rectangle.Intersects`.
fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

impl RevengeStore {
    /// The `RevengeMarker` constructor: the expiration from the store's game time, the id from the counter unless given.
    fn new_marker(&mut self, m: RevengeMarker, unique_id: i32) -> RevengeMarker {
        let mut m = m;
        m.expiration_time = expiration_time(self.game_time, m.coins_value);
        m.force_expire = 0;
        m.attempted_respawn = 0;
        if unique_id == -1 {
            m.unique_id = self.unique_id_counter;
            self.unique_id_counter += 1;
        } else {
            m.unique_id = unique_id;
        }
        m
    }

    /// `AddMarkerFromReader`: a marker from the network, its id kept.
    pub fn add_from_net(&mut self, m: RevengeMarker) {
        let m = self.new_marker(m, m.unique_id);
        self.markers.push(m);
    }

    /// `DestroyMarker`.
    pub fn destroy(&mut self, unique_id: i32) {
        self.markers.retain(|m| m.unique_id != unique_id);
    }

    /// `Reset`: the markers and the game time (the id counter is a static and stays).
    pub fn reset(&mut self) {
        self.markers.clear();
        self.game_time = 0;
    }

    /// `CacheEnemy`.
    pub fn cache_enemy(&mut self, n: &RevengeNpc, w: &RevengeWorld, h: &mut dyn RevengeHost) {
        if n.boss != 0
            || (n.real_life != -1 && n.real_life != n.who_am_i)
            || n.rarity > 0
            || n.extra_value < MINIMUM_COINS_FOR_CACHING
            || n.position_x < w.left_world + 640.0 + 16.0
            || n.position_x + n.width as f32 > w.right_world - 640.0 - 32.0
            || n.position_y < w.top_world + 640.0 + 16.0
            || n.position_y > w.bottom_world - 640.0 - 32.0 - n.height as f32
        {
            return;
        }
        if n.net_id == 0 {
            return;
        }
        let m = RevengeMarker {
            location_x: n.center_x,
            location_y: n.center_y,
            npc_hp_percent: n.life_percent,
            base_value: n.value,
            npc_net_id: n.net_id,
            npc_type: n.npc_type,
            npc_ai_style: n.ai_style,
            coins_value: n.extra_value,
            spawned_from_statue: n.spawned_from_statue,
            ..Default::default()
        };
        let m = self.new_marker(m, -1);
        self.markers.push(m);
        if w.net_mode == 2 {
            h.op(op::SEND_MARKER, -1, &m);
        }
    }

    /// `Update`.
    pub fn update(&mut self, w: &RevengeWorld, h: &mut dyn RevengeHost) {
        self.game_time += 1;
        if w.net_mode == 1 && self.game_time % 60 == 0 {
            self.remove_expired_or_invalid(w, h);
        }
    }

    /// `RevengeMarker.IsInvalid`.
    fn is_invalid(m: &RevengeMarker, w: &RevengeWorld, h: &mut dyn RevengeHost) -> bool {
        let group = h.op(op::INVASION_GROUP, m.npc_type, m);
        match group {
            1..=4 => group != w.invasion_type,
            -3 => w.dd2_ongoing == 0,
            -2 => if w.pumpkin_moon != 0 { w.day_time != 0 } else { true },
            -1 => if w.snow_moon != 0 { w.day_time != 0 } else { true },
            _ => matches!(m.npc_type, 158 | 159 | 162 | 166 | 251 | 253 | 460 | 461 | 462 | 463 | 466 | 467 | 468 | 469 | 477 | 478 | 479)
                && (w.eclipse == 0 || w.day_time == 0),
        }
    }

    /// `RevengeMarker.IsExpired`.
    fn is_expired(m: &RevengeMarker, game_time: i32) -> bool {
        m.force_expire != 0 || m.expiration_time <= game_time
    }

    /// `RemoveExpiredOrInvalidMarkers`: the invalid ones, then the expired ones. Vanilla's two "removed" lists are lazy queries
    /// read after the removal, so they are empty and a dedicated server sends nothing here; that is kept.
    fn remove_expired_or_invalid(&mut self, w: &RevengeWorld, h: &mut dyn RevengeHost) {
        let mut kept = Vec::with_capacity(self.markers.len());
        for m in self.markers.drain(..) {
            if !Self::is_invalid(&m, w, h) {
                kept.push(m);
            }
        }
        let t = self.game_time;
        kept.retain(|m| !Self::is_expired(m, t));
        self.markers = kept;
    }

    /// `CheckRespawns`, with `players` the active, living players in slot order.
    pub fn check_respawns(&mut self, players: &[RevengePlayer], w: &RevengeWorld, h: &mut dyn RevengeHost) {
        if self.markers.is_empty() || players.is_empty() {
            return;
        }
        let boxes: Vec<(i32, (i32, i32, i32, i32))> = players.iter().map(|p| (p.index, centered(p.center_x, p.center_y, PLAYER_BOX_OUTER))).collect();
        self.remove_expired_or_invalid(w, h);
        let mut spawned: Vec<i32> = Vec::new();
        for j in 0..self.markers.len() {
            let hitbox = centered(self.markers[j].location_x, self.markers[j].location_y, ENEMY_BOX);
            let target = boxes.iter().find(|(_, outer)| intersects(*outer, hitbox)).map(|(i, _)| *i);
            let Some(player) = target else {
                self.markers[j].attempted_respawn = 0;
                continue;
            };
            if self.markers[j].attempted_respawn != 0 {
                continue;
            }
            self.markers[j].attempted_respawn = 1;
            let m = self.markers[j];
            if h.op(op::DISCOURAGED, player, &m) != 0 {
                self.markers[j].force_expire = 1;
                continue;
            }
            h.op(op::SPAWN_ENEMY, 0, &m);
            spawned.push(m.unique_id);
            if w.ded_serv != 0 {
                h.op(op::SEND_DESTROY, m.unique_id, &m);
            }
        }
        self.markers.retain(|m| !spawned.contains(&m.unique_id));
    }
}

fn store() -> &'static Mutex<RevengeStore> {
    static STORE: OnceLock<Mutex<RevengeStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(RevengeStore::default()))
}

/// The host's operation, as the C ABI passes it.
pub type HostOp = extern "C" fn(op: i32, a: i32, marker: *const RevengeMarker) -> i32;

struct FfiHost(HostOp);

impl RevengeHost for FfiHost {
    fn op(&mut self, op: i32, a: i32, marker: &RevengeMarker) -> i32 {
        (self.0)(op, a, marker as *const RevengeMarker)
    }
}

fn with_store<R>(f: impl FnOnce(&mut RevengeStore) -> R) -> Option<R> {
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
        f(&mut s)
    }));
    res.ok()
}

fn status<R>(r: Option<R>) -> i32 {
    if r.is_some() { 0 } else { 2 }
}

/// The three record sizes for the host's layout check: marker, world, NPC (player is 12).
#[no_mangle]
pub extern "C" fn trs_revenge_layout(out: *mut i32) -> i32 {
    if out.is_null() {
        return 1;
    }
    // SAFETY: the host passes room for four ints.
    unsafe {
        *out = std::mem::size_of::<RevengeMarker>() as i32;
        *out.add(1) = std::mem::size_of::<RevengeWorld>() as i32;
        *out.add(2) = std::mem::size_of::<RevengeNpc>() as i32;
        *out.add(3) = std::mem::size_of::<RevengePlayer>() as i32;
    }
    0
}

#[no_mangle]
pub extern "C" fn trs_revenge_reset() -> i32 {
    status(with_store(|s| s.reset()))
}

#[no_mangle]
pub extern "C" fn trs_revenge_update(world: *const RevengeWorld, host: Option<HostOp>) -> i32 {
    let (Some(host), false) = (host, world.is_null()) else { return 1 };
    // SAFETY: the host's records for the duration of the call.
    let w = unsafe { *world };
    status(with_store(|s| s.update(&w, &mut FfiHost(host))))
}

#[no_mangle]
pub extern "C" fn trs_revenge_cache_enemy(npc: *const RevengeNpc, world: *const RevengeWorld, host: Option<HostOp>) -> i32 {
    let (Some(host), false, false) = (host, npc.is_null(), world.is_null()) else { return 1 };
    // SAFETY: as above.
    let (n, w) = unsafe { (*npc, *world) };
    status(with_store(|s| s.cache_enemy(&n, &w, &mut FfiHost(host))))
}

#[no_mangle]
pub extern "C" fn trs_revenge_check_respawns(players: *const RevengePlayer, count: i32, world: *const RevengeWorld, host: Option<HostOp>) -> i32 {
    let (Some(host), false) = (host, world.is_null()) else { return 1 };
    if count < 0 || (count > 0 && players.is_null()) {
        return 1;
    }
    // SAFETY: the host passes `count` players.
    let (p, w) = unsafe { (if count == 0 { &[][..] } else { std::slice::from_raw_parts(players, count as usize) }, *world) };
    status(with_store(|s| s.check_respawns(p, &w, &mut FfiHost(host))))
}

#[no_mangle]
pub extern "C" fn trs_revenge_add_from_net(marker: *const RevengeMarker) -> i32 {
    if marker.is_null() {
        return 1;
    }
    // SAFETY: as above.
    let m = unsafe { *marker };
    status(with_store(|s| s.add_from_net(m)))
}

#[no_mangle]
pub extern "C" fn trs_revenge_destroy(unique_id: i32) -> i32 {
    status(with_store(|s| s.destroy(unique_id)))
}

/// The marker count (for the snapshot and `SendAllMarkersToPlayer`); -1 on a failure.
#[no_mangle]
pub extern "C" fn trs_revenge_count() -> i32 {
    with_store(|s| s.markers.len() as i32).unwrap_or(-1)
}

/// Marker `index` in list order into `out`. 0 on success, 1 for a bad index or argument.
#[no_mangle]
pub extern "C" fn trs_revenge_get(index: i32, out: *mut RevengeMarker) -> i32 {
    if out.is_null() || index < 0 {
        return 1;
    }
    match with_store(|s| s.markers.get(index as usize).copied()) {
        Some(Some(m)) => {
            // SAFETY: the host's record.
            unsafe { *out = m };
            0
        }
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        log: Vec<(i32, i32, i32)>,
        group: i32,
        discouraged: bool,
    }

    impl RevengeHost for Fake {
        fn op(&mut self, op: i32, a: i32, m: &RevengeMarker) -> i32 {
            self.log.push((op, a, m.unique_id));
            match op {
                op::INVASION_GROUP => self.group,
                op::DISCOURAGED => i32::from(self.discouraged),
                _ => 0,
            }
        }
    }

    fn world() -> RevengeWorld {
        RevengeWorld { left_world: 0.0, right_world: 100_000.0, top_world: 0.0, bottom_world: 50_000.0, net_mode: 2, ded_serv: 1, day_time: 1, ..Default::default() }
    }

    fn npc() -> RevengeNpc {
        RevengeNpc { position_x: 5000.0, position_y: 5000.0, center_x: 5010.0, center_y: 5010.0, life_percent: 0.5, value: 75.0, width: 20, height: 20, real_life: -1, who_am_i: 3, extra_value: 5000, net_id: 1, npc_type: 1, ai_style: 1, ..Default::default() }
    }

    #[test]
    fn expiration_follows_vanilla_including_the_platinum_quirk() {
        // Silver band: 36000 + (108000 - 36000) * (5000 - 100) / (10000 - 100), truncated, plus 18000.
        assert_eq!(expiration_time(0, 5000), (36000.0f32 + 72000.0 * (4900.0 / 9900.0)) as i32 + 18000);
        assert_eq!(expiration_time(10, 50), (3600.0f32 * (49.0 / 99.0)) as i32 + 18000 + 10);
        assert_eq!(expiration_time(0, 1_000_000), 432000 + 18000);
        // Gold band lerps over silver..gold (vanilla's quirk): well past 1.
        let gold = 500_000.0f32;
        assert_eq!(expiration_time(0, 500_000), (108000.0f32 + 108000.0 * ((gold - 100.0) / 9900.0)) as i32 + 18000);
    }

    #[test]
    fn cache_skips_bosses_and_cheap_npcs_and_sends_on_a_server() {
        let mut s = RevengeStore::default();
        let mut h = Fake { log: vec![], group: 0, discouraged: false };
        s.cache_enemy(&RevengeNpc { boss: 1, ..npc() }, &world(), &mut h);
        s.cache_enemy(&RevengeNpc { extra_value: 999, ..npc() }, &world(), &mut h);
        assert!(s.markers.is_empty());
        s.cache_enemy(&npc(), &world(), &mut h);
        assert_eq!(s.markers.len(), 1);
        assert_eq!(s.markers[0].unique_id, 0);
        assert_eq!(h.log, vec![(op::SEND_MARKER, -1, 0)]);
    }

    #[test]
    fn a_near_player_respawns_once_and_the_marker_goes() {
        let mut s = RevengeStore::default();
        let mut h = Fake { log: vec![], group: 0, discouraged: false };
        s.cache_enemy(&npc(), &world(), &mut h);
        h.log.clear();
        let p = [RevengePlayer { index: 0, center_x: 5100.0, center_y: 5100.0 }];
        s.check_respawns(&p, &world(), &mut h);
        assert!(s.markers.is_empty());
        assert!(h.log.contains(&(op::SPAWN_ENEMY, 0, 0)));
        assert!(h.log.contains(&(op::SEND_DESTROY, 0, 0)));
    }

    #[test]
    fn a_discouraged_marker_expires_instead_of_spawning() {
        let mut s = RevengeStore::default();
        let mut h = Fake { log: vec![], group: 0, discouraged: true };
        s.cache_enemy(&npc(), &world(), &mut h);
        let p = [RevengePlayer { index: 2, center_x: 5100.0, center_y: 5100.0 }];
        s.check_respawns(&p, &world(), &mut h);
        assert_eq!(s.markers.len(), 1);
        assert_eq!(s.markers[0].force_expire, 1);
        assert!(!h.log.iter().any(|e| e.0 == op::SPAWN_ENEMY));
        // The next check removes it as expired.
        s.check_respawns(&p, &world(), &mut h);
        assert!(s.markers.is_empty());
    }

    #[test]
    fn a_far_player_clears_the_attempt_lock_and_an_invasion_marker_goes_invalid() {
        let mut s = RevengeStore::default();
        let mut h = Fake { log: vec![], group: 0, discouraged: false };
        s.cache_enemy(&npc(), &world(), &mut h);
        s.markers[0].attempted_respawn = 1;
        let far = [RevengePlayer { index: 0, center_x: 50_000.0, center_y: 40_000.0 }];
        s.check_respawns(&far, &world(), &mut h);
        assert_eq!(s.markers[0].attempted_respawn, 0);
        h.group = 1; // a goblin marker while no invasion runs
        s.check_respawns(&far, &world(), &mut h);
        assert!(s.markers.is_empty());
    }
}
