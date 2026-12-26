//! Effects (step 1d): everything the simulation emits for presentation, in order.
//!
//! An effect carries the command a module's pump used to yield for it (its kind, ints and floats), so the host plays
//! it with the handler that answered the command before: the handlers move, they are not rewritten. Nothing reads an
//! answer, and the host plays effects after the update, on their own random stream (`SwapRandom("Effects")`;
//! decision of 2026-12-03, plan 63).

/// The module whose pump emitted the effect (which C# handler plays it).
pub const FX_PLAYER: u8 = 0;
pub const FX_NPC: u8 = 1;
pub const FX_PROJECTILE: u8 = 2;
pub const FX_ITEM: u8 = 3;
/// The projectile kill pump (its command kinds overlap the AI pumps').
pub const FX_PROJECTILE_KILL: u8 = 5;
/// The projectile scheduler pump (collision, sound and post-movement presentation).
pub const FX_PROJECTILE_SCHEDULER: u8 = 6;

/// One effect.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Effect {
    pub tick: u32,
    /// `FX_*`.
    pub source: u8,
    /// The emitting entity's slot (player, NPC, projectile or item index), -1 for none.
    pub entity: i32,
    /// The module's command kind (`*_CMD_PRESENTATION`, `*_CMD_SOUND`, a presentation CALL, ...).
    pub kind: u16,
    pub ints: [i32; 8],
    /// 16, the widest command that becomes an effect (a projectile command).
    pub floats: [f32; 16],
}

/// Version 51: the bytes of one [`Effect`] row on the wire (tick u32, source u8, entity i32, kind u16, ints 8 x i32, floats
/// 16 x f32; little-endian, no padding). The same 107 bytes as the struct.
pub(crate) const EFFECT_ROW_BYTES: usize = 107;

/// Version 51: decodes one effect row (the first [`EFFECT_ROW_BYTES`] of `b`, which must hold them).
pub(crate) fn decode_effect(b: &[u8]) -> Effect {
    let i32_at = |at: usize| i32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let mut ints = [0i32; 8];
    for (k, v) in ints.iter_mut().enumerate() {
        *v = i32_at(11 + 4 * k);
    }
    let mut floats = [0f32; 16];
    for (k, v) in floats.iter_mut().enumerate() {
        *v = f32::from_bits(i32_at(43 + 4 * k) as u32);
    }
    Effect {
        tick: u32::from_le_bytes(b[0..4].try_into().unwrap()),
        source: b[4],
        entity: i32_at(5),
        kind: u16::from_le_bytes(b[9..11].try_into().unwrap()),
        ints,
        floats,
    }
}
