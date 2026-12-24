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

/// `NetMessage.SendData` in the translated code. The text is not kept yet: chat comes with the events (plan 75, 15b-7).
#[allow(clippy::too_many_arguments)]
pub fn send_data(g: &crate::game::Game, message: i32, to: i32, except: i32, _: Cut, number: i32, n2: f32, n3: f32, n4: f32, n5: i32, n6: i32, n7: i32) {
    g.sync.push(SyncEvent { message, to, except, number, numbers: [n2, n3, n4], more: [n5, n6, n7], text: None });
}
