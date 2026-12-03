//! Per-type behaviour hooks (platform step 0b, PLATFORM_ARCHITECTURE §10 rule 3): the shared registry behind every
//! dispatch point that switches on a content type (a buff, an item, an NPC, a mount).
//!
//! A dispatch point keeps one [`TypeHooks`] table keyed by the content type. A hook registered for a type runs instead
//! of vanilla's case for that type; a type without one runs vanilla's case. Vanilla registers nothing, so a run without
//! mods takes the vanilla path everywhere (the fast path skips the lock: [`TypeHooks::get`] reads one atomic while the
//! table is empty). The mod loader (step 14) registers here; registration replaces and returns the previous hook.
//!
//! The tables themselves live next to their dispatch points: `player::hooks` (buffs, accessories, armor sets, shoot),
//! `player::mount` (mounts), `npc::hooks` (NPC buffs, death, the spawn pool).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};

/// A registry of hooks `H` keyed by content type (`i32`: a buff, item, NPC or mount type).
pub struct TypeHooks<H: Copy + 'static> {
    table: OnceLock<RwLock<HashMap<i32, H>>>,
    any: AtomicBool,
}

impl<H: Copy + 'static> TypeHooks<H> {
    pub const fn new() -> Self {
        TypeHooks { table: OnceLock::new(), any: AtomicBool::new(false) }
    }

    fn table(&self) -> &RwLock<HashMap<i32, H>> {
        self.table.get_or_init(|| RwLock::new(HashMap::new()))
    }

    /// Register (or replace) the hook of type `t`; returns the one it replaced.
    pub fn register(&self, t: i32, hook: H) -> Option<H> {
        let mut table = self.table().write().unwrap_or_else(|e| e.into_inner());
        let old = table.insert(t, hook);
        self.any.store(true, Ordering::Release);
        old
    }

    /// Remove the hook of type `t` (the type runs vanilla's case again); returns it.
    pub fn unregister(&self, t: i32) -> Option<H> {
        let mut table = self.table().write().unwrap_or_else(|e| e.into_inner());
        let old = table.remove(&t);
        self.any.store(!table.is_empty(), Ordering::Release);
        old
    }

    /// The hook registered for type `t`, if any.
    pub fn get(&self, t: i32) -> Option<H> {
        if !self.any.load(Ordering::Acquire) {
            return None;
        }
        self.table().read().unwrap_or_else(|e| e.into_inner()).get(&t).copied()
    }

    /// Whether no hook is registered.
    pub fn is_empty(&self) -> bool {
        !self.any.load(Ordering::Acquire)
    }
}

impl<H: Copy + 'static> Default for TypeHooks<H> {
    fn default() -> Self {
        Self::new()
    }
}

/// A list registry (hooks not keyed by one type, such as the spawn pool's entries), in registration order.
pub struct HookList<H: Copy + 'static> {
    list: OnceLock<RwLock<Vec<H>>>,
    any: AtomicBool,
}

impl<H: Copy + 'static> HookList<H> {
    pub const fn new() -> Self {
        HookList { list: OnceLock::new(), any: AtomicBool::new(false) }
    }

    fn list(&self) -> &RwLock<Vec<H>> {
        self.list.get_or_init(|| RwLock::new(Vec::new()))
    }

    /// Append `hook`.
    pub fn push(&self, hook: H) {
        self.list().write().unwrap_or_else(|e| e.into_inner()).push(hook);
        self.any.store(true, Ordering::Release);
    }

    /// Remove every hook `keep` rejects; returns how many were removed.
    pub fn retain(&self, keep: impl Fn(&H) -> bool) -> usize {
        let mut list = self.list().write().unwrap_or_else(|e| e.into_inner());
        let before = list.len();
        list.retain(|h| keep(h));
        self.any.store(!list.is_empty(), Ordering::Release);
        before - list.len()
    }

    /// A copy of the hooks (empty without a lock while none is registered).
    pub fn snapshot(&self) -> Vec<H> {
        if !self.any.load(Ordering::Acquire) {
            return Vec::new();
        }
        self.list().read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn is_empty(&self) -> bool {
        !self.any.load(Ordering::Acquire)
    }
}

impl<H: Copy + 'static> Default for HookList<H> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_hooks_register_replace_unregister() {
        static T: TypeHooks<i32> = TypeHooks::new();
        assert!(T.is_empty());
        assert_eq!(T.get(5), None);
        assert_eq!(T.register(5, 1), None);
        assert_eq!(T.register(5, 2), Some(1));
        assert_eq!(T.get(5), Some(2));
        assert_eq!(T.get(6), None);
        assert_eq!(T.unregister(5), Some(2));
        assert!(T.is_empty());
        assert_eq!(T.get(5), None);
    }

    #[test]
    fn hook_list_push_retain() {
        static L: HookList<i32> = HookList::new();
        assert!(L.snapshot().is_empty());
        L.push(1);
        L.push(2);
        assert_eq!(L.snapshot(), vec![1, 2]);
        assert_eq!(L.retain(|h| *h != 1), 1);
        assert_eq!(L.snapshot(), vec![2]);
        L.retain(|_| false);
        assert!(L.is_empty());
    }
}
