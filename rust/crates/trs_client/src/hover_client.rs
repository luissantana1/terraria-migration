//! Plan 72, 10a.9 round 4 item 4: the world hovers of layer 39 (`DrawInterface_39_MouseOver` -> `DrawMouseOver`, Main.cs 43773-44023):
//! the dropped item under the mouse, another player, and the NPC name (`HoverOverNPCs`), built from the snapshot.
//!
//! Inputs by source:
//! - a dropped item: the `SNAP_ITEM` row (type, stack in `life`, position, size) with `prefix`, `rare` and `expert` from the UI
//!   section's item entries (indexed by item slot); its record is `SetDefaults(type)` (`item_defaults`) with those three fields set;
//! - another player: the `PlayerSnap` (name, life, draw flags) and the UI section's per-slot `hostile` and `difficulty`;
//! - an NPC: the `EntitySnap` (position, net offset, size, frame size, ai, shimmer, life, name) and the sets below.
//!
//! Gaps (named): `townNPC` and `catchItem` are not in the snapshot; `townNPC` is the table below (every `townNPC = true` site of
//! `NPC.SetDefaults`), and `AppearsFriendlyToHunterPotion` uses `friendly` and the `damage == 0 && lifeMax == 5` rule without
//! `catchItem` (only read with the hunter potion). `Item.GetDrawHitbox(type, null)` is the item texture's size when the sheet is
//! loaded (an animated item's frame is not known: such an item is not hoverable until its sheet is one frame).

use terraria_rs::item_record::ItemRecord;
use terraria_rs::sim::snapshot::{Snapshot, EntitySnap, PlayerSnap, SNAP_ITEM, SNAP_NPC, PLAYER_SNAP_DRAW_SHOULD_NOT_DRAW, SNAP_NPC_FLAG_FRIENDLY, UI_PLAYER_HOSTILE};
use trs_ui::mouse_over::{OtherPlayerIn, WorldDropIn};
use trs_ui::npc_hover::NpcRowIn;

/// `Main.maxNPCs`.
pub const NPC_SLOTS: usize = 200;

/// The NPC types whose `SetDefaults` sets `townNPC = true` (NPC.cs 9017-17635, one site each; the Guide 22 and 18-20 are the
/// first, the town pets 638 and 656, the town slimes 670 and 684 and the Princess 663 are in it).
pub const TOWN_NPC_TYPES: [i32; 32] = [17, 18, 19, 20, 22, 37, 38, 54, 107, 108, 124, 142, 160, 178, 207, 208, 209, 227, 228, 229, 353, 368, 369, 441, 550, 588, 633, 638, 656, 663, 670, 684];

/// `townNPC` of an NPC type.
pub fn town_npc(ty: i32) -> bool {
    TOWN_NPC_TYPES.contains(&ty)
}

/// `Player.tileRangeX` and `tileRangeY` (`DefaultTileRangeX` 5 and `DefaultTileRangeY` 4; the range-extending items are not applied).
pub const TILE_RANGE: [i32; 2] = [5, 4];

/// `TileReachCheckSettings.Simple.GetWorldRegion(player)` (TileReachCheckSettings.cs 70-85): the range is limited to 20 tiles.
pub fn world_region(position: [f32; 2], size: [i32; 2], range: [i32; 2]) -> [i32; 4] {
    let (x, y) = (range[0].min(20), range[1].min(20));
    let lx = (position[0] / 16.0) as i32 - x;
    let hx = ((position[0] + size[0] as f32) / 16.0).ceil() as i32 - 1 + x;
    let ly = (position[1] / 16.0) as i32 - y;
    let hy = ((position[1] + size[1] as f32) / 16.0).ceil() as i32 - 1 + y;
    let (lx, ly, hx, hy) = (lx * 16, ly * 16, hx * 16 + 15, hy * 16 + 15);
    [lx, ly, hx - lx, hy - ly]
}

/// One NPC slot of the stage, from its snapshot row (`None`: an empty slot).
pub fn npc_row(index: usize, e: Option<&EntitySnap>, damage_and_flags: bool) -> NpcRowIn {
    npc_row_facts(index, e, damage_and_flags, None)
}

/// [`npc_row`] with the host's facts of the slot (hover facts frame 0x92): its `townNPC` and `catchItem` replace the type table, and
/// `catchItem > 0` joins `AppearsFriendlyToHunterPotion`.
pub fn npc_row_facts(index: usize, e: Option<&EntitySnap>, damage_and_flags: bool, fact: Option<crate::hover_facts::NpcFact>) -> NpcRowIn {
    let Some(e) = e else {
        return NpcRowIn { index: index as i32, real_life: -1, ..Default::default() };
    };
    let friendly = e.npc_flags & SNAP_NPC_FLAG_FRIENDLY != 0;
    let given: [u16; 32] = e.given_name;
    let name_len = (e.given_name_len as usize).min(given.len());
    NpcRowIn {
        index: index as i32,
        active: true,
        type_: e.type_,
        position: [e.x, e.y],
        net_offset: e.net_offset,
        size: [e.width, e.height],
        frame: [e.frame_width, e.frame_height],
        direction: e.direction,
        ai: e.ai,
        ai_style: e.ai_style,
        shimmer_transparency: e.shimmer_transparency,
        hunter_friendly: friendly || fact.is_some_and(|f| f.catch_item > 0) || (damage_and_flags && e.npc_damage == 0 && e.life_max == 5),
        town_npc: fact.map_or_else(|| town_npc(e.type_), |f| f.town_npc),
        real_life: e.real_life,
        life: e.life,
        life_max: e.life_max,
        show_life: e.show_life != 0,
        given_name: String::from_utf16_lossy(&given[..name_len]),
    }
}

/// All 200 NPC slots in order (an empty slot is inactive), the `npcs` of `NpcHoverIn`.
pub fn npc_rows(snap: &Snapshot, facts: &crate::hover_facts::HoverState, texture_size: &dyn Fn(i32) -> [i32; 2]) -> Vec<NpcRowIn> {
    let mut by_slot: Vec<Option<&EntitySnap>> = vec![None; NPC_SLOTS];
    for e in snap.entities.iter().filter(|e| e.kind == SNAP_NPC) {
        if let Some(s) = by_slot.get_mut(e.index.max(0) as usize) {
            *s = Some(e);
        }
    }
    by_slot
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let mut r = npc_row_facts(i, *e, true, facts.npcs.get(i).copied().flatten());
            // The host is a dedicated server: `NPC.FindFrame` returns at once there, so the snapshot's frame is empty. Vanilla's frame is the
            // texture's width and one frame's height (`npcFrameCount`): the hover box reads it (round 9: no NPC name under the cursor).
            // The Deerclops' and a few others' width is known (`frame.Width = 180`), the height is not.
            let own = e.map_or(0, terraria_rs::item::modded::npc_of);
            let own = if own >= terraria_rs::item::modded::VANILLA_NPCS { terraria_rs::item::modded::npc(own).map(|m| (own, m)) } else { None };
            if let Some((_, m)) = own.as_ref().filter(|_| r.given_name.is_empty()) {
                r.given_name = m.title.clone();
            }
            if r.active && r.frame.contains(&0) {
                let [tw, th] = texture_size(own.as_ref().map_or(r.type_, |o| o.0));
                if tw > 0 && th > 0 {
                    let frames = own.map(|o| o.1.frames).filter(|f| *f > 0).unwrap_or(trs_present::npc_frame_count::frame_count(r.type_));
                    let own = [tw, th / frames.max(1)];
                    r.frame = [0, 1].map(|i| if r.frame[i] == 0 { own[i] } else { r.frame[i] });
                }
            }
            r
        })
        .collect()
}

/// The dropped items under consideration, in slot order. `size_of(type)` is the item texture's size (0 for none loaded).
pub fn world_drops(snap: &Snapshot, size_of: &dyn Fn(i32) -> [i32; 2]) -> Vec<WorldDropIn> {
    let mut rows: Vec<&EntitySnap> = snap.entities.iter().filter(|e| e.kind == SNAP_ITEM).collect();
    rows.sort_by_key(|e| e.index);
    rows.into_iter()
        .filter_map(|e| {
            let hitbox = size_of(e.type_);
            if hitbox[0] <= 0 || hitbox[1] <= 0 {
                return None;
            }
            let mut item: ItemRecord = crate::item_defaults::defaults_for(e.type_)?;
            item.stack = e.life;
            if let Some(u) = snap.ui.items.get(e.index.max(0) as usize) {
                item.prefix = u.prefix;
                item.rare = u.rare;
                item.expert = u.expert as u8;
            }
            Some(WorldDropIn { item, position: [e.x, e.y], size: [e.width, e.height], draw_hitbox: hitbox })
        })
        .collect()
}

/// The other players (every slot but `my_index` is filtered by the stage itself).
pub fn other_players(snap: &Snapshot) -> Vec<OtherPlayerIn> {
    snap.players
        .iter()
        .filter_map(|p: &PlayerSnap| {
            let row = snap.entities.iter().find(|e| e.kind == 0 && e.index == p.index)?;
            let name_units: [u16; 20] = p.name;
            let name_len = (p.name_len as usize).min(name_units.len());
            let ui = snap.ui.players.get(p.index.max(0) as usize);
            Some(OtherPlayerIn {
                index: p.index,
                position: [row.x, row.y],
                size: [row.width, row.height],
                dead: p.dead != 0,
                should_not_draw: p.draw_flags & PLAYER_SNAP_DRAW_SHOULD_NOT_DRAW != 0,
                stealth: p.stealth,
                name: String::from_utf16_lossy(&name_units[..name_len]),
                stat_life: p.stat_life,
                stat_life_max2: p.stat_life_max,
                hostile: ui.is_some_and(|u| u.flags & UI_PLAYER_HOSTILE != 0),
                difficulty: ui.map_or(0, |u| u.difficulty),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TileReachCheckSettings.cs 70-85 by hand: a 20 by 42 player at (160, 320) with the default range 5 by 4: LX = 10 - 5 = 5,
    /// HX = ceil(180 / 16) - 1 + 5 = 12 - 1 + 5 = 16 (ceil(11.25) = 12), LY = 20 - 4 = 16, HY = ceil(362 / 16) - 1 + 4 = 23 - 1 + 4 = 26;
    /// the world rectangle is (80, 256, HX * 16 + 15 - 80 = 191, HY * 16 + 15 - 256 = 175).
    #[test]
    fn the_world_region_follows_the_tile_reach_rules() {
        assert_eq!(world_region([160.0, 320.0], [20, 42], TILE_RANGE), [80, 256, 191, 175]);
        // The limit of 20 tiles caps a larger range.
        assert_eq!(world_region([160.0, 320.0], [20, 42], [30, 30])[0], (10 - 20) * 16);
    }

    #[test]
    fn the_town_table_has_every_town_site_once() {
        assert_eq!(TOWN_NPC_TYPES.len(), 32);
        assert!(town_npc(22) && town_npc(17) && !town_npc(1));
        let mut s = TOWN_NPC_TYPES.to_vec();
        s.sort();
        s.dedup();
        assert_eq!(s.len(), 32);
    }

    #[test]
    fn an_empty_slot_is_inactive_and_a_row_keeps_its_slot() {
        let r = npc_row(7, None, true);
        assert!(!r.active && r.index == 7 && r.real_life == -1);
        let mut snap = Snapshot::default();
        let mut e = EntitySnap::default();
        e.kind = SNAP_NPC;
        e.index = 3;
        e.type_ = 22;
        e.width = 18;
        e.height = 40;
        snap.entities.push(e);
        let rows = npc_rows(&snap, &crate::hover_facts::HoverState::default(), &|_| [0, 0]);
        assert_eq!(rows.len(), NPC_SLOTS);
        assert!(rows[3].active && rows[3].town_npc && rows[3].type_ == 22);
        assert!(!rows[2].active);
    }
}
