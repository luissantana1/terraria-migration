//! Plan 72, 10a.9 round 4 item 4: the item tooltip's producer (`Main.HoverItem`, `MouseText_DrawItemTooltip`'s inputs). The hover
//! producers give the hovered item record next to the hover name; this module builds what `trs_ui::mouse_text::HoverItemIn`
//! reads: the language texts ([`LocText`], over `trs_lang`), the player and world values of `GetLinesInfo` from the snapshot's
//! UI section (plan 70 8e1d, v55), and the shop inputs.
//!
//! Gaps (named, not guessed):
//! - the shop price takes the happiness modifier and the discount (`shop_in_priced`); a custom currency keeps the base value;
//! - `shopSellbackHelper.GetAmount` (0: not in the snapshot);
//! - the journey sacrifice lines and the armour set text are fed from the creative feed and the hover facts frame by the caller;
//!   `tooltipPrefixComparisonItem` (`prefix_base`) is the item's defaults (`item_defaults`).

use terraria_rs::item_record::ItemRecord;
use terraria_rs::sim::snapshot::{Snapshot, UI_LOCAL_MAGIC_QUIVER, UI_LOCAL_SPACE_GUN, UI_WORLD_DOWNED_PLANT_BOSS, UI_WORLD_TENTH_ANNIVERSARY, SNAP_EVENT_DD2_DOWNED_ANY, SNAP_EVENT_EXPERT, SNAP_EVENT_GET_GOOD_WORLD, SNAP_EVENT_MECH_QUEEN_UP};
use trs_lang::data::Localization;
use trs_lang::format::Arg;
use trs_ui::item_lines::{LineEnv, LineText, Loadout, PlayerLineStats, WorldLineFlags};
use trs_ui::item_lines_part3::Sacrifice;
use trs_ui::item_tooltip::{ShopIn, ShopText};

/// `Language.GetTextValue` and the `Lang` caches as `trs_ui`'s `LineText`.
pub struct LocText<'a> {
    pub loc: &'a Localization,
}

impl LineText for LocText<'_> {
    fn value(&self, key: &str, args: &[i64]) -> String {
        let a: Vec<Arg> = args.iter().map(|&v| Arg::Int(v as i32)).collect();
        self.loc.manager.get_text_value_args(key, &a).unwrap_or_default()
    }
    fn value_named(&self, key: &str, name: &str) -> String {
        self.loc.manager.get_text_value_args(key, &[Arg::Str(name.to_string())]).unwrap_or_default()
    }
    fn hover_name(&self, item: &ItemRecord, stack: i32) -> String {
        let (ty, prefix) = (item.type_, item.prefix as i32);
        let name = self.loc.lang.affix_name(&self.loc.manager, ty, prefix, None).unwrap_or_default();
        if stack > 1 {
            format!("{name} ({stack})")
        } else {
            name
        }
    }
    fn item_name(&self, ty: i32) -> String {
        self.loc.lang.item_name(&self.loc.manager, ty).value(&self.loc.manager.globals).unwrap_or_default()
    }
    fn item_tooltip(&self, ty: i32) -> Vec<String> {
        // `ItemTooltip.FromLanguageKey`: the text split at new lines; an item with no key has none.
        let key = match self.loc.lang.item_tooltip_keys.get(ty.max(0) as usize) {
            Some(k) if !k.is_empty() && ty > 0 => k,
            _ => return Vec::new(),
        };
        // `ValidateTooltip` (ItemTooltip.cs 66-81): no lines unless the text `HasValue` (a missing key printed itself before,
        // `ItemTooltip.CopperAxe`; 10b-0a census scene).
        match self.loc.manager.find(key) {
            Some(t) if t.has_value() => t.value(&self.loc.manager.globals).map(|v| v.split('\n').map(str::to_string).collect()).unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}

/// `Player.GetWeaponDamageMultiplier(item)` from the UI section's damage values (Player.cs 54117-54148).
pub fn weapon_damage_multiplier(snap: &Snapshot, item: &ItemRecord) -> f32 {
    use terraria_rs::content_sets::ammo::{IS_ARROW, IS_BULLET, IS_SPECIALIST};
    let u = &snap.ui;
    let (ammo, use_ammo) = (item.ammo, item.use_ammo);
    let in_set = |set: &terraria_rs::content_sets::IdSet, t: i32| t >= 0 && set.get(t) != 0;
    if item.melee != 0 {
        u.melee_damage
    } else if item.ranged != 0 {
        if in_set(&IS_ARROW, use_ammo) || in_set(&IS_ARROW, ammo) {
            u.bow_damage
        } else if in_set(&IS_BULLET, use_ammo) || in_set(&IS_BULLET, ammo) {
            u.gun_damage
        } else if in_set(&IS_SPECIALIST, use_ammo) || in_set(&IS_SPECIALIST, ammo) {
            u.specialist_damage
        } else {
            u.ranged_damage
        }
    } else if item.magic != 0 {
        u.magic_damage
    } else if item.summon != 0 {
        u.summon_damage
    } else {
        1.0
    }
}

/// The `LineEnv` of a hovered item: the stats of the UI section, the world flags, the held item. `local` is the local player's
/// snapshot row (its `stealth`, `selected_item`, `held_type`).
pub fn line_env(snap: &Snapshot, item: &ItemRecord, held_crit: i32, held_type: i32, stealth: f32, npc_shop: i32, loadout: Loadout, difficulty: u8) -> LineEnv {
    let u = &snap.ui;
    let ev = snap.world.event_flags;
    LineEnv {
        display_stack: item.stack,
        name_color: [255; 4],
        loadout,
        chest_blocked: false,
        player: PlayerLineStats {
            weapon_damage_multiplier: weapon_damage_multiplier(snap, item) + terraria_rs::item::modded::bonus(item.type_).0,
            rapid_attack_bonus: u.rapid_attack_bonus,
            melee_crit: u.melee_crit,
            ranged_crit: u.ranged_crit,
            magic_crit: u.magic_crit,
            held_crit,
            held_type,
            revolver_crit_bonus: u.revolver_crit_bonus,
            minion_kb: u.minion_kb,
            magic_quiver: u.local_flags & UI_LOCAL_MAGIC_QUIVER != 0,
            stealth,
            space_gun: u.local_flags & UI_LOCAL_SPACE_GUN != 0,
            mana_cost: u.mana_cost,
            has_item_905: false,
            downed_dd2_any: ev & SNAP_EVENT_DD2_DOWNED_ANY != 0,
        },
        world: WorldLineFlags {
            expert_mode: ev & SNAP_EVENT_EXPERT != 0,
            downed_plant_boss: u.world_flags & UI_WORLD_DOWNED_PLANT_BOSS != 0,
            tenth_anniversary_world: u.world_flags & UI_WORLD_TENTH_ANNIVERSARY != 0,
            get_good_world: ev & SNAP_EVENT_GET_GOOD_WORLD != 0,
            mechdusa: ev & SNAP_EVENT_MECH_QUEEN_UP != 0,
            npc_shop,
        },
        old_kb: item.knock_back,
        prefix_base: if item.prefix > 0 { crate::item_defaults::defaults_for(item.type_) } else { None },
        show_loadout_share_hint: false,
        armor_set_text: None,
        sacrifice: if difficulty == 3 { Sacrifice::NotPorted } else { Sacrifice::NotJourney },
        bestiary_notes: None,
    }
}

/// The shop inputs of a hovered item (see the gaps: the price is the base value).
pub fn shop_in(item: &ItemRecord, npc_shop: i32) -> ShopIn {
    shop_in_priced(item, npc_shop, 1.0, false)
}

/// `Player.GetItemExpectedPrice` (Player.cs 36750-36790) for an ordinary currency: `discountAvailable` takes a fifth off a buy-once-less
/// item (and the sell price of a shop item follows), then `currentShoppingSettings.PriceAdjustment` (the town NPCs' happiness) divides
/// or multiplies. A custom currency (`shopSpecialCurrency != -1`) keeps the base value (`CustomCurrencyManager.GetPrices` is not here).
pub fn expected_price(item: &ItemRecord, adjust: f32, discount: bool) -> (i64, i64) {
    let store = item.value as i64;
    if item.shop_special_currency != -1 {
        return (store, store);
    }
    let buy_once = item.buy_once != 0;
    let (mut selling, mut buying) = (store, store);
    if discount {
        if !buy_once {
            buying = ((buying as f32) * 0.8) as i64;
        }
        if item.is_a_shop_item != 0 {
            selling = buying;
        }
    }
    // Math.Round: banker's rounding of a float (ties to even), the same as `round_ties_even`.
    let round = |v: f32| v.round_ties_even() as i64;
    if buy_once {
        buying = round(buying as f32 / adjust);
        selling = round(selling as f32 / adjust);
    } else {
        buying = round(buying as f32 * adjust);
        selling = round(selling as f32 / adjust);
    }
    if buy_once {
        buying /= 5;
        if store != 0 && buying < 1 {
            buying = 1;
        }
    }
    (selling, buying)
}

/// [`shop_in`] with the shopping settings: the happiness price adjustment and the discount of the hair feed's facts.
pub fn shop_in_priced(item: &ItemRecord, npc_shop: i32, adjust: f32, discount: bool) -> ShopIn {
    let (sell, buy) = expected_price(item, adjust, discount);
    ShopIn {
        npc_shop,
        value: item.value,
        item_type: item.type_,
        is_shop_item: item.is_a_shop_item != 0,
        buy_once: item.buy_once != 0,
        buy: item.buy != 0,
        special_currency: item.shop_special_currency,
        stack: item.stack,
        estimate_stack: item.stack as i64,
        sell_price: sell,
        buy_price: buy,
        sellback_amount: 0,
    }
}

/// The item under the mouse on a crafting surface (plan 72 round 4 item 4): the crafting window's hovered ingredient, result or grid
/// cell (`HandleCraftSlot`'s `ItemSlot.MouseHover(recipe.createItem, 41)`, `HoverOverCraftingItemButton`, `DrawRecipeSlot`), else the pip
/// list's recipe or ingredient. The grid index of `CraftingPanelOut::hovered_grid` is the book index (`state.seen[k]`), `shown` is the
/// book index of the detail. The record is `SetDefaults(type)` with the recipe's stack (`createItem` is a clone of the result item).
pub fn recipe_hover_record(
    book: &terraria_rs::item::recipe::RecipeBook,
    crafting: Option<&trs_ui::crafting::CraftingPanelOut>,
    pips: Option<(usize, Option<usize>)>,
) -> Option<ItemRecord> {
    let pick = |r: usize, material: Option<usize>, result: bool| {
        let e = book.entries.get(r)?;
        match (material, result) {
            (Some(j), _) => e.ingredients.get(j).copied(),
            (None, true) => Some(e.result),
            (None, false) => Some(e.result),
        }
    };
    let (ty, stack) = match crafting {
        Some(c) if c.hovered_material.is_some() => pick(c.shown?, c.hovered_material, false),
        Some(c) if c.hovered_result => pick(c.shown?, None, true),
        Some(c) if c.hovered_grid.is_some() => pick(c.hovered_grid?, None, false),
        _ => pips.and_then(|(r, m)| pick(r, m, false)),
    }?;
    let mut rec = crate::item_defaults::defaults_for(ty)?;
    rec.stack = stack;
    Some(rec)
}

/// `Lang.inter[15..18]` and `Lang.tip[49..51]`.
pub fn shop_text(loc: &Localization) -> ShopText {
    let t = LocText { loc };
    ShopText { units: [t.inter(15), t.inter(16), t.inter(17), t.inter(18)], tip_sell: t.tip(49), tip_buy: t.tip(50), tip_none: t.tip(51), medals: t.value("Currency.DefenderMedals_PriceText", &[]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shop_text_keys_are_the_legacy_interface_and_tooltip_arrays() {
        // `LineText::inter(i)` is `LegacyInterface.i` and `tip(i)` is `LegacyTooltip.i` (Lang.inter / Lang.tip).
        struct K;
        impl LineText for K {
            fn value(&self, key: &str, _: &[i64]) -> String {
                key.to_string()
            }
            fn value_named(&self, key: &str, _: &str) -> String {
                key.to_string()
            }
            fn hover_name(&self, _: &ItemRecord, _: i32) -> String {
                String::new()
            }
            fn item_name(&self, _: i32) -> String {
                String::new()
            }
            fn item_tooltip(&self, _: i32) -> Vec<String> {
                Vec::new()
            }
        }
        assert_eq!(K.inter(15), "LegacyInterface.15");
        assert_eq!(K.tip(51), "LegacyTooltip.51");
    }

    /// Player.cs 54117-54148: melee reads meleeDamage; a ranged weapon that uses arrows (ammo 40) reads bowEffectiveDamage, one that
    /// uses bullets (97) gunEffectiveDamage, otherwise rangedDamage; magic and summon their own; anything else is 1.
    #[test]
    fn the_weapon_damage_multiplier_picks_the_class_value_of_vanilla() {
        let mut snap = Snapshot::default();
        snap.ui.melee_damage = 1.5;
        snap.ui.ranged_damage = 1.25;
        snap.ui.bow_damage = 1.75;
        snap.ui.gun_damage = 1.125;
        snap.ui.magic_damage = 2.0;
        snap.ui.summon_damage = 2.5;
        let mut it = ItemRecord::new_item();
        assert_eq!(weapon_damage_multiplier(&snap, &it), 1.0, "a non-weapon");
        it.melee = 1;
        assert_eq!(weapon_damage_multiplier(&snap, &it), 1.5);
        it.melee = 0;
        it.ranged = 1;
        it.use_ammo = 40;
        assert_eq!(weapon_damage_multiplier(&snap, &it), 1.75, "arrows: bowEffectiveDamage");
        it.use_ammo = 97;
        assert_eq!(weapon_damage_multiplier(&snap, &it), 1.125, "bullets: gunEffectiveDamage");
        it.use_ammo = 0;
        assert_eq!(weapon_damage_multiplier(&snap, &it), 1.25);
        it.ranged = 0;
        it.magic = 1;
        assert_eq!(weapon_damage_multiplier(&snap, &it), 2.0);
        it.magic = 0;
        it.summon = 1;
        assert_eq!(weapon_damage_multiplier(&snap, &it), 2.5);
    }

    /// The real English tables (skipped without the install): type 1 is the Iron Pickaxe, it reads "Iron Pickaxe", with a prefix of 1 ("Large") the affix name is "Large Iron Pickaxe", and a stack of 3 adds
    /// " (3)" (`Item.AffixName`, `Item.GetHoverName`); the shop's coin names and `Lang.tip[49]`.
    #[test]
    fn the_real_english_names_and_shop_texts() {
        let Some(dir) = trs_assets::root::data_dir().map(|d| d.join("lang").join("en-US")) else { return };
        let Ok(loc) = trs_lang::data::load_english(&dir) else { return };
        let t = LocText { loc: &loc };
        let mut it = ItemRecord::new_item();
        it.type_ = 1;
        assert_eq!(t.item_name(1), "Iron Pickaxe");
        assert_eq!(t.hover_name(&it, 1), "Iron Pickaxe");
        it.prefix = 1;
        assert_eq!(t.hover_name(&it, 3), "Large Iron Pickaxe (3)");
        let st = shop_text(&loc);
        assert_eq!(st.units, ["platinum", "gold", "silver", "copper"].map(String::from));
        assert!(!st.tip_sell.is_empty() && !st.tip_buy.is_empty() && !st.tip_none.is_empty());
    }

    /// Hand case on the real recipe book: the first recipe of the book makes some item; the grid hover reads the book index, a hovered
    /// ingredient reads the shown recipe's ingredient with its stack, and nothing hovered gives none.
    #[test]
    fn the_recipe_hover_picks_the_result_or_the_ingredient_of_the_shown_recipe() {
        let Ok(book) = terraria_rs::item::recipe::RecipeBook::build() else { return };
        let e = &book.entries[0];
        let (rt, rs) = e.result;
        let grid = trs_ui::crafting::CraftingPanelOut { hovered_grid: Some(0), ..Default::default() };
        let r = recipe_hover_record(&book, Some(&grid), None).expect("the grid cell");
        let (t, st) = (r.type_, r.stack);
        assert_eq!((t, st), (rt, rs));
        let mat = trs_ui::crafting::CraftingPanelOut { shown: Some(0), hovered_material: Some(0), ..Default::default() };
        let r = recipe_hover_record(&book, Some(&mat), None).expect("the ingredient");
        let (t, st) = (r.type_, r.stack);
        assert_eq!((t, st), e.ingredients[0]);
        assert!(recipe_hover_record(&book, Some(&trs_ui::crafting::CraftingPanelOut::default()), None).is_none());
        let r = recipe_hover_record(&book, None, Some((0, None))).expect("the pip list");
        let t = r.type_;
        assert_eq!(t, rt);
    }

    #[test]
    fn the_expected_price_follows_the_happiness_adjustment_and_the_discount() {
        let mut it = terraria_rs::item_record::ItemRecord::new_item();
        it.value = 1000;
        it.shop_special_currency = -1;
        assert_eq!(expected_price(&it, 1.0, false), (1000, 1000));
        // Happy town NPC (0.9): buy 900, sell 1000 / 0.9 = 1111.
        assert_eq!(expected_price(&it, 0.9, false), (1111, 900));
        // Discount: buy 800; a shop item sells at the discounted price.
        assert_eq!(expected_price(&it, 1.0, true).1, 800);
        it.is_a_shop_item = 1;
        assert_eq!(expected_price(&it, 1.0, true), (800, 800));
        it.buy_once = 1;
        it.is_a_shop_item = 0;
        assert_eq!(expected_price(&it, 1.0, false).1, 200);
    }

    #[test]
    fn the_shop_inputs_follow_the_record() {
        let mut it = ItemRecord::new_item();
        it.type_ = 3;
        it.stack = 5;
        it.value = 120;
        it.buy = 1;
        it.is_a_shop_item = 1;
        let s = shop_in(&it, 4);
        assert_eq!((s.npc_shop, s.value, s.stack, s.estimate_stack, s.sell_price, s.buy_price), (4, 120, 5, 5, 120, 120));
        assert!(s.buy && s.is_shop_item && !s.buy_once);
        let sc = it.shop_special_currency;
        assert_eq!(s.special_currency, sc);
    }
}
