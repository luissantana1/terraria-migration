//! Connections between a server and its players (plan 76, step 13): whole messages, in order, nothing of what they mean. The game cannot tell the
//! kinds apart: [`memory`] joins two games in one program (tests, with delay and cuts made on purpose), [`tcp`] two computers.

use std::sync::Arc;

pub mod hello;
pub mod memory;
mod sha;
pub mod tcp;

/// One message, its length in front. Everybody it goes to shares the bytes.
pub type Message = Arc<[u8]>;

/// One end of a connection.
pub trait Connection {
    fn send(&mut self, message: &Message);
    /// All of a tick at once, so that it goes in as few pieces as it can.
    fn send_all(&mut self, messages: &[Message]) {
        messages.iter().for_each(|m| self.send(m));
    }
    /// Bytes that went out on the line and came in, squeezed as they are.
    fn on_line(&self) -> (u64, u64) {
        (0, 0)
    }
    /// The next message that has arrived.
    fn receive(&mut self) -> Option<Message>;
    /// Whether something can still arrive: what was sent before an orderly end is received first.
    fn is_open(&self) -> bool;
    /// An orderly end: what was sent still arrives at the other end.
    fn close(&mut self);
    /// Whether the other end is a program on this computer.
    fn is_local(&self) -> bool;
    /// Whether the connection has checked the password and watches by itself that the other end is alive; else the game does both, as in vanilla.
    fn is_guarded(&self) -> bool {
        false
    }
    /// Where the other end is; `None` within one program.
    fn address(&self) -> Option<std::net::SocketAddr> {
        None
    }
    /// Why it has ended, for the log.
    fn why(&self) -> Option<String> {
        None
    }
}
