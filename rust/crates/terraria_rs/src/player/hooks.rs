//! Player per-type behaviour hooks (platform step 0b, PLATFORM_ARCHITECTURE §10 rule 3). Mount hooks are in
//! `player::mount`; the registry type is `crate::hooks`.
//!
//! | table | keyed by | dispatch point | replaces | when the hook is done |
//! |-------|----------|----------------|----------|-----------------------|
//! | [`BUFF_HOOKS`] | `buffType[j]` | `UpdateBuffs` (entry 400), each slot after `buffTime[j]--` | the type's `else if` branch of the chain | next slot (`j++`) |
//! | [`EQUIP_HOOKS`] | `currentItem.type` | `ApplyEquipFunctional` (entry 512), before the first statement | the whole method for that item | DONE |
//! | [`SHOOT_HOOKS`] | `sItem.type` | `ItemCheck_Shoot` (entry 272), before the first statement | the whole method for that item | DONE |
//! | [`USE_HOOKS`] | `sItem.type` | `ItemCheck` (entry 209), the use effects (`ItemTimeIsZero && itemAnimation > 0`: hair dye, heal, buff, the per-type uses) | that block | vanilla's tail (`lastVisualizedSelectedItem`, wand, consumption) |
//! | [`ARMOR_PIECE_HOOKS`] | `armorPiece.type` | `GrantArmorBenefits` (entry 496), after the info / mechanical refresh and the unconditional defense, `lifeRegen` and shield lines | the type's statements (flower boots, the switch, the `if` groups) | DONE |
//! | [`ARMOR_SET_HOOKS`] | head, body, legs types | `UpdateArmorSets` (entry 544), before vanilla's `GetCompleteSet` | the complete set's effect | the `Always_*` methods (vanilla's next part) |
//!
//! Every hook is a resumable step function, the same shape as a ported segment ([`PlayerStepHook`]). The dispatch point
//! first calls it with `state.phase == `[`HOOK_PHASE`] and no host answer. The hook either yields a command with
//! [`hook_yield`] (it is called again with the host's answer at the phase it chose, inside
//! [`HOOK_PHASE`]`..=`[`HOOK_PHASE_END`]) or ends with [`hook_done`]. It owns `scratch`, `scratch_f` and `extra` while
//! it runs, and every `locals` slot but [`HOOK_KEY`] (the type or set it runs for) and, in `UpdateBuffs`,
//! `locals[0]` (the slot `j`, [`super::buffs::buff_j`]) and the cross-segment slots 1..=3. In `ItemCheck` the dispatch point keeps its own
//! frame safe ([`save_frame`]), so there the hook owns `scratch`, `scratch_f` and `extra`, but not `locals[0..12]` /
//! `locals_f[0..8]`. It reads the entry's arguments as vanilla's code does
//! (`ArgReader::args`), and its mod data in the record's `ext` slot.

use super::*;
use crate::hooks::{HookList, TypeHooks};

/// A per-type hook: one step of a resumable function (see the module docs).
pub type PlayerStepHook = fn(&mut PlayerState, Option<&PlayerHostResult>, &PlayerContext, &mut UnifiedRandom) -> Result<PlayerCommand, i32>;

/// The phase a hook starts at; it may resume at any phase up to [`HOOK_PHASE_END`]. No vanilla segment uses these.
pub const HOOK_PHASE: u16 = 9000;
pub const HOOK_PHASE_END: u16 = 9999;
/// `state.locals` slot holding the key the running hook was found by (its type; the set's index for armor sets), so
/// it is found again on resume even when the hook changes the type. No vanilla segment of these entries uses it.
pub const HOOK_KEY: usize = 31;
/// A command kind never sent to the host: "the hook is done, carry on after it" ([`hook_done`]).
pub const HOOK_DONE: u16 = 0xFFFB;

/// End the hook: the dispatch point goes on after the case it replaced (see the module table).
pub fn hook_done() -> PlayerCommand {
    PlayerCommand::new(HOOK_DONE)
}

/// Yield `c` and resume the hook at `HOOK_PHASE + step` (`step` < 1000).
pub fn hook_yield(state: &mut PlayerState, step: u16, c: PlayerCommand) -> Result<PlayerCommand, i32> {
    if step > HOOK_PHASE_END - HOOK_PHASE {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    yield_at(state, HOOK_PHASE + step, c)
}

/// Whether `phase` is a hook's.
pub fn in_hook(phase: u16) -> bool {
    (HOOK_PHASE..=HOOK_PHASE_END).contains(&phase)
}

/// Enter `hook` registered under `key`: the first step at [`HOOK_PHASE`].
pub fn start(key: i32, hook: PlayerStepHook, state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<Option<PlayerCommand>, i32> {
    state.locals[HOOK_KEY] = key;
    state.phase = HOOK_PHASE;
    step(hook, state, None, ctx, rng)
}

/// The key of the running hook.
pub fn key(state: &PlayerState) -> i32 {
    state.locals[HOOK_KEY]
}

/// Run one step of `hook`: `Some(command)` to send to the host, `None` when it is done.
pub fn step(hook: PlayerStepHook, state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<Option<PlayerCommand>, i32> {
    let c = hook(state, host, ctx, rng)?;
    if c.kind == HOOK_DONE {
        return Ok(None);
    }
    if !in_hook(state.phase) {
        // A hook must resume inside its own phases (hook_yield).
        return Err(PLAYER_ERR_BAD_STATE);
    }
    Ok(Some(c))
}

/// Buff hooks, by buff type.
pub static BUFF_HOOKS: TypeHooks<PlayerStepHook> = TypeHooks::new();
/// Accessory / equipment hooks (`ApplyEquipFunctional`), by item type.
pub static EQUIP_HOOKS: TypeHooks<PlayerStepHook> = TypeHooks::new();
/// Shoot hooks (`ItemCheck_Shoot`), by item type.
pub static SHOOT_HOOKS: TypeHooks<PlayerStepHook> = TypeHooks::new();

/// A registered armor set: complete when the effective head, body and legs are these types (0: that part is not
/// needed). Registered sets are tried before vanilla's, in registration order.
#[derive(Clone, Copy)]
pub struct ArmorSetHook {
    pub head: i32,
    pub body: i32,
    pub legs: i32,
    pub effect: PlayerStepHook,
}

impl ArmorSetHook {
    /// Whether the set is complete on these armor types (at least one part is needed).
    pub fn complete(&self, head: i32, body: i32, legs: i32) -> bool {
        let parts = [(self.head, head), (self.body, body), (self.legs, legs)];
        parts.iter().any(|(want, _)| *want != 0) && parts.iter().all(|(want, have)| *want == 0 || want == have)
    }
}

/// Item use hooks (`ItemCheck`'s use effects), by item type.
pub static USE_HOOKS: TypeHooks<PlayerStepHook> = TypeHooks::new();
/// Armor piece hooks (`GrantArmorBenefits`, once per equipped piece), by item type.
pub static ARMOR_PIECE_HOOKS: TypeHooks<PlayerStepHook> = TypeHooks::new();

/// Register (or replace) the `ItemCheck` use hook of item type `t`.
pub fn register_use_hook(t: i32, hook: PlayerStepHook) -> Option<PlayerStepHook> {
    USE_HOOKS.register(t, hook)
}

/// Register (or replace) the `GrantArmorBenefits` hook of armor item type `t`.
pub fn register_armor_piece_hook(t: i32, hook: PlayerStepHook) -> Option<PlayerStepHook> {
    ARMOR_PIECE_HOOKS.register(t, hook)
}

/// Keep the dispatch point's working slots across a hook: `scratch` to `locals[0..8]`, `extra[0..4]` to
/// `locals[8..12]`, `scratch_f` to `locals_f[0..8]` (for entries that keep their state in those slots).
pub fn save_frame(state: &mut PlayerState) {
    let (sc, sf, ex) = (state.scratch, state.scratch_f, state.extra);
    let (mut l, mut lf) = (state.locals, state.locals_f);
    l[0..8].copy_from_slice(&sc);
    l[8..12].copy_from_slice(&ex[0..4]);
    lf[0..8].copy_from_slice(&sf);
    state.locals = l;
    state.locals_f = lf;
}

/// Undo [`save_frame`] (the hook's `scratch`, `scratch_f` and `extra` are dropped).
pub fn restore_frame(state: &mut PlayerState) {
    let (l, lf) = (state.locals, state.locals_f);
    let mut sc = [0; 8];
    sc.copy_from_slice(&l[0..8]);
    let mut ex = [0; 16];
    ex[0..4].copy_from_slice(&l[8..12]);
    let mut sf = [0.0; 8];
    sf.copy_from_slice(&lf[0..8]);
    state.scratch = sc;
    state.extra = ex;
    state.scratch_f = sf;
}

/// Armor set hooks (`UpdateArmorSets`).
pub static ARMOR_SET_HOOKS: HookList<ArmorSetHook> = HookList::new();

/// Register (or replace) the hook of buff type `t`; returns the one it replaced.
pub fn register_buff_hook(t: i32, hook: PlayerStepHook) -> Option<PlayerStepHook> {
    BUFF_HOOKS.register(t, hook)
}

/// Register (or replace) the `ApplyEquipFunctional` hook of item type `t`.
pub fn register_equip_hook(t: i32, hook: PlayerStepHook) -> Option<PlayerStepHook> {
    EQUIP_HOOKS.register(t, hook)
}

/// Register (or replace) the `ItemCheck_Shoot` hook of item type `t`.
pub fn register_shoot_hook(t: i32, hook: PlayerStepHook) -> Option<PlayerStepHook> {
    SHOOT_HOOKS.register(t, hook)
}

/// Register an armor set (tried before vanilla's sets and the ones registered after it).
pub fn register_armor_set(set: ArmorSetHook) {
    ARMOR_SET_HOOKS.push(set);
}

/// The index of the first registered set complete on these types, if any.
pub fn complete_armor_set(head: i32, body: i32, legs: i32) -> Option<(usize, ArmorSetHook)> {
    ARMOR_SET_HOOKS.snapshot().into_iter().enumerate().find(|(_, s)| s.complete(head, body, legs))
}

/// The registered set at `index` (the one `UpdateArmorSets` is running).
pub fn armor_set_at(index: usize) -> Option<ArmorSetHook> {
    ARMOR_SET_HOOKS.snapshot().get(index).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noop(_: &mut PlayerState, _: Option<&PlayerHostResult>, _: &PlayerContext, _: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
        Ok(hook_done())
    }

    #[test]
    fn armor_set_needs_its_parts() {
        let s = ArmorSetHook { head: 10, body: 0, legs: 12, effect: noop };
        assert!(s.complete(10, 99, 12));
        assert!(!s.complete(10, 99, 13));
        assert!(!s.complete(0, 0, 12));
        let none = ArmorSetHook { head: 0, body: 0, legs: 0, effect: noop };
        assert!(!none.complete(0, 0, 0));
    }

    use crate::player::tests::{item_table, tables_empty};
    use std::cell::Cell;

    /// The test hooks: step 0 sets `ext` to the key and yields CALL 7777; step 1 adds the host's answer and is done.
    fn tagging(state: &mut PlayerState, host: Option<&PlayerHostResult>, _: &PlayerContext, _: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
        match (state.phase, host) {
            (HOOK_PHASE, None) => {
                state.record.ext = key(state) as u32;
                hook_yield(state, 1, call(7777))
            }
            (p, Some(h)) if p == HOOK_PHASE + 1 => {
                state.record.ext += h.int_value as u32;
                Ok(hook_done())
            }
            _ => Err(PLAYER_ERR_BAD_STATE),
        }
    }

    type Chain = fn(&mut PlayerState, Option<&PlayerHostResult>, &PlayerContext, &mut UnifiedRandom) -> Result<PlayerCommand, i32>;

    /// Run `chain` from `state` until DONE, answering each command with int_value 5; returns the commands.
    fn drive(chain: Chain, state: &mut PlayerState, rows: Vec<PlayerItemRow>) -> Vec<PlayerCommand> {
        let (ps, ns, js) = tables_empty();
        let cells: Vec<Cell<PlayerItemRow>> = rows.into_iter().map(Cell::new).collect();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        let mut rng = UnifiedRandom::new(1);
        let mut out = Vec::new();
        let mut host = None;
        for _ in 0..64 {
            let c = chain(state, host.as_ref(), &ctx, &mut rng).expect("step");
            out.push(c);
            if c.kind == PLAYER_CMD_DONE {
                return out;
            }
            host = Some(PlayerHostResult { int_value: 5, ..PlayerHostResult::default() });
        }
        panic!("the entry did not end");
    }

    fn calls(out: &[PlayerCommand]) -> Vec<i32> {
        out.iter().filter(|c| c.kind == PLAYER_CMD_CALL).map(|c| { c.ints }[0]).collect()
    }

    fn rows_with(row: usize, t: i32) -> Vec<PlayerItemRow> {
        let mut rows = item_table();
        rows[row].record.type_ = t;
        rows[row].present = 1;
        rows[row].sets = 0;
        rows
    }

    #[test]
    fn buff_hook_replaces_the_branch_then_the_loop_goes_on() {
        crate::player::buffs::tests::install_test_table();
        register_buff_hook(377, tagging);
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, ..PlayerState::default() };
        state.args = OutWriter::done().build().unwrap();
        state.args.kind = PLAYER_ENTRY_UPDATE_BUFFS as u16;
        super::super::buffs::set_buff_type(&mut state.record, 0, 377).unwrap();
        super::super::buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let out = drive(super::super::buffs_chain, &mut state, item_table());
        assert_eq!(calls(&out).first(), Some(&7777));
        assert_eq!({ state.record.ext }, 377 + 5);
        assert_eq!(super::super::buffs::buff_time_checked(&state.record, 0).unwrap(), 4);
        // The loop went on past slot 0 to its end.
        assert_eq!({ state.locals }[0], PLAYER_BUFF_SLOTS as i32);
    }

    #[test]
    fn equip_hook_replaces_the_method() {
        register_equip_hook(6001, tagging);
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, ..PlayerState::default() };
        state.args = OutWriter::done().int(3).item(10).build().unwrap();
        state.args.kind = PLAYER_ENTRY_APPLY_EQUIP_FUNCTIONAL as u16;
        let out = drive(super::super::equip_chain, &mut state, rows_with(10, 6001));
        assert_eq!(calls(&out), vec![7777]);
        assert_eq!(out.len(), 2);
        assert_eq!({ state.record.ext }, 6001 + 5);
    }

    #[test]
    fn shoot_hook_replaces_the_method() {
        register_shoot_hook(6002, tagging);
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, ..PlayerState::default() };
        state.args = OutWriter::done().int(0).item(11).int(9).bool(true).build().unwrap();
        state.args.kind = PLAYER_ENTRY_SHOOT as u16;
        let out = drive(super::super::shoot_chain, &mut state, rows_with(11, 6002));
        assert_eq!(calls(&out), vec![7777]);
        assert_eq!(out.len(), 2);
        assert_eq!({ state.record.ext }, 6002 + 5);
    }

    #[test]
    fn armor_set_hook_replaces_the_set_effect_then_the_always_part_runs() {
        register_armor_set(ArmorSetHook { head: 6003, body: 6004, legs: 0, effect: tagging });
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, ..PlayerState::default() };
        state.args = OutWriter::done().int(0).build().unwrap();
        state.args.kind = PLAYER_ENTRY_UPDATE_ARMOR_SETS as u16;
        let mut rows = rows_with(PLAYER_ITEM_ROW_ARMOR as usize, 6003);
        rows[PLAYER_ITEM_ROW_ARMOR as usize + 1].record.type_ = 6004;
        rows[PLAYER_ITEM_ROW_ARMOR as usize + 1].present = 1;
        let out = drive(super::super::u34_sets::advance, &mut state, rows);
        // The hook's CALL, then vanilla's ApplyArmorSoundAndDustChanges (CALL 560), then DONE.
        assert_eq!(calls(&out), vec![7777, PLAYER_CALL_APPLY_ARMOR_SOUND_AND_DUST]);
        assert_eq!({ state.record.ext } as i32, key(&state) + 5);
    }

    /// Run an entry through the pump to DONE, answering with int_value 5; returns (status, the CALL ids, the state).
    fn pump(entry: i32, args: PlayerCommand, record: PlayerRecord, items: &mut [PlayerItemRow]) -> (i32, Vec<i32>, Box<PlayerState>) {
        use crate::player::tests::{resume_items, run_item_entry};
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let (mut status, mut state, mut c) = run_item_entry(entry, args, record, PlayerFacts::default(), input, items);
        let mut ids = Vec::new();
        for _ in 0..100 {
            if status != 0 || c.kind == PLAYER_CMD_DONE {
                return (status, ids, state);
            }
            if c.kind == PLAYER_CMD_CALL {
                ids.push({ c.ints }[0]);
            }
            let (s, next, cmd) = resume_items(&state, PlayerHostResult { int_value: 5, ..PlayerHostResult::default() }, items);
            (status, state, c) = (s, next, cmd);
        }
        panic!("the entry did not end");
    }

    #[test]
    fn use_hook_replaces_the_use_effects_and_the_tail_runs() {
        register_use_hook(6005, tagging);
        let mut items = item_table();
        items[0].record.type_ = 6005;
        items[0].record.use_style = 1;
        items[0].record.use_time = 20;
        items[0].record.heal_life = 50;
        items[0].sets = 0;
        let record = PlayerRecord { who_am_i: 0, item_animation: 3, item_animation_max: 10, is_allowed_to_hold_items: 1, ..PlayerRecord::default() };
        let (status, ids, state) = pump(PLAYER_ENTRY_ITEM_CHECK, PlayerCommand::default(), record, &mut items);
        assert_eq!(status, 0);
        assert!(ids.contains(&7777));
        // Vanilla's heal (ApplyLifeAndOrMana) did not run; the tail did (the held item light comes after it).
        assert!(!ids.contains(&(PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_APPLY_LIFE_AND_OR_MANA)));
        assert!(ids.contains(&PLAYER_CALL_EMIT_HELD_ITEM_LIGHT));
        assert_eq!({ state.record.ext }, 6005 + 5);
    }

    #[test]
    fn armor_piece_hook_replaces_the_type_statements_after_the_defense_lines() {
        register_armor_piece_hook(6006, tagging);
        let mut items = item_table();
        items[0].record.type_ = 6006;
        items[0].record.defense = 3;
        items[0].sets = 0;
        let mut args = PlayerCommand::default();
        args.ints[0] = 0;
        let (status, ids, state) = pump(PLAYER_ENTRY_GRANT_ARMOR_BENEFITS, args, PlayerRecord::default(), &mut items);
        assert_eq!((status, ids), (0, vec![7777]));
        assert_eq!(({ state.record.stat_defense }, { state.record.ext }), (3, 6006 + 5));
    }

    #[test]
    fn hook_yield_stays_in_range() {
        let mut s = PlayerState::default();
        assert!(hook_yield(&mut s, 999, done()).is_ok());
        assert_eq!({ s.phase }, HOOK_PHASE_END);
        assert!(hook_yield(&mut s, 1000, done()).is_err());
    }
}
