//! What other players would have to be told (plan 75, rule 4). Where vanilla's server calls `NetMessage.SendData`, the game notes the call and goes
//! on; nothing is packed or sent here. In single player the list is dropped after every tick. Step 13 delivers it, in its own protocol.

use std::cell::RefCell;
use trs_worldgen::rt::Cut;

/// One call of `NetMessage.SendData`, with vanilla's message number. The numbers name things (a slot, a tile, a value); whoever delivers the event
/// reads the thing itself from the state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SyncEvent {
    pub message: i32,
    /// The only player to tell, or -1: everybody.
    pub to: i32,
    /// The player who knows already, or -1.
    pub except: i32,
    pub number: i32,
    pub numbers: [f32; 3],
    pub more: [i32; 3],
    /// Chat and other texts.
    pub text: Option<String>,
}

#[derive(Default)]
pub struct SyncEvents(RefCell<Vec<SyncEvent>>);

impl SyncEvents {
    pub fn push(&self, e: SyncEvent) {
        self.0.borrow_mut().push(e);
    }
    /// The events since the last call, in their order.
    pub fn take(&self) -> Vec<SyncEvent> {
        self.0.take()
    }
}

/// `NetMessage.SendData` in the translated code. The text is not kept yet: chat comes with the events (plan 75, 15b-7). What vanilla's server changes in
/// the thing it sends is changed here; what it notes for each player who listens (`playerNetSyncState`) is for whoever delivers the event.
#[allow(clippy::too_many_arguments)]
pub fn send_data(g: &crate::game::Game, message: i32, to: i32, except: i32, _: Cut, number: i32, n2: f32, n3: f32, n4: f32, n5: i32, n6: i32, n7: i32) {
    if g.main.net_mode.get() == 0 {
        return;
    }
    let mut message = message;
    let slot = number as usize;
    match message {
        21 => {
            let i = g.main.item.get().at(slot).get();
            if i.instanced.get() {
                return;
            }
            if crate::state::world_item::get_is_air(g, &i) {
                message = 151;
            }
        }
        28 if g.main.npc.get().at(slot).get().spawn_needs_syncing.get() => send_data(g, 23, -1, -1, Cut, number, 0.0, 0.0, 0.0, 0, 0, 0),
        _ => {}
    }
    match message {
        151 => g.main.item.get().at(slot).get().player_index_the_item_is_reserved_for.set(255),
        23 if to == -1 => {
            let n = g.main.npc.get().at(slot).get();
            if n.boss.get() || n.net_always.get() || n.town_npc.get() || !n.active.get() || n.life.get() <= 0 || n.spawn_needs_syncing.get() {
                n.spawn_needs_syncing.set(false);
                n.net_stream.set(0);
                n.net_update.set(false);
                n.net_update_pending_spam_cooldown.set(false);
                n.net_update_pending_full_spam_cooldown.set(false);
                let s = n.player_net_sync_state.get();
                s.clear_range(0, s.len());
            }
        }
        27 if to == -1 => {
            let p = g.main.projectile.get().at(slot).get();
            if p.type_.get() == 12 || g.main.proj_pet.get().at(p.type_.get() as usize).get() || p.ai_style.get() == 11 || p.net_important.get() {
                let s = p.net_sync_skipped_for_player.get();
                s.clear_range(0, s.len());
            }
        }
        _ => {}
    }
    g.sync.push(SyncEvent { message, to, except, number, numbers: [n2, n3, n4], more: [n5, n6, n7], text: None });
}

/// Vanilla's number for a message of a net module.
pub const MODULE: i32 = 82;

/// `NetLiquidModule` tells everybody which liquids changed: they stand by section in the state (`net_liquid_module.changes_by_chunk_coords`).
pub fn liquids(g: &crate::game::Game) {
    g.sync.push(SyncEvent { message: MODULE, to: -1, except: -1, ..Default::default() });
}

/// `Netplay.Clients[to].TileSections[x, y] = false`: that player needs the section again (message 10 asks for it).
pub fn forget_section(g: &crate::game::Game, to: i32, x: i32, y: i32) {
    g.sync.push(SyncEvent { message: 10, to, except: -1, number: x, numbers: [y as f32, 0.0, 0.0], ..Default::default() });
}
