//! `Chest.BestiaryGirl_IsFairyTorchAvailable()` and `Chest.DidDiscoverBestiaryEntry(npcId)` (plans/59 ABI 41, step 3;
//! pristine Chest.cs 3547-3567). The first is logic over the bestiary's unlock states; the second reads the managed
//! bestiary registry (`Main.BestiaryDB.FindEntryByNPCID(id).UIInfoProvider.GetEntryUICollectionInfo().UnlockState`).
//! That lookup is the `BestiaryEnv` input, and its comparison with `NotKnownAtAll` is native here.

/// `BestiaryEntryUnlockState` (GameContent/Bestiary/BestiaryEntryUnlockState.cs), in the enum's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BestiaryUnlockState {
    NotKnownAtAll = 0,
    CanShowPortraitOnly = 1,
    CanShowStats = 2,
    CanShowDropsWithoutDropRates = 3,
    CanShowDropsWithDropRates = 4,
}

/// A failure of a bestiary read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BestiaryError {
    /// `FindEntryByNPCID` found no entry for the id (pristine: a NullReferenceException).
    NoEntry(i32),
}

/// The managed bestiary, as the item module reads it.
pub trait BestiaryEnv {
    /// The unlock state of the entry for `npc_id` (`Main.BestiaryDB`'s entry UI info, managed).
    fn unlock_state(&self, npc_id: i32) -> Result<BestiaryUnlockState, BestiaryError>;
}

/// `Chest.DidDiscoverBestiaryEntry(npcId)`: the entry is known past "not known at all".
pub fn did_discover_bestiary_entry<E: BestiaryEnv + ?Sized>(env: &E, npc_id: i32) -> Result<bool, BestiaryError> {
    Ok(env.unlock_state(npc_id)? > BestiaryUnlockState::NotKnownAtAll)
}

/// `Chest.BestiaryGirl_IsFairyTorchAvailable()`: the three entries 585, 584 and 583 are all discovered. They are read in
/// that order, and the first one not discovered ends the check (later entries are not read).
pub fn bestiary_girl_is_fairy_torch_available<E: BestiaryEnv + ?Sized>(env: &E) -> Result<bool, BestiaryError> {
    for npc_id in [585, 584, 583] {
        if !did_discover_bestiary_entry(env, npc_id)? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Entries by id; ids not in the list have no entry. Records the ids read, in order.
    struct Book {
        states: Vec<(i32, BestiaryUnlockState)>,
        reads: RefCell<Vec<i32>>,
    }

    impl Book {
        fn new(states: &[(i32, BestiaryUnlockState)]) -> Self {
            Book { states: states.to_vec(), reads: RefCell::new(Vec::new()) }
        }
    }

    impl BestiaryEnv for Book {
        fn unlock_state(&self, npc_id: i32) -> Result<BestiaryUnlockState, BestiaryError> {
            self.reads.borrow_mut().push(npc_id);
            self.states
                .iter()
                .find(|(id, _)| *id == npc_id)
                .map(|&(_, s)| s)
                .ok_or(BestiaryError::NoEntry(npc_id))
        }
    }

    #[test]
    fn the_unlock_states_order_as_the_enum_does() {
        assert!(BestiaryUnlockState::NotKnownAtAll < BestiaryUnlockState::CanShowPortraitOnly);
        assert!(BestiaryUnlockState::CanShowStats < BestiaryUnlockState::CanShowDropsWithDropRates);
        assert_eq!(BestiaryUnlockState::CanShowDropsWithDropRates as i32, 4);
    }

    #[test]
    fn a_portrait_is_already_a_discovery_and_not_known_at_all_is_not() {
        let book = Book::new(&[(1, BestiaryUnlockState::NotKnownAtAll), (2, BestiaryUnlockState::CanShowPortraitOnly)]);
        assert_eq!(did_discover_bestiary_entry(&book, 1), Ok(false));
        assert_eq!(did_discover_bestiary_entry(&book, 2), Ok(true));
        assert_eq!(did_discover_bestiary_entry(&book, 3), Err(BestiaryError::NoEntry(3)));
    }

    #[test]
    fn the_fairy_torch_needs_all_three_entries_in_order() {
        let all = [
            (585, BestiaryUnlockState::CanShowStats),
            (584, BestiaryUnlockState::CanShowPortraitOnly),
            (583, BestiaryUnlockState::CanShowDropsWithDropRates),
        ];
        let book = Book::new(&all);
        assert_eq!(bestiary_girl_is_fairy_torch_available(&book), Ok(true));
        assert_eq!(*book.reads.borrow(), vec![585, 584, 583], "read in pristine's order");
    }

    #[test]
    fn the_first_undiscovered_entry_ends_the_check() {
        // 584 is not known: the check returns false after reading 584, and 583 is not read (pristine's early returns).
        let book = Book::new(&[(585, BestiaryUnlockState::CanShowStats), (584, BestiaryUnlockState::NotKnownAtAll), (583, BestiaryUnlockState::CanShowStats)]);
        assert_eq!(bestiary_girl_is_fairy_torch_available(&book), Ok(false));
        assert_eq!(*book.reads.borrow(), vec![585, 584]);
    }

    #[test]
    fn a_missing_entry_is_an_error_not_a_false() {
        let book = Book::new(&[(585, BestiaryUnlockState::CanShowStats)]);
        assert_eq!(bestiary_girl_is_fairy_torch_available(&book), Err(BestiaryError::NoEntry(584)));
    }
}
