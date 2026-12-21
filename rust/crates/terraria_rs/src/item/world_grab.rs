//! `Player.GrabItems(i)` and its pull helpers in the world-item pump (plan 72 10b-8, the user's decision 2026-12-21; plans/59
//! ABI 38, unit 50 entry 1). Pristine Player.cs 35248-35476 and 39535-39547.
//!
//! The loop over `Main.item[0..400]` is native: the filter (active, `shimmerTime`, grab delay and delay player 255, reservation,
//! `CanAcceptItemIntoInventory` with `preventAllItemPickups` and `IgnoresEncumberingStone`, the shimmered speed test), the range
//! tests on the player's hitbox and its inflated grab box (`GetItemGrabRange` is [`item_grab_range`]), the choice of pull, and
//! the pull velocities (`PullItem_Pickup`, `PullItem_Common`, `PullItem_ToVoidVault`) with pristine's float and double arithmetic.
//! Fix 2 (plan 72 "10b-8 GrabItems fix 2 status"): the player's inventory is a view (`inv`, 59 inventory rows then 40 bank4
//! rows, [`GRAB_VIEW_ROWS`]), so `ItemSpace` and `CanPullItem` are native here, and `PickupItem` is native through
//! [`super::grab_pickup`] (its `GetItem` is the ported `inventory::get_item`). The managed services left are the effects
//! (sounds, popups, logs, achievements), `Heal`, the mana star's block, the nebula levelup and `SyncItem` (see `grab_pickup`).
//!
//! No `Main.rand` draw. Arguments (the player, read live by the host at the call): `ints[0]` player, `[1]` width, `[2]` height,
//! `[3]` the [`GRAB_*`] flag bits, `[4]` the selected inventory slot; `floats[0..2]` position, `[2]` velocity X, `[3]`
//! `itemGrabSpeed`, `[4]` `itemGrabSpeedMax`. Locals in `scratch`: `[0]` player, `[1]` the next row, `[2]` flags, `[3]` width,
//! `[4]` height, `[5]` the row in flight, `[6]` the service kind in flight, `[7]` the selected slot.

use super::grab_pickup::{item_space_view, PickFacts, GRAB_VIEW_ROWS};
use super::id_sets::{IGNORES_ENCUMBERING_STONE, NEBULA_PICKUP};
use super::inventory::INVENTORY_SLOTS;
use super::pump::{ItemCommand, ItemHostResult, ItemState, ITEM_CMD_DONE, ITEM_CMD_SERVICE, ITEM_ERR_BAD_STATE};
use super::world::{ItemRowSet, ItemTable, Vec2, WorldItem, ITEM_TABLE_ROWS};
use super::world_native::{NativeDefaults};
use super::world_owner::{item_grab_range, item_hitbox, PlayerGrabFlags, Rect};
use crate::item_record::ItemRecord;

/// The service of the grab that the host answers (`ItemCalls.cs`): `Player.PickupItem(item)`, managed in part A. Service 8
/// (ItemSpace with CanPullItem) is native.
pub const ITEM_SERVICE_GRAB_PICKUP: i32 = 9;

pub const GRAB_GOLD_RING: i32 = 1;
pub const GRAB_MANA_MAGNET: i32 = 2;
pub const GRAB_LIFE_MAGNET: i32 = 4;
pub const GRAB_TREASURE_MAGNET: i32 = 8;
/// `difficulty == 3 && FarPlacementRangePower.IsEnabledForPlayer(whoAmI)`.
pub const GRAB_FAR: i32 = 16;
pub const GRAB_MY_PLAYER: i32 = 32;
/// `itemAnimation <= 0` (the static half of `inventory[selectedItem].type != 0 || itemAnimation <= 0`; the slot is read live).
pub const GRAB_ITEM_IDLE: i32 = 64;
/// `statMana != statManaMax2` at the call; the mana star's service updates it.
pub const GRAB_MANA_NOT_FULL: i32 = 256;
pub const GRAB_PREVENT_PICKUPS: i32 = 512;
/// `useVoidBag()`.
pub const GRAB_USE_VOID_BAG: i32 = 1024;
/// `IsVoidVaultEnabled`.
pub const GRAB_VOID_VAULT: i32 = 2048;
/// `Main.remixWorld`.
pub const GRAB_REMIX: i32 = 4096;

const PH_NEXT: u16 = 0;
/// The pickup's service is in flight (`scratch[5]` is the row).
const PH_PICK: u16 = 2;

/// Fills the state for a start: the arguments of `args` into `scratch`.
pub fn init(s: &mut ItemState, args: &ItemCommand) {
    s.phase = PH_NEXT;
    s.scratch[0] = args.ints[0];
    s.scratch[1] = 0;
    s.scratch[2] = args.ints[3];
    s.scratch[3] = args.ints[1];
    s.scratch[4] = args.ints[2];
    s.scratch[5] = 0;
    s.scratch[7] = args.ints[4];
    let f = args.floats;
    s.scratch_f[0] = f[0];
    s.scratch_f[1] = f[1];
    s.scratch_f[2] = f[2];
    s.scratch_f[3] = f[3];
    s.scratch_f[4] = f[4];
}

fn service(id: i32, player: i32, a: i32) -> ItemCommand {
    let mut c = ItemCommand::new(ITEM_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = player;
    c.ints[2] = a;
    c
}

fn yield_at(s: &mut ItemState, phase: u16, c: ItemCommand) -> Result<ItemCommand, i32> {
    s.phase = phase;
    s.waiting = c.kind;
    Ok(c)
}

fn done(s: &mut ItemState) -> Result<ItemCommand, i32> {
    s.waiting = ITEM_CMD_DONE;
    Ok(ItemCommand::new(ITEM_CMD_DONE))
}

/// The player as the loop reads it.
struct Me {
    flags: i32,
    pos: Vec2,
    vel_x: f32,
    width: i32,
    height: i32,
    grab_speed: f32,
    grab_speed_max: f32,
}

impl Me {
    fn of(s: &ItemState) -> Me {
        Me {
            flags: s.scratch[2],
            pos: Vec2::new(s.scratch_f[0], s.scratch_f[1]),
            vel_x: s.scratch_f[2],
            width: s.scratch[3],
            height: s.scratch[4],
            grab_speed: s.scratch_f[3],
            grab_speed_max: s.scratch_f[4],
        }
    }

    fn has(&self, bit: i32) -> bool {
        self.flags & bit != 0
    }

    fn grab_flags(&self) -> PlayerGrabFlags {
        PlayerGrabFlags { gold_ring: self.has(GRAB_GOLD_RING), mana_magnet: self.has(GRAB_MANA_MAGNET), life_magnet: self.has(GRAB_LIFE_MAGNET), treasure_magnet: self.has(GRAB_TREASURE_MAGNET), far_pickup: self.has(GRAB_FAR) }
    }

    fn facts(&self) -> PickFacts {
        PickFacts { remix: self.has(GRAB_REMIX), use_void_bag: self.has(GRAB_USE_VOID_BAG), void_vault: self.has(GRAB_VOID_VAULT) }
    }

    /// `Entity.Center`.
    fn center(&self) -> Vec2 {
        Vec2::new(self.pos.x + (self.width / 2) as f32, self.pos.y + (self.height / 2) as f32)
    }

    /// `Player.Hitbox`.
    fn hitbox(&self) -> Rect {
        Rect { x: self.pos.x as i32, y: self.pos.y as i32, w: self.width, h: self.height }
    }
}

/// `CanAcceptItemIntoInventory(item)` (pristine 35239).
pub fn can_accept(prevent_all: bool, item_type: i32) -> bool {
    if prevent_all {
        return IGNORES_ENCUMBERING_STONE.get(item_type) != 0;
    }
    true
}

/// `PullItem_Pickup(item, speed, acc)` (pristine 35374).
pub fn pull_pickup(me_center: Vec2, w: &mut WorldItem, speed: f32, acc: i32) {
    let vx = w.position.x + (w.width / 2) as f32;
    let vy = w.position.y + (w.height / 2) as f32;
    let mut num = me_center.x - vx;
    let mut num2 = me_center.y - vy;
    let mut num3 = ((num * num + num2 * num2) as f64).sqrt() as f32;
    num3 = speed / num3;
    num *= num3;
    num2 *= num3;
    w.velocity.x = (w.velocity.x * (acc - 1) as f32 + num) / acc as f32;
    w.velocity.y = (w.velocity.y * (acc - 1) as f32 + num2) / acc as f32;
}

/// `PullItem_Common(item, xPullSpeed)` (pristine 35326), with the player's position, size, velocity X and grab speeds.
#[allow(clippy::too_many_arguments)]
pub fn pull_common(pos: Vec2, width: i32, height: i32, vel_x: f32, grab_speed: f32, grab_speed_max: f32, w: &mut WorldItem, x_pull_speed: f32) {
    if pos.x as f64 + width as f64 * 0.5 > w.position.x as f64 + w.width as f64 * 0.5 {
        if w.velocity.x < grab_speed_max + vel_x {
            w.velocity.x += grab_speed;
        }
        if w.velocity.x < 0.0 {
            w.velocity.x += grab_speed * x_pull_speed;
        }
    } else {
        if w.velocity.x > 0.0 - grab_speed_max + vel_x {
            w.velocity.x -= grab_speed;
        }
        if w.velocity.x > 0.0 {
            w.velocity.x -= grab_speed * x_pull_speed;
        }
    }
    if pos.y as f64 + height as f64 * 0.5 > w.position.y as f64 + w.height as f64 * 0.5 {
        if w.velocity.y < grab_speed_max {
            w.velocity.y += grab_speed;
        }
        if w.velocity.y < 0.0 {
            w.velocity.y += grab_speed * x_pull_speed;
        }
    } else {
        if w.velocity.y > 0.0 - grab_speed_max {
            w.velocity.y -= grab_speed;
        }
        if w.velocity.y > 0.0 {
            w.velocity.y -= grab_speed * x_pull_speed;
        }
    }
}

/// The loop from row `scratch[1]`; returns the next command (a service or DONE).
fn run_loop<T: ItemTable + ?Sized>(s: &mut ItemState, items: &mut T, inv: &mut [ItemRecord]) -> Result<ItemCommand, i32> {
    let me = Me::of(s);
    let i = s.scratch[0];
    let sel = s.scratch[7];
    if sel < 0 || sel as usize >= INVENTORY_SLOTS || inv.len() != GRAB_VIEW_ROWS {
        return Err(ITEM_ERR_BAD_STATE);
    }
    let sel = sel as usize;
    let f = me.facts();
    while (s.scratch[1] as usize) < ITEM_TABLE_ROWS {
        let j = s.scratch[1] as usize;
        let w = items.get(j);
        let t = w.inner.type_;
        if !w.active()
            || w.shimmer_time != 0.0
            || (w.grab_delay_time > 0 && (w.grab_delay_player == i || w.grab_delay_player == 255))
            || w.player_reserved_for != i
            || !can_accept(me.has(GRAB_PREVENT_PICKUPS), t)
            || (w.shimmered && !((((w.velocity.x * w.velocity.x + w.velocity.y * w.velocity.y) as f64).sqrt() as f32 as f64) < 0.2))
        {
            s.scratch[1] += 1;
            continue;
        }
        // The held item is read live: a pickup of an earlier row may have filled it.
        let held = inv[sel];
        let can_pick = held.type_ != 0 || me.has(GRAB_ITEM_IDLE);
        let range = item_grab_range(me.grab_flags(), &w);
        let hitbox = item_hitbox(&w);
        if me.hitbox().intersects(hitbox) {
            if me.has(GRAB_MY_PLAYER) && can_pick {
                s.scratch[5] = j as i32;
                return yield_at(s, PH_PICK, service(ITEM_SERVICE_GRAB_PICKUP, i, j as i32));
            }
            s.scratch[1] += 1;
            continue;
        }
        let near = Rect { x: me.pos.x as i32 - range, y: me.pos.y as i32 - range, w: me.width + range * 2, h: me.height + range * 2 };
        if !near.intersects(hitbox) {
            s.scratch[1] += 1;
            continue;
        }
        // `ItemSpace(item)` and `CanPullItem(item, status)` (pristine 35283-35286), native over the view.
        let status = item_space_view(inv, &w.inner, f)?;
        if status.can_take_item && can_accept(me.has(GRAB_PREVENT_PICKUPS), t) {
            let held_magic = held.magic != 0;
            pull(s, items, j, status.item_is_going_to_void_vault, held_magic);
        }
        s.scratch[1] = j as i32 + 1;
    }
    done(s)
}

/// The pull of row `j` once `ItemSpace` and `CanPullItem` said yes (pristine 35288-35345); `void_vault` is the status.
fn pull<T: ItemTable + ?Sized>(s: &mut ItemState, items: &mut T, j: usize, void_vault: bool, held_magic: bool) {
    let me = Me::of(s);
    let mut w = items.get(j);
    w.shimmered = false;
    w.being_grabbed = true;
    let far = me.has(GRAB_FAR);
    let t = w.inner.type_;
    let flag2 = t == 184 || t == 1735 || t == 1868;
    let center = me.center();
    if me.has(GRAB_MANA_MAGNET) && flag2 {
        pull_pickup(center, &mut w, 12.0, 5);
    } else if !flag2 || held_magic || me.has(GRAB_MANA_NOT_FULL) {
        if me.has(GRAB_LIFE_MAGNET) && (t == 58 || t == 1734 || t == 1867) {
            pull_pickup(center, &mut w, 15.0, 5);
        } else if NEBULA_PICKUP.get(t) != 0 {
            pull_pickup(center, &mut w, 12.0, 5);
        } else if void_vault {
            pull_pickup(center, &mut w, 12.0, 5);
        } else if me.has(GRAB_GOLD_RING) && w.is_a_coin() {
            pull_pickup(center, &mut w, 12.0, 5);
        } else if far {
            pull_pickup(center, &mut w, 7.0, 1);
        } else {
            pull_common(me.pos, me.width, me.height, me.vel_x, me.grab_speed, me.grab_speed_max, &mut w, 0.75);
        }
    }
    items.set(j, w);
    s.dirty.mark(j);
}

/// One step of `GrabItems`: the first call (`host` None) starts the loop; a resume answers the service in flight. `inv` is the
/// player's view and `pick` the queue of the pickup in flight (both kept by the host for the whole grab).
pub fn advance<T: ItemTable + ?Sized>(s: &mut ItemState, host: Option<&ItemHostResult>, items: &mut T, inv: &mut [ItemRecord]) -> Result<ItemCommand, i32> {
    match (s.phase, host) {
        (PH_NEXT, None) => run_loop(s, items, inv),
        (PH_PICK, Some(h)) => {
            // The pickup's service answers whether `statMana` is below its maximum now (the flag for the next row's pulls).
            if h.int_value != 0 {
                s.scratch[2] |= GRAB_MANA_NOT_FULL;
            } else {
                s.scratch[2] &= !GRAB_MANA_NOT_FULL;
            }
            s.scratch[1] = s.scratch[5] + 1;
            run_loop(s, items, inv)
        }
        _ => Err(ITEM_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::pump::{resume_grab, start_grab, ITEM_ENTRY_GRAB_ITEMS};
    use super::super::world::{NET_SINGLE, NO_PLAYER};
    use crate::item::defaults_table::VANILLA_ITEM_COUNT;
    use crate::item::registry;
    use crate::item_record::ItemRecord as Rec;

    fn table() -> Vec<WorldItem> {
        vec![WorldItem::default(); ITEM_TABLE_ROWS]
    }

    fn drop_item(t: &mut [WorldItem], j: usize, ty: i32, x: f32, y: f32, for_player: i32) {
        let mut r = Rec::new_item();
        r.type_ = ty;
        r.stack = 1;
        let mut w = WorldItem::new(r, 0, NET_SINGLE);
        w.position = Vec2::new(x, y);
        w.player_reserved_for = for_player;
        w.who_am_i = j as i32;
        t[j] = w;
    }

    fn air_view() -> Vec<Rec> {
        registry::set_item_count(VANILLA_ITEM_COUNT).unwrap();
        vec![Rec::new_item(); GRAB_VIEW_ROWS]
    }

    fn args(flags: i32) -> ItemCommand {
        let mut c = ItemCommand::new(0);
        c.kind = ITEM_ENTRY_GRAB_ITEMS as u16;
        c.ints = [0, 20, 42, flags, 0, 0, 0, 0];
        c.floats = [1000.0, 1000.0, 0.0, 0.5, 6.0, 0.0, 0.0, 0.0];
        c
    }

    fn start(t: &mut [WorldItem], inv: &mut [Rec], flags: i32) -> (ItemState, ItemCommand) {
        let mut st = ItemState::default();
        let c = start_grab(t, inv, &args(flags), &mut st).expect("start");
        (st, c)
    }

    fn answer(st: &mut ItemState, t: &mut [WorldItem], inv: &mut [Rec], int_value: i32) -> ItemCommand {
        let mut h = ItemHostResult::default();
        h.int_value = int_value;
        resume_grab(st, &h, t, inv).expect("resume")
    }

    #[test]
    fn an_item_in_the_grab_box_is_pulled_without_a_service_when_the_space_allows_it() {
        let mut t = table();
        let mut inv = air_view();
        // The player is at (1000, 1000), 20 x 42; the item 30 px to the right, inside the 42 px default range, not overlapping.
        drop_item(&mut t, 5, 3, 1050.0, 1000.0, 0);
        let (st, c) = start(&mut t, &mut inv, GRAB_MY_PLAYER | GRAB_ITEM_IDLE);
        assert_eq!(c.kind, ITEM_CMD_DONE, "ItemSpace and CanPullItem are native: the grab finishes in one step");
        // The item is right of the player: the common pull gives it -itemGrabSpeed on X, then -speed * 0.75 once it is positive... (0 -> -0.5).
        assert_eq!((t[5].velocity.x, t[5].being_grabbed, t[5].shimmered), (-0.5, true, false));
        assert!(st.dirty.bits[0] & (1 << 5) != 0);
    }

    #[test]
    fn a_refused_pull_leaves_the_row_alone_and_the_filters_skip_other_items() {
        let mut t = table();
        let mut inv = air_view();
        drop_item(&mut t, 2, 3, 1050.0, 1000.0, 0);
        drop_item(&mut t, 3, 3, 1050.0, 1000.0, 1); // reserved for another player
        drop_item(&mut t, 4, 3, 1050.0, 1000.0, 0);
        t[4].grab_delay_time = 30;
        t[4].grab_delay_player = 255;
        drop_item(&mut t, 6, 3, 1050.0, 1000.0, NO_PLAYER);
        // A full inventory refuses the plain items: no row of the table moves.
        for row in inv.iter_mut().take(INVENTORY_SLOTS) {
            *row = { let mut r = Rec::new_item(); r.type_ = 1; r.stack = 1; r };
        }
        let (_, c) = start(&mut t, &mut inv, GRAB_MY_PLAYER | GRAB_ITEM_IDLE);
        assert_eq!(c.kind, ITEM_CMD_DONE);
        assert_eq!((t[2].velocity.x, t[2].being_grabbed), (0.0, false));
    }

    #[test]
    fn an_overlapping_item_is_picked_up_by_a_service_only_for_the_local_player_with_a_free_hand() {
        let mut t = table();
        let mut inv = air_view();
        drop_item(&mut t, 7, 3, 1005.0, 1010.0, 0);
        let (mut st, c) = start(&mut t, &mut inv, GRAB_MY_PLAYER | GRAB_ITEM_IDLE);
        assert_eq!((c.ints[0], c.ints[2]), (ITEM_SERVICE_GRAB_PICKUP, 7));
        let c = answer(&mut st, &mut t, &mut inv, 1);
        assert_eq!(c.kind, ITEM_CMD_DONE, "the pickup's service is the last row's step");
        assert!(st.scratch[2] & GRAB_MANA_NOT_FULL != 0, "the service's answer sets the mana flag");
        let (_, c) = start(&mut t, &mut inv, GRAB_MY_PLAYER);
        assert_eq!(c.kind, ITEM_CMD_DONE, "item in use: no pickup");
        let (_, c) = start(&mut t, &mut inv, GRAB_ITEM_IDLE);
        assert_eq!(c.kind, ITEM_CMD_DONE, "another player's grab does not pick up");
    }

    #[test]
    fn hearts_and_coins_use_their_magnets_and_the_void_vault_pull() {
        let mut t = table();
        let mut inv = air_view();
        drop_item(&mut t, 1, 58, 1100.0, 1000.0, 0); // a heart, 100 px away: inside the life magnet's range
        let _ = start(&mut t, &mut inv, GRAB_LIFE_MAGNET);
        // PullItem_Pickup(15, 5): the vector to the player's centre scaled to 15, averaged with the old velocity over 5.
        let (cx, cy) = (1000.0 + 10.0, 1000.0 + 21.0);
        let (dx, dy) = (cx - (1100.0 + 8.0), cy - (t[1].position.y + 8.0));
        let len = ((dx * dx + dy * dy) as f64).sqrt() as f32;
        let k = 15.0 / len;
        assert_eq!(t[1].velocity.x, (0.0 * 4.0 + dx * k) / 5.0);
        let mut t = table();
        let mut inv = air_view();
        drop_item(&mut t, 1, 3, 1050.0, 1000.0, 0);
        let _ = start(&mut t, &mut inv, GRAB_VOID_VAULT);
        assert!(t[1].velocity.x < 0.0, "the void vault pull moves it toward the player");
    }

    #[test]
    fn the_encumbering_stone_only_lets_its_items_through() {
        assert!(can_accept(false, 3));
        assert!(!can_accept(true, 3));
        assert!(can_accept(true, 58));
        let mut t = table();
        let mut inv = air_view();
        drop_item(&mut t, 9, 3, 1050.0, 1000.0, 0);
        let (_, c) = start(&mut t, &mut inv, GRAB_PREVENT_PICKUPS);
        assert_eq!(c.kind, ITEM_CMD_DONE);
    }
}
