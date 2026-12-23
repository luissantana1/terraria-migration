//! The second half of the chain (plan 72 10b-12a2, pristine Player.cs 33022-33605): signs, clocks, the Lihzahrd altar, doors, dressers, cannons,
//! party bubble machines, chests and banks, the minecart track.
use super::*;

/// The player's and the windows' state the containers read.
#[derive(Clone, Copy)]
struct State {
    sign: i32,
    chest: i32,
    chest_x: i32,
    chest_y: i32,
    edited_name: bool,
    edit_chest: bool,
    direction: i32,
    /// `disableVoidBag < 0`
    void_vault_opens: bool,
    who: i32,
    gravity_down: bool,
}

const INVENTORY: i32 = 0;
const VOID_BAG: i32 = 1;

impl<E: UseEnv> Use<'_, E> {
    fn state(&mut self) -> State {
        let mut a = [0; ARGS];
        self.env.op(op::STATE, 0, 0, &mut a);
        State {
            sign: a[0],
            chest: a[1],
            chest_x: a[2],
            chest_y: a[3],
            edited_name: a[4] != 0,
            edit_chest: a[5] != 0,
            direction: a[6],
            void_vault_opens: a[7] != 0,
            who: a[8],
            gravity_down: a[9] != 0,
        }
    }
    fn sound(&mut self, ty: i32) {
        self.ab(op::SOUND, ty, 0);
    }
    /// (type, stack) of a slot.
    fn item(&mut self, bag: i32, slot: i32) -> (i32, i32) {
        let mut a = [0; ARGS];
        (self.env.op(op::ITEM, bag, slot, &mut a), a[0])
    }

    pub(super) fn sign(&mut self, t: Tile) {
        let open = self.state().sign;
        if open >= 0 && self.with(op::READ_SIGN, self.x, self.y, &[0]) == open {
            self.ab(op::CLOSE_SIGN, 0, 0);
            return;
        }
        if self.ab(op::NET_MODE, 0, 0) == 0 {
            let s = self.with(op::READ_SIGN, self.x, self.y, &[1]);
            self.ab(op::OPEN_SIGN, s, 0);
            return;
        }
        let mut col = t.fx / 18;
        while col > 1 {
            col -= 2;
        }
        let (x, y) = (self.x - col, self.y - t.fy / 18);
        if self.tile(x, y).sign {
            self.send(46, x, &[y as f32]);
        }
    }

    pub(super) fn clock(&mut self) {
        let mut a = [0; ARGS];
        let day = self.env.op(op::TIME, 0, 0, &mut a) != 0;
        let mut time = f64::from_bits(a[0] as u32 as u64 | (a[1] as u32 as u64) << 32);
        if !day {
            time += 54000.0;
        }
        time = time / 86400.0 * 24.0;
        time = time - 7.5 - 12.0;
        if time < 0.0 {
            time += 24.0;
        }
        let past = (time >= 12.0) as i32;
        let mut hour = time as i32;
        let minutes = ((time - f64::from(hour)) * 60.0) as i32;
        if hour > 12 {
            hour -= 12;
        }
        if hour == 0 {
            hour = 12;
        }
        self.with(op::TELL_TIME, hour, minutes, &[past]);
    }

    /// Tile 237: a power cell wakes the Golem.
    pub(super) fn altar(&mut self) {
        if self.ab(op::ALTAR_READY, 0, 0) == 0 {
            return;
        }
        let Some(slot) = (0..58).find(|&i| self.item(INVENTORY, i).0 == 1293) else { return };
        self.with(op::USE_ITEM, INVENTORY, slot, &[1]);
        self.ab(op::ROAR, 0, 0);
        if self.multiplayer_client() {
            let who = self.state().who;
            self.send(61, who, &[245.0]);
        } else {
            self.ab(op::SPAWN_ON_PLAYER, 245, 0);
        }
    }

    pub(super) fn closed_door(&mut self) {
        let (x, y) = (self.x, self.y);
        if self.here(op::IS_LOCKED_DOOR) != 0 {
            if !self.unlock_door(INVENTORY, 58) && self.ab(op::USE_VOID_BAG, 0, 0) != 0 {
                let n = self.ab(op::VOID_BAG_SIZE, 0, 0);
                self.unlock_door(VOID_BAG, n);
            }
            return;
        }
        for side in [1, -1] {
            let dir = self.state().direction * side;
            self.with(op::OPEN_DOOR, x, y, &[dir]);
            if self.tile(x, y).ty != 10 {
                let dir = self.state().direction * side;
                self.send(19, 0, &[x as f32, y as f32, dir as f32]);
                return;
            }
        }
    }
    fn unlock_door(&mut self, bag: i32, slots: i32) -> bool {
        for i in 0..slots {
            let (ty, stack) = self.item(bag, i);
            if ty == 1141 && stack > 0 {
                self.ab(op::USE_ITEM, bag, i);
                self.here(op::UNLOCK_DOOR);
                self.sent_unlock(2.0, self.x, self.y);
                return true;
            }
        }
        false
    }
    fn sent_unlock(&mut self, kind: f32, x: i32, y: i32) {
        if self.multiplayer_client() {
            let who = self.state().who;
            self.send(52, who, &[kind, x as f32, y as f32]);
        }
    }

    pub(super) fn open_door(&mut self) {
        if self.here(op::CLOSE_DOOR) != 0 {
            let dir = self.state().direction;
            self.send(19, 1, &[self.x as f32, self.y as f32, dir as f32]);
        }
    }

    /// What opening any container closes first: the sign, the chat, the chest's name box.
    fn close_talk(&mut self) {
        self.ab(op::CLOSE_SIGN, 0, 0);
        self.ab(op::CLOSE_CHAT, 0, 0);
        if self.state().edit_chest {
            self.sound(12);
            self.ab(op::END_EDIT_CHEST, 0, 0);
        }
        if self.state().edited_name {
            self.ab(op::SEND_CHEST_NAME, 0, 0);
        }
    }
    fn close_chest(&mut self) {
        self.ab(op::SET_CHEST, -1, 0);
        self.sound(11);
    }

    pub(super) fn dresser(&mut self, t: Tile) {
        let (x, y) = (self.x - t.fx / 18 % 3, self.y - t.fy / 18);
        if t.fy != 0 {
            self.ab(op::CLOTHES_WINDOW, x, y);
            return;
        }
        self.ab(op::CANCEL_CLOTHES, 0, 0);
        self.ab(op::CLEAR_RIGHT_RELEASE, 0, 0);
        self.close_talk();
        if self.multiplayer_client() {
            let s = self.state();
            if (x, y) == (s.chest_x, s.chest_y) && s.chest != -1 {
                self.close_chest();
            } else {
                self.send(31, x, &[y as f32]);
                self.ab(op::STACK_SPLIT, 600, 0);
            }
            return;
        }
        self.ab(op::CLEAR_BANK_PROJECTILES, 0, 0);
        let found = self.ab(op::FIND_CHEST, x, y);
        if found != -1 {
            self.ab(op::STACK_SPLIT, 600, 0);
            self.toggle_chest(x, y, found);
        }
    }
    /// Closes the open container or opens `found`; true when it opened with none open before.
    fn toggle_chest(&mut self, x: i32, y: i32, found: i32) -> bool {
        let open = self.state().chest;
        if found == open {
            self.close_chest();
            return false;
        }
        self.with(op::OPEN_CHEST, x, y, &[found]);
        self.sound(if open == -1 { 10 } else { 12 });
        open == -1
    }

    /// Tile 209: the side columns aim the cannon, the middle ones fire (portal gun stations) or turn it.
    pub(super) fn cannon(&mut self, t: Tile) {
        let (col, row) = (t.fx % 72 / 18, t.fy % 54 / 18);
        let (x0, y0) = (self.x - col, self.y - row);
        let (angle, kind) = (t.fy / 54, t.fx / 72);
        let station = kind == 3 || kind == 4;
        let middle = (col == 1 || col == 2).then_some(row);
        let mut turn = 0;
        if col == 3 || (col == 2 && !station) {
            turn = -54;
        }
        if col == 0 || (col == 1 && !station) {
            turn = 54;
        }
        if (angle >= 8 && turn > 0) || (angle == 0 && turn < 0) {
            turn = 0;
        }
        let mut sent = false;
        if turn != 0 {
            self.shift_frames(x0, y0, 4, 3, 0, turn);
            sent = true;
        }
        if station && matches!(middle, Some(0 | 1)) {
            self.shift_frames(x0, y0, 4, 3, if kind == 3 { 72 } else { -72 }, 0);
            sent = true;
        }
        if sent {
            self.with(op::SEND_SQUARE, x0, y0, &[4, 3]);
        }
        if station && middle == Some(2) {
            self.with(op::SHOOT_CANNON, x0, y0, &[angle, kind + 1]);
        }
    }
    fn shift_frames(&mut self, x0: i32, y0: i32, w: i32, h: i32, dx: i32, dy: i32) {
        for x in x0..x0 + w {
            for y in y0..y0 + h {
                self.with(op::ADD_FRAME, x, y, &[dx, dy]);
            }
        }
    }

    /// Tiles 510 and 511: the angle steps and wraps over eight.
    pub(super) fn turntable(&mut self, t: Tile) {
        let (col, row) = (t.fx % 36 / 18, t.fy % 36 / 18);
        let (x0, y0) = (self.x - col, self.y - row);
        let angle = t.fy / 36;
        let mut turn = match col {
            0 => -36,
            1 => 36,
            _ => 0,
        };
        if angle >= 7 && turn > 0 {
            turn = -252;
        }
        if angle == 0 && turn < 0 {
            turn = 252;
        }
        if turn != 0 {
            self.shift_frames(x0, y0, 2, 2, 0, turn);
            self.with(op::SEND_SQUARE, x0, y0, &[2, 2]);
        }
    }

    /// The chests and the four personal banks.
    pub(super) fn container(&mut self, t: Tile) {
        self.ab(op::CLEAR_RIGHT_RELEASE, 0, 0);
        let mut col = t.fx / 18;
        while col > 1 {
            col -= 2;
        }
        let (mut x, mut y) = (self.x - col, self.y - t.fy / 18);
        if t.ty == 463 || t.ty == 491 {
            x += if t.fx != 36 { 1 } else { -1 };
            y += 2;
        }
        let bank = match t.ty {
            29 => -2,
            97 => -3,
            463 => -4,
            491 => -5,
            _ => 0,
        };
        self.close_talk();
        let locked = self.ab(op::IS_LOCKED, x, y) != 0;
        if bank == 0 && !locked && self.multiplayer_client() {
            let s = self.state();
            if (x, y) == (s.chest_x, s.chest_y) && s.chest != -1 {
                self.close_chest();
            } else {
                if self.ab(op::IS_RIGGED, x, y) != 0 {
                    self.ab(op::DEADMANS_TIMER, 600, 0);
                }
                self.send(31, x, &[y as f32]);
                self.ab(op::STACK_SPLIT, 600, 0);
            }
            return;
        }
        let found = match bank {
            0 if locked => {
                self.unlock_chest(x, y);
                -1
            }
            0 => self.ab(op::FIND_CHEST, x, y),
            -5 if !self.state().void_vault_opens => -1,
            b => b,
        };
        if found == -1 {
            return;
        }
        self.ab(op::STACK_SPLIT, 600, 0);
        let rigged = self.ab(op::IS_RIGGED, x, y) != 0;
        if self.toggle_chest(x, y, found) && (36..72).contains(&self.tile(x, y).fx) {
            self.ab(op::ACHIEVEMENT_EVENT, 16, 0);
        }
        if rigged {
            self.hit_switch();
            self.ab(op::DEADMANS_TIMER, 600, 0);
        }
    }

    /// The key of a locked chest, and its use. The loops go on after the unlock as vanilla's do (`Chest.Unlock` then refuses).
    fn unlock_chest(&mut self, x: i32, y: i32) {
        let t = self.tile(x, y);
        let key = match t.ty {
            21 if (144..=178).contains(&t.fx) => 329,
            21 if (828..=1006).contains(&t.fx) => 1533 + t.fx / 36 - 23,
            467 if t.fx / 36 == 13 => 4714,
            _ => 327,
        };
        if !self.try_key(INVENTORY, 59, key, x, y) && self.ab(op::USE_VOID_BAG, 0, 0) != 0 {
            let n = self.ab(op::VOID_BAG_SIZE, 0, 0);
            self.try_key(VOID_BAG, n, key, x, y);
        }
    }
    fn try_key(&mut self, bag: i32, slots: i32, key: i32, x: i32, y: i32) -> bool {
        let mut opened = false;
        for i in 0..slots {
            let (ty, stack) = self.item(bag, i);
            if ty != key || stack <= 0 || self.ab(op::UNLOCK_CHEST, x, y) == 0 {
                continue;
            }
            opened = true;
            // The shadow key stays.
            if key != 329 {
                self.ab(op::USE_ITEM, bag, i);
                if bag == INVENTORY && i == 58 {
                    self.ab(op::MOUSE_ITEM_FROM_SLOT, 0, 0);
                }
            }
            self.sent_unlock(1.0, x, y);
        }
        opened
    }

    /// Tile 314: `None` (no branch) when gravity is reversed.
    pub(super) fn track(&mut self) -> Option<()> {
        if !self.state().gravity_down {
            return None;
        }
        // bit 0: a mount is active, bit 1: it is a cart
        let mount = self.ab(op::MOUNT, 0, 0);
        if mount & 1 != 0 {
            self.ab(op::TRY_DISMOUNT, 0, 0);
        }
        if mount != 3 {
            self.here(op::MINECART_HOOK);
        }
        Some(())
    }
}
