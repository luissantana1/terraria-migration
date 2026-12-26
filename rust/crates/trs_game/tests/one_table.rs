//! Plan 75, 15b-2e: `terraria_rs` and `trs_world` have tables of their own (made from the C# text by the `tools/gen-*.py` scripts), which the
//! client reads. `Game::initialize` makes the same tables by running vanilla's code. Until one of the two goes
//! (plan 75, "15b-2e status"), these tests hold them equal: a change on one side alone fails here.

use std::collections::{BTreeMap, HashMap};
use terraria_rs::item::drop_rules::{ChainKind, Cond, DropDatabase, Kind, RuleId};
use terraria_rs::item::{lookup_table, prefix_table, recipe, recipe_table, variant_table};
use terraria_rs::player::{minecart_table, mount_data_table as mounts, set_table, ARMOR_SET_BENEFITS};
use terraria_rs::projectile::{self, fishing};
use trs_game::game::Game;
use trs_game::state::{i_item_drop_rule as rule, i_item_drop_rule_chain_attempt as attempt, i_item_drop_rule_condition as condition};
use trs_worldgen::check::Fields;
use trs_worldgen::rt::{Arr, Fun, Rand, Ref, Var};

/// Collects what differs, so that one run shows all of it.
#[derive(Default)]
struct Differ(Vec<String>);
impl Differ {
    fn same<T: PartialEq + std::fmt::Debug>(&mut self, what: impl std::fmt::Display, table: T, game: T) {
        if table != game {
            self.0.push(format!("{what}: the table has {table:?}, the game {game:?}"));
        }
    }
}
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// The end of a delegate's path is the method's name.
fn is_method<T: ?Sized>(f: &Fun<T>, name: &str) -> bool {
    plain(&format!("{f:?}")).ends_with(&plain(name))
}

/// The client's tables, as text: no need to build the client for them.
#[path = "../../trs_ui/src/banner_tables.rs"]
#[allow(dead_code)]
mod banner_tables;
#[path = "../../trs_present/src/npc_frame_count.rs"]
#[allow(dead_code)]
mod npc_frame_count;

fn ints(a: &Arr<i32>) -> Vec<i32> {
    a.to_list().to_vec()
}

#[test]
fn the_tables_are_the_ones_vanillas_code_makes() {
    // The objects of the state are not shared between threads, and vanilla's start needs a deep stack.
    std::thread::Builder::new()
        .stack_size(1 << 28)
        .spawn(|| {
            let g = Game::start("/nowhere");
            g.initialize(Rand::new(1));
            let parts: [(&str, fn(&Game, &mut Differ)); 10] = [
                ("sets", sets),
                ("recipes", recipes),
                ("drops", drops),
                ("fishing", fishing_rules),
                ("mounts and minecarts", ride),
                ("armour sets", armour_sets),
                ("prefixes", prefixes),
                ("dyes, pets and variants", lookups),
                ("projectiles", projectiles),
                ("the client's tables", client),
            ];
            let differences = |part: fn(&Game, &mut Differ)| {
                let mut d = Differ::default();
                part(&g, &mut d);
                d.0
            };
            let mut bad = String::new();
            for (name, part) in parts {
                let d = differences(part);
                if !d.is_empty() {
                    bad += &format!("{name}: {} differences\n{}", d.len(), d.iter().take(20).map(|d| format!("  {d:.300}\n")).collect::<String>());
                }
            }
            assert!(bad.is_empty(), "{bad}");

            // One wrong value must be found.
            let found = |what: &str, part: fn(&Game, &mut Differ), spoil: &dyn Fn(i32)| {
                spoil(1);
                assert!(!differences(part).is_empty(), "{what}: a wrong value was not found");
                spoil(-1);
                assert!(differences(part).is_empty(), "{what}: not mended");
            };
            let add = |v: &Var<i32>, by: i32| v.set(v.get() + by);
            let falling = g.tile_id_sets.falling.get();
            found("sets", sets, &|_| falling.at(1).set(!falling.at(1).get()));
            let made = g.main.recipe.get().at(3000).get().create_item.get();
            found("recipes", recipes, &|by| add(&made.stack, by));
            let rules = g.main.item_drops_db.get().entries_by_npc_net_id.get().to_vec();
            let common = rules.into_iter().flat_map(|(_, l)| l.to_vec()).find(|r| r.kind.get() == rule::KIND_COMMON_DROP).unwrap();
            found("drops", drops, &|by| add(&common.common_drop_chance_denominator, by));
            let catch = g.main.fish_drops_db.get().rules.get().get(20);
            found("fishing", fishing_rules, &|by| add(&catch.chance_denominator, by));
            let mount = g.mount.mounts.get().at(6).get();
            found("mounts", ride, &|by| add(&mount.height_boost, by));
            let set = g.armor_set_bonuses.all.get().get(30);
            found("armour sets", armour_sets, &|by| add(&set.head, by));
            let sample = g.content_samples.projectiles_by_type.get().get(&1);
            found("projectiles", projectiles, &|by| add(&sample.penetrate, by));
        })
        .unwrap()
        .join()
        .unwrap_or_else(|e| std::panic::resume_unwind(e));
}

/// Every `IdSet` whose comment names a C# set, read from the source text of the generated files.
fn sets(g: &Game, d: &mut Differ) {
    let files = [include_str!("../../terraria_rs/src/content_sets.rs"), include_str!("../../terraria_rs/src/item/id_sets.rs"), include_str!("../../trs_world/src/tables.rs")];
    let mut tables: BTreeMap<String, Vec<(i32, Vec<(i32, i32)>)>> = BTreeMap::new();
    for text in files {
        let mut name = None;
        for l in text.lines().map(str::trim) {
            if let Some(c) = l.strip_prefix("/// `") {
                name = c.split_once('`').map(|c| c.0);
            } else if let (Some(at), Some(n)) = (l.find("IdSet { default: "), name.take()) {
                let (default, rest) = l[at + 17..].split_once(", entries: &[").expect(l);
                let entries = rest.split("), (").filter_map(|e| e.trim_matches(|c: char| !c.is_ascii_digit() && c != '-').split_once(", "));
                tables.entry(n.to_string()).or_default().push((default.parse().expect(l), entries.map(|(a, b)| (a.parse().expect(l), b.parse().expect(l))).collect()));
            }
        }
    }
    let mut found = 0;
    g.statics.visit(&mut |clr, field| {
        // `Terraria.ID.TileID+Sets+Conversion.Dirt` is `TileID.Sets.Conversion.Dirt` there.
        let short = clr.trim_start_matches("Terraria.").trim_start_matches("ID.").replace('+', ".");
        let Some(copies) = tables.remove(&short) else { return };
        // Empty there: `recipe::RecipeBook` makes them, `recipes` compares them.
        if ["IsAMaterial", "IsCrafted", "IsCraftedCrimson", "IsCraftedCorruption"].iter().any(|n| short == format!("ItemID.Sets.{n}")) {
            return;
        }
        let any = field.any().expect(clr);
        let game: Vec<i32> = if let Some(v) = any.downcast_ref::<Var<Arr<bool>>>() {
            v.get().to_list().to_vec().into_iter().map(i32::from).collect()
        } else if let Some(v) = any.downcast_ref::<Var<Arr<i32>>>() {
            ints(&v.get())
        } else if let Some(v) = any.downcast_ref::<Var<Arr<i16>>>() {
            v.get().to_list().to_vec().into_iter().map(i32::from).collect()
        } else if let Some(v) = any.downcast_ref::<Var<Arr<u8>>>() {
            v.get().to_list().to_vec().into_iter().map(i32::from).collect()
        } else if let Some(v) = any.downcast_ref::<Var<Arr<u16>>>() {
            v.get().to_list().to_vec().into_iter().map(i32::from).collect()
        } else if let Some(v) = any.downcast_ref::<Var<Arr<Option<bool>>>>() {
            v.get().to_list().to_vec().into_iter().map(|b| b.map_or(-1, i32::from)).collect()
        } else {
            d.0.push(format!("{clr}: another type"));
            return;
        };
        for (default, entries) in copies {
            found += 1;
            let mut table = vec![default; game.len()];
            for (id, v) in entries {
                match table.get_mut(id as usize) {
                    Some(t) => *t = v,
                    None => d.0.push(format!("{clr}: no kind {id}")),
                }
            }
            for i in (0..game.len()).filter(|&i| table[i] != game[i]) {
                d.same(format!("{clr}[{i}]"), table[i], game[i]);
            }
        }
    });
    tables.keys().for_each(|n| d.0.push(format!("{n} is not in the game's state")));
    // Another number means that the files are read wrongly, or that a set came or went (only sets in use are kept).
    d.same("the number of sets", 261, found);
}

fn recipes(g: &Game, d: &mut Differ) {
    terraria_rs::item::registry::set_item_count(terraria_rs::item::defaults_table::VANILLA_ITEM_COUNT).unwrap();
    let book = recipe::RecipeBook::build().expect("the recipes");
    d.same("the number of recipes", book.entries.len() as i32, g.recipe.num_recipes.get());
    use recipe_table::*;
    for (i, e) in book.entries.iter().enumerate() {
        let r = g.main.recipe.get().at(i).get();
        let item = |i: &Ref<trs_game::state::item::Object>| (i.type_.get(), i.stack.get());
        d.same(format!("recipe {i} makes"), e.result, item(&r.create_item.get()));
        d.same(format!("recipe {i} needs"), e.ingredients.clone(), r.required_item.get().to_list().to_vec().iter().map(item).filter(|i| i.0 != 0).collect());
        d.same(format!("recipe {i}, groups"), e.groups.clone(), ints(&r.accepted_groups.get()).into_iter().filter(|g| *g >= 0).collect());
        d.same(format!("recipe {i}, station"), e.station, r.required_tile.get());
        let bits = [
            (RECIPE_NEED_HONEY, &r.need_honey),
            (RECIPE_NEED_WATER, &r.need_water),
            (RECIPE_NEED_LAVA, &r.need_lava),
            (RECIPE_NEED_TORCH_GODS_FAVOR, &r.need_torch_gods_favor),
            (RECIPE_ALCHEMY, &r.alchemy),
            (RECIPE_NEED_SNOW_BIOME, &r.need_snow_biome),
            (RECIPE_NEED_GRAVEYARD_BIOME, &r.need_graveyard_biome),
            (RECIPE_NEED_MECHDUSA, &r.need_mechdusa),
            (RECIPE_NOT_DECRAFTABLE, &r.not_decraftable),
            (RECIPE_CRIMSON, &r.crimson),
            (RECIPE_CORRUPTION, &r.corruption),
        ];
        d.same(format!("recipe {i}, flags"), e.flags, bits.iter().filter(|b| b.1.get()).map(|b| b.0).sum());
        let shimmer = r.custom_shimmer_results.get();
        d.same(format!("recipe {i}, shimmer"), e.shimmer.clone(), if shimmer.is_null() { vec![] } else { shimmer.to_vec().iter().map(item).collect() });
        let quick = r.required_item_quick_lookup.get().to_list().to_vec();
        d.same(
            format!("recipe {i}, lookups"),
            book.lookups[i].iter().map(|l| (l.key, l.stack)).collect(),
            quick.iter().map(|q| (q.item_id_or_recipe_group, q.stack)).filter(|q| q.0 != 0).collect::<Vec<_>>(),
        );
        d.same(format!("recipe {i}, after Skeletron"), book.post_skeletron[i], g.shimmer_transforms_recipe_sets.post_skeletron.get().at(i).get());
        d.same(format!("recipe {i}, after the Golem"), book.post_golem[i], g.shimmer_transforms_recipe_sets.post_golem.get().at(i).get());
    }
    let s = &g.item_id_sets;
    for (name, table, set) in [
        ("crafted", &book.crafted, &s.is_crafted),
        ("crafted in crimson", &book.crafted_crimson, &s.is_crafted_crimson),
        ("crafted in corruption", &book.crafted_corruption, &s.is_crafted_corruption),
    ] {
        for (i, v) in ints(&set.get()).into_iter().enumerate() {
            d.same(format!("item {i} {name}"), table.get(&(i as i32)).map_or(-1, |r| *r as i32), v);
        }
    }
    for i in 0..s.is_a_material.get().len() {
        d.same(format!("item {i} is a material"), book.materials.contains(&i), s.is_a_material.get().at(i as usize).get());
    }
    let groups = g.recipe_group.recipe_groups.get();
    d.same("the number of groups", RECIPE_GROUPS.len() as i32, groups.count());
    for (i, r) in RECIPE_GROUPS.iter().enumerate() {
        d.same(format!("group {i}"), r.items.to_vec(), groups.get(&(i as i32)).items.get().to_vec());
    }
}

/// The class numbers of the drop conditions, by their name without marks.
fn conditions() -> HashMap<String, u16> {
    let text = include_str!("../src/state/i_item_drop_rule_condition.rs");
    let names = text.split('"').filter(|n| n.starts_with("Terraria.GameContent.ItemDropRules.Conditions+"));
    names
        .map(|n| {
            let o = condition::Object::default();
            o.set_class(n);
            (plain(n.rsplit_once('+').unwrap().1), o.kind.get())
        })
        .collect()
}

struct Drops<'a> {
    db: DropDatabase,
    conditions: HashMap<String, u16>,
    seen: std::collections::HashSet<(RuleId, *const rule::Object)>,
    d: &'a mut Differ,
}
impl Drops<'_> {
    fn condition(&mut self, at: &str, c: Option<Cond>, o: &Ref<condition::Object>) {
        let Some(c) = c else { return self.d.same(format!("{at}: no condition"), true, o.is_null()) };
        if o.is_null() {
            return self.d.0.push(format!("{at}: the game has no condition, the table {c:?}"));
        }
        let name = format!("{c:?}");
        let name = match name.split('(').next().unwrap() {
            "AlwaysTrue" => "mechanicalbossesdummycondition".into(),
            n => plain(n),
        };
        self.d.same(format!("{at}: condition {c:?}"), self.conditions.get(&name).copied(), Some(o.kind.get()));
        match c {
            Cond::FromCertainWaveAndAbove(n) => self.d.same(format!("{at}: wave"), n, o.conditions_from_certain_wave_and_above_needed_wave.get()),
            Cond::NamedNpc(n) => self.d.same(format!("{at}: name"), n.to_string(), o.conditions_named_npc_needed_name.get().0.as_deref().unwrap_or_default().to_string()),
            _ => {}
        }
    }

    fn rule(&mut self, at: &str, id: RuleId, o: &Ref<rule::Object>) {
        if o.is_null() {
            return self.d.0.push(format!("{at}: null in the game"));
        }
        if !self.seen.insert((id, &**o as *const _)) {
            return;
        }
        let node = self.db.node(id).unwrap().clone();
        let common = |item, denom, numer, min, max| (item, denom, numer, min, max);
        let has = || {
            common(
                o.common_drop_item_id.get(),
                o.common_drop_chance_denominator.get(),
                o.common_drop_chance_numerator.get(),
                o.common_drop_amount_dropped_minimum.get(),
                o.common_drop_amount_dropped_maximum.get(),
            )
        };
        let kind = |s: &mut Self, k: u16| s.d.same(format!("{at}: class of {:?}", node.kind), k, o.kind.get());
        let chains = match node.kind.clone() {
            Kind::Common { item, denom, numer, min, max } => {
                kind(self, rule::KIND_COMMON_DROP);
                self.d.same(at, common(item, denom, numer, min, max), has());
                &o.common_drop_chained_rules
            }
            Kind::Rerolls { item, denom, numer, min, max, times } => {
                kind(self, rule::KIND_COMMON_DROP_WITH_REROLLS);
                self.d.same(at, common(item, denom, numer, min, max), has());
                self.d.same(format!("{at}: rolls"), times, o.common_drop_with_rerolls_times_to_roll.get());
                &o.common_drop_chained_rules
            }
            Kind::NotScalingWithLuck { item, denom, numer, min, max } => {
                kind(self, rule::KIND_COMMON_DROP_NOT_SCALING_WITH_LUCK);
                self.d.same(at, common(item, denom, numer, min, max), has());
                &o.common_drop_chained_rules
            }
            Kind::ScalingWithOnlyBadLuck { item, denom, numer, min, max } => {
                kind(self, rule::KIND_COMMON_DROP_SCALING_WITH_ONLY_BAD_LUCK);
                self.d.same(at, common(item, denom, numer, min, max), has());
                &o.common_drop_chained_rules
            }
            Kind::WithCondition { item, denom, numer, min, max, cond } => {
                kind(self, rule::KIND_ITEM_DROP_WITH_CONDITION_RULE);
                self.d.same(at, common(item, denom, numer, min, max), has());
                self.condition(at, Some(cond), &o.item_drop_with_condition_rule_condition.get());
                &o.common_drop_chained_rules
            }
            Kind::PerPlayer { item, denom, numer, min, max, cond } => {
                kind(self, rule::KIND_DROP_PER_PLAYER_ON_THE_PLAYER);
                self.d.same(at, common(item, denom, numer, min, max), has());
                self.condition(at, cond, &o.drop_per_player_on_the_player_condition.get());
                &o.common_drop_chained_rules
            }
            Kind::LocalPerClient { item, denom, numer, min, max, cond } => {
                kind(self, rule::KIND_DROP_LOCAL_PER_CLIENT_AND_RESETS_NPC_MONEY_TO0);
                self.d.same(at, common(item, denom, numer, min, max), has());
                self.condition(at, cond, &o.drop_local_per_client_and_resets_npc_money_to0_condition.get());
                &o.common_drop_chained_rules
            }
            Kind::OneFromOptions { denom, numer, options } => {
                kind(self, rule::KIND_ONE_FROM_OPTIONS_DROP_RULE);
                let has = (
                    o.one_from_options_drop_rule_chance_denominator.get(),
                    o.one_from_options_drop_rule_chance_numerator.get(),
                    ints(&o.one_from_options_drop_rule_drop_ids.get()),
                );
                self.d.same(at, (denom, numer, options), has);
                &o.one_from_options_drop_rule_chained_rules
            }
            Kind::OneFromOptionsNotScalingWithLuck { denom, numer, options } => {
                kind(self, rule::KIND_ONE_FROM_OPTIONS_NOT_SCALED_WITH_LUCK_DROP_RULE);
                let has = (
                    o.one_from_options_not_scaled_with_luck_drop_rule_chance_denominator.get(),
                    o.one_from_options_not_scaled_with_luck_drop_rule_chance_numerator.get(),
                    ints(&o.one_from_options_not_scaled_with_luck_drop_rule_drop_ids.get()),
                );
                self.d.same(at, (denom, numer, options), has);
                &o.one_from_options_not_scaled_with_luck_drop_rule_chained_rules
            }
            Kind::DropNothing => {
                kind(self, rule::KIND_DROP_NOTHING);
                &o.drop_nothing_chained_rules
            }
            Kind::Leading { cond } => {
                kind(self, rule::KIND_LEADING_CONDITION_RULE);
                self.condition(at, Some(cond), &o.leading_condition_rule_condition.get());
                &o.leading_condition_rule_chained_rules
            }
            Kind::OneFromRules { denom, options } => {
                kind(self, rule::KIND_ONE_FROM_RULES_RULE);
                self.d.same(at, denom, o.one_from_rules_rule_chance_denominator.get());
                self.rules(&format!("{at}, one of"), options, o.one_from_rules_rule_options.get().to_list().to_vec());
                &o.one_from_rules_rule_chained_rules
            }
            Kind::FromOptionsWithoutRepeats { count, options } => {
                kind(self, rule::KIND_FROM_OPTIONS_WITHOUT_REPEATS_DROP_RULE);
                self.d.same(at, (count, options), (o.from_options_without_repeats_drop_rule_drop_count.get(), ints(&o.from_options_without_repeats_drop_rule_drop_ids.get())));
                &o.from_options_without_repeats_drop_rule_chained_rules
            }
            Kind::ExpertMode { normal, expert } => {
                kind(self, rule::KIND_DROP_BASED_ON_EXPERT_MODE);
                self.rule(&format!("{at}, normal"), normal, &o.drop_based_on_expert_mode_rule_for_normal_mode.get());
                self.rule(&format!("{at}, expert"), expert, &o.drop_based_on_expert_mode_rule_for_expert_mode.get());
                &o.drop_based_on_expert_mode_chained_rules
            }
            Kind::MasterMode { default, master } => {
                kind(self, rule::KIND_DROP_BASED_ON_MASTER_MODE);
                self.rule(&format!("{at}, default"), default, &o.drop_based_on_master_mode_rule_for_default.get());
                self.rule(&format!("{at}, master"), master, &o.drop_based_on_master_mode_rule_for_master_mode.get());
                &o.drop_based_on_master_mode_chained_rules
            }
            Kind::MasterAndExpert { default, expert, master } => {
                kind(self, rule::KIND_DROP_BASED_ON_MASTER_AND_EXPERT_MODE);
                self.rule(&format!("{at}, default"), default, &o.drop_based_on_master_and_expert_mode_rule_for_default.get());
                self.rule(&format!("{at}, expert"), expert, &o.drop_based_on_master_and_expert_mode_rule_for_expertmode.get());
                self.rule(&format!("{at}, master"), master, &o.drop_based_on_master_and_expert_mode_rule_for_master_mode.get());
                &o.drop_based_on_master_and_expert_mode_chained_rules
            }
            Kind::ExtraGel { normal, extra } => {
                kind(self, rule::KIND_DROP_BASED_ON_EXTRA_GEL);
                self.rule(&format!("{at}, normal"), normal, &o.drop_based_on_extra_gel_rule_for_normal.get());
                self.rule(&format!("{at}, extra gel"), extra, &o.drop_based_on_extra_gel_rule_for_extra_gel.get());
                &o.drop_based_on_extra_gel_chained_rules
            }
            Kind::OneByOne { item, params: p } => {
                kind(self, rule::KIND_DROP_ONE_BY_ONE);
                let h = o.drop_one_by_one_parameters.get();
                self.d.same(
                    at,
                    [item, p.chance_numerator, p.chance_denominator, p.min_count, p.max_count, p.min_stack_base, p.max_stack_base, p.bonus_min_per_player, p.bonus_max_per_player],
                    [
                        o.drop_one_by_one_item_id.get(),
                        h.chance_numerator,
                        h.chance_denominator,
                        h.minimum_item_drops_count,
                        h.maximum_item_drops_count,
                        h.minimum_stack_per_chunk_base,
                        h.maximum_stack_per_chunk_base,
                        h.bonus_min_drops_per_chunk_per_player,
                        h.bonus_max_drops_per_chunk_per_player,
                    ],
                );
                &o.drop_one_by_one_chained_rules
            }
            Kind::MechBossSpawners => {
                kind(self, rule::KIND_MECH_BOSS_SPAWNERS_DROP_RULE);
                &o.mech_boss_spawners_drop_rule_chained_rules
            }
            Kind::SlimeBody => {
                kind(self, rule::KIND_SLIME_BODY_ITEM_DROP_RULE);
                &o.slime_body_item_drop_rule_chained_rules
            }
            Kind::StatueMimic => {
                kind(self, rule::KIND_STATUE_MIMIC_ITEM_DROP_RULE);
                &o.statue_mimic_item_drop_rule_chained_rules
            }
        }
        .get();
        let chains = if chains.is_null() { vec![] } else { chains.to_vec() };
        self.d.same(format!("{at}: number of chained rules"), node.chains.len(), chains.len());
        for (i, (c, o)) in node.chains.iter().zip(&chains).enumerate() {
            let (k, next) = match c.kind {
                ChainKind::OnSuccess => (attempt::KIND_CHAINS_TRY_IF_SUCCEEDED, &o.chains_try_if_succeeded_rule_to_chain),
                ChainKind::OnFailedRoll => (attempt::KIND_CHAINS_TRY_IF_FAILED_RANDOM_ROLL, &o.chains_try_if_failed_random_roll_rule_to_chain),
                ChainKind::OnFailedConditions => (attempt::KIND_CHAINS_TRY_IF_DOESNT_FILL_CONDITIONS, &o.chains_try_if_doesnt_fill_conditions_rule_to_chain),
            };
            self.d.same(format!("{at}: chain {i}"), k, o.kind.get());
            self.rule(&format!("{at}, chain {i}"), c.rule, &next.get());
        }
    }

    fn rules(&mut self, at: &str, ids: Vec<RuleId>, game: Vec<Ref<rule::Object>>) {
        self.d.same(format!("{at}: number of rules"), ids.len(), game.len());
        for (i, (id, o)) in ids.into_iter().zip(&game).enumerate() {
            self.rule(&format!("{at} {i}"), id, o);
        }
    }
}

fn drops(g: &Game, d: &mut Differ) {
    let game = g.main.item_drops_db.get();
    let mut c = Drops { db: DropDatabase::builtin(), conditions: conditions(), seen: Default::default(), d };
    c.rules("every NPC", c.db.global_rules().to_vec(), game.global_entries.get().to_vec());
    let kinds: Vec<(i32, i32)> = game.npc_net_ids_by_type.get().to_vec().into_iter().flat_map(|(t, l)| l.to_vec().into_iter().map(move |n| (n, t))).collect();
    let entries: HashMap<i32, _> = game.entries_by_npc_net_id.get().to_vec().into_iter().collect();
    for net in -65..697 {
        let table = c.db.rules_for_net_id(net, &kinds)[c.db.global_rules().len()..].to_vec();
        c.rules(&format!("NPC {net}"), table, entries.get(&net).map_or(vec![], |l| l.to_vec()));
    }
}

fn fishing_rules(g: &Game, d: &mut Differ) {
    let rules = g.main.fish_drops_db.get().rules.get().to_vec();
    d.same("the number of rules", fishing::RULES.len(), rules.len());
    // Vanilla has one object for each condition and each rarity: the same one wherever the table has the same name.
    let (mut conds, mut rarities): (HashMap<String, usize>, HashMap<String, usize>) = Default::default();
    for (i, (t, o)) in fishing::RULES.iter().zip(&rules).enumerate() {
        d.same(format!("rule {i}"), (t.items.to_vec(), t.num, t.den), (ints(&o.possible_items.get()), o.chance_numerator.get(), o.chance_denominator.get()));
        let r = o.rarity.get();
        d.same(format!("rule {i}, how often"), t.rarity.frequency(), r.frequency_of_appearance_for_visuals.get());
        let at = &*r as *const _ as usize;
        d.same(format!("rule {i}, rarity {:?}", t.rarity), *rarities.entry(format!("{:?}", t.rarity)).or_insert(at), at);
        let game = o.conditions.get().to_list().to_vec();
        d.same(format!("rule {i}, number of conditions of {:?}", t.conds), t.conds.len(), game.len());
        for (c, o) in t.conds.iter().zip(&game) {
            use trs_game::state::a_fishing_condition as f;
            match c {
                fishing::C::Quest(t) => d.same(
                    format!("rule {i}, quest"),
                    (f::KIND_FISHING_CONDITIONS_QUEST_FISH_CONDITION, *t),
                    (o.kind.get(), o.fishing_conditions_quest_fish_condition_checked_type.get()),
                ),
                fishing::C::QuestRemix(t) => d.same(
                    format!("rule {i}, remix quest"),
                    (f::KIND_FISHING_CONDITIONS_QUEST_FISH_CONDITION_REMIX, *t),
                    (o.kind.get(), o.fishing_conditions_quest_fish_condition_remix_checked_type.get()),
                ),
                c => {
                    let at = &**o as *const _ as usize;
                    d.same(format!("rule {i}, condition {c:?}"), *conds.entry(format!("{c:?}")).or_insert(at), at);
                }
            }
        }
    }
    for (what, m) in [("conditions", &conds), ("rarities", &rarities)] {
        d.same(format!("different {what}"), m.len(), m.values().collect::<std::collections::HashSet<_>>().len());
    }
}

macro_rules! fields {
    ($d:ident, $at:expr, $t:ident, $o:ident: $($f:ident)*) => { $( $d.same(format!("{}: {}", $at, stringify!($f)), $t.$f, $o.$f.get()); )* };
}

fn ride(g: &Game, d: &mut Differ) {
    let game = g.mount.mounts.get();
    d.same("the number of mounts", mounts::MOUNT_DATA.len() as i32, game.len());
    for (i, t) in mounts::MOUNT_DATA.iter().enumerate() {
        let o = game.at(i).get();
        d.same(format!("mount {i} is there"), t.is_some(), !o.is_null());
        let Some(t) = t else { continue };
        fields!(d, format!("mount {i}"), t, o: x_offset y_offset body_frame player_head_offset height_boost buff flight_time_max uses_hover run_speed dash_speed swim_speed
            acceleration jump_speed jump_height fall_damage extra_fall fatigue_max constant_jump block_extra_jumps ability_charge_max ability_duration ability_cooldown
            walking_grace_time_max dismounts_on_item_use spawn_dust spawn_dust_no_gravity total_frames standing_frame_start standing_frame_count standing_frame_delay
            running_frame_start running_frame_count running_frame_delay flying_frame_start flying_frame_count flying_frame_delay in_air_frame_start in_air_frame_count
            in_air_frame_delay idle_frame_start idle_frame_count idle_frame_delay idle_frame_loop swim_frame_start swim_frame_count swim_frame_delay dashing_frame_start
            dashing_frame_count dashing_frame_delay minecart can_ride_minecart_tracks can_use_wings movement_stats_are_additive emits_light player_x_offset);
        let y = o.player_y_offsets.get();
        d.same(format!("mount {i}: player_y_offsets"), t.player_y_offsets.to_vec(), if y.is_null() { vec![] } else { ints(&y) });
        let l = o.light_color.get();
        d.same(format!("mount {i}: light_color"), t.light_color, [l.x, l.y, l.z]);
        let how = o.delegations.get();
        let mut method = |what: &str, id: u8, names: &[&str], game: String| {
            let table = if id == 0 { "null".to_string() } else { plain(names[id as usize - 1].trim_start_matches("DelegateMethods.")) };
            if !plain(&game).ends_with(&table) {
                d.0.push(format!("mount {i}: {what}: the table has {table}, the game {game}"));
            }
        };
        method("minecart_dust", t.minecart_dust, mounts::MINECART_DUST_NAMES, format!("{:?}", how.minecart_dust.get()));
        method("minecart_jumping_sound", t.minecart_jumping_sound, mounts::MINECART_JUMPING_SOUND_NAMES, format!("{:?}", how.minecart_jumping_sound.get()));
        method("minecart_landing_sound", t.minecart_landing_sound, mounts::MINECART_LANDING_SOUND_NAMES, format!("{:?}", how.minecart_landing_sound.get()));
        method("minecart_bumper_sound", t.minecart_bumper_sound, mounts::MINECART_BUMPER_SOUND_NAMES, format!("{:?}", how.minecart_bumper_sound.get()));
        method("mouth_position", t.mouth_position, mounts::MOUTH_POSITION_NAMES, format!("{:?}", how.mouth_position.get()));
        method("hand_position", t.hand_position, mounts::HAND_POSITION_NAMES, format!("{:?}", how.hand_position.get()));
        method("player_size", t.player_size, mounts::PLAYER_SIZE_NAMES, format!("{:?}", how.player_size.get()));
        method("dash_dust", t.dash_dust, mounts::DASH_DUST_NAMES, format!("{:?}", how.dash_dust.get()));
    }
    let m = &g.minecart;
    use minecart_table::*;
    d.same("track: left side", LEFT_SIDE_CONNECTION.to_vec(), ints(&m.left_side_connection.get()));
    d.same("track: right side", RIGHT_SIDE_CONNECTION.to_vec(), ints(&m.right_side_connection.get()));
    d.same("track: type", TRACK_TYPE.to_vec(), ints(&m.track_type.get()));
    d.same("track: boost left", BOOST_LEFT.to_vec(), m.boost_left.get().to_list().to_vec());
    d.same("track: heights", TILE_HEIGHT.iter().map(|h| h.to_vec()).collect::<Vec<_>>(), m.tile_height.get().to_list().to_vec().iter().map(ints).collect());
    let options = m.track_switch_options.get().to_list().to_vec();
    d.same("track: switches", TRACK_SWITCH_OPTIONS.iter().map(|o| o.map(|o| o.to_vec())).collect::<Vec<_>>(), options.iter().map(|o| (!o.is_null()).then(|| ints(o))).collect());
    d.same(
        "track: first frames",
        [FIRST_PRESSURE_FRAME, FIRST_LEFT_BOOST_FRAME, FIRST_RIGHT_BOOST_FRAME],
        [m.first_pressure_frame.get(), m.first_left_boost_frame.get(), m.first_right_boost_frame.get()],
    );
}

fn armour_sets(g: &Game, d: &mut Differ) {
    let all = g.armor_set_bonuses.all.get().to_vec();
    d.same("the number of sets", set_table::SET_ENTRIES.len(), all.len());
    for (i, (t, o)) in set_table::SET_ENTRIES.iter().zip(&all).enumerate() {
        d.same(format!("set {i}"), (t.1, t.2, t.3), (o.head.get(), o.body.get(), o.legs.get()));
        let (name, effect) = (ARMOR_SET_BENEFITS[t.0 as usize], o.effect.get());
        d.same(format!("set {i}: {effect:?} is {name}"), true, is_method(&effect, name));
    }
}

fn prefixes(g: &Game, d: &mut Differ) {
    use prefix_table::*;
    let (p, s) = (&g.prefix_legacy_prefixes, &g.prefix_legacy_item_sets);
    for (name, t, o) in [
        ("accessories", PREFIXES_FOR_ACCESSORIES, &p.prefixes_for_accessories),
        ("boomerangs", PREFIXES_FOR_BOOMERANS_AND_CHAKRUMS, &p.prefixes_for_boomerans_and_chakrums),
        ("the Terrarian", PREFIXES_FOR_BOOMERANS_AND_CHAKRUMS__TERRARIAN_YOYO, &p.prefixes_for_boomerans_and_chakrums_terrarian_yoyo),
        ("guns", PREFIXES_FOR_GUNS_BOWS, &p.prefixes_for_guns_bows),
        ("magic", PREFIXES_FOR_MAGIC, &p.prefixes_for_magic),
        ("spears", PREFIXES_FOR_SPEARS, &p.prefixes_for_spears),
        ("summons", PREFIXES_FOR_SUMMONS, &p.prefixes_for_summons),
        ("swords", PREFIXES_FOR_SWORDS, &p.prefixes_for_swords),
    ] {
        d.same(name, t.to_vec(), ints(&o.get()));
    }
    for (name, t, o) in [
        ("boomerangs", &PREFIX_SET_BOOMERANGS_CHAKRAMS, &s.boomerangs_chakrams),
        ("guns", &PREFIX_SET_GUNS_BOWS, &s.guns_bows),
        ("Legendary 2", &PREFIX_SET_ITEMS_THAT_CAN_HAVE_LEGENDARY2, &s.items_that_can_have_legendary2),
        ("magic", &PREFIX_SET_MAGIC, &s.magic),
        ("spears", &PREFIX_SET_SPEARS_MACES_CHAINSAWS_DRILLS_PUNCH_CANNON, &s.spears_maces_chainsaws_drills_punch_cannon),
        ("summons", &PREFIX_SET_SUMMON, &s.summon),
        ("swords", &PREFIX_SET_SWORDS_HAMMERS_AXES_PICKS, &s.swords_hammers_axes_picks),
        ("rarer prefixes", &PREFIX_ID_SET_REDUCED_NATURAL_CHANCE, &g.prefix_id_sets.reduced_natural_chance),
    ] {
        for (i, v) in o.get().to_list().to_vec().into_iter().enumerate() {
            d.same(format!("the set for {name}, {i}"), t.get(i as i32) != 0, v);
        }
    }
}

fn lookups(g: &Game, d: &mut Differ) {
    for (name, t, o) in [
        ("vanity pet", &lookup_table::VANITY_PET, &g.main.vanity_pet),
        ("light pet", &lookup_table::LIGHT_PET, &g.main.light_pet),
        ("wall lets the wind through", &lookup_table::WALL_ALLOWS_WIND, &g.wall_id_sets.allows_wind),
    ] {
        for (i, v) in o.get().to_list().to_vec().into_iter().enumerate() {
            d.same(format!("{name} {i}"), t.get(i as i32) != 0, v);
        }
    }
    let v = &g.item_variants;
    let variant = [&v.stronger_variant, &v.weaker_variant, &v.rebalanced_variant, &v.enabled_variant, &v.disabled_boss_summon_variant];
    let cond = [&v.remix_world, &v.get_good_world, &v.mechdusa_world, &v.skyblock_world];
    let table: HashMap<i32, Vec<(u8, Vec<u8>)>> = variant_table::VARIANTS.iter().map(|(t, l)| (*t, l.iter().map(|(v, c)| (*v, c.to_vec())).collect())).collect();
    for (i, l) in v.variants.get().to_list().to_vec().into_iter().enumerate() {
        let l = if l.is_null() { vec![] } else { l.to_vec() };
        let game: Vec<(u8, Vec<u8>)> = l
            .iter()
            .map(|e| {
                let id = |list: &[u8], at: Option<usize>| at.map_or(0, |i| list[i]);
                let conds = e.conditions.get().to_vec();
                (
                    id(&[1, 2, 3, 4, 5], variant.iter().position(|v| v.get().same(&e.variant.get()))),
                    conds.iter().map(|c| id(&[1, 2, 3, 4], cond.iter().position(|k| k.get().same(c)))).collect(),
                )
            })
            .collect();
        d.same(format!("variants of item {i}"), table.get(&(i as i32)).cloned().unwrap_or_default(), game);
    }
}

fn projectiles(g: &Game, d: &mut Differ) {
    let samples = g.content_samples.projectiles_by_type.get();
    let curves = &g.game_difficulty_data;
    for type_ in 1..projectile::PROJECTILE_TYPES as i32 {
        let Some(t) = projectile::default_record(type_) else { return d.0.push(format!("no projectile {type_}")) };
        let o = samples.get(&type_);
        if o.is_null() {
            d.0.push(format!("projectile {type_} is not in the game"));
            continue;
        }
        let at = format!("projectile {type_}");
        macro_rules! same { ($($f:ident)*) => { $( { let v = t.$f; d.same(format!("{at}: {}", stringify!($f)), v, o.$f.get()); } )* }; }
        if projectile::random_scale_max(type_) == 0 {
            // The others get a random size, which changes these three.
            same!(scale width height);
        }
        same!(direction ai_style time_left extra_updates num_updates damage original_damage penetrate max_penetrate knock_back rotation gfx_off_y step_speed
            alpha frame frame_counter sprite_direction sound_delay net_spam local_npc_hit_cooldown id_static_npc_hit_cooldown num_hits minion_pos restrike_delay draw_layer
            tag_effect_type bonus_tag_damage armor_penetration bonus_crit_chance minion_slots light glow_mask owner_hit_check_distance);
        let banner = t.banner_id;
        d.same(format!("{at}: banner"), banner, o.banner_id_to_respond_to.get());
        let bits = |f: &[&Var<bool>]| f.iter().enumerate().filter(|(_, v)| v.get()).map(|(i, _)| 1u32 << i).sum::<u32>();
        let first = [
            &o.net_important,
            &o.arrow,
            &o.bobber,
            &o.no_drop_item,
            &o.counterweight,
            &o.sentry,
            &o.hostile,
            &o.reflected,
            &o.friendly,
            &o.uses_local_npc_immunity,
            &o.uses_id_static_npc_immunity,
            &o.applies_immunity_time_on_single_hits,
            &o.net_update,
            &o.net_update2,
            &o.minion,
            &o.tile_collide,
            &o.stops_dealing_damage_after_penetrate_hits,
            &o.ignore_water,
            &o.is_a_preview_dummy,
            &o.is_a_preview_display_doll,
            &o.uses_owner_light,
            &o.hide,
            &o.owner_hit_check,
            &o.uses_owner_melee_hit_cd,
            &o.melee,
            &o.ranged,
            &o.magic,
            &o.cold_damage,
            &o.no_enchantments,
            &o.no_enchantment_visuals,
            &o.trap,
            &o.npc_proj,
        ];
        let never = Var::<bool>::default();
        let second = [&o.originated_from_activable_tile, &o.manual_direction_change, &never, &o.decides_manual_fall_through, &o.should_fall_through];
        // `correctSlopeCollision` is `Main.projPet` when the projectile is made, but for three kinds. The samples are older than that set.
        let pet = !matches!(type_, 1098 | 1105 | 1123);
        d.same(format!("{at}: slopes"), t.flags_1 >> 2 & 1 != 0, if pet { g.main.proj_pet.get().at(type_ as usize).get() } else { o.correct_slope_collision.get() });
        let (f0, f1) = (t.flags_0, t.flags_1 & !(1 << 2));
        d.same(format!("{at}: flags"), format!("{f0:032b} {f1:05b}"), format!("{:032b} {:05b}", bits(&first), bits(&second)));
        let (ai, local) = ({ t.ai }.to_vec(), { t.local_ai }.to_vec());
        d.same(format!("{at}: ai"), (ai, local), (o.ai.get().to_list().to_vec(), o.local_ai.get().to_list().to_vec()));
        let trail = t.trail_length;
        d.same(format!("{at}: trail"), trail, o.old_pos.get().len());
        let keys = o.hostile_damage_scaling.get().keys;
        let curve = [&curves.hostile_projectile_damage_multiplier, &curves.lightning_player_damage_scaling, &curves.no_difficulty_player_damage_scaling];
        d.same(format!("{at}: damage by difficulty"), Some(t.difficulty_curve_kind as usize), curve.iter().position(|c| c.get().keys.same(&keys)));
    }
}

fn client(g: &Game, d: &mut Differ) {
    d.same("NPC frames", npc_frame_count::NPC_FRAME_COUNT.map(i32::from).to_vec(), ints(&g.main.npc_frame_count.get()));
    for (i, item) in banner_tables::BANNER_TO_ITEM.into_iter().enumerate() {
        d.same(format!("the item of banner {i}"), item, trs_game::state::banner_system::banner_to_item(g, i as i32));
    }
}
