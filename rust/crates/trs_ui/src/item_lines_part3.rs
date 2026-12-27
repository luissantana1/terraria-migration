//! Part 3 of the item tooltip lines (plan 70, 8e1f): vanilla's `MouseText_DrawItemTooltip_GetLinesInfo` (Main.cs 21243-21568). The
//! prefix lines (the comparison with `SetDefaults(type)`, then the prefix's own lines 62-80), the armour set bonus tooltip (the
//! `if (true)` block), the loadout share hint, the creative (journey) sacrifice lines and the bestiary notes. The shared buffer and
//! the strings are in `item_lines`; parts 1 and 2 are there too.
//!
//! Caller inputs (in `LineEnv`, not computed here): the comparison item (`SetDefaults(item.type)`, `prefix_base`), `oldKB`
//! (`old_kb`), the armour set tooltip text and its complete flag (`armor_set_text`; the set membership IS read here, from the
//! generated set table), the journey sacrifice state (`sacrifice`), the client setting `ShowLoadoutShareHint`, and the item's
//! `BestiaryNotes` (`bestiary_notes`). A caller input that is missing where the item needs it is a port stop (`Blocked`).
//!
//! Colours: vanilla's `color` (190,120,120) for a loss and `color2` (120,190,120) for a gain (`loss` below). The mana line is the one
//! inverted case (`num10 > 0 ? color : color2`), kept as vanilla.
//!
//! Gaps (named in the 8e1f status): a zero base in a percentage gives inf or NaN in vanilla's double arithmetic (written here as
//! "Infinity" or "NaN", not checked against C#); the bestiary note lines keep a stale colour in vanilla (white here); the
//! comparison item is the caller's `SetDefaults` result, not vanilla's cached `tooltipPrefixComparisonItem` (same value when the type
//! matches, as vanilla's cache does not change the fields).

use terraria_rs::item_record::ItemRecord;
use terraria_rs::player::set_table::SET_ENTRIES;

use crate::chat::Rgba;
use crate::item_lines::{Buf, LineEnv, LineText, Loadout};
use crate::mouse_text::MouseTextError;

/// `color` (Main.cs 20836): a loss.
const LOSS: Rgba = [190, 120, 120, 255];
/// `color2` (Main.cs 20837): a gain.
const GAIN: Rgba = [120, 190, 120, 255];
/// `new Color(130, 130, 130, 190)`: a set piece that is not worn (Main.cs 21491-21535).
const SET_SINGLE: Rgba = [130, 130, 130, 190];
/// `new Color(130, 130, 130)`: a worn set that is not complete (Main.cs 21298).
const SET_GREY: Rgba = [130, 130, 130, 255];
/// `Color.LimeGreen`: a complete worn set.
const LIME_GREEN: Rgba = [50, 205, 50, 255];
/// `OurFavoriteColor` (255, 231, 69) at alpha 190 (Main.cs 21539).
const SHARE_HINT: Rgba = [255, 231, 69, 190];
/// `Colors.JourneyMode` = `Color.Lerp(Color.HotPink, Color.White, 0.1f)` (ID/Colors.cs 41). The value is worked out by hand (the
/// XNA truncation of the 0.1 lerp is assumed); see the 8e1f gaps.
const JOURNEY_MODE: Rgba = [255, 120, 187, 255];

/// The contexts of the creative sacrifice lines (Main.cs 21541-21542).
const SACRIFICE_CONTEXTS: [i32; 17] = [0, 2, 1, 3, 4, 32, 15, 6, 22, 35, 7, 5, 29, 34, 41, 42, 43];

/// The armour set tooltip the caller resolves: `GetTooltipForSinglePiece` (not worn) or `GetTooltipForWornArmor` (worn), and for
/// the worn case whether the set is complete (`result.Complete`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetBonusText {
    pub text: String,
    pub complete: bool,
}

/// The creative (journey) sacrifice counts of an item (`ItemSacrifices.TryGetSacrificeNumbers`, and the teammate credit).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SacrificeIn {
    pub have: i32,
    pub needed_total: i32,
    /// `TryGetTeammateUnlockCredit`: the teammate's name, when the credit exists (read only in context 29).
    pub teammate_unlock: Option<String>,
}

/// The journey sacrifice state of the item, as the caller knows it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Sacrifice {
    /// `LocalPlayer.difficulty` is not 3 (no sacrifice lines).
    #[default]
    NotJourney,
    /// Journey, but the item is not a sacrifice item (`TryGetSacrificeNumbers` is false).
    NotASacrifice,
    /// Journey and a sacrifice item: the counts.
    Numbers(SacrificeIn),
    /// Journey, and the sacrifice data is not ported: a port stop, when the item's context takes the lines.
    NotPorted,
}

/// `SetsContaining[type].Length != 0`: the item is a head, body or legs piece of an armour set (the generated set table).
pub fn in_armor_set(ty: i32) -> bool {
    ty > 0 && SET_ENTRIES.iter().any(|e| e.1 == ty || e.2 == ty || e.3 == ty)
}

/// The colour of a percentage or flat change: a loss is `color`, a gain `color2` (`num < 0.0 ? color : color2`).
fn loss(v: f64) -> Rgba {
    if v < 0.0 {
        LOSS
    } else {
        GAIN
    }
}

/// A C# double as the string concatenation writes it (`"+" + num + unit`). Infinite and NaN values are written as .NET does.
fn fmt(v: f64) -> String {
    if v.is_nan() {
        "NaN".to_string()
    } else if v.is_infinite() {
        if v > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
    } else {
        format!("{v}")
    }
}

/// `"+" + v + unit` when `v > 0.0`, else `v + unit`.
fn signed(v: f64, unit: &str) -> String {
    if v > 0.0 {
        format!("+{}{}", fmt(v), unit)
    } else {
        format!("{}{}", fmt(v), unit)
    }
}

/// The percentage change of `new` against `base` (vanilla's `num = (float)new - (float)base; num = num / (double)base * 100.0;
/// num = Math.Round(num)`). The float subtraction comes first, then the double division; `Math.Round` is to even.
fn pct(new: f32, base: f32) -> f64 {
    let diff = (new - base) as f64;
    (diff / base as f64 * 100.0).round_ties_even()
}

/// The prefix's own line (Main.cs 21376-21490): the sign, the unit's text key and its tip index.
fn prefix_own_line(prefix: u8) -> Option<(&'static str, usize)> {
    Some(match prefix {
        62 => ("+1", 25),
        63 => ("+2", 25),
        64 => ("+3", 25),
        65 => ("+4", 25),
        66 => ("+20 ", 31),
        67 => ("+2", 5),
        68 => ("+4", 5),
        69 => ("+1", 39),
        70 => ("+2", 39),
        71 => ("+3", 39),
        72 => ("+4", 39),
        73 => ("+1", 46),
        74 => ("+2", 46),
        75 => ("+3", 46),
        76 => ("+4", 46),
        77 => ("+1", 47),
        78 => ("+2", 47),
        79 => ("+3", 47),
        80 => ("+4", 47),
        _ => return None,
    })
}

/// The prefix lines (Main.cs 21243-21517): the comparison of each field with `SetDefaults(type)`, then the prefix's own line.
/// The order is vanilla's: damage, use time, crit, mana, scale, shoot speed, knockback, armour penetration, bonus tag damage,
/// then the prefix's own line.
pub(crate) fn prefix_lines(b: &mut Buf, it: &ItemRecord, env: &LineEnv, text: &dyn LineText) -> Result<(), MouseTextError> {
    if it.prefix == 0 {
        return Ok(());
    }
    let Some(base) = env.prefix_base.as_ref() else {
        return Err(MouseTextError::Blocked("the prefix comparison item (SetDefaults of the item's type: caller input LineEnv::prefix_base)"));
    };
    if base.damage != it.damage {
        let v = pct(it.damage as f32, base.damage as f32);
        b.add_colored(signed(v, &text.tip(39)), loss(v));
    }
    if base.use_animation != it.use_animation {
        // vanilla negates the rounded change (`num8 *= -1.0`): a faster weapon is a gain
        let v = -pct(it.use_animation as f32, base.use_animation as f32);
        b.add_colored(signed(v, &text.tip(40)), loss(v));
    }
    if base.crit != it.crit {
        let v = (it.crit as f32 - base.crit as f32) as f64;
        b.add_colored(signed(v, &text.tip(41)), loss(v));
    }
    if base.mana != it.mana {
        // inverted, as vanilla: a mana increase is shown in `color`
        let v = pct(it.mana as f32, base.mana as f32);
        b.add_colored(signed(v, &text.tip(42)), if v > 0.0 { LOSS } else { GAIN });
    }
    if base.scale != it.scale {
        let v = pct(it.scale, base.scale);
        b.add_colored(signed(v, &text.tip(43)), loss(v));
    }
    if base.shoot_speed != it.shoot_speed {
        let v = pct(it.shoot_speed, base.shoot_speed);
        b.add_colored(signed(v, &text.tip(44)), loss(v));
    }
    if base.knock_back != env.old_kb {
        // `oldKB` is the caller's knockback (the shell's argument); the base is the comparison item's
        let v = pct(env.old_kb, base.knock_back);
        b.add_colored(signed(v, &text.tip(45)), loss(v));
    }
    if base.armor_penetration != it.armor_penetration {
        let n = it.armor_penetration - base.armor_penetration;
        b.add_colored(text.value("CommonItemTooltip.PrefixArmorPenetration", &[n as i64]), if n < 0 { LOSS } else { GAIN });
    }
    if base.bonus_tag_damage != it.bonus_tag_damage {
        let n = it.bonus_tag_damage - base.bonus_tag_damage;
        b.add_colored(text.value("CommonItemTooltip.PrefixTagDamage", &[n as i64]), if n < 0 { LOSS } else { GAIN });
    }
    if let Some((sign, tip)) = prefix_own_line(it.prefix) {
        b.add_colored(format!("{sign}{}", text.tip(tip)), GAIN);
    }
    if let Some(own) = terraria_rs::item::modded::prefix(it.prefix.into()) {
        own.tooltip.split('\n').filter(|l| !l.is_empty()).for_each(|l| b.add_colored(l.to_string(), GAIN));
    }
    Ok(())
}

/// The armour set bonus block (Main.cs 21491-21535, `if (true)`): a set piece shows the set's tooltip in grey; worn, the set's
/// tooltip is green when complete. The text is the caller's (`LineEnv::armor_set_text`); a set piece without it is a port stop.
pub(crate) fn armor_set_line(b: &mut Buf, it: &ItemRecord, env: &LineEnv) -> Result<(), MouseTextError> {
    // A mod's set is known by its text only.
    let mods = env.armor_set_text.as_ref().is_some_and(|s| !s.text.is_empty());
    if !in_armor_set(it.type_) && !mods {
        return Ok(());
    }
    let Some(s) = env.armor_set_text.as_ref() else {
        return Err(MouseTextError::Blocked("the armour set bonus tooltip (ArmorSetBonus.GetTooltipFor..., caller input LineEnv::armor_set_text)"));
    };
    if it.worn_armor == 0 {
        b.add_colored(s.text.clone(), SET_SINGLE);
    } else {
        b.add_colored(s.text.clone(), if s.complete { LIME_GREEN } else { SET_GREY });
    }
    Ok(())
}

/// The loadout share hint (Main.cs 21536-21540): `flag2` (in a loadout, not shared, not favourited) and the client setting.
pub(crate) fn loadout_share_hint(b: &mut Buf, it: &ItemRecord, env: &LineEnv, text: &dyn LineText) {
    let flag2 = matches!(env.loadout, Loadout::Inside { shared_from: None }) && it.favorited == 0;
    if flag2 && env.show_loadout_share_hint {
        b.add_colored(text.value("UI.ItemLoadoutShareHint", &[]), SHARE_HINT);
    }
}

/// The creative (journey) sacrifice lines (Main.cs 21541-21557): the needed count, or the teammate's unlock in context 29.
pub(crate) fn sacrifice_lines(b: &mut Buf, it: &ItemRecord, env: &LineEnv, text: &dyn LineText) -> Result<(), MouseTextError> {
    // a copy: the record is packed, and a reference to its field is unaligned
    let ctx = { it.tooltip_context };
    if !SACRIFICE_CONTEXTS.contains(&ctx) {
        return Ok(());
    }
    match &env.sacrifice {
        Sacrifice::NotJourney | Sacrifice::NotASacrifice => {}
        Sacrifice::NotPorted => {
            return Err(MouseTextError::Blocked("the journey sacrifice counts (ItemSacrifices, not ported)"));
        }
        Sacrifice::Numbers(s) => {
            if s.have < s.needed_total {
                let n = (s.needed_total - s.have) as i64;
                b.add_colored(text.value("CommonItemTooltip.CreativeSacrificeNeeded", &[n]), JOURNEY_MODE);
            } else if ctx == 29 {
                if let Some(name) = &s.teammate_unlock {
                    b.add_colored(text.value_named("CommonItemTooltip.ItemUnlockedByTeammate", name), JOURNEY_MODE);
                }
            }
        }
    }
    Ok(())
}

/// The bestiary notes (Main.cs 21558-21568): each line of the note is a line of its own; a blank note adds nothing.
pub(crate) fn bestiary_note_lines(b: &mut Buf, env: &LineEnv) {
    if let Some(notes) = &env.bestiary_notes {
        if !notes.trim().is_empty() {
            for line in notes.split('\n') {
                b.add(line.to_string());
            }
        }
    }
}

/// Part 3 (Main.cs 21243-21568), in vanilla's order.
pub(crate) fn part3(b: &mut Buf, it: &ItemRecord, env: &LineEnv, text: &dyn LineText) -> Result<(), MouseTextError> {
    prefix_lines(b, it, env, text)?;
    armor_set_line(b, it, env)?;
    loadout_share_hint(b, it, env, text);
    sacrifice_lines(b, it, env, text)?;
    bestiary_note_lines(b, env);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_lines::test_text::Keys;
    use crate::item_lines::{get_lines_info, Loadout, PlayerLineStats, WorldLineFlags};
    use crate::item_tooltip::TooltipLines;

    fn env() -> LineEnv {
        LineEnv {
            display_stack: 1,
            name_color: [1, 2, 3, 255],
            loadout: Loadout::Outside,
            chest_blocked: false,
            player: PlayerLineStats { weapon_damage_multiplier: 1.0, mana_cost: 1.0, ..Default::default() },
            world: WorldLineFlags::default(),
            old_kb: 4.0,
            prefix_base: None,
            show_loadout_share_hint: false,
            armor_set_text: None,
            sacrifice: Sacrifice::NotJourney,
            bestiary_notes: None,
        }
    }

    /// The comparison item: a sword as `SetDefaults` would leave it (damage 20, use time 25, crit 4, mana 10, scale 1, shoot speed
    /// 10, knockback 4). The test items are copies with one or two fields changed, so only those fields differ.
    fn base() -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = 1;
        r.damage = 20;
        r.use_animation = 25;
        r.crit = 4;
        r.mana = 10;
        r.scale = 1.0;
        r.shoot_speed = 10.0;
        r.knock_back = 4.0;
        r
    }

    fn with_env(prefix: u8) -> (ItemRecord, LineEnv) {
        let mut it = base();
        it.prefix = prefix;
        let mut e = env();
        e.prefix_base = Some(base());
        (it, e)
    }

    fn lines_of(it: &ItemRecord, e: &LineEnv) -> TooltipLines {
        get_lines_info(it, e, &Keys).unwrap()
    }

    fn texts(l: &TooltipLines) -> Vec<String> {
        l.lines.iter().map(|x| x.text.clone()).collect()
    }

    /// The last `n` lines as (text, colour).
    fn tail(l: &TooltipLines, n: usize) -> Vec<(String, Rgba)> {
        l.lines[l.lines.len() - n..].iter().map(|x| (x.text.clone(), x.color)).collect()
    }

    const GREEN: Rgba = [120, 190, 120, 255];
    const RED: Rgba = [190, 120, 120, 255];

    #[test]
    fn prefixed_item_lines_compare_with_the_base_in_vanilla_order() {
        // damage 22 against 20 (+10%), use time 20 against 25 (+20% speed), crit 6 against 4 (+2), then the prefix's own line
        let (mut it, e) = with_env(62);
        it.damage = 22;
        it.use_animation = 20;
        it.crit = 6;
        let l = lines_of(&it, &e);
        assert_eq!(
            tail(&l, 4),
            vec![
                ("+10LegacyTooltip.39".to_string(), GREEN),
                ("+20LegacyTooltip.40".to_string(), GREEN),
                ("+2LegacyTooltip.41".to_string(), GREEN),
                ("+1LegacyTooltip.25".to_string(), GREEN),
            ]
        );
    }

    #[test]
    fn a_loss_is_red_and_the_mana_increase_is_inverted_as_vanilla() {
        // damage -10% (18 against 20), crit -2 (2 against 4), mana +20% (12 against 10): mana is shown in the loss colour
        let (mut it, e) = with_env(63);
        it.damage = 18;
        it.crit = 2;
        it.mana = 12;
        let l = lines_of(&it, &e);
        assert_eq!(
            tail(&l, 4),
            vec![
                ("-10LegacyTooltip.39".to_string(), RED),
                ("-2LegacyTooltip.41".to_string(), RED),
                ("+20LegacyTooltip.42".to_string(), RED),
                ("+2LegacyTooltip.25".to_string(), GREEN),
            ]
        );
    }

    #[test]
    fn prefix_66_is_a_fixed_twenty_line_with_a_trailing_space() {
        let (it, e) = with_env(66);
        let l = lines_of(&it, &e);
        assert_eq!(tail(&l, 1), vec![("+20 LegacyTooltip.31".to_string(), GREEN)]);
    }

    #[test]
    fn the_knockback_line_compares_old_kb_with_the_base() {
        // oldKB 5 against a base of 4: +25%; the prefix line follows
        let (it, mut e) = with_env(62);
        e.old_kb = 5.0;
        let l = lines_of(&it, &e);
        assert_eq!(tail(&l, 2), vec![("+25LegacyTooltip.45".to_string(), GREEN), ("+1LegacyTooltip.25".to_string(), GREEN)]);
        // oldKB equal to the base: no knockback line
        e.old_kb = 4.0;
        let l = lines_of(&it, &e);
        assert!(!texts(&l).iter().any(|t| t.contains("LegacyTooltip.45")), "no knockback line when oldKB equals the base");
        assert_eq!(tail(&l, 1), vec![("+1LegacyTooltip.25".to_string(), GREEN)]);
    }

    #[test]
    fn a_prefixed_item_without_its_comparison_item_is_a_port_stop() {
        let (it, mut e) = with_env(62);
        e.prefix_base = None;
        assert!(matches!(get_lines_info(&it, &e, &Keys), Err(MouseTextError::Blocked(m)) if m.contains("prefix comparison")));
    }

    #[test]
    fn expert_lines_come_before_the_prefix_lines() {
        // an expert item with a prefix and the same fields as its base (damage 0 so no weapon lines): part 2's expert line,
        // then part 3's prefix line
        let mut it = ItemRecord::new_item();
        it.type_ = 1;
        it.expert = 1;
        it.prefix = 62;
        // every compared field is 0 on both sides (the knockback too: oldKB is 0), so only the prefix's own line follows
        let mut e = env();
        e.old_kb = 0.0;
        e.prefix_base = Some(ItemRecord::new_item());
        e.prefix_base.as_mut().unwrap().type_ = 1;
        assert_eq!(texts(&lines_of(&it, &e)), vec!["HOVER:1:1", "GameUI.Expert", "+1LegacyTooltip.25"]);
    }

    #[test]
    fn loadout_share_hint_for_a_loadout_item_that_is_not_shared_or_favourited() {
        let mut it = ItemRecord::new_item();
        it.type_ = 8;
        let mut e = env();
        e.loadout = Loadout::Inside { shared_from: None };
        e.show_loadout_share_hint = true;
        let l = lines_of(&it, &e);
        assert_eq!(texts(&l), vec!["HOVER:8:1", "UI.ItemLoadoutShareHint"]);
        assert_eq!(l.lines[1].color, SHARE_HINT);
        // the client setting off: no hint
        e.show_loadout_share_hint = false;
        assert_eq!(texts(&lines_of(&it, &e)), vec!["HOVER:8:1"]);
        // shared from a loadout, or favourited: no hint (the part 1 line replaces it)
        e.show_loadout_share_hint = true;
        e.loadout = Loadout::Inside { shared_from: Some(0) };
        assert_eq!(texts(&lines_of(&it, &e)), vec!["HOVER:8:1", "UI.ItemLoadoutSharedFrom[1]"]);
    }

    #[test]
    fn an_item_with_bestiary_notes_gets_one_line_per_note_line() {
        let mut it = ItemRecord::new_item();
        it.type_ = 9;
        let mut e = env();
        e.bestiary_notes = Some("First note\nSecond note".to_string());
        assert_eq!(texts(&lines_of(&it, &e)), vec!["HOVER:9:1", "First note", "Second note"]);
        e.bestiary_notes = Some("  \n ".to_string());
        assert_eq!(texts(&lines_of(&it, &e)), vec!["HOVER:9:1"]);
    }

    #[test]
    fn an_armour_set_piece_needs_its_tooltip_and_takes_the_worn_colours() {
        // 1548 is a head piece of the first set in the generated table
        assert!(in_armor_set(1548));
        assert!(!in_armor_set(1));
        let mut it = ItemRecord::new_item();
        it.type_ = 1548;
        let mut e = env();
        assert!(matches!(get_lines_info(&it, &e, &Keys), Err(MouseTextError::Blocked(m)) if m.contains("armour set")));
        e.armor_set_text = Some(SetBonusText { text: "SET".to_string(), complete: false });
        let l = lines_of(&it, &e);
        assert_eq!(tail(&l, 1), vec![("SET".to_string(), SET_SINGLE)]);
        it.worn_armor = 1;
        assert_eq!(tail(&lines_of(&it, &e), 1), vec![("SET".to_string(), SET_GREY)]);
        e.armor_set_text = Some(SetBonusText { text: "SET".to_string(), complete: true });
        assert_eq!(tail(&lines_of(&it, &e), 1), vec![("SET".to_string(), LIME_GREEN)]);
    }

    #[test]
    fn journey_sacrifice_lines_follow_the_context_and_the_port_stop() {
        let mut it = ItemRecord::new_item();
        it.type_ = 1;
        it.tooltip_context = 0;
        let mut e = env();
        // not journey: nothing, even in a sacrifice context
        assert_eq!(texts(&lines_of(&it, &e)), vec!["HOVER:1:1"]);
        // journey, not ported: a port stop in a sacrifice context, nothing outside the list
        e.sacrifice = Sacrifice::NotPorted;
        assert!(matches!(get_lines_info(&it, &e, &Keys), Err(MouseTextError::Blocked(m)) if m.contains("sacrifice")));
        it.tooltip_context = 99;
        assert_eq!(texts(&lines_of(&it, &e)), vec!["HOVER:1:1"]);
        // needed count: 5 - 2 = 3
        it.tooltip_context = 0;
        e.sacrifice = Sacrifice::Numbers(SacrificeIn { have: 2, needed_total: 5, teammate_unlock: None });
        let l = lines_of(&it, &e);
        assert_eq!(tail(&l, 1), vec![("CommonItemTooltip.CreativeSacrificeNeeded[3]".to_string(), JOURNEY_MODE)]);
        // enough sacrificed: no count line; context 29 with a teammate credit gets the unlock line
        e.sacrifice = Sacrifice::Numbers(SacrificeIn { have: 5, needed_total: 5, teammate_unlock: Some("Alice".to_string()) });
        assert_eq!(texts(&lines_of(&it, &e)), vec!["HOVER:1:1"]);
        it.tooltip_context = 29;
        assert_eq!(texts(&lines_of(&it, &e)), vec!["HOVER:1:1", "CommonItemTooltip.ItemUnlockedByTeammate[Alice]"]);
    }

    #[test]
    fn the_full_part_three_order_is_prefix_set_hint_sacrifice_then_notes() {
        let (mut it, mut e) = with_env(62);
        it.type_ = 1548;
        // no weapon or mana lines: damage and mana 0 on both sides (the mana line is part 2's UsesMana)
        it.damage = 0;
        it.mana = 0;
        e.prefix_base.as_mut().unwrap().damage = 0;
        e.prefix_base.as_mut().unwrap().mana = 0;
        e.armor_set_text = Some(SetBonusText { text: "SET".to_string(), complete: false });
        e.loadout = Loadout::Inside { shared_from: None };
        e.show_loadout_share_hint = true;
        e.bestiary_notes = Some("NOTE".to_string());
        let l = lines_of(&it, &e);
        assert_eq!(texts(&l), vec!["HOVER:1548:1", "+1LegacyTooltip.25", "SET", "UI.ItemLoadoutShareHint", "NOTE"]);
    }
}
