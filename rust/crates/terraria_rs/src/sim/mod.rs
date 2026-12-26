//! What passes between the game and the client: each player's input for the tick ([`input`]), what is to be heard and seen once ([`effect`]), the
//! state to draw ([`snapshot`]) and the open or nearby containers ([`nearby`]).

pub mod effect;
pub mod input;
pub mod nearby;
pub mod snapshot;

/// Serialises the tests that read or write the global sim (its client-effect buffer is shared by the whole test binary).
#[cfg(test)]
pub static SIM_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
