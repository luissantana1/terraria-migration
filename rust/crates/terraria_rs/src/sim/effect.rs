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
pub const FX_WORLD: u8 = 4;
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

/// Version 51 (plan 70 8d3d, decision 56; decision 57): the effect kinds the snapshot's client-effect section carries (the
/// per-tick copy the client reads). Such a row always goes to the section (`sim::defer_client_fx`); it goes to the host's
/// effect queue (drained by `trs_sim_drain_effects`) only while the sim defers effects (SIM_EFFECTS=1). A kind is matched on
/// its number only. The coin-state reset (`PLAYER_FX_COIN_STATE`, 24) and the glow (`PLAYER_FX_SET_GLOW`, 25, plan 70 8d5e,
/// decision 69: the same section, no bump); later UI effects are added here.
pub const CLIENT_EFFECT_KINDS: &[u16] = &[crate::player::PLAYER_FX_COIN_STATE, crate::player::PLAYER_FX_SET_GLOW];

/// Version 51: the bytes of one [`Effect`] row on the wire (tick u32, source u8, entity i32, kind u16, ints 8 x i32, floats
/// 16 x f32; little-endian, no padding). The same 107 bytes as the struct.
pub const EFFECT_ROW_BYTES: usize = 107;

/// Version 51: encodes one effect row in the wire layout of [`EFFECT_ROW_BYTES`].
pub fn encode_effect(e: &Effect) -> [u8; EFFECT_ROW_BYTES] {
    let mut out = [0u8; EFFECT_ROW_BYTES];
    let (tick, source, entity, kind, ints, floats) = ({ e.tick }, { e.source }, { e.entity }, { e.kind }, { e.ints }, { e.floats });
    out[0..4].copy_from_slice(&tick.to_le_bytes());
    out[4] = source;
    out[5..9].copy_from_slice(&entity.to_le_bytes());
    out[9..11].copy_from_slice(&kind.to_le_bytes());
    for (k, v) in ints.iter().enumerate() {
        out[11 + 4 * k..15 + 4 * k].copy_from_slice(&v.to_le_bytes());
    }
    for (k, v) in floats.iter().enumerate() {
        out[43 + 4 * k..47 + 4 * k].copy_from_slice(&v.to_le_bytes());
    }
    out
}

/// Version 51: decodes one effect row (the first [`EFFECT_ROW_BYTES`] of `b`, which must hold them).
pub fn decode_effect(b: &[u8]) -> Effect {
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

/// The ordered queue of one tick's effects.
#[derive(Clone, Debug, Default)]
pub struct EffectQueue {
    effects: Vec<Effect>,
}

impl EffectQueue {
    pub fn push(&mut self, e: Effect) {
        self.effects.push(e);
    }

    pub fn len(&self) -> usize {
        self.effects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.effects.is_empty()
    }

    /// Move up to `out.len()` effects, oldest first, into `out`; returns how many.
    pub fn drain_into(&mut self, out: &mut [Effect]) -> usize {
        let n = out.len().min(self.effects.len());
        for (slot, e) in out.iter_mut().zip(self.effects.drain(..n)) {
            *slot = e;
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_effect_row_round_trips_in_107_bytes() {
        assert_eq!(std::mem::size_of::<Effect>(), EFFECT_ROW_BYTES);
        let e = Effect { tick: 9, source: FX_PLAYER, entity: -1, kind: 24, ints: [1, 2, -3, 4, 5, 6, 7, 8], floats: [0.5; 16], ..Effect::default() };
        assert_eq!(decode_effect(&encode_effect(&e)), e);
    }

    #[test]
    fn drain_keeps_order_and_leaves_the_rest() {
        let mut q = EffectQueue::default();
        for k in 0..5 {
            q.push(Effect { entity: k, ..Effect::default() });
        }
        let mut out = [Effect::default(); 3];
        assert_eq!(q.drain_into(&mut out), 3);
        assert_eq!(out.iter().map(|e| e.entity).collect::<Vec<_>>(), vec![0, 1, 2]);
        assert_eq!(q.len(), 2);
        let mut rest = [Effect::default(); 8];
        assert_eq!(q.drain_into(&mut rest), 2);
        assert_eq!({ rest[0].entity }, 3);
        assert!(q.is_empty());
    }
}
