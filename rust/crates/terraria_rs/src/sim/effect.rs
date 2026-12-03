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
