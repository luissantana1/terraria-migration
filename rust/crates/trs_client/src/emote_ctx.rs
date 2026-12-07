//! The inputs of `PickNPCEmote` (`EmoteContext`, plan 69, 7c part 4, emote batch step 1), filled from the client's data:
//! the snapshot's world part and rows (`WorldSnap`, `EntitySnap`) and the loaded world's size and layer lines
//! ([`WorldGeo`]). Every field's source is named where it is set; nothing here draws or reads a random stream.

use terraria_rs::sim::snapshot::{
    EntitySnap, WorldSnap, SNAP_EVENT_BLOOD_MOON, SNAP_EVENT_CRIMSON, SNAP_EVENT_DD2_DOWNED_ANY, SNAP_EVENT_DD2_ONGOING,
    SNAP_EVENT_ECLIPSE, SNAP_EVENT_EXPERT, SNAP_EVENT_HARD_MODE, SNAP_EVENT_PARTY_IS_UP, SNAP_EVENT_PUMPKIN_MOON,
    SNAP_EVENT_SNOW_MOON, SNAP_EVENT_SPAWN_METEOR, SNAP_STATUS_BOSS, SNAP_STATUS_ON_FIRE, SNAP_STATUS_ON_FIRE2,
    SNAP_STATUS_POISONED, SNAP_STATUS_ZONE_CORRUPT, SNAP_STATUS_ZONE_CRIMSON, SNAP_STATUS_ZONE_DESERT,
    SNAP_STATUS_ZONE_HALLOW, SNAP_STATUS_ZONE_JUNGLE, SNAP_STATUS_ZONE_SNOW, SNAP_NPC, SNAP_PLAYER, SNAP_STATUS_DEAD,
};
use trs_present::emote_pick::{EmoteContext, EmoteNpc, EmotePlayer, EmoteWorld};
use trs_world::World;

/// The loaded world's size and layer lines: `Main.maxTilesX`, `Main.maxTilesY`, `Main.worldSurface`, `Main.rockLayer`.
/// The client's world is the one the snapshot's rows are in, so these come from the file it loaded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldGeo {
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub world_surface: f64,
    pub rock_layer: f64,
}

impl WorldGeo {
    pub fn of(w: &World) -> Self {
        Self {
            max_tiles_x: w.width as i32,
            max_tiles_y: w.height as i32,
            world_surface: w.world_surface,
            rock_layer: w.rock_layer,
        }
    }
}

/// `Entity.Center` of a row: `position + size / 2` (the row's top-left and its width and height).
pub fn center_of(r: &EntitySnap) -> [f32; 2] {
    [r.x + r.width as f32 / 2.0, r.y + r.height as f32 / 2.0]
}

/// `Player.FindClosest(position, 0, 0)` over the snapshot's player rows (Player.cs 4934-4960): among the non-dead players,
/// the one whose `position.X + width / 2` and `position.Y + height / 2` (integer halves, as vanilla) are nearest to
/// `position` in the sum of the two absolute differences; the lowest slot wins a tie. `None` when no player is alive.
pub fn nearest_player(rows: &[EntitySnap], position: [f32; 2]) -> Option<EntitySnap> {
    let mut best: Option<(f32, EntitySnap)> = None;
    for r in rows.iter().filter(|r| r.kind == SNAP_PLAYER && r.status & SNAP_STATUS_DEAD == 0) {
        let d = (r.x + (r.width / 2) as f32 - position[0]).abs() + (r.y + (r.height / 2) as f32 - position[1]).abs();
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, *r));
        }
    }
    best.map(|(_, r)| r)
}

fn has(bits: u32, bit: u32) -> bool {
    bits & bit != 0
}

/// The nearest player's fields (`EmotePlayer`) from a player row. Sources: `position` and `Center` from the row's
/// position and size; the zone flags, `onFire`, `onFire2` and `poisoned` from `status` (version 7); `selectedItem`'s
/// type from `held_type` and `statLifeMax2` from `life_max` (version 7); `statLife` from `life`.
pub fn player_fields(r: &EntitySnap) -> EmotePlayer {
    let s = r.status;
    EmotePlayer {
        position: [r.x, r.y],
        center: center_of(r),
        zone_snow: has(s, SNAP_STATUS_ZONE_SNOW),
        zone_hallow: has(s, SNAP_STATUS_ZONE_HALLOW),
        zone_corrupt: has(s, SNAP_STATUS_ZONE_CORRUPT),
        zone_crimson: has(s, SNAP_STATUS_ZONE_CRIMSON),
        zone_jungle: has(s, SNAP_STATUS_ZONE_JUNGLE),
        zone_desert: has(s, SNAP_STATUS_ZONE_DESERT),
        on_fire: has(s, SNAP_STATUS_ON_FIRE),
        on_fire2: has(s, SNAP_STATUS_ON_FIRE2),
        poisoned: has(s, SNAP_STATUS_POISONED),
        selected_item_type: r.held_type,
        stat_life: r.life,
        stat_life_max2: r.life_max,
    }
}

/// The anchored NPC's fields (`EmoteNpc`) from an NPC row: `netID` (the row's type), `Center`, `position.Y` (the row's
/// top edge) and the fire and poison flags from `status`.
pub fn npc_fields(r: &EntitySnap) -> EmoteNpc {
    EmoteNpc {
        npc_type: r.type_,
        center: center_of(r),
        position_y: r.y,
        on_fire: has(r.status, SNAP_STATUS_ON_FIRE),
        poisoned: has(r.status, SNAP_STATUS_POISONED),
    }
}

/// The world flags and numbers (`EmoteWorld`). Sources: `day_time` and `time` from the world part (version 1);
/// `cloud_bg_active` and `cloud_alpha` from the world part (version 7); the flags from `event_flags` (version 7, the
/// bits are `SNAP_EVENT_*`); the size and layer lines from `geo` (the client's loaded world). The downed flags are the
/// `event_flags` bits 11 to 34 (`snapshot.rs`, the order of the `NPC.downedX` flags).
pub fn world_fields(w: &WorldSnap, geo: &WorldGeo) -> EmoteWorld {
    let f = w.event_flags;
    let on = |bit: u32| f & (1u64 << bit) != 0;
    EmoteWorld {
        day_time: w.day_time != 0,
        time: w.time,
        blood_moon: f & SNAP_EVENT_BLOOD_MOON != 0,
        eclipse: f & SNAP_EVENT_ECLIPSE != 0,
        hard_mode: f & SNAP_EVENT_HARD_MODE != 0,
        pumpkin_moon: f & SNAP_EVENT_PUMPKIN_MOON != 0,
        snow_moon: f & SNAP_EVENT_SNOW_MOON != 0,
        expert_mode: f & SNAP_EVENT_EXPERT != 0,
        crimson: f & SNAP_EVENT_CRIMSON != 0,
        spawn_meteor: f & SNAP_EVENT_SPAWN_METEOR != 0,
        party_is_up: f & SNAP_EVENT_PARTY_IS_UP != 0,
        dd2_ongoing: f & SNAP_EVENT_DD2_ONGOING != 0,
        dd2_downed_any: f & SNAP_EVENT_DD2_DOWNED_ANY != 0,
        cloud_bg_active: w.cloud_bg_active,
        cloud_alpha: w.cloud_alpha,
        max_tiles_x: geo.max_tiles_x,
        max_tiles_y: geo.max_tiles_y,
        world_surface: geo.world_surface,
        rock_layer: geo.rock_layer,
        downed_boss1: on(11),
        downed_boss2: on(12),
        downed_boss3: on(13),
        downed_queen_bee: on(14),
        downed_mech_boss_any: on(15),
        downed_mech_boss1: on(16),
        downed_mech_boss2: on(17),
        downed_mech_boss3: on(18),
        downed_plant_boss: on(19),
        downed_golem_boss: on(20),
        downed_ancient_cultist: on(21),
        downed_moonlord: on(22),
        downed_goblins: on(23),
        downed_frost: on(24),
        downed_pirates: on(25),
        downed_martians: on(26),
        downed_halloween_king: on(27),
        downed_halloween_tree: on(28),
        downed_christmas_ice_queen: on(29),
        downed_christmas_santank: on(30),
        downed_christmas_tree: on(31),
        downed_empress_of_light: on(32),
        downed_queen_slime: on(33),
        downed_deerclops: on(34),
    }
}

/// The whole context for one anchored NPC (`npc`, an NPC row), the nearest player (`player`, a player row, chosen by the
/// caller as `Player.FindClosest` would), the other anchor's type (`None` for no other anchor) and the snapshot's rows.
/// `active_npc_types` is every NPC row's type, and `boss_active` is any NPC row with the boss status bit: the rows are the
/// active NPC slots, so this is `Main.npc[i].active` over all slots.
pub fn context(
    world: &WorldSnap,
    geo: &WorldGeo,
    npc: &EntitySnap,
    player: &EntitySnap,
    other_type: Option<i32>,
    rows: &[EntitySnap],
) -> EmoteContext {
    let npcs = || rows.iter().filter(|r| r.kind == SNAP_NPC);
    EmoteContext {
        player: player_fields(player),
        npc: npc_fields(npc),
        other_type,
        world: world_fields(world, geo),
        active_npc_types: npcs().map(|r| r.type_).collect(),
        boss_active: npcs().any(|r| has(r.status, SNAP_STATUS_BOSS)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geo() -> WorldGeo {
        WorldGeo { max_tiles_x: 4200, max_tiles_y: 1200, world_surface: 300.5, rock_layer: 500.25 }
    }

    #[test]
    fn player_fields_come_from_the_row() {
        let r = EntitySnap {
            kind: SNAP_PLAYER,
            x: 100.0,
            y: 200.0,
            width: 20,
            height: 42,
            life: 300,
            life_max: 400,
            held_type: 757,
            status: SNAP_STATUS_ZONE_SNOW | SNAP_STATUS_ON_FIRE2 | SNAP_STATUS_POISONED,
            ..EntitySnap::default()
        };
        let p = player_fields(&r);
        assert_eq!(p.position, [100.0, 200.0]);
        assert_eq!(p.center, [110.0, 221.0]);
        assert!(p.zone_snow && p.on_fire2 && p.poisoned);
        assert!(!p.zone_hallow && !p.on_fire);
        assert_eq!((p.selected_item_type, p.stat_life, p.stat_life_max2), (757, 300, 400));
    }

    #[test]
    fn world_fields_come_from_the_flags_and_the_geometry() {
        let w = WorldSnap {
            day_time: 0,
            time: 1234.0,
            cloud_alpha: 0.5,
            event_flags: SNAP_EVENT_BLOOD_MOON | SNAP_EVENT_HARD_MODE | (1 << 34) | (1 << 11),
            ..WorldSnap::default()
        };
        let f = world_fields(&w, &geo());
        assert!(!f.day_time && f.blood_moon && f.hard_mode && !f.eclipse);
        assert!(f.downed_deerclops && f.downed_boss1 && !f.downed_boss2);
        assert_eq!((f.max_tiles_x, f.max_tiles_y, f.world_surface, f.rock_layer), (4200, 1200, 300.5, 500.25));
        assert_eq!((f.time, f.cloud_alpha, f.cloud_bg_active), (1234.0, 0.5, 0.0));
    }

    #[test]
    fn context_lists_the_npc_rows_and_the_boss_flag() {
        let npc = EntitySnap { kind: SNAP_NPC, type_: 19, x: 10.0, y: 20.0, width: 18, height: 40, ..EntitySnap::default() };
        let boss = EntitySnap { kind: SNAP_NPC, type_: 13, status: SNAP_STATUS_BOSS, ..EntitySnap::default() };
        let player = EntitySnap { kind: SNAP_PLAYER, ..EntitySnap::default() };
        let rows = [player, npc, boss];
        let c = context(&WorldSnap::default(), &geo(), &npc, &player, Some(22), &rows);
        assert_eq!(c.active_npc_types, vec![19, 13]);
        assert!(c.boss_active);
        assert_eq!(c.npc.npc_type, 19);
        assert_eq!(c.npc.center, [19.0, 40.0]);
        assert_eq!(c.other_type, Some(22));
    }
}
