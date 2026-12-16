//! Part 2 of the item tooltip lines (plan 70, 8e1e): `MouseText_DrawItemTooltip_GetLinesInfo` (Main.cs 21014-21242). The
//! fishing and bait lines, the equip line, the tile wand, quest, vanity, defence and tools, the tile boost, heal, mana and the buff
//! and mount lines, the placement, material and wiring lines, the item's own `ToolTip`, the tenth-anniversary, Mechdusa, DD2 and
//! well-fed notes, the buff duration, the yoyo logo, expert and master. The shared buffer and the strings are in `item_lines`.
//!
//! Part 3 (the prefix, Main.cs 21243-21568) is 8e1f. Its lines come after the `rare == -13` line of this part.

use terraria_rs::content_sets;
use terraria_rs::item::id_sets::{IS_WIREABLE_STATUE, PLACE_TILE_ON_ALT_USE, USES_CURSED_BY_PLANTERA_TOOLTIP};
use terraria_rs::item::native_lookups::{light_pet, proj_hook, vanity_pet};
use terraria_rs::item_record::ItemRecord;

use crate::item_lines::{Buf, LineEnv, LineText};

/// `ItemID` of the DD2 summon items that need `downedDD2EventAnyDifficulty` (Main.cs 21198).
const DD2_TYPES: [i32; 12] = [3818, 3819, 3820, 3824, 3825, 3826, 3829, 3830, 3831, 3832, 3833, 3834];
/// The yoyo items, whose tooltip has the One Drop logo line (Main.cs 21226).
const YOYO_TYPES: [i32; 11] = [3262, 3282, 3283, 3284, 3285, 3286, 3316, 3315, 3317, 3291, 3389];
/// `WIRING` sets: `TileID.Sets.Wiring.IsATrigger` and `IsAMechanism` (the `content_sets` tables).
fn is_wiring(tile: i32) -> bool {
    content_sets::tile::WIRING_IS_A_TRIGGER.get(tile) != 0 || content_sets::tile::WIRING_IS_A_MECHANISM.get(tile) != 0
}

/// `Math.Round(double)`: the default is to-even (banker's rounding), as for `Math.Round((double)buffTime / 60.0)`.
fn round_even(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// Part 2 (Main.cs 21014-21242). `in_loadout` is part 1's `flag`: the equip line is skipped for a loadout item. Returns the index
/// of the yoyo logo line (`yoyoLogo`), or -1 when there is none.
pub(crate) fn part2(b: &mut Buf, src: &ItemRecord, env: &LineEnv, text: &dyn LineText, in_loadout: bool) -> i32 {
    // a copy: the record is packed, and `format!` takes references to its fields
    let it = *src;
    let p = &env.player;
    let w = &env.world;
    let ty = it.type_;
    let mut yoyo_logo = -1i32;

    if it.fishing_pole > 0 {
        b.add(text.value("GameUI.PrecentFishingPower", &[it.fishing_pole as i64]));
        b.add(text.value("GameUI.BaitRequired", &[]));
    }
    if it.bait > 0 {
        b.add(text.value("GameUI.BaitPower", &[it.bait as i64]));
    }
    let pet = it.buff_type > 0 && (light_pet(it.buff_type) || vanity_pet(it.buff_type));
    if !in_loadout
        && (it.head_slot > 0 || it.body_slot > 0 || it.leg_slot > 0 || it.accessory != 0 || proj_hook(it.shoot) || it.mount_type != -1 || pet)
    {
        if (ty == 854 || ty == 3035) && w.npc_shop > 0 {
            b.add(text.tip(60));
        } else {
            b.add(text.tip(23));
        }
    }
    if it.tile_wand > 0 {
        let name = text.item_name(it.tile_wand);
        b.add(format!("{}{}", text.tip(52), name));
    }
    if it.quest_item != 0 {
        b.add(text.inter(65));
    }
    if it.vanity != 0 {
        b.add(text.tip(24));
    }
    if it.defense > 0 {
        b.add(format!("{}{}", { it.defense }, text.tip(25)));
    }
    if it.pick > 0 {
        b.add(format!("{}{}", { it.pick }, text.tip(26)));
    }
    if it.axe > 0 {
        b.add(format!("{}{}", { it.axe * 5 }, text.tip(27)));
    }
    if it.hammer > 0 {
        b.add(format!("{}{}", { it.hammer }, text.tip(28)));
    }
    if it.tile_boost != 0 {
        let tb = { it.tile_boost };
        let sign = if tb > 0 { "+" } else { "" };
        b.add(format!("{sign}{tb}{}", text.tip(54)));
    }
    if it.heal_life > 0 {
        if ty == 3001 {
            b.add(text.value("CommonItemTooltip.RestoresLifeRange", &[it.heal_life as i64, 120]));
        } else {
            b.add(text.value("CommonItemTooltip.RestoresLife", &[it.heal_life as i64]));
        }
    }
    if it.heal_mana > 0 {
        b.add(text.value("CommonItemTooltip.RestoresMana", &[it.heal_mana as i64]));
    }
    if it.buff_type > 0 && it.summon == 0 && !pet {
        b.add(text.value("CommonItemTooltip.Buffs", &[]));
    } else if it.heal_life > 0 {
        b.add(text.value("CommonItemTooltip.Healing", &[]));
    } else if it.heal_mana > 0 {
        b.add(text.value("CommonItemTooltip.ManaHealing", &[]));
    } else if it.mount_type > 0 && content_sets::mount::CART.get(it.mount_type) == 0 {
        b.add(text.value("CommonItemTooltip.Mount", &[]));
    }
    if it.mana > 0 && ((ty != 127 && ty != 4347 && ty != 4348 && ty != 514) || !p.space_gun) {
        let cost = (it.mana as f32 * p.mana_cost) as i64;
        b.add(text.value("CommonItemTooltip.UsesMana", &[cost]));
    }
    if it.create_wall > 0 || it.create_tile > -1 || ty == 849 {
        if PLACE_TILE_ON_ALT_USE.get(ty) != 0 || it.consumable != 0 {
            b.add(text.tip(33));
        }
    } else if it.ammo > 0 && it.not_ammo == 0 {
        b.add(text.tip(34));
    } else if it.consumable != 0 && it.chlorophyte_extractinator_consumable == 0 {
        b.add(text.tip(35));
    }
    if it.material != 0 {
        b.add(text.tip(36));
    }
    let ct = it.create_tile;
    if ct > -1 && is_wiring(ct) && (ct != 105 || IS_WIREABLE_STATUE.get(ty) != 0) {
        b.add(text.value("CommonItemTooltip.Wireable", &[]));
    }
    if ct == 21 || ct == 467 {
        b.add(text.value("CommonItemTooltip.Container", &[]));
    }
    if ct == 441 || ct == 468 {
        b.add(text.value("CommonItemTooltip.WireTrigger", &[]));
    }
    for (i, line) in text.item_tooltip(ty).into_iter().enumerate() {
        if i == 0 && USES_CURSED_BY_PLANTERA_TOOLTIP.get(ty) != 0 && !w.downed_plant_boss {
            b.add(text.tip(59));
        } else {
            b.add(line);
        }
    }
    if w.tenth_anniversary_world && ty == 238 {
        b.add(text.value("CommonItemTooltip.WizardHatDuringAnniversary", &[]));
    }
    if w.get_good_world && ty == 1127 {
        b.add(text.value("CommonItemTooltip.BurningBlock", &[]));
    }
    if w.mechdusa {
        if ty == 556 || ty == 557 || ty == 544 {
            b.back();
            b.put(text.value("CommonItemTooltip.MechSummonDuringEverything", &[]));
            b.next();
        }
    } else if ty == 5334 {
        // vanilla: numLines--; [numLines] = ""; numLines--; [numLines] = text; numLines++ (this overwrites the lines below the count)
        b.back();
        b.put(String::new());
        b.back();
        b.put(text.value("CommonItemTooltip.MechdusaSummonNotDuringEverything", &[]));
        b.next();
    }
    if DD2_TYPES.contains(&ty) && !p.downed_dd2_any {
        b.add(text.misc(104));
    }
    if it.buff_type > 0 && content_sets::buff::IS_WELL_FED.get(it.buff_type) != 0 && w.expert_mode {
        b.add(text.misc(40));
    }
    if it.buff_time > 0 {
        let line = if it.buff_time / 60 < 60 {
            text.value("CommonItemTooltip.SecondDuration", &[round_even(it.buff_time as f64 / 60.0)])
        } else {
            text.value("CommonItemTooltip.MinuteDuration", &[round_even((it.buff_time / 60) as f64 / 60.0)])
        };
        b.add(line);
    }
    if YOYO_TYPES.contains(&ty) {
        yoyo_logo = b.count() as i32;
        b.add(" ".to_string());
    }
    if it.expert != 0 {
        b.add(text.value("GameUI.Expert", &[]));
    }
    if it.rare == -13 {
        b.add(text.value("GameUI.Master", &[]));
    }
    yoyo_logo
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_lines::test_text::Keys;
    use crate::item_lines::{get_lines_info, Loadout, PlayerLineStats, WorldLineFlags};
    use crate::item_lines_part3::Sacrifice;
    use crate::item_tooltip::{LineKind, TooltipLines};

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
            player: PlayerLineStats { weapon_damage_multiplier: 1.0, mana_cost: 1.0, ..Default::default() },
            world: WorldLineFlags::default(),
            old_kb: 0.0,
            prefix_base: None,
            show_loadout_share_hint: false,
            armor_set_text: None,
            sacrifice: Sacrifice::NotJourney,
            bestiary_notes: None,
        }
    }

    fn run(it: &ItemRecord, e: &LineEnv) -> Vec<String> {
        get_lines_info(it, e, &Keys).unwrap().lines.into_iter().map(|l| l.text).collect()
    }

    fn lines(it: &ItemRecord, e: &LineEnv) -> TooltipLines {
        get_lines_info(it, e, &Keys).unwrap()
    }

    fn named(ty: i32, rest: &[&str]) -> Vec<String> {
        let mut v = vec![format!("HOVER:{ty}:1")];
        v.extend(rest.iter().map(|s| s.to_string()));
        v
    }

    #[test]
    fn fishing_pole_and_bait_lines() {
        let mut pole = item(2290);
        pole.fishing_pole = 15;
        assert_eq!(run(&pole, &env()), named(2290, &["GameUI.PrecentFishingPower[15]", "GameUI.BaitRequired"]));
        let mut bait = item(2291);
        bait.bait = 20;
        assert_eq!(run(&bait, &env()), named(2291, &["GameUI.BaitPower[20]"]));
    }

    #[test]
    fn equip_line_then_defence_and_the_shop_mannequin_key() {
        let mut helm = item(1);
        helm.head_slot = 1;
        helm.defense = 4;
        assert_eq!(run(&helm, &env()), named(1, &["LegacyTooltip.23", "4LegacyTooltip.25"]));
        // type 854 with a shop open: the other key (tip 60)
        let mut mannequin = item(854);
        mannequin.accessory = 1;
        let mut e = env();
        e.world.npc_shop = 1;
        assert_eq!(run(&mannequin, &e), named(854, &["LegacyTooltip.60"]));
        e.world.npc_shop = 0;
        assert_eq!(run(&mannequin, &e), named(854, &["LegacyTooltip.23"]));
    }

    #[test]
    fn a_loadout_item_has_no_equip_line() {
        let mut acc = item(9);
        acc.accessory = 1;
        let mut e = env();
        e.loadout = Loadout::Inside { shared_from: None };
        assert_eq!(run(&acc, &e), named(9, &[]));
    }

    #[test]
    fn tile_wand_quest_and_vanity_lines() {
        let mut it = item(7);
        it.tile_wand = 5;
        it.quest_item = 1;
        it.vanity = 1;
        assert_eq!(run(&it, &env()), named(7, &["LegacyTooltip.52ITEM:5", "LegacyInterface.65", "LegacyTooltip.24"]));
    }

    #[test]
    fn tools_and_tile_boost_signs() {
        let mut it = item(8);
        it.pick = 35;
        it.axe = 5;
        it.hammer = 60;
        it.tile_boost = 3;
        assert_eq!(
            run(&it, &env()),
            named(8, &["35LegacyTooltip.26", "25LegacyTooltip.27", "60LegacyTooltip.28", "+3LegacyTooltip.54"])
        );
        it.tile_boost = -2;
        assert_eq!(run(&it, &env()), named(8, &["35LegacyTooltip.26", "25LegacyTooltip.27", "60LegacyTooltip.28", "-2LegacyTooltip.54"]));
    }

    #[test]
    fn potion_with_a_buff_and_a_minute_duration() {
        // heal 100: RestoresLife; a buff (not a summon, not a pet): Buffs, not Healing; consumable (tip 35); 3600 ticks = 1 minute
        let mut it = item(5);
        it.heal_life = 100;
        it.buff_type = 5;
        it.consumable = 1;
        it.buff_time = 3600;
        assert_eq!(
            run(&it, &env()),
            named(5, &["CommonItemTooltip.RestoresLife[100]", "CommonItemTooltip.Buffs", "LegacyTooltip.35", "CommonItemTooltip.MinuteDuration[1]"])
        );
    }

    #[test]
    fn life_range_potion_and_the_healing_line() {
        let mut it = item(3001);
        it.heal_life = 150;
        assert_eq!(run(&it, &env()), named(3001, &["CommonItemTooltip.RestoresLifeRange[150, 120]", "CommonItemTooltip.Healing"]));
    }

    #[test]
    fn mana_potion_has_mana_healing() {
        let mut it = item(5);
        it.heal_mana = 50;
        assert_eq!(run(&it, &env()), named(5, &["CommonItemTooltip.RestoresMana[50]", "CommonItemTooltip.ManaHealing"]));
    }

    #[test]
    fn mana_cost_is_truncated_and_the_space_gun_is_excepted() {
        let mut it = item(5);
        it.mana = 10;
        let mut e = env();
        e.player.mana_cost = 0.85;
        assert_eq!(run(&it, &e), named(5, &["CommonItemTooltip.UsesMana[8]"]));
        // type 127 with the space gun: no mana line
        let mut gun = item(127);
        gun.mana = 10;
        e.player.mana_cost = 1.0;
        e.player.space_gun = true;
        assert_eq!(run(&gun, &e), named(127, &[]));
        e.player.space_gun = false;
        assert_eq!(run(&gun, &e), named(127, &["CommonItemTooltip.UsesMana[10]"]));
    }

    #[test]
    fn placement_ammo_and_consumable_lines() {
        // a placeable consumable (createTile 1, not a wiring tile): tip 33 only with consumable
        let mut placeable = item(5);
        placeable.create_tile = 1;
        placeable.consumable = 1;
        assert_eq!(run(&placeable, &env()), named(5, &["LegacyTooltip.33"]));
        placeable.consumable = 0;
        assert_eq!(run(&placeable, &env()), named(5, &[]));
        // ammo (not a weapon): tip 34
        let mut ammo = item(5);
        ammo.ammo = 40;
        assert_eq!(run(&ammo, &env()), named(5, &["LegacyTooltip.34"]));
        // a consumable with no tile: tip 35, unless chlorophyte extractinator
        let mut food = item(5);
        food.consumable = 1;
        assert_eq!(run(&food, &env()), named(5, &["LegacyTooltip.35"]));
        food.chlorophyte_extractinator_consumable = 1;
        assert_eq!(run(&food, &env()), named(5, &[]));
    }

    #[test]
    fn material_and_wiring_lines() {
        let mut mat = item(5);
        mat.material = 1;
        assert_eq!(run(&mat, &env()), named(5, &["LegacyTooltip.36"]));

        let mut trigger = item(5);
        trigger.create_tile = 132;
        assert_eq!(run(&trigger, &env()), named(5, &["CommonItemTooltip.Wireable"]));
        // tile 105 is only wireable for a wireable statue (type 438)
        let mut statue = item(5);
        statue.create_tile = 105;
        assert_eq!(run(&statue, &env()), named(5, &[]));
        let mut wired_statue = item(438);
        wired_statue.create_tile = 105;
        assert_eq!(run(&wired_statue, &env()), named(438, &["CommonItemTooltip.Wireable"]));

        // tiles 21 and 441 are also wiring tiles (mechanism and trigger): the wire line comes first
        let mut chest = item(5);
        chest.create_tile = 21;
        assert_eq!(run(&chest, &env()), named(5, &["CommonItemTooltip.Wireable", "CommonItemTooltip.Container"]));
        let mut plate = item(5);
        plate.create_tile = 441;
        assert_eq!(run(&plate, &env()), named(5, &["CommonItemTooltip.Wireable", "CommonItemTooltip.WireTrigger"]));
    }

    #[test]
    fn the_item_tooltip_lines_and_the_cursed_by_plantera_first_line() {
        // type 1533 uses the Plantera line for its first ToolTip line until Plantera is down
        let it = item(1533);
        assert_eq!(run(&it, &env()), named(1533, &["LegacyTooltip.59", "TT1"]));
        let mut e = env();
        e.world.downed_plant_boss = true;
        assert_eq!(run(&it, &e), named(1533, &["TT0", "TT1"]));
    }

    #[test]
    fn mechdusa_summon_replaces_the_line_below_the_count() {
        // Mechdusa on, type 556, with one line before it (material): vanilla numLines-- then the write at index 1 replaces it
        let mut it = item(556);
        it.material = 1;
        let mut e = env();
        e.world.mechdusa = true;
        assert_eq!(run(&it, &e), named(556, &["CommonItemTooltip.MechSummonDuringEverything"]));
    }

    #[test]
    fn mechdusa_off_and_the_5334_branch_overwrites_two_lines() {
        // 5334 with defence (index 1) and material (index 2): the write at index 2 is "" and the text lands at index 1, count 2
        let mut it = item(5334);
        it.defense = 2;
        it.material = 1;
        assert_eq!(run(&it, &env()), named(5334, &["CommonItemTooltip.MechdusaSummonNotDuringEverything"]));
    }

    #[test]
    fn dd2_summon_needs_the_downed_flag() {
        let it = item(3818);
        assert_eq!(run(&it, &env()), named(3818, &["LegacyMisc.104"]));
        let mut e = env();
        e.player.downed_dd2_any = true;
        assert_eq!(run(&it, &e), named(3818, &[]));
    }

    #[test]
    fn well_fed_buff_in_expert_mode() {
        let mut it = item(1);
        it.buff_type = 26;
        assert_eq!(run(&it, &env()), named(1, &["CommonItemTooltip.Buffs"]));
        let mut e = env();
        e.world.expert_mode = true;
        assert_eq!(run(&it, &e), named(1, &["CommonItemTooltip.Buffs", "LegacyMisc.40"]));
    }

    #[test]
    fn buff_duration_rounds_half_to_even_and_switches_to_minutes_at_3600() {
        // 90 ticks = 1.5 s (to even: 2); 150 = 2.5 s (to even: 2); 3600 = 60 s, so minutes: 1; 5400 = 1.5 min (to even: 2)
        let cases: [(i32, &str); 4] = [
            (90, "CommonItemTooltip.SecondDuration[2]"),
            (150, "CommonItemTooltip.SecondDuration[2]"),
            (3600, "CommonItemTooltip.MinuteDuration[1]"),
            (5400, "CommonItemTooltip.MinuteDuration[2]"),
        ];
        for (ticks, want) in cases {
            // no buff type: the duration line alone (the Buffs line needs buffType > 0)
            let mut it = item(5);
            it.buff_time = ticks;
            assert_eq!(run(&it, &env()), named(5, &[want]), "buffTime {ticks}");
        }
    }

    #[test]
    fn yoyo_logo_is_a_blank_line_of_its_own_kind() {
        let it = item(3262);
        let l = lines(&it, &env());
        assert_eq!(l.lines.len(), 2);
        assert_eq!(l.lines[1].text, " ");
        assert_eq!(l.lines[1].kind, LineKind::YoyoLogo);
        assert_eq!(l.lines[0].kind, LineKind::Name);
    }

    #[test]
    fn expert_then_master_at_the_end() {
        let mut it = item(1);
        it.expert = 1;
        it.rare = -13;
        assert_eq!(run(&it, &env()), named(1, &["GameUI.Expert", "GameUI.Master"]));
    }

    #[test]
    fn the_name_colour_and_the_white_lines() {
        let mut it = item(1);
        it.material = 1;
        let l = lines(&it, &env());
        assert_eq!(l.lines[0].color, [1, 2, 3, 255]);
        assert_eq!(l.lines[1].color, [255, 255, 255, 255]);
        assert_eq!(l.lines[1].kind, LineKind::Plain);
    }
}
