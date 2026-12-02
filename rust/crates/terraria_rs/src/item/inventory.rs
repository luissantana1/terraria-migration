//! Player inventory operations (plans/59 ABI 39, unit 51; pristine `Player.cs` `GetItem` and its helpers, `FillAmmo`,
//! `DoCoins`, `ItemSpace`, `HasItem`, `FindItem`, `CountItem`, `ConsumeItem`; `GetItemSettings.cs`).
//!
//! The inventory is `Player.inventory` as a slice of 59 records: 0..50 main slots, 50..54 coins, 54..58 ammo, 58 the
//! mouse slot. The void vault (`bank4.item`) is a second slice. The pickup side effects (sounds, popups, the item
//! logger, achievements, the axe message, the post-action delegate) are `InventoryEnv` calls, in pristine's order. Where
//! pristine's code reads or writes the player's inventory through a bank index (`DoCoins(i)` in the void empty path),
//! this port does the same, and says so at the call.

use crate::item::defaults::{apply_defaults, DefaultsEnv, DefaultsError};
use crate::item::id_sets::IS_A_PICKUP;
use crate::item::stacking::{can_stack, paint_or_coating, ItemLookups, only_need_one_in_record};
use crate::item_record::ItemRecord;

/// `Player.inventory.Length`: 50 main slots, 4 coins, 4 ammo, and the mouse slot.
pub const INVENTORY_SLOTS: usize = 59;
/// The `HasItem` / `FindItem` / `CountItem` / `ConsumeItem` search range (0..58, the mouse slot is excluded).
pub const SEARCH_SLOTS: usize = 58;
/// The number of main slots that `DoCoins` and `ItemSpace` read for a non-coin (`0..54`, main slots and coins).
const COIN_MERGE_SLOTS: usize = 54;

/// `GetItemLogger.Add`'s container: the player's inventory or the void vault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogTarget {
    Inventory,
    Void,
}

/// `GetItemSettings.StepAfterHandlingSlotNormally`: the delegates pristine passes, as data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PostAction {
    #[default]
    None,
    /// `MakeNewAndShiny`: `item.newAndShiny = true`.
    MakeNewAndShiny,
}

/// `GetItemSettings` (the struct's fields; the presets follow).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GetItemSettings {
    pub long_text: bool,
    pub no_text: bool,
    pub can_go_into_void_vault: bool,
    pub no_sound: bool,
    pub no_coin_merge: bool,
    pub post: PostAction,
}

impl GetItemSettings {
    /// `GetItemSettings.GiftRecieved`.
    pub const GIFT_RECEIVED: Self = Self { long_text: true, ..Self::NONE };
    /// `GetItemSettings.LootAllFromBank` (`default`).
    pub const LOOT_ALL_FROM_BANK: Self = Self::NONE;
    /// `GetItemSettings.LootAllFromChest`.
    pub const LOOT_ALL_FROM_CHEST: Self = Self { can_go_into_void_vault: true, ..Self::NONE };
    /// `GetItemSettings.PickupItemFromWorld`.
    pub const PICKUP_ITEM_FROM_WORLD: Self = Self { can_go_into_void_vault: true, ..Self::NONE };
    /// `GetItemSettings.QuickTransferFromSlot`.
    pub const QUICK_TRANSFER_FROM_SLOT: Self = Self { no_text: true, ..Self::NONE };
    /// `GetItemSettings.ReturnItemFromSlot`.
    pub const RETURN_ITEM_FROM_SLOT: Self = Self { no_text: true, ..Self::NONE };
    /// `GetItemSettings.ReturnItemShowAsNew`.
    pub const RETURN_ITEM_SHOW_AS_NEW: Self = Self { no_text: true, post: PostAction::MakeNewAndShiny, ..Self::NONE };
    /// `GetItemSettings.ItemCreatedFromItemUsage` (`default`).
    pub const ITEM_CREATED_FROM_ITEM_USAGE: Self = Self::NONE;
    /// `GetItemSettings.RefundConsumedItem`.
    pub const REFUND_CONSUMED_ITEM: Self =
        Self { no_text: true, can_go_into_void_vault: true, no_sound: true, ..Self::NONE };
    /// `GetItemSettings.ReturnItemShowAsNewNoCoinMerge`.
    pub const RETURN_ITEM_SHOW_AS_NEW_NO_COIN_MERGE: Self =
        Self { no_text: true, no_coin_merge: true, post: PostAction::MakeNewAndShiny, ..Self::NONE };

    const NONE: Self = Self {
        long_text: false,
        no_text: false,
        can_go_into_void_vault: false,
        no_sound: false,
        no_coin_merge: false,
        post: PostAction::None,
    };
}

/// `Player.ItemSpaceStatus`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemSpaceStatus {
    pub can_take_item: bool,
    pub item_is_going_to_void_vault: bool,
}

/// The side effects and per-player inputs of the inventory operations.
pub trait InventoryEnv: DefaultsEnv + ItemLookups {
    /// `SoundEngine.PlaySound(id)`.
    fn play_sound(&mut self, id: i32);
    /// `PopupText.NewText(RegularItemPickup, item, Center, count, noStack: false, longText)`.
    fn popup_pickup(&mut self, item: &ItemRecord, count: i32, long_text: bool);
    /// `PopupText.NewText(ItemPickupToVoidContainer, ...)`.
    fn popup_void(&mut self, item: &ItemRecord, count: i32, long_text: bool);
    /// `GetItemLogger.Add(container, slot, context, count)`.
    fn log_add(&mut self, target: LogTarget, slot: usize, context: i32, count: i32);
    /// `AchievementsHelper.NotifyItemPickup(player, item[, count])`.
    fn notify_pickup(&mut self, item: &ItemRecord, count: Option<i32>);
    /// `LucyAxeMessage.Create(PickedUp, Top, ...)`, for the local player picking up a Lucy the axe.
    fn lucy_axe_message(&mut self);
    /// `whoAmI == Main.myPlayer`.
    fn is_my_player(&self) -> bool;
    /// `useVoidBag()`.
    fn use_void_bag(&self) -> bool;
    /// `IsVoidVaultEnabled`.
    fn void_vault_enabled(&self) -> bool;
}

/// `Item.IsACoin`: types 71 to 74.
pub fn is_a_coin(item: &ItemRecord) -> bool {
    let t = item.type_;
    (71..=74).contains(&t)
}

fn air() -> ItemRecord {
    ItemRecord::new_item()
}

/// `Item.FitsAmmoSlot`.
pub fn fits_ammo_slot(item: &ItemRecord) -> bool {
    let poc = paint_or_coating(item.paint, item.paint_coating);
    if (item.type_ != 0 && item.ammo <= 0 && item.bait <= 0 && item.type_ != 530 && item.type_ != 849 && !poc)
        || item.not_ammo != 0
    {
        return item.type_ == 353;
    }
    true
}

/// `Item.CanFillEmptyAmmoSlot`.
pub fn can_fill_empty_ammo_slot(item: &ItemRecord) -> bool {
    let poc = paint_or_coating(item.paint, item.paint_coating);
    if item.bait <= 0
        && !poc
        && !matches!(item.type_, 353 | 849 | 169 | 75 | 23 | 408 | 370 | 1246)
    {
        return item.not_ammo == 0;
    }
    false
}

/// `Player.CanVoidVaultAccept`.
pub fn can_void_vault_accept(item: &ItemRecord) -> bool {
    if item.quest_item != 0 {
        return false;
    }
    item.type_ != 3822
}

/// `Player.GetFittingItemSlotContext`.
pub fn fitting_item_slot_context(slot: usize) -> i32 {
    if slot >= 54 {
        2
    } else if slot >= 50 {
        1
    } else {
        0
    }
}

/// `Item.SetDefaults(type)` on a record: the defaults table (`DefaultsError` when a statement is not ported).
fn set_defaults<E: DefaultsEnv>(env: &E, rec: &mut ItemRecord, item_type: i32) -> Result<(), DefaultsError> {
    apply_defaults(rec, item_type, env).map(|_| ())
}

/// `Item.TurnToAir`.
fn turn_to_air<E: DefaultsEnv>(env: &E, rec: &mut ItemRecord) -> Result<(), DefaultsError> {
    if rec.type_ != 0 || rec.stack != 0 {
        set_defaults(env, rec, 0)?;
    }
    Ok(())
}

fn post_action(settings: GetItemSettings, rec: &mut ItemRecord) {
    if settings.post == PostAction::MakeNewAndShiny {
        rec.new_and_shiny = 1;
    }
}

/// `Player.CanItemSlotAcceptPickup(theSlot, theItemToAccept)`.
pub fn can_item_slot_accept_pickup<E: ItemLookups>(env: &E, slot: &ItemRecord, item: &ItemRecord) -> bool {
    if slot.type_ == 0 {
        return true;
    }
    if slot.favorited != 0 && only_need_one_in_record(slot, env) {
        return false;
    }
    if slot.stack < slot.max_stack && can_stack(item.type_, item.prefix, slot.type_, slot.prefix) {
        return true;
    }
    false
}

/// `Player.CanGoIntoAmmoOnPickup(theSlot, theItemToAccept)`.
fn can_go_into_ammo_on_pickup<E: ItemLookups>(env: &E, slot: &ItemRecord, item: &ItemRecord) -> bool {
    if !can_fill_empty_ammo_slot(item) && slot.type_ == 0 {
        return false;
    }
    can_item_slot_accept_pickup(env, slot, item)
}

/// `Player.DoCoins(i)`: a full stack of copper, silver or gold becomes the next coin, and the stacks of the same coin
/// elsewhere in the main slots (0..54) merge into it. Reads and writes `inventory`.
pub fn do_coins<E: DefaultsEnv>(env: &E, inventory: &mut [ItemRecord], i: usize) -> Result<(), DefaultsError> {
    let t = inventory[i].type_;
    if inventory[i].stack != 100 || (t != 71 && t != 72 && t != 73) {
        return Ok(());
    }
    set_defaults(env, &mut inventory[i], t + 1)?;
    for j in 0..COIN_MERGE_SLOTS {
        if inventory[j].type_ == inventory[i].type_ && j != i && inventory[j].stack < inventory[j].max_stack {
            inventory[j].stack += 1;
            turn_to_air(env, &mut inventory[i])?;
            do_coins(env, inventory, j)?;
        }
    }
    Ok(())
}

/// `Player.GetItem_FillIntoOccupiedSlot`: fills a non-full slot of the same kind. `true` when the whole item is used.
fn fill_into_occupied<E: InventoryEnv>(
    env: &mut E,
    inventory: &mut [ItemRecord],
    item: &mut ItemRecord,
    settings: GetItemSettings,
    i: usize,
) -> Result<bool, DefaultsError> {
    if inventory[i].type_ > 0 && inventory[i].stack < inventory[i].max_stack && can_item_slot_accept_pickup(env, &inventory[i], item) {
        if !settings.no_sound {
            env.play_sound(if is_a_coin(item) { 38 } else { 7 });
        }
        if item.stack + inventory[i].stack <= inventory[i].max_stack {
            inventory[i].stack += item.stack;
            env.log_add(LogTarget::Inventory, i, fitting_item_slot_context(i), item.stack);
            if !settings.no_text {
                env.popup_pickup(item, item.stack, settings.long_text);
            }
            if !settings.no_coin_merge {
                do_coins(env, inventory, i)?;
            }
            env.notify_pickup(item, None);
            post_action(settings, &mut inventory[i]);
            return Ok(true);
        }
        let room = inventory[i].max_stack - inventory[i].stack;
        env.log_add(LogTarget::Inventory, i, fitting_item_slot_context(i), room);
        env.notify_pickup(item, Some(room));
        item.stack -= room;
        if !settings.no_text {
            env.popup_pickup(item, room, settings.long_text);
        }
        inventory[i].stack = inventory[i].max_stack;
        if !settings.no_coin_merge {
            do_coins(env, inventory, i)?;
        }
        post_action(settings, &mut inventory[i]);
    }
    Ok(false)
}

/// `Player.GetItem_FillEmptyInventorySlot`: an empty slot takes the whole item. `true` when it did.
fn fill_empty<E: InventoryEnv>(
    env: &mut E,
    inventory: &mut [ItemRecord],
    item: &ItemRecord,
    settings: GetItemSettings,
    i: usize,
) -> Result<bool, DefaultsError> {
    if inventory[i].type_ != 0 {
        return Ok(false);
    }
    if !settings.no_sound {
        env.play_sound(if is_a_coin(item) { 38 } else { 7 });
    }
    inventory[i] = *item;
    env.log_add(LogTarget::Inventory, i, fitting_item_slot_context(i), item.stack);
    if !settings.no_text {
        env.popup_pickup(item, item.stack, settings.long_text);
    }
    if !settings.no_coin_merge {
        do_coins(env, inventory, i)?;
    }
    env.notify_pickup(item, None);
    if env.is_my_player() && item.type_ == 5095 {
        env.lucy_axe_message();
    }
    post_action(settings, &mut inventory[i]);
    Ok(true)
}

/// `Player.FillAmmo(newItem, settings)`: stacks into the ammo slots (54..58), then takes an empty ammo slot. Returns the
/// item that is left (`newItem`, with its stack reduced), or air when it is used up.
pub fn fill_ammo<E: InventoryEnv>(
    env: &mut E,
    inventory: &mut [ItemRecord],
    mut new_item: ItemRecord,
    settings: GetItemSettings,
) -> Result<ItemRecord, DefaultsError> {
    for i in 54..58 {
        if inventory[i].type_ <= 0 || inventory[i].stack >= inventory[i].max_stack || !can_stack(new_item.type_, new_item.prefix, inventory[i].type_, inventory[i].prefix) {
            continue;
        }
        if !settings.no_sound {
            env.play_sound(7);
        }
        if new_item.stack + inventory[i].stack <= inventory[i].max_stack {
            inventory[i].stack += new_item.stack;
            env.log_add(LogTarget::Inventory, i, 2, new_item.stack);
            if !settings.no_text {
                env.popup_pickup(&new_item, new_item.stack, false);
            }
            if !settings.no_coin_merge {
                do_coins(env, inventory, i)?;
            }
            post_action(settings, &mut inventory[i]);
            return Ok(air());
        }
        let room = inventory[i].max_stack - inventory[i].stack;
        new_item.stack -= room;
        env.log_add(LogTarget::Inventory, i, 2, room);
        if !settings.no_text {
            env.popup_pickup(&new_item, room, false);
        }
        inventory[i].stack = inventory[i].max_stack;
        if !settings.no_coin_merge {
            do_coins(env, inventory, i)?;
        }
        post_action(settings, &mut inventory[i]);
    }
    if can_fill_empty_ammo_slot(&new_item) {
        for j in 54..58 {
            if inventory[j].type_ == 0 {
                inventory[j] = new_item;
                env.log_add(LogTarget::Inventory, j, 2, new_item.stack);
                if !settings.no_text {
                    env.popup_pickup(&new_item, new_item.stack, false);
                }
                if !settings.no_coin_merge {
                    do_coins(env, inventory, j)?;
                }
                // Unlike the other branches, pristine plays this sound without the NoSound check.
                env.play_sound(7);
                post_action(settings, &mut inventory[j]);
                return Ok(air());
            }
        }
    }
    Ok(new_item)
}

/// `Player.GetItem_FillIntoOccupiedSlot_VoidBag`.
fn fill_into_occupied_void<E: InventoryEnv>(
    env: &mut E,
    bank: &mut [ItemRecord],
    item: &mut ItemRecord,
    settings: GetItemSettings,
    i: usize,
) -> bool {
    if bank[i].type_ > 0 && bank[i].stack < bank[i].max_stack && can_stack(item.type_, item.prefix, bank[i].type_, bank[i].prefix) {
        if !settings.no_sound {
            env.play_sound(if is_a_coin(item) { 38 } else { 7 });
        }
        if item.stack + bank[i].stack <= bank[i].max_stack {
            bank[i].stack += item.stack;
            env.log_add(LogTarget::Void, i, 32, item.stack);
            if !settings.no_text {
                env.popup_void(item, item.stack, settings.long_text);
            }
            env.notify_pickup(item, None);
            post_action(settings, &mut bank[i]);
            return true;
        }
        let room = bank[i].max_stack - bank[i].stack;
        env.log_add(LogTarget::Void, i, 32, room);
        env.notify_pickup(item, Some(room));
        item.stack -= room;
        if !settings.no_text {
            env.popup_void(item, room, settings.long_text);
        }
        bank[i].stack = bank[i].max_stack;
        post_action(settings, &mut bank[i]);
    }
    false
}

/// `Player.GetItem_FillEmptyInventorySlot_VoidBag`. Pristine's `DoCoins(i)` here runs on the player's `inventory` with
/// the bank index, so this port does too (`inventory` is passed for it).
fn fill_empty_void<E: InventoryEnv>(
    env: &mut E,
    inventory: &mut [ItemRecord],
    bank: &mut [ItemRecord],
    item: &ItemRecord,
    settings: GetItemSettings,
    i: usize,
) -> Result<bool, DefaultsError> {
    if bank[i].type_ != 0 {
        return Ok(false);
    }
    if !settings.no_sound {
        env.play_sound(if is_a_coin(item) { 38 } else { 7 });
    }
    bank[i] = *item;
    env.log_add(LogTarget::Void, i, 32, item.stack);
    if !settings.no_text {
        env.popup_void(item, item.stack, settings.long_text);
    }
    if !settings.no_coin_merge {
        do_coins(env, inventory, i)?;
    }
    env.notify_pickup(item, None);
    post_action(settings, &mut bank[i]);
    Ok(true)
}

/// `Player.GetItem_VoidVault(bank4.item, newItem, settings, item)`.
fn get_item_void_vault<E: InventoryEnv>(
    env: &mut E,
    inventory: &mut [ItemRecord],
    bank: &mut [ItemRecord],
    item: &mut ItemRecord,
    settings: GetItemSettings,
) -> Result<bool, DefaultsError> {
    if !can_void_vault_accept(item) {
        return Ok(false);
    }
    for i in 0..bank.len() {
        if fill_into_occupied_void(env, bank, item, settings, i) {
            return Ok(true);
        }
    }
    for j in 0..bank.len() {
        if fill_empty_void(env, inventory, bank, item, settings, j)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `Player.GetItem(newItem, settings)`: puts the item into the inventory. Returns what is left (air when all of it went
/// in). Order: unique check, ammo, occupied slots (coins first), the first ten empty slots for a usable item, empty
/// slots (ascending for a favourite, descending otherwise), then the void vault when the settings allow it.
pub fn get_item<E: InventoryEnv>(
    env: &mut E,
    inventory: &mut [ItemRecord],
    bank: &mut [ItemRecord],
    new_item: ItemRecord,
    settings: GetItemSettings,
) -> Result<ItemRecord, DefaultsError> {
    let is_coin = is_a_coin(&new_item);
    // `item` is `newItem` itself in pristine (`Item item = newItem`), so one value stands for both.
    let mut item = new_item;
    let mut num2: i32 = 0;
    let mut num: i32 = 50;
    if new_item.unique_stack != 0 && has_item(inventory, new_item.type_) {
        return Ok(item);
    }
    if is_coin {
        num2 = -4;
        num = 54;
    }
    if fits_ammo_slot(&item) {
        item = fill_ammo(env, inventory, item, settings)?;
        if item.type_ == 0 || item.stack == 0 {
            return Ok(air());
        }
    }
    for i in num2..50 {
        let slot = if i < 0 { (54 + i) as usize } else { i as usize };
        if fill_into_occupied(env, inventory, &mut item, settings, slot)? {
            return Ok(air());
        }
    }
    if !is_coin && new_item.use_style != 0 {
        for j in 0..10 {
            if fill_empty(env, inventory, &item, settings, j)? {
                return Ok(air());
            }
        }
    }
    if new_item.favorited != 0 {
        for k in 0..num as usize {
            if fill_empty(env, inventory, &item, settings, k)? {
                return Ok(air());
            }
        }
    } else {
        for k in (0..num as usize).rev() {
            if fill_empty(env, inventory, &item, settings, k)? {
                return Ok(air());
            }
        }
    }
    if settings.can_go_into_void_vault
        && env.void_vault_enabled()
        && can_void_vault_accept(&new_item)
        && get_item_void_vault(env, inventory, bank, &mut item, settings)?
    {
        return Ok(air());
    }
    Ok(item)
}

/// `Player.HasItem(type)`: a non-empty stack of the type in the search range.
pub fn has_item(inventory: &[ItemRecord], item_type: i32) -> bool {
    inventory[..SEARCH_SLOTS].iter().any(|s| item_type == s.type_ && s.stack > 0)
}

/// `Player.HasItem(type, collection)`.
pub fn has_item_in(collection: &[ItemRecord], item_type: i32) -> bool {
    collection.iter().any(|s| item_type == s.type_ && s.stack > 0)
}

/// `Player.FindItem(type)`: the first slot of the search range with a non-empty stack of the type, or -1.
pub fn find_item(inventory: &[ItemRecord], item_type: i32) -> i32 {
    for (i, s) in inventory[..SEARCH_SLOTS].iter().enumerate() {
        if item_type == s.type_ && s.stack > 0 {
            return i as i32;
        }
    }
    -1
}

/// `Player.FindItem(List<int> types)`.
pub fn find_item_of_types(inventory: &[ItemRecord], types: &[i32]) -> i32 {
    for (i, s) in inventory[..SEARCH_SLOTS].iter().enumerate() {
        let t = s.type_;
        if s.stack > 0 && types.contains(&t) {
            return i as i32;
        }
    }
    -1
}

/// `Player.FindItem(bool[] validtypes)`: `validtypes[type]` (a type past the array is a C# exception: `None`).
pub fn find_item_valid(inventory: &[ItemRecord], valid: &[bool]) -> Result<i32, usize> {
    for (i, s) in inventory[..SEARCH_SLOTS].iter().enumerate() {
        if s.stack > 0 {
            let t = s.type_ as usize;
            match valid.get(t) {
                Some(true) => return Ok(i as i32),
                Some(false) => {}
                None => return Err(t),
            }
        }
    }
    Ok(-1)
}

/// `Player.FindItem(int type, Item[] collection)`. Pristine loops over `collection.Length` but reads the stack of
/// `inventory[i]` and the type of `collection[i]`. This port keeps that pairing; the result is the index in the
/// inventory, or -1. `Err` when the collection is longer than the inventory (pristine's IndexOutOfRange).
pub fn find_item_in_collection(inventory: &[ItemRecord], item_type: i32, collection: &[ItemRecord]) -> Result<i32, usize> {
    for (i, c) in collection.iter().enumerate() {
        let inv = inventory.get(i).ok_or(i)?;
        if inv.stack > 0 && item_type == c.type_ {
            return Ok(i as i32);
        }
    }
    Ok(-1)
}

/// `Player.CountItem(type, stopCountingAt)`: the stacks of the type in the search range, stopping once the count
/// reaches `stop_counting_at`.
pub fn count_item(inventory: &[ItemRecord], item_type: i32, stop_counting_at: i32) -> i32 {
    let mut num = 0;
    for s in &inventory[..SEARCH_SLOTS] {
        if s.stack > 0 && s.type_ == item_type {
            num += s.stack;
            if num >= stop_counting_at {
                return num;
            }
        }
    }
    num
}

/// `Player.ConsumeItem(type, reverseOrder, includeVoidBag)`. Takes one from the first matching stack (from slot 57 down
/// when `reverse_order`), or from the void vault when allowed. Returns whether one was taken.
pub fn consume_item<E: InventoryEnv>(
    env: &mut E,
    inventory: &mut [ItemRecord],
    bank: &mut [ItemRecord],
    item_type: i32,
    reverse_order: bool,
    include_void_bag: bool,
) -> Result<bool, DefaultsError> {
    let order: Vec<usize> = if reverse_order { (0..SEARCH_SLOTS).rev().collect() } else { (0..SEARCH_SLOTS).collect() };
    for i in order {
        if inventory[i].stack > 0 && inventory[i].type_ == item_type {
            inventory[i].stack -= 1;
            if inventory[i].stack <= 0 {
                set_defaults(env, &mut inventory[i], 0)?;
            }
            return Ok(true);
        }
    }
    if include_void_bag && env.use_void_bag() {
        // `FindItem(type, bank4.item)`: the same pairing as `find_item_in_collection`.
        let n = match find_item_in_collection(inventory, item_type, bank) {
            Ok(n) => n,
            Err(_) => return Ok(false),
        };
        if n == -1 {
            return Ok(false);
        }
        let k = n as usize;
        bank[k].stack -= 1;
        if bank[k].stack <= 0 {
            turn_to_air(env, &mut bank[k])?;
        }
        return Ok(true);
    }
    Ok(false)
}

/// `Player.ItemSpaceForCofveve` (the void vault has room for the item).
fn item_space_for_void<E: InventoryEnv>(env: &E, bank: &[ItemRecord], item: &ItemRecord) -> bool {
    if !env.void_vault_enabled() || !can_void_vault_accept(item) {
        return false;
    }
    bank.iter().any(|slot| can_item_slot_accept_pickup(env, slot, item))
}

/// `Player.ItemSpace(newItem)`: whether the inventory (or the void vault) has room for the item.
pub fn item_space<E: InventoryEnv>(env: &E, inventory: &[ItemRecord], bank: &[ItemRecord], item: &ItemRecord) -> ItemSpaceStatus {
    let take = ItemSpaceStatus { can_take_item: true, item_is_going_to_void_vault: false };
    let no = ItemSpaceStatus { can_take_item: false, item_is_going_to_void_vault: false };
    if IS_A_PICKUP.get(item.type_) != 0 {
        return take;
    }
    if item.unique_stack != 0 && has_item(inventory, item.type_) {
        return no;
    }
    let num = if is_a_coin(item) { 54 } else { 50 };
    for slot in &inventory[..num] {
        if can_item_slot_accept_pickup(env, slot, item) {
            return take;
        }
    }
    if item.ammo > 0 && item.not_ammo == 0 {
        for slot in &inventory[54..58] {
            if can_go_into_ammo_on_pickup(env, slot, item) {
                return take;
            }
        }
    }
    for slot in &inventory[54..58] {
        if slot.type_ > 0 && slot.stack < slot.max_stack && can_stack(item.type_, item.prefix, slot.type_, slot.prefix) {
            return take;
        }
    }
    if item_space_for_void(env, bank, item) {
        return ItemSpaceStatus { can_take_item: true, item_is_going_to_void_vault: true };
    }
    no
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::defaults::apply_defaults;
    use crate::item::stacking::ItemLookups;

    #[derive(Default)]
    struct Fake {
        sounds: Vec<i32>,
        popups: Vec<(bool, i32, i32)>,
        logs: Vec<(LogTarget, usize, i32, i32)>,
        notes: Vec<Option<i32>>,
        axe: u32,
        local: bool,
        void_on: bool,
        void_enabled: bool,
    }

    impl DefaultsEnv for Fake {
        fn item_count(&self) -> i32 {
            6196
        }
        fn variant_condition(&self, _condition: u8) -> bool {
            false
        }
        fn infected_seed(&self) -> bool {
            false
        }
        fn is_a_material(&self, _id: i32) -> bool {
            false
        }
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn dye_armor(&self, _id: i32) -> i32 {
            0
        }
        fn dye_hair(&self, _id: i32) -> i32 {
            0
        }
    }

    impl ItemLookups for Fake {
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn vanity_pet(&self, _buff: i32) -> bool {
            false
        }
        fn light_pet(&self, _buff: i32) -> bool {
            false
        }
    }

    impl InventoryEnv for Fake {
        fn play_sound(&mut self, id: i32) {
            self.sounds.push(id);
        }
        fn popup_pickup(&mut self, _item: &ItemRecord, count: i32, _long: bool) {
            self.popups.push((false, count, 0));
        }
        fn popup_void(&mut self, _item: &ItemRecord, count: i32, _long: bool) {
            self.popups.push((true, count, 0));
        }
        fn log_add(&mut self, target: LogTarget, slot: usize, context: i32, count: i32) {
            self.logs.push((target, slot, context, count));
        }
        fn notify_pickup(&mut self, _item: &ItemRecord, count: Option<i32>) {
            self.notes.push(count);
        }
        fn lucy_axe_message(&mut self) {
            self.axe += 1;
        }
        fn is_my_player(&self) -> bool {
            self.local
        }
        fn use_void_bag(&self) -> bool {
            self.void_on
        }
        fn void_vault_enabled(&self) -> bool {
            self.void_enabled
        }
    }

    fn rec(env: &Fake, t: i32, stack: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        apply_defaults(&mut r, t, env).unwrap();
        r.stack = stack;
        r
    }

    fn empty() -> Vec<ItemRecord> {
        vec![ItemRecord::new_item(); INVENTORY_SLOTS]
    }

    #[test]
    fn ammo_slot_predicates_follow_pristine() {
        let env = Fake::default();
        let arrow = rec(&env, 40, 1);
        assert!(fits_ammo_slot(&arrow));
        assert!(can_fill_empty_ammo_slot(&arrow));
        // A feather is not ammo, so it does not fit an ammo slot; it may still fill an empty one (not in the exception list).
        let feather = rec(&env, 8, 1);
        assert!(!fits_ammo_slot(&feather));
        assert!(can_fill_empty_ammo_slot(&feather));
    }

    #[test]
    fn a_feather_stacks_into_its_occupied_slot() {
        let mut env = Fake::default();
        let mut inv = empty();
        inv[3] = rec(&env, 8, 3);
        let mut bank = Vec::new();
        let item_8_5 = rec(&env, 8, 5);
        let left = get_item(&mut env, &mut inv, &mut bank, item_8_5, GetItemSettings::LOOT_ALL_FROM_BANK).unwrap();
        assert!(left.is_air_record());
        { let vinv_3__stack = inv[3].stack; assert_eq!(vinv_3__stack, 8); }
        assert_eq!(env.logs, vec![(LogTarget::Inventory, 3, 0, 5)]);
        assert_eq!(env.sounds, vec![7]);
        assert_eq!(env.notes, vec![None]);
    }

    #[test]
    fn a_usable_item_goes_to_the_first_empty_slot_and_others_to_the_last() {
        let mut env = Fake::default();
        let mut inv = empty();
        let mut bank = Vec::new();
        // Copper shortsword (use style 1): the first ten slots, so slot 0.
        let sword = rec(&env, 1, 1);
        get_item(&mut env, &mut inv, &mut bank, sword, GetItemSettings::LOOT_ALL_FROM_BANK).unwrap();
        { let vinv_0__type_ = inv[0].type_; assert_eq!(vinv_0__type_, 1); }
        // A feather has a use style too, so the first-ten pass takes slot 1 (slot 0 is the sword).
        let item_8_1 = rec(&env, 8, 1);
        get_item(&mut env, &mut inv, &mut bank, item_8_1, GetItemSettings::LOOT_ALL_FROM_BANK).unwrap();
        { let vinv_1__type_ = inv[1].type_; assert_eq!(vinv_1__type_, 8); }
        // The first strictly-defaulted type with no use style and no coin takes the last empty slot (the descending pass).
        let plain = (9..400)
            .find(|&t| {
                let mut r = ItemRecord::new_item();
                apply_defaults(&mut r, t, &env).is_ok() && r.use_style == 0 && !is_a_coin(&r) && r.type_ == t
            })
            .expect("a plain item type");
        let plain_item = rec(&env, plain, 1);
        get_item(&mut env, &mut inv, &mut bank, plain_item, GetItemSettings::LOOT_ALL_FROM_BANK).unwrap();
        { let vinv_49__type_ = inv[49].type_; assert_eq!(vinv_49__type_, plain); }
        assert_eq!(env.axe, 0);
    }

    #[test]
    fn copper_coins_merge_into_silver_when_a_stack_fills() {
        let mut env = Fake::default();
        let mut inv = empty();
        inv[50] = rec(&env, 71, 99);
        let mut bank = Vec::new();
        let item_71_1 = rec(&env, 71, 1);
        let left = get_item(&mut env, &mut inv, &mut bank, item_71_1, GetItemSettings::LOOT_ALL_FROM_BANK).unwrap();
        assert!(left.is_air_record());
        // The full copper stack became one silver coin in the same slot.
        { let vinv_50__type_ = inv[50].type_; assert_eq!(vinv_50__type_, 72); }
        { let vinv_50__stack = inv[50].stack; assert_eq!(vinv_50__stack, 1); }
    }

    #[test]
    fn consume_takes_from_the_first_or_the_last_stack() {
        let mut env = Fake::default();
        let mut inv = empty();
        inv[3] = rec(&env, 8, 2);
        inv[7] = rec(&env, 8, 1);
        let mut bank = Vec::new();
        assert!(consume_item(&mut env, &mut inv, &mut bank, 8, false, false).unwrap());
        { let vinv_3__stack = inv[3].stack; assert_eq!(vinv_3__stack, 1); }
        assert!(consume_item(&mut env, &mut inv, &mut bank, 8, false, false).unwrap());
        assert!(inv[3].is_air_record());
        assert!(consume_item(&mut env, &mut inv, &mut bank, 8, true, false).unwrap());
        assert!(inv[7].is_air_record());
        assert!(!consume_item(&mut env, &mut inv, &mut bank, 8, false, false).unwrap());
    }

    #[test]
    fn counting_and_finding_follow_the_search_range() {
        let env = Fake::default();
        let mut inv = empty();
        inv[2] = rec(&env, 8, 4);
        inv[9] = rec(&env, 8, 6);
        inv[58] = rec(&env, 8, 100);
        // `stopCountingAt` defaults to 0: pristine returns after the first stack.
        assert_eq!(count_item(&inv, 8, 0), 4);
        assert_eq!(count_item(&inv, 8, i32::MAX), 10);
        assert_eq!(count_item(&inv, 8, 5), 10);
        assert_eq!(count_item(&inv, 8, 4), 4);
        assert_eq!(find_item(&inv, 8), 2);
        assert!(has_item(&inv, 8));
        assert!(!has_item(&inv, 9));
        assert_eq!(find_item_of_types(&inv, &[9, 8]), 2);
        // The mouse slot (58) is outside the search range.
        assert_eq!(count_item(&inv, 8, i32::MAX), 10);
    }

    #[test]
    fn the_collection_search_pairs_inventory_stacks_with_collection_types() {
        let env = Fake::default();
        let mut inv = empty();
        inv[0] = rec(&env, 8, 1);
        let bank = vec![rec(&env, 8, 1), rec(&env, 9, 1)];
        assert_eq!(find_item_in_collection(&inv, 8, &bank), Ok(0));
        // Type 9 is in the collection at 1, but inventory[1] is empty, so nothing is found.
        assert_eq!(find_item_in_collection(&inv, 9, &bank), Ok(-1));
    }

    #[test]
    fn space_reports_the_slot_the_item_would_use() {
        let env = Fake::default();
        let mut inv = empty();
        let bank: Vec<ItemRecord> = Vec::new();
        assert!(item_space(&env, &inv, &bank, &rec(&env, 8, 1)).can_take_item);
        for slot in inv.iter_mut().take(50) {
            *slot = rec(&env, 1, 1);
        }
        assert!(!item_space(&env, &inv, &bank, &rec(&env, 8, 1)).can_take_item);
        // A pickup item always fits.
        let coin_pickup = IS_A_PICKUP.entries.first().map(|e| e.0);
        if let Some(t) = coin_pickup {
            assert!(item_space(&env, &inv, &bank, &rec(&env, t, 1)).can_take_item);
        }
    }

    #[test]
    fn the_void_vault_takes_what_the_inventory_cannot() {
        let mut env = Fake { void_enabled: true, ..Fake::default() };
        let mut inv = empty();
        for slot in inv.iter_mut().take(50) {
            *slot = rec(&env, 1, 1);
        }
        let mut bank = vec![ItemRecord::new_item(); 4];
        let item_8_2 = rec(&env, 8, 2);
        let left = get_item(&mut env, &mut inv, &mut bank, item_8_2, GetItemSettings::PICKUP_ITEM_FROM_WORLD).unwrap();
        assert!(left.is_air_record());
        { let vbank_0__type_ = bank[0].type_; assert_eq!(vbank_0__type_, 8); }
        assert_eq!(env.logs.last().map(|l| l.0), Some(LogTarget::Void));
    }

    trait AirRecord {
        fn is_air_record(&self) -> bool;
    }

    impl AirRecord for ItemRecord {
        fn is_air_record(&self) -> bool {
            crate::item::stacking::is_air(self.type_, self.stack)
        }
    }
}
