//! Plan 72, 10b-6 part 3: `LeashedKite` (placeholder until part 3).

use super::leashed::{Ctx, Entity};

#[derive(Clone, Debug, Default)]
pub struct Kite {}

pub fn init(_e: &mut Entity) {}

pub fn ported(_kind: i32) -> bool {
    false
}

pub fn create(_item_type: i32, _c: &mut Ctx) -> Option<Entity> {
    None
}

pub fn spawn(_e: &mut Entity, _newly_added: bool, _c: &mut Ctx) {}

pub fn update(_e: &mut Entity, _fast_forward: bool, _c: &mut Ctx) {}

pub fn net_send(_e: &Entity, _full: bool, _out: &mut Vec<u8>) {}
