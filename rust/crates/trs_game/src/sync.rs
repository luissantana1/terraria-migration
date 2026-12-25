//! What other players would have to be told (plan 75, rule 4). Where vanilla's server calls `NetMessage.SendData`, the game notes the call and goes
//! on; nothing is packed or sent here. In single player the list is dropped after every tick. Step 13 delivers it, in its own protocol.

use std::cell::RefCell;
use trs_worldgen::rt::Str;
use trs_worldgen::vals::Color;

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

/// `NetMessage.SendData` in the translated code. What vanilla's server changes in
/// the thing it sends is changed here; what it notes for each player who listens (`playerNetSyncState`) is for whoever delivers the event.
#[allow(clippy::too_many_arguments)]
pub fn send_data(g: &crate::game::Game, message: i32, to: i32, except: i32, text: Str, number: i32, n2: f32, n3: f32, n4: f32, n5: i32, n6: i32, n7: i32) {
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
        28 if g.main.npc.get().at(slot).get().spawn_needs_syncing.get() => send_data(g, 23, -1, -1, Str::default(), number, 0.0, 0.0, 0.0, 0, 0, 0),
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
        // Who is thrown out leaves as soon as he has been told why.
        2 if g.main.net_mode.get() == 2 => g.netplay.clients.get().at(if to >= 0 { to as usize } else { 256 }).get().pending_termination.set(true),
        // The player's program says when it has seen the teleport.
        65 if g.main.net_mode.get() == 2 && number == 0 && n2 != except as f32 => {
            let waits = g.main.player.get().at(n2 as usize).get();
            waits.unacknowledged_teleports.set(waits.unacknowledged_teleports.get() + 1);
        }
        _ => {}
    }
    g.sync.push(SyncEvent { message, to, except, number, numbers: [n2, n3, n4], more: [n5, n6, n7], text: text.0.as_deref().map(str::to_string) });
}

/// Vanilla's number for a message of a net module.
pub const MODULE: i32 = 82;

/// `NetLiquidModule` tells everybody which liquids changed: they stand by section in the state (`net_liquid_module.changes_by_chunk_coords`).
pub fn liquids(g: &crate::game::Game) {
    g.sync.push(SyncEvent { message: MODULE, to: -1, except: -1, ..Default::default() });
}

/// `NetMessage.SendSection`: a player gets a part of the world he does not have, with its NPCs and what is in its chests.
pub fn send_section(g: &crate::game::Game, to: i32, x: i32, y: i32) {
    let m = &g.main;
    if m.net_mode.get() != 2 || x < 0 || y < 0 || x >= m.max_sections_x.get() || y >= m.max_sections_y.get() {
        return;
    }
    let sections = g.netplay.clients.get().at(to as usize).get().tile_sections.get();
    if sections.at(x, y).get() {
        return;
    }
    sections.at(x, y).set(true);
    let tell = |message, number, n2: i32, n3: f32, n4: f32| send_data(g, message, to, -1, Str::default(), number, n2 as f32, n3, n4, 0, 0, 0);
    tell(10, x * 200, y * 150, 200.0, 150.0);
    let npcs = m.npc.get();
    for i in 0..200 {
        let n = npcs.at(i).get();
        let at = n.position.get();
        if n.active.get() && n.town_npc.get() && ((at.x / 16.0) as i32 / 200, (at.y / 16.0) as i32 / 150) == (x, y) {
            tell(23, i as i32, 0, 0.0, 0.0);
        }
    }
    let chests = m.chest.get();
    for i in 0..chests.len() as usize {
        let c = chests.at(i).get();
        if !c.is_null() && (c.x.get() / 200, c.y.get() / 150) == (x, y) {
            tell(155, i as i32, c.max_items.get(), 0.0, 0.0);
            (0..c.max_items.get()).for_each(|slot| tell(32, i as i32, slot, 0.0, 0.0));
        }
    }
}

/// `NetMessage.BootPlayer`.
pub fn boot_player(g: &crate::game::Game, player: i32, why: Str) {
    send_data(g, 2, player, -1, why, 0, 0.0, 0.0, 0.0, 0, 0, 0);
}

/// `RemoteClient.NetSectionActivated`: its two listeners.
pub fn net_section_activated(g: &crate::game::Game, to: i32, section: trs_worldgen::vals::Point) {
    crate::state::world_item::sync_items_in_section(g, to, section);
    crate::state::leashed_entity::sync_entities_in_section(g, to, section);
}

/// Chat lines: what `ChatHelper` sends. In single player everybody is the player of this game, so the lines are kept there too.
fn say(g: &crate::game::Game, text: Str, c: Color, to: i32, except: i32, from: i32) {
    let text = text.0.as_deref().map(str::to_string);
    g.sync.push(SyncEvent { message: MODULE, to, except, number: 1, numbers: [c.r() as f32, c.g() as f32, c.b() as f32], more: [from, 0, 0], text });
}
pub fn broadcast_chat_message(g: &crate::game::Game, text: Str, c: Color, except: i32) {
    say(g, text, c, -1, except, 255);
}
pub fn send_chat_message_to_client(g: &crate::game::Game, text: Str, c: Color, to: i32) {
    say(g, text, c, to, -1, 255);
}
pub fn display_message(g: &crate::game::Game, text: Str, c: Color, from: u8) {
    say(g, text, c, g.main.my_player.get(), -1, from as i32);
}
/// `Main.NewText`.
pub fn new_text(g: &crate::game::Game, text: Str, r: u8, green: u8, b: u8) {
    display_message(g, text, Color::new_i32_i32_i32(r as i32, green as i32, b as i32), 255);
}
/// `Main.NewText(text, color)`.
pub fn new_text_in(g: &crate::game::Game, text: Str, c: Color) {
    display_message(g, text, c, 255);
}
/// `ActiveSections.SectionActivated`: its one listener, `LeashedEntity`.
pub fn section_activated(g: &crate::game::Game, section: trs_worldgen::vals::Point) {
    use crate::state::{leashed_entity, leashed_entity_section_entity_list};
    leashed_entity_section_entity_list::activate(g, &leashed_entity::get_section(g, section));
}
