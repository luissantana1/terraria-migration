//! The item tooltip lines (plan 70, 8e1d-8e1e): vanilla's `MouseText_DrawItemTooltip_GetLinesInfo` (Main.cs 20835-21242), parts 1
//! and 2. Part 1 (20835-21013): the name, the loadout and favourite lines, social, the damage line, the crit line, the use speed
//! and the knockback. Part 2 (21014-21242): fishing, bait, equip, tile wand, quest, vanity, defence and tools, heal, mana, buffs,
//! material, wiring, the item's own `ToolTip` lines, the world notes, the buff duration, the yoyo logo, expert and master.
//! Part 3 (the prefix, 21243-21568) is 8e1f and is not here.
//!
//! Pure: the record (`ItemRecord`; the caller passes a copy, so a hover item's knockback is already changed by the caller), the
//! player and world values the lines read (`LineEnv`), and the English strings (`LineText`, resolved by the caller from `trs_lang`).
//! Every line is white except line 0 (the name, `name_color`, which the shell's `name_line` gives). The buffer mirrors vanilla's
//! `toolTipLine` and `numLines`: a write at an index below the count overwrites, and `numLines--` moves the count back.
//!
//! Not in this module: the shop lines (`item_tooltip::add_shop_lines`, appended by the shell after this), the crafting lines
//! (8d6, a port stop), and the buff tooltip (8e1g).

use terraria_rs::content_sets;
use terraria_rs::item::id_sets::RAPID_ATTACK_BONUS_DAMAGE;
use terraria_rs::item_record::ItemRecord;

use crate::chat::Rgba;
use crate::item_lines_part2::part2;
use crate::item_lines_part3::{part3, SetBonusText, Sacrifice};
use crate::item_tooltip::{LineKind, TooltipLine, TooltipLines};
use crate::mouse_text::MouseTextError;

/// `AmmoID.Arrow` (AmmoID.cs 116).
const AMMO_ARROW: i32 = 40;
/// `AmmoID.Stake` (AmmoID.cs 142).
const AMMO_STAKE: i32 = 1836;

/// The English strings the lines read. The caller resolves them with `trs_lang` (the Lang key names of vanilla; the legacy
/// arrays are `LegacyTooltip.N` for `Lang.tip[N]`, `LegacyInterface.N` for `Lang.inter[N]` and `LegacyMisc.N` for `Lang.misc[N]`).
pub trait LineText {
    /// `Language.GetTextValue(key, args)`: the formatted value (`args` are the integer arguments, in order).
    fn value(&self, key: &str, args: &[i64]) -> String;
    /// `Language.GetTextValue(key, name)` with a string argument (the teammate's name).
    fn value_named(&self, key: &str, name: &str) -> String;
    /// `Lang.tip[i].Value`.
    fn tip(&self, i: usize) -> String {
        self.value(&format!("LegacyTooltip.{i}"), &[])
    }
    /// `Lang.inter[i].Value`.
    fn inter(&self, i: usize) -> String {
        self.value(&format!("LegacyInterface.{i}"), &[])
    }
    /// `Lang.misc[i].Value`.
    fn misc(&self, i: usize) -> String {
        self.value(&format!("LegacyMisc.{i}"), &[])
    }
    /// `Item.GetHoverName(item, stack)`: the affix name, and ` (stack)` when the stack is above 1.
    fn hover_name(&self, item: &ItemRecord, stack: i32) -> String;
    /// `Lang.GetItemNameValue(type)`.
    fn item_name(&self, ty: i32) -> String;
    /// The item's `ToolTip` lines (`ItemTooltip.GetLine(i)` for `i < Lines`); empty when the item has none.
    fn item_tooltip(&self, ty: i32) -> Vec<String>;
}

/// Whether the item is in a loadout the player can share from (`canLoadoutShareAt[tooltipContext]`, with the context >= 0), and
/// for the shared case the loadout it came from (`ItemSlot.GetSharedLoadoutItem`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loadout {
    Outside,
    Inside { shared_from: Option<i32> },
}

/// The player values the lines read (`LocalPlayer` and `player[myPlayer]`). Not in the snapshot (decision needed, plan 70 8e1d):
/// the damage and crit values are the caller's until the user names the fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerLineStats {
    /// `LocalPlayer.GetWeaponDamageMultiplier(item)` for the item in hand (the caller evaluates it for this item).
    pub weapon_damage_multiplier: f32,
    /// `player.rapidAttackBonus` (read only: `ApplyRapidAttackBonus` with `increaseBonus` false).
    pub rapid_attack_bonus: f32,
    /// `player.meleeCrit`, `rangedCrit`, `magicCrit`.
    pub melee_crit: i32,
    pub ranged_crit: i32,
    pub magic_crit: i32,
    /// `LocalPlayer.inventory[selectedItem].crit` and `.type`: the held item.
    pub held_crit: i32,
    pub held_type: i32,
    /// `player.revolverCritChanceBonus` (only for the revolver, type 2269).
    pub revolver_crit_bonus: i32,
    /// `player.minionKB`.
    pub minion_kb: f32,
    /// `player.magicQuiver`.
    pub magic_quiver: bool,
    /// `player.stealth`.
    pub stealth: f32,
    /// `player.spaceGun` and `player.manaCost`.
    pub space_gun: bool,
    pub mana_cost: f32,
    /// `player[myPlayer].HasItem(905)` (the ammo-less weapons of types 71-74 need it).
    pub has_item_905: bool,
    /// `player.downedDD2EventAnyDifficulty`.
    pub downed_dd2_any: bool,
}

/// The world values the lines read (`Main` and `NPC` statics, the world flags, the seed).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldLineFlags {
    /// `Main.expertMode`.
    pub expert_mode: bool,
    /// `NPC.downedPlantBoss`.
    pub downed_plant_boss: bool,
    /// `Main.tenthAnniversaryWorld`, `Main.getGoodWorld`, `SpecialSeedFeatures.Mechdusa`.
    pub tenth_anniversary_world: bool,
    pub get_good_world: bool,
    pub mechdusa: bool,
    /// `Main.npcShop` (0 for no shop).
    pub npc_shop: i32,
}

/// Everything `GetLinesInfo` reads besides the record and the strings.
#[derive(Clone, Debug, PartialEq)]
pub struct LineEnv {
    /// `ItemSlot.EstimateDisplayStack(item)`: the stack the name shows.
    pub display_stack: i32,
    /// The colour of line 0 (`item_tooltip::item_name_color(tooltip_rare(rare, expert), diff, env)`, the shell's `name_line`).
    pub name_color: Rgba,
    pub loadout: Loadout,
    /// `LocalPlayer.chest != -1 && ChestUI.IsBlockedFromTransferIntoChest(item, container)`.
    pub chest_blocked: bool,
    pub player: PlayerLineStats,
    pub world: WorldLineFlags,
    /// `oldKB`: the knockback the shell passes to `GetLinesInfo` (a caller value; read by the prefix knockback line, part 3).
    pub old_kb: f32,
    /// `tooltipPrefixComparisonItem` for the item's type: `SetDefaults(item.type)`, the caller's value. Required when the item has a
    /// prefix (a port stop otherwise).
    pub prefix_base: Option<ItemRecord>,
    /// `Player.Settings.ShowLoadoutShareHint` (a client setting).
    pub show_loadout_share_hint: bool,
    /// The armour set tooltip, required when the item is a set piece (`in_armor_set`). The caller resolves the text.
    pub armor_set_text: Option<SetBonusText>,
    /// The journey sacrifice state of the item.
    pub sacrifice: Sacrifice,
    /// `item.BestiaryNotes` (a caller value; each line of it is a tooltip line).
    pub bestiary_notes: Option<String>,
}

/// The line buffer: `toolTipLine` (`text`) and `numLines` (`n`). Line 0 is the name, so `n` starts at 1 (the shell's `numLines = 1`).
pub(crate) struct Buf {
    text: Vec<String>,
    /// `lineColors[i]` where a part sets it; `None` is white (the default of `TooltipLine::white`).
    color: Vec<Option<Rgba>>,
    n: usize,
}

impl Buf {
    pub(crate) fn new(name: String) -> Buf {
        Buf { text: vec![name], color: vec![None], n: 1 }
    }
    /// `toolTipLine[numLines] = s`, with the line's colour left white.
    pub(crate) fn put(&mut self, s: String) {
        self.put_with(s, None);
    }
    /// `toolTipLine[numLines] = s; lineColors[numLines] = c`.
    pub(crate) fn put_colored(&mut self, s: String, c: Rgba) {
        self.put_with(s, Some(c));
    }
    fn put_with(&mut self, s: String, c: Option<Rgba>) {
        if self.n < self.text.len() {
            self.text[self.n] = s;
            self.color[self.n] = c;
        } else {
            self.text.push(s);
            self.color.push(c);
        }
    }
    /// `toolTipLine[numLines] = s; lineColors[numLines] = c; numLines++;`.
    pub(crate) fn add_colored(&mut self, s: String, c: Rgba) {
        self.put_colored(s, c);
        self.next();
    }
    /// `numLines++`.
    pub(crate) fn next(&mut self) {
        self.n += 1;
    }
    /// `numLines--`. Vanilla indexes -1 at most in a case no item reaches (see the 5334 branch in part 2); saturates here.
    pub(crate) fn back(&mut self) {
        self.n = self.n.saturating_sub(1);
    }
    /// `toolTipLine[numLines] = s; numLines++;`.
    pub(crate) fn add(&mut self, s: String) {
        self.put(s);
        self.next();
    }
    /// `numLines` (the index the next line gets).
    pub(crate) fn count(&self) -> usize {
        self.n
    }
    /// The lines below `numLines`, with their colours (`None` is white).
    pub(crate) fn finish(mut self) -> Vec<(String, Option<Rgba>)> {
        self.text.truncate(self.n);
        self.color.truncate(self.n);
        self.text.into_iter().zip(self.color).collect()
    }
}

/// `ItemID.Sets.ToolTipDamageMultiplier` (ItemID.cs 252): the default 1, and the ten items that differ.
pub fn tooltip_damage_multiplier(ty: i32) -> f32 {
    const TABLE: [(i32, f32); 10] = [
        (162, 2.0),
        (163, 2.0),
        (220, 2.0),
        (389, 2.0),
        (801, 2.0),
        (1259, 2.0),
        (4272, 2.0),
        (5011, 2.0),
        (5012, 2.0),
        (5526, 2.0),
    ];
    TABLE.iter().find(|e| e.0 == ty).map_or(1.0, |e| e.1)
}

/// `LocalPlayer.ApplyRapidAttackBonus(damage, type)` (Player.cs 18365), read only.
fn apply_rapid_attack_bonus(damage: i32, ty: i32, bonus: f32) -> i32 {
    if RAPID_ATTACK_BONUS_DAMAGE.get(ty) == 0 {
        return damage;
    }
    let mut num3 = bonus;
    if num3 > 0.5f32 {
        num3 = 0.5f32;
    }
    (damage as f32 * (1f32 + num3)) as i32
}

/// The crit of the item for the lines (`GetVisualCritChance`, Item.cs 638): its `crit`, and the revolver's bonus clamped to 0-100.
fn visual_crit(it: &ItemRecord, p: &PlayerLineStats) -> i32 {
    let mut num = it.crit;
    if it.type_ == 2269 && p.revolver_crit_bonus > 0 {
        num = (num + p.revolver_crit_bonus).clamp(0, 100);
    }
    num
}

/// Part 1 (Main.cs 20835-21013). Returns whether the item is in a loadout (`flag`, read by part 2).
pub(crate) fn part1(b: &mut Buf, it: &ItemRecord, env: &LineEnv, text: &dyn LineText) -> bool {
    let p = &env.player;
    let ty = it.type_;
    let in_loadout = matches!(env.loadout, Loadout::Inside { .. });
    match env.loadout {
        Loadout::Inside { shared_from: Some(slot) } => {
            b.add(text.value("UI.ItemLoadoutSharedFrom", &[slot as i64 + 1]));
        }
        Loadout::Inside { shared_from: None } => {
            if it.favorited != 0 {
                b.add(text.value("UI.ItemLoadoutShared", &[]));
            }
        }
        Loadout::Outside => {
            if it.favorited != 0 {
                b.add(text.tip(56));
                b.add(text.tip(57));
                if env.chest_blocked {
                    b.add(text.value("UI.ItemCannotBePlacedInsideItself", &[]));
                }
            }
        }
    }
    if it.social != 0 && it.vanity == 0 && it.has_vanity_effects == 0 {
        b.add(text.tip(61));
    }
    let weapon_gate = it.not_ammo == 0 || it.use_style != 0;
    let type_gate = ty < 71 || ty > 74 || p.has_item_905;
    if it.damage > 0 && weapon_gate && type_gate {
        // float damage = (int)((float)damage * ToolTipDamageMultiplier); the rapid bonus; then the shown value
        let mut damage = (it.damage as f32 * tooltip_damage_multiplier(ty)) as i32;
        if RAPID_ATTACK_BONUS_DAMAGE.get(ty) != 0 {
            damage = apply_rapid_attack_bonus(damage, ty, p.rapid_attack_bonus);
        }
        let shown = (p.weapon_damage_multiplier * damage as f32 + 5e-6f32) as i32;
        let suffix = if let Some(title) = terraria_rs::item::modded::class_title(ty) {
            format!(" {title}")
        } else if it.melee != 0 {
            text.tip(2)
        } else if it.ranged != 0 {
            text.tip(3)
        } else if it.magic != 0 {
            text.tip(4)
        } else if it.summon != 0 {
            text.tip(53)
        } else {
            text.tip(55)
        };
        b.add(format!("{shown}{suffix}"));

        let visual = visual_crit(it, p) + terraria_rs::item::modded::bonus(ty).1;
        if it.melee != 0 {
            let num2 = p.melee_crit - p.held_crit + visual;
            b.add(format!("{num2}{}", text.tip(5)));
        } else if it.ranged != 0 {
            let num3 = p.ranged_crit - p.held_crit + visual;
            b.add(format!("{num3}{}", text.tip(5)));
        } else if it.magic != 0 {
            let num4 = p.magic_crit - p.held_crit + visual;
            b.add(format!("{num4}{}", text.tip(5)));
        }

        if it.use_style != 0 && (it.summon == 0 || (it.shoot >= 0 && content_sets::projectile::IS_A_WHIP.get(it.shoot) != 0)) {
            let ua = it.use_animation;
            let idx = if ua <= 8 {
                6
            } else if ua <= 20 {
                7
            } else if ua <= 25 {
                8
            } else if ua <= 30 {
                9
            } else if ua <= 35 {
                10
            } else if ua <= 45 {
                11
            } else if ua <= 55 {
                12
            } else {
                13
            };
            b.add(text.tip(idx));
        }

        let mut kb = it.knock_back;
        if it.summon != 0 {
            kb += p.minion_kb;
        }
        if (p.magic_quiver && it.use_ammo == AMMO_ARROW) || it.use_ammo == AMMO_STAKE {
            kb = ((kb * 1.1f32) as i32) as f32;
        }
        if p.held_type == 3106 && ty == 3106 {
            kb += kb * (1f32 - p.stealth);
        }
        let idx = if kb == 0f32 {
            14
        } else if kb <= 1.5f32 {
            15
        } else if kb <= 3f32 {
            16
        } else if kb <= 4f32 {
            17
        } else if kb <= 6f32 {
            18
        } else if kb <= 7f32 {
            19
        } else if kb <= 9f32 {
            20
        } else if kb <= 11f32 {
            21
        } else {
            22
        };
        b.add(text.tip(idx));
    }
    in_loadout
}

/// `MouseText_DrawItemTooltip_GetLinesInfo` (Main.cs 20835-21242): the lines of the item, in vanilla's order. Line 0 is the name.
/// The line kinds are `Name` for line 0 and `Plain` otherwise; part 2 sets `YoyoLogo` on the logo line.
///
/// Parts 1 to 3 in vanilla's order. `Err` is a port stop (`MouseTextError::Blocked`): a caller input the item needs is missing
/// (the prefix comparison item, the armour set text, the journey sacrifice state), so the lines would not be vanilla's.
pub fn get_lines_info(item: &ItemRecord, env: &LineEnv, text: &dyn LineText) -> Result<TooltipLines, MouseTextError> {
    let it = *item;
    let mut b = Buf::new(text.hover_name(&it, env.display_stack));
    let in_loadout = part1(&mut b, &it, env, text);
    let yoyo_logo = part2(&mut b, &it, env, text, in_loadout);
    part3(&mut b, &it, env, text)?;
    let lines = b
        .finish()
        .into_iter()
        .enumerate()
        .map(|(i, (s, c))| {
            if i == 0 {
                TooltipLine { text: s, color: env.name_color, kind: LineKind::Name }
            } else if i as i32 == yoyo_logo {
                TooltipLine::white(&s, LineKind::YoyoLogo)
            } else {
                TooltipLine { text: s, color: c.unwrap_or([255, 255, 255, 255]), kind: LineKind::Plain }
            }
        })
        .collect();
    Ok(TooltipLines { lines })
}

#[cfg(test)]
pub(crate) mod test_text {
    use super::*;

    /// Test strings: the key itself, with the integer arguments in brackets (`GameUI.BaitPower[20]`). The English is the caller's.
    pub struct Keys;

    impl LineText for Keys {
        fn value(&self, key: &str, args: &[i64]) -> String {
            if args.is_empty() {
                key.to_string()
            } else {
                format!("{key}{args:?}")
            }
        }
        fn value_named(&self, key: &str, name: &str) -> String {
            format!("{key}[{name}]")
        }
        fn hover_name(&self, item: &ItemRecord, stack: i32) -> String {
            let ty = item.type_;
            format!("HOVER:{ty}:{stack}")
        }
        fn item_name(&self, ty: i32) -> String {
            format!("ITEM:{ty}")
        }
        fn item_tooltip(&self, ty: i32) -> Vec<String> {
            if ty == 1533 {
                vec!["TT0".to_string(), "TT1".to_string()]
            } else {
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_text::Keys;
    use super::*;

    fn item(ty: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = ty;
        r
    }

    fn env() -> LineEnv {
        LineEnv {
            display_stack: 1,
            name_color: [1, 2, 3, 255],
            loadout: Loadout::Outside,
            chest_blocked: false,
            player: PlayerLineStats { weapon_damage_multiplier: 1.0, ..Default::default() },
            world: WorldLineFlags::default(),
            old_kb: 0.0,
            prefix_base: None,
            show_loadout_share_hint: false,
            armor_set_text: None,
            sacrifice: Sacrifice::NotJourney,
            bestiary_notes: None,
        }
    }

    /// The text of each line, in order (colours are checked by their own test).
    fn texts(lines: &TooltipLines) -> Vec<String> {
        lines.lines.iter().map(|l| l.text.clone()).collect()
    }

    fn run(it: &ItemRecord, e: &LineEnv) -> Vec<String> {
        texts(&get_lines_info(it, e, &Keys).unwrap())
    }

    #[test]
    fn melee_sword_damage_crit_use_and_knockback() {
        // damage 20, melee, useAnimation 25 (tip 8), knockBack 4.5 (<= 6: tip 18), crit 4 + meleeCrit 4 - held 0 = 8
        let mut it = item(1);
        it.damage = 20;
        it.melee = 1;
        it.use_style = 1;
        it.use_animation = 25;
        it.knock_back = 4.5;
        it.crit = 4;
        let mut e = env();
        e.player.melee_crit = 4;
        assert_eq!(run(&it, &e), vec!["HOVER:1:1", "20LegacyTooltip.2", "8LegacyTooltip.5", "LegacyTooltip.8", "LegacyTooltip.18"]);
    }

    #[test]
    fn melee_damage_multiplier_and_rapid_bonus_apply_before_the_shown_value() {
        // ToolTipDamageMultiplier 2 for type 162: 10 * 2 = 20; rapid is not set for 162, so 20 * 1.0 = 20
        let mut it = item(162);
        it.damage = 10;
        it.melee = 1;
        let e = env();
        assert_eq!(run(&it, &e), vec!["HOVER:162:1", "20LegacyTooltip.2", "0LegacyTooltip.5", "LegacyTooltip.14"]);
    }

    #[test]
    fn rapid_attack_bonus_adds_up_to_half_for_the_listed_items() {
        // type 672 is in RapidAttackBonusDamage; bonus 0.25: 40 * 1.25 = 50 (no multiplier for 672)
        let mut it = item(672);
        it.damage = 40;
        it.melee = 1;
        let mut e = env();
        e.player.rapid_attack_bonus = 0.25;
        assert_eq!(run(&it, &e)[1], "50LegacyTooltip.2");
        // a bonus above 0.5 counts as 0.5: 40 * 1.5 = 60
        e.player.rapid_attack_bonus = 0.9;
        assert_eq!(run(&it, &e)[1], "60LegacyTooltip.2");
    }

    #[test]
    fn ranged_bow_uses_the_ranged_crit_and_the_knockback_band() {
        // damage 12, ranged, useStyle 1, useAnimation 30 (tip 9), knockBack 3 (<= 3: tip 16), crit 4 + rangedCrit 4 - held 0 = 8
        let mut it = item(3);
        it.damage = 12;
        it.ranged = 1;
        it.use_style = 1;
        it.use_animation = 30;
        it.knock_back = 3.0;
        it.crit = 4;
        let mut e = env();
        e.player.ranged_crit = 4;
        assert_eq!(run(&it, &e), vec!["HOVER:3:1", "12LegacyTooltip.3", "8LegacyTooltip.5", "LegacyTooltip.9", "LegacyTooltip.16"]);
    }

    #[test]
    fn magic_staff_uses_the_magic_crit_and_no_knockback_is_tip_14() {
        let mut it = item(4);
        it.damage = 20;
        it.magic = 1;
        it.use_style = 1;
        it.use_animation = 30;
        let mut e = env();
        e.player.magic_crit = 4;
        assert_eq!(run(&it, &e), vec!["HOVER:4:1", "20LegacyTooltip.4", "4LegacyTooltip.5", "LegacyTooltip.9", "LegacyTooltip.14"]);
    }

    #[test]
    fn summon_staff_has_no_use_speed_line_and_adds_minion_knockback() {
        // summon, shoot 0 (not a whip): no use line; knockBack 2 + minionKB 1.5 = 3.5 (<= 4: tip 17)
        let mut it = item(5);
        it.damage = 15;
        it.summon = 1;
        it.use_style = 1;
        it.knock_back = 2.0;
        it.shoot = 0;
        let mut e = env();
        e.player.minion_kb = 1.5;
        assert_eq!(run(&it, &e), vec!["HOVER:5:1", "15LegacyTooltip.53", "LegacyTooltip.17"]);
    }

    #[test]
    fn whip_keeps_the_use_speed_line() {
        // shoot 841 is a whip: the use line (useAnimation 20: tip 7) is kept; no crit line for a summon
        let mut it = item(6);
        it.damage = 25;
        it.summon = 1;
        it.use_style = 1;
        it.use_animation = 20;
        it.knock_back = 2.5;
        it.shoot = 841;
        assert_eq!(run(&it, &env()), vec!["HOVER:6:1", "25LegacyTooltip.53", "LegacyTooltip.7", "LegacyTooltip.16"]);
    }

    #[test]
    fn ammo_arrow_is_a_ranged_weapon_line_with_no_use_line() {
        // damage 4, ranged, notAmmo 0 (the damage line shows); use style 0; knockBack 1.5 (tip 15); rangedCrit 4
        let mut it = item(40);
        it.damage = 4;
        it.ranged = 1;
        it.knock_back = 1.5;
        let mut e = env();
        e.player.ranged_crit = 4;
        assert_eq!(run(&it, &e), vec!["HOVER:40:1", "4LegacyTooltip.3", "4LegacyTooltip.5", "LegacyTooltip.15"]);
    }

    #[test]
    fn ammo_less_weapon_types_need_item_905() {
        // types 71-74 with a damage: the damage line only with HasItem(905)
        let mut it = item(72);
        it.damage = 1;
        it.melee = 1;
        let mut e = env();
        assert_eq!(run(&it, &e), vec!["HOVER:72:1"]);
        e.player.has_item_905 = true;
        assert_eq!(run(&it, &e), vec!["HOVER:72:1", "1LegacyTooltip.2", "0LegacyTooltip.5", "LegacyTooltip.14"]);
    }

    #[test]
    fn favourite_lines_and_the_chest_block() {
        let mut it = item(7);
        it.favorited = 1;
        let mut e = env();
        assert_eq!(run(&it, &e), vec!["HOVER:7:1", "LegacyTooltip.56", "LegacyTooltip.57"]);
        e.chest_blocked = true;
        assert_eq!(run(&it, &e), vec!["HOVER:7:1", "LegacyTooltip.56", "LegacyTooltip.57", "UI.ItemCannotBePlacedInsideItself"]);
    }

    #[test]
    fn loadout_lines_replace_the_favourite_lines() {
        let mut it = item(8);
        it.favorited = 1;
        it.tooltip_context = 2;
        let mut e = env();
        e.loadout = Loadout::Inside { shared_from: Some(2) };
        assert_eq!(run(&it, &e), vec!["HOVER:8:1", "UI.ItemLoadoutSharedFrom[3]"]);
        e.loadout = Loadout::Inside { shared_from: None };
        assert_eq!(run(&it, &e), vec!["HOVER:8:1", "UI.ItemLoadoutShared"]);
        it.favorited = 0;
        assert_eq!(run(&it, &e), vec!["HOVER:8:1"]);
    }

    #[test]
    fn social_line_needs_no_vanity_flags() {
        let mut it = item(9);
        it.social = 1;
        assert_eq!(run(&it, &env()), vec!["HOVER:9:1", "LegacyTooltip.61"]);
        // a vanity item: no social line; part 2 adds its own vanity line (tip 24)
        it.vanity = 1;
        assert_eq!(run(&it, &env()), vec!["HOVER:9:1", "LegacyTooltip.24"]);
    }

    #[test]
    fn name_line_is_white_text_with_the_name_colour_and_stack_in_the_name() {
        let it = item(10);
        let mut e = env();
        e.display_stack = 5;
        let lines = get_lines_info(&it, &e, &Keys).unwrap();
        assert_eq!(lines.lines[0], TooltipLine { text: "HOVER:10:5".to_string(), color: [1, 2, 3, 255], kind: LineKind::Name });
        assert_eq!(lines.lines.len(), 1);
    }

    #[test]
    fn a_non_weapon_with_no_damage_has_no_weapon_lines() {
        // damage 0 (the gate is `damage > 0`): nothing from part 1
        let mut it = item(11);
        it.damage = 0;
        it.melee = 1;
        it.knock_back = 9.0;
        assert_eq!(run(&it, &env()), vec!["HOVER:11:1"]);
    }
}
