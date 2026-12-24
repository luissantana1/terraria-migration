//! The running game in Rust (plans/75-step-15b-no-csharp-left.md): the whole state, the tick that will run on it, and the check against the state
//! the C# host writes (csharp/common/PortDiag/StateDump.cs, tools/state-dump.sh).

pub mod files;
pub mod game;
pub mod given;
pub mod state;
pub mod sync;
pub mod tick;
