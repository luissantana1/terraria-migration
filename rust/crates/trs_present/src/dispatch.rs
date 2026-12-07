//! The per-type draw dispatch (§10: mods hook drawing without patching it). One [`Table`] per entity kind maps a type
//! id to its hooks. A draw runs in this order:
//!
//! 1. `pre`: returns `false` to skip the default drawing (and `instead`); `true` lets it run. No pre means `true`.
//! 2. `instead` if set, else the table's `default`.
//! 3. `post`: always runs after the above, as vanilla's `PostDraw` does.

use std::collections::HashMap;

use crate::draw_list::DrawList;
use crate::entity::{EntityView, Kind};

/// Draws one entity at interpolation `alpha` into the list.
pub type Draw<E> = fn(&E, f32, &mut DrawList);
/// Runs before the default drawing; `false` skips it.
pub type Pre<E> = fn(&E, f32, &mut DrawList) -> bool;

pub struct Hooks<E> {
    pub pre: Option<Pre<E>>,
    pub instead: Option<Draw<E>>,
    pub post: Option<Draw<E>>,
}

impl<E> Default for Hooks<E> {
    fn default() -> Self {
        Self { pre: None, instead: None, post: None }
    }
}

/// The drawing of one entity kind: the default for every type, and the hooks registered per type id.
pub struct Table<E> {
    default: Draw<E>,
    hooks: HashMap<i32, Hooks<E>>,
}

impl<E> Table<E> {
    pub fn new(default: Draw<E>) -> Self {
        Self { default, hooks: HashMap::new() }
    }

    /// The hooks for a type id, created on first use.
    pub fn hooks_mut(&mut self, type_: i32) -> &mut Hooks<E> {
        self.hooks.entry(type_).or_default()
    }

    pub fn draw(&self, type_: i32, e: &E, alpha: f32, list: &mut DrawList) {
        let hooks = self.hooks.get(&type_);
        let default_runs = hooks.and_then(|h| h.pre).is_none_or(|pre| pre(e, alpha, list));
        if default_runs {
            match hooks.and_then(|h| h.instead) {
                Some(instead) => instead(e, alpha, list),
                None => (self.default)(e, alpha, list),
            }
        }
        if let Some(post) = hooks.and_then(|h| h.post) {
            post(e, alpha, list);
        }
    }
}

/// The four kinds' tables for entities.
pub struct Dispatch {
    tables: [Table<EntityView>; 4],
}

impl Dispatch {
    /// Every kind drawn by `default`, with no hooks.
    pub fn new(default: Draw<EntityView>) -> Self {
        Self { tables: [Table::new(default), Table::new(default), Table::new(default), Table::new(default)] }
    }

    pub fn table_mut(&mut self, kind: Kind) -> &mut Table<EntityView> {
        &mut self.tables[kind as usize]
    }

    pub fn draw(&self, e: &EntityView, alpha: f32, list: &mut DrawList) {
        self.tables[e.kind as usize].draw(e.type_, e, alpha, list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_list::SortKey;
    use trs_render::Sprite;

    // Each drawing writes one sprite whose x is a marker, so the tests can read the order of the calls.
    fn marker(x: f32) -> Sprite {
        Sprite::solid(x, 0.0, 1.0, 1.0, [1.0; 4])
    }
    fn default_draw(_: &i32, _: f32, list: &mut DrawList) {
        list.push(SortKey::default(), marker(1.0));
    }
    fn instead_draw(_: &i32, _: f32, list: &mut DrawList) {
        list.push(SortKey::default(), marker(2.0));
    }
    fn post_draw(_: &i32, _: f32, list: &mut DrawList) {
        list.push(SortKey::default(), marker(3.0));
    }
    fn pre_yes(_: &i32, _: f32, list: &mut DrawList) -> bool {
        list.push(SortKey::default(), marker(10.0));
        true
    }
    fn pre_no(_: &i32, _: f32, list: &mut DrawList) -> bool {
        list.push(SortKey::default(), marker(20.0));
        false
    }

    fn run(table: &Table<i32>, type_: i32) -> Vec<f32> {
        let mut list = DrawList::default();
        table.draw(type_, &0, 0.0, &mut list);
        let mut out = Vec::new();
        list.append_sorted(&mut out);
        out.iter().map(|s| s.dst[0]).collect()
    }

    #[test]
    fn default_runs_for_a_type_without_hooks() {
        let table: Table<i32> = Table::new(default_draw);
        assert_eq!(run(&table, 7), vec![1.0]);
    }

    #[test]
    fn instead_replaces_the_default_and_post_follows() {
        let mut table: Table<i32> = Table::new(default_draw);
        table.hooks_mut(7).instead = Some(instead_draw);
        table.hooks_mut(7).post = Some(post_draw);
        assert_eq!(run(&table, 7), vec![2.0, 3.0]);
        assert_eq!(run(&table, 8), vec![1.0], "other types keep the default");
    }

    #[test]
    fn pre_false_skips_the_default_but_post_still_runs() {
        let mut table: Table<i32> = Table::new(default_draw);
        table.hooks_mut(7).pre = Some(pre_no);
        table.hooks_mut(7).post = Some(post_draw);
        assert_eq!(run(&table, 7), vec![20.0, 3.0]);
    }

    #[test]
    fn pre_true_runs_before_the_default() {
        let mut table: Table<i32> = Table::new(default_draw);
        table.hooks_mut(7).pre = Some(pre_yes);
        assert_eq!(run(&table, 7), vec![10.0, 1.0]);
    }

    #[test]
    fn kinds_have_their_own_tables() {
        let mut dispatch = Dispatch::new(crate::entity::standin);
        dispatch.table_mut(Kind::Npc).hooks_mut(4).instead = Some(|_, _, list| list.push(SortKey::default(), marker(9.0)));
        let npc = EntityView { kind: Kind::Npc, type_: 4, prev: [0.0; 2], cur: [0.0; 2], size: [4.0, 4.0], alpha: 0 };
        let item = EntityView { kind: Kind::Item, ..npc };
        let mut list = DrawList::default();
        dispatch.draw(&npc, 0.0, &mut list);
        dispatch.draw(&item, 0.0, &mut list);
        let mut out = Vec::new();
        list.append_sorted(&mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].dst[0], 9.0, "the NPC's instead replaced the stand-in");
        assert_eq!(out[1].dst[0], 0.0, "the item still gets the stand-in");
    }
}
