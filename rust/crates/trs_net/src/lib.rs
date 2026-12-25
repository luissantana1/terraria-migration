//! Connections between a server and its players (plan 76, step 13): whole messages, in order, nothing of what they mean. The game cannot tell the
//! kinds apart: [`memory`] joins two games in one program (tests, with delay and cuts made on purpose), TCP comes with 13-4.

use std::sync::Arc;

pub mod memory;

/// One message, its length in front. Everybody it goes to shares the bytes.
pub type Message = Arc<[u8]>;

/// One end of a connection.
pub trait Connection {
    fn send(&mut self, message: &Message);
    /// The next message that has arrived.
    fn receive(&mut self) -> Option<Message>;
    /// Whether something can still arrive: what was sent before an orderly end is received first.
    fn is_open(&self) -> bool;
    /// An orderly end: what was sent still arrives at the other end.
    fn close(&mut self);
    /// Whether the other end is a program on this computer.
    fn is_local(&self) -> bool;
}
