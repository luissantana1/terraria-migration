//! The wired chests (pristine Wiring.cs): the extractinator fed from a chest, and the hopper that pulls items from the ground.
use super::*;

/// `Wiring.HopperGrabHitboxSize`.
const REACH: i32 = 192;

#[derive(Clone, Copy)]
struct WorldItem {
    ty: i32,
    hitbox: [i32; 4],
    active: bool,
    mine: bool,
    banned: bool,
    coin: bool,
    stack: i32,
    prefix: i32,
    value: i32,
}

/// `Rectangle.Intersects`.
pub(super) fn intersects(a: [i32; 4], b: [i32; 4]) -> bool {
    b[0] < a[0] + a[2] && a[0] < b[0] + b[2] && b[1] < a[1] + a[3] && a[1] < b[1] + b[3]
}

impl<E: Env> Do<'_, E> {
    fn world_item(&mut self, i: i32) -> WorldItem {
        let mut a = [0; ARGS];
        let ty = self.0.op(op::WORLD_ITEM, i, 0, &mut a);
        let bit = |n: i32| a[4] & (1 << n) != 0;
        WorldItem { ty, hitbox: [a[0], a[1], a[2], a[3]], active: bit(0), mine: bit(1), banned: bit(2), coin: bit(3), stack: a[5], prefix: a[6], value: a[7] }
    }

    pub(super) fn extractinator(&mut self, sx: i32, sy: i32) {
        let t = self.tile(sx, sy);
        let (x, y) = (sx - t.fx % 54 / 18, sy - t.fy % 54 / 18);
        if self.ab(op::CHECK_MECH, x, y) == 0 {
            return;
        }
        let Some(chest) = self.extractinator_chest(x, y) else { return };
        if self.ab(op::USING_CHEST, chest, 0) != -1 {
            return;
        }
        let Some(c) = self.bind(chest) else { return };
        for i in (0..c.max).rev() {
            let s = self.slot(i);
            if s.air() {
                continue;
            }
            let mut a = [0; ARGS];
            let mode = self.0.op(op::EXTRACT_MODE, s.ty, 0, &mut a);
            let (drop, stack) = self.roll_extract(mode, t.ty, a[0] != 0);
            if drop > 0 {
                self.ab(op::SET_STACK, i, s.stack - 1);
                if s.stack - 1 <= 0 {
                    self.ab(op::TURN_TO_AIR, i, 0);
                }
                self.with(op::WIRED_ITEM, x, y, &[drop, stack]);
                return;
            }
        }
    }
    pub(super) fn roll_extract(&mut self, mode: i32, block: i32, hard_mode: bool) -> (i32, i32) {
        super::extract::roll_drop(mode, block, hard_mode, &mut |lo, hi| self.ab(op::RAND, lo, hi))
    }
    fn extractinator_chest(&mut self, x: i32, y: i32) -> Option<i32> {
        for i in x - 2..=x + 5 {
            for j in y - 2..=y + 5 {
                if self.ab(op::IS_LOCKED, i, j) == 0 {
                    let c = self.ab(op::FIND_CHEST, i, j);
                    if c != -1 {
                        return Some(c);
                    }
                }
            }
        }
        None
    }

    pub(super) fn hopper(&mut self, sx: i32, sy: i32) {
        let t = self.tile(sx, sy);
        let (x, y) = (sx - (t.fx % 36 != 0) as i32, sy - (t.fy % 36 != 0) as i32);
        if self.ab(op::CHECK_MECH, x, y) == 0 || self.ab(op::IS_LOCKED, x, y) != 0 {
            return;
        }
        let chest = self.ab(op::FIND_CHEST, x, y);
        if chest == -1 || self.ab(op::USING_CHEST, chest, 0) != -1 {
            return;
        }
        let Some(c) = self.bind(chest) else { return };
        let area = [x * 16 + 16 - REACH / 2, y * 16 + 16 - REACH / 2, REACH, REACH];
        let mut moved = false;
        for i in 0..400 {
            let w = self.world_item(i);
            if w.active && w.mine && !w.banned && intersects(w.hitbox, area) && self.put_in_chest(w, c) {
                moved = true;
                self.with(op::HOPPER_MOVED, x * 16 + 16, y * 16 + 16, &[w.ty]);
            }
        }
        if moved {
            self.ab(op::SORT_CHEST, 0, 0);
        }
    }
    fn put_in_chest(&mut self, w: WorldItem, c: Bound) -> bool {
        if w.coin {
            return self.put_coins(w, c);
        }
        for i in 0..c.max {
            let s = self.slot(i);
            if s.stack >= s.max || (s.ty, s.prefix) != (w.ty, w.prefix) {
                continue;
            }
            let n = if w.stack + s.stack > s.max { s.max - s.stack } else { w.stack };
            self.ab(op::WORLD_STACK, w.stack - n, 0);
            self.ab(op::SET_STACK, i, s.stack + n);
            if w.stack - n <= 0 {
                self.ab(op::WORLD_TO_AIR, 0, 0);
            }
            return true;
        }
        for i in 0..c.max {
            if self.slot(i).stack == 0 {
                self.ab(op::GRAB_SOUND, 0, 0);
                self.ab(op::CLONE_TO_SLOT, i, 0);
                self.ab(op::WORLD_TO_AIR, 0, 0);
                return true;
            }
        }
        false
    }
    /// `TryMoveCoinsInChest`: all coins of the chest and the item, split again into the first free or coin slots, platinum first.
    fn put_coins(&mut self, w: WorldItem, c: Bound) -> bool {
        const WORTH: [i64; 4] = [1, 100, 10_000, 1_000_000];
        let slots: Vec<Slot> = (0..c.len).map(|i| self.slot(i)).collect();
        let held: i64 = slots.iter().filter(|s| s.coin()).map(|s| i64::from(s.stack) * WORTH[(s.ty - 71) as usize]).sum();
        let mut left = held + i64::from((w.value / 5).wrapping_mul(w.stack));
        let mut counts = [0i32; 4];
        for k in (0..4).rev() {
            counts[k] = (left / WORTH[k]) as i32;
            left -= i64::from(counts[k]) * WORTH[k];
        }
        let mut to = [0; 4];
        let mut next = 0;
        for k in (0..4).rev().filter(|&k| counts[k] != 0) {
            while next < c.max && !(slots[next as usize].air() || slots[next as usize].coin()) {
                next += 1;
            }
            if next >= c.max {
                return false;
            }
            to[k] = next;
            next += 1;
        }
        for (i, _) in slots.iter().enumerate().filter(|(_, s)| s.coin()) {
            self.ab(op::TURN_TO_AIR, i as i32, 0);
        }
        for k in (0..4).rev().filter(|&k| counts[k] != 0) {
            let ty = 71 + k as i32;
            let n = self.ab(op::MAX_STACK, ty, 0).min(counts[k]);
            self.ab(op::SET_DEFAULTS, to[k], ty);
            self.ab(op::SET_STACK, to[k], n);
        }
        self.ab(op::WORLD_TO_AIR, 0, 0);
        true
    }
}
