//! Plan 72, 10b-6 part 2: `LeashedCritter` and its movers (placeholder until part 2).

use super::leashed::{Ctx, Entity};

#[derive(Clone, Debug, Default)]
pub struct Critter {}

pub fn init(_e: &mut Entity) {}

pub fn ported(_kind: i32) -> bool {
    false
}

pub fn create(_item_type: i32, _c: &mut Ctx) -> Option<Entity> {
    None
}

pub fn spawn(_e: &mut Entity, _c: &mut Ctx) {}

pub fn update(_e: &mut Entity, _c: &mut Ctx) {}

pub fn net_send(_e: &Entity, _full: bool, _out: &mut Vec<u8>) {}
