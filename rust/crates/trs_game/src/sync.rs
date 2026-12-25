//! The lines of the chat, and the listeners of vanilla's events around the parts of the world. What goes to other computers is net.rs.

use std::cell::RefCell;
use trs_worldgen::rt::Str;
use trs_worldgen::vals::Color;

/// A line of the chat for the player at this computer.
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

/// Vanilla's number for a message of a net module.
pub const MODULE: i32 = 82;

/// `RemoteClient.NetSectionActivated`: its two listeners.
pub fn net_section_activated(g: &crate::game::Game, to: i32, section: trs_worldgen::vals::Point) {
    crate::state::world_item::sync_items_in_section(g, to, section);
    crate::state::leashed_entity::sync_entities_in_section(g, to, section);
}

/// `ChatHelper`: a server tells the others; alone, the player of this game is everybody.
fn say(g: &crate::game::Game, text: Str, c: Color, to: i32, except: i32, from: i32) {
    let text = text.0.as_deref().map(str::to_string);
    g.sync.push(SyncEvent { message: MODULE, to, except, number: 1, numbers: [c.r() as f32, c.g() as f32, c.b() as f32], more: [from, 0, 0], text });
}
pub fn broadcast_chat_message(g: &crate::game::Game, text: Str, c: Color, except: i32) {
    broadcast_chat_message_as(g, 255, text, c, except);
}
pub fn broadcast_chat_message_as(g: &crate::game::Game, from: u8, text: Str, c: Color, except: i32) {
    match g.main.net_mode.get() {
        2 => {
            if from < 255 {
                let name = g.main.player.get().at(from as usize).get().name.get();
                g.net.said.borrow_mut().push(format!("<{}> {}", name.0.as_deref().unwrap_or(""), text.0.as_deref().unwrap_or("")));
            }
            crate::net::send_line(g, &text, c, from, -1, except)
        }
        0 => say(g, text, c, -1, except, from as i32),
        _ => {}
    }
}
pub fn send_chat_message_to_client(g: &crate::game::Game, text: Str, c: Color, to: i32) {
    send_chat_message_to_client_as(g, 255, text, c, to);
}
pub fn send_chat_message_to_client_as(g: &crate::game::Game, from: u8, text: Str, c: Color, to: i32) {
    if g.main.net_mode.get() == 2 {
        crate::net::send_line(g, &text, c, from, to, -1);
    } else if to == g.main.my_player.get() {
        display_message(g, text, c, from);
    }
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
