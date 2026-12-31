//! Plan 82, 14b: the mods' changes put into the game's tables. Called from the translated code (ModSource.cs) where vanilla has just made each.

use super::content::{group, projectile_field, put_in_list, put_in_set, same_sets, OF_MAIN, Near, Seed, Step, Titled, When};
use crate::game::Game;
use crate::state::*;
use std::cell::Cell;
use terraria_rs::item::{modded, recipe::RecipeEntry, recipe_table as flags};
use trs_worldgen::rt::{Arr, Ref};

/// At the end of `Projectile.SetDefaults`; `kind` is what was asked for. A mod's was made as the one it is like and gets its own number and values here.
pub fn projectile_numbers(g: &Game, p: Ref<projectile::Object>, kind: i32) {
    if let Some(m) = g.mods.loaded.projectile(kind) {
        if p.type_.get() != m.like {
            return;
        }
        if p.immunity_identity.get() == m.like {
            p.immunity_identity.set(kind);
        }
        p.type_.set(kind);
        // Vanilla made room for as many old places as the one it is like remembers.
        let many = g.projectile_id_sets.trail_cache_length.get().at(kind as usize).get();
        if many as usize != p.old_pos.get().len() as usize {
            p.old_pos.set(Arr::new(many));
            p.old_rot.set(Arr::new(many));
            p.old_sprite_direction.set(Arr::new(many));
        }
        m.changes.iter().for_each(|(name, v)| projectile_field(&p, name, v).expect("checked when it was read"));
    }
    let all = &g.mods.loaded.content.projectiles;
    if !all.is_empty() {
        all.get(&p.type_.get()).into_iter().flatten().for_each(|(name, v)| projectile_field(&p, name, v).expect("checked when it was read"));
    }
}

fn note(g: &Game, text: String) {
    g.mods.notes.borrow_mut().push(text);
}

fn name_of(g: &Game, item: i32) -> String {
    super::item_key(g, item).0.as_deref().unwrap_or_default().to_string()
}

/// After vanilla's recipes, before what is made from them.
pub fn recipes(g: &Game) {
    let c = &g.mods.loaded.content;
    for (item, name) in &c.groups {
        group(&g.recipe_groups, name, |r| {
            if r.valid_items.get().add(*item) {
                r.items.get().add(*item);
            }
        });
    }
    let all = g.main.recipe.get();
    for &(result, with) in &c.no_recipes {
        let has = |r: &Ref<recipe::Object>| with.is_none_or(|w| r.required_item.get().to_list().to_vec().iter().any(|i| i.type_.get() == w));
        let n = g.recipe.num_recipes.get() as usize;
        let (gone, left): (Vec<_>, Vec<_>) = (0..n).map(|i| all.at(i).get()).partition(|r| r.create_item.get().type_.get() == result && has(r));
        if gone.is_empty() {
            note(g, format!("recipes.toml: nothing to remove for {}", name_of(g, result)));
            continue;
        }
        left.iter().enumerate().for_each(|(i, r)| all.at(i).set(r.clone()));
        (left.len()..n).for_each(|i| all.at(i).set(recipe::new(g)));
        g.recipe.num_recipes.set(left.len() as i32);
    }
    let put = |i: Ref<item::Object>, (kind, stack): (i32, i32)| {
        crate::given::item_set_defaults(g, &i, kind, Default::default());
        i.stack.set(stack);
    };
    for (item, to, itself) in &c.shimmer {
        let all = g.item_id_sets.shimmer_transform_to_item.get();
        all.at(*item as usize).set(if *itself { *to } else { all.at(*to as usize).get() });
    }
    for (result, steps) in &c.changes {
        let of: Vec<_> = (0..g.recipe.num_recipes.get() as usize).map(|i| all.at(i).get()).filter(|r| r.create_item.get().type_.get() == *result).collect();
        if of.is_empty() {
            note(g, format!("recipes.toml: nothing to change for {}", name_of(g, *result)));
        }
        of.iter().for_each(|r| steps.iter().for_each(|s| change(g, r, s)));
    }
    // Vanilla's come first; those of mods have a name.
    let mine: Vec<(&str, Ref<recipe_group::Object>)> = c.own_groups.iter().map(|(name, items, [fed, chests], places)| {
        let mut items = items.clone();
        if *fed {
            let i = item::new(g);
            for kind in (1..g.item_id_sets.shimmer_transform_to_item.get().len()).filter(|k| !items.contains(k)).collect::<Vec<_>>() {
                crate::given::item_set_defaults(g, &i, kind, Default::default());
                if i.buff_type.get() > 0 && i.type_.get() == kind && g.buff_id_sets.is_well_fed.get().at(i.buff_type.get() as usize).get() {
                    items.push(kind);
                }
            }
        }
        if !places.is_empty() {
            let i = item::new(g);
            for kind in (1..terraria_rs::item::defaults_table::VANILLA_ITEM_COUNT).filter(|k| !items.contains(k)).collect::<Vec<_>>() {
                crate::given::item_set_defaults(g, &i, kind, Default::default());
                if i.type_.get() == kind && places.contains(&i.create_tile.get()) {
                    items.push(kind);
                }
            }
        }
        if *chests {
            let i = item::new(g);
            for kind in (1..g.item_id_sets.shimmer_transform_to_item.get().len()).filter(|k| !items.contains(k)).collect::<Vec<_>>() {
                crate::given::item_set_defaults(g, &i, kind, Default::default());
                if i.type_.get() == kind && i.create_tile.get() >= 0 && g.tile_id_sets.basic_chest.get().at(i.create_tile.get() as usize).get() {
                    items.push(kind);
                }
            }
        }
        (name.as_str(), recipe_group::register(g, &recipe_group::new_func_string_i32s(g, Default::default(), Arr::from_vec(items))))
    }).collect();
    let mut asks = g.mods.asks.borrow_mut();
    asks.clear();
    for r in &c.recipes {
        let now = g.recipe.current_recipe.get();
        put(now.create_item.get(), r.result);
        r.ingredients.iter().enumerate().for_each(|(n, i)| put(now.required_item.get().at(n).get(), *i));
        r.groups.iter().for_each(|name| match mine.iter().find(|m| m.0 == name) {
            Some(m) => recipe::require_group(g, &now, m.1.clone()),
            None => drop(group(&g.recipe_groups, name, |r| recipe::require_group(g, &now, r))),
        });
        now.required_tile.set(r.station);
        for n in &r.near {
            match n {
                Near::Water => now.need_water.set(true),
                Near::Honey => now.need_honey.set(true),
                Near::Lava => now.need_lava.set(true),
                Near::Shimmer => {}
                Near::Snow => now.need_snow_biome.set(true),
                Near::Graveyard => now.need_graveyard_biome.set(true),
            }
        }
        if !r.decraft {
            now.not_decraftable.set(true);
        }
        let shimmer = r.near.iter().any(|n| matches!(n, Near::Shimmer));
        if shimmer || !r.worlds.is_empty() {
            asks.push((now.clone(), shimmer, r.worlds.clone()));
        }
        recipe::add_recipe(g);
    }
}

fn change(g: &Game, r: &Ref<recipe::Object>, s: &Step) {
    let with = r.required_item.get();
    let many = (0..with.len() as usize).take_while(|n| with.at(*n).get().type_.get() > 0).count();
    let at = |item: i32| (0..many).find(|n| with.at(*n).get().type_.get() == item);
    let stand_at = |t: i32| {
        r.required_tile.set(t);
        g.recipe.tile_used_in_recipes.get().at(t as usize).set(true);
    };
    match s {
        Step::Makes(n) => r.create_item.get().stack.set(r.create_item.get().stack.get().max(*n)),
        Step::Stack(item, n) => at(*item).into_iter().for_each(|i| with.at(i).get().stack.set(*n)),
        Step::Add(item, n) if many < with.len() as usize => {
            let i = with.at(many).get();
            crate::given::item_set_defaults(g, &i, *item, Default::default());
            i.stack.set(*n);
        }
        Step::Add(..) => note(g, format!("recipes.toml: the recipe of {} has no room for more", name_of(g, r.create_item.get().type_.get()))),
        Step::Remove(item) => {
            if let Some(i) = at(*item) {
                (i..many - 1).for_each(|n| with.at(n).set(with.at(n + 1).get()));
                with.at(many - 1).set(item::new(g));
            }
        }
        Step::Group(name) => drop(group(&g.recipe_groups, name, |all| recipe::require_group(g, r, all))),
        Step::Station(to, from) => {
            let now = r.required_tile.get();
            if from.map_or(now < 0, |f| f == now) {
                stand_at(*to);
            }
        }
        Step::Order(from) if from.len() <= many => {
            let was: Vec<_> = (0..from.len()).map(|n| with.at(n).get()).collect();
            from.iter().enumerate().for_each(|(n, f)| with.at(n).set(was[*f].clone()));
        }
        Step::Count(n, stack) if *n < many => with.at(*n).get().stack.set(*stack),
        Step::Order(_) | Step::Count(..) => {}
        Step::Shimmer(item, n) => drop(recipe::add_custom_shimmer_result(g, r, *item, *n)),
    }
}

/// Shimmer nearby, looked for as `Player.AdjTiles` looks for water.
pub fn by_shimmer(g: &Game, p: Ref<player::Object>) -> bool {
    if !g.mods.asks.borrow().iter().any(|a| a.1) {
        return false;
    }
    let mut how = g.tile_reach_check_settings.simple.get();
    let around = tile_reach_check_settings::get_tile_region_player_i32(g, &mut how, p.clone(), if p.ate_artisan_bread.get() { 4 } else { 0 });
    let around = world_utils::clamp_to_world(g, around, 0);
    (around.left()..=around.right()).any(|x| (around.top()..=around.bottom()).any(|y| {
        let t = g.grid.at(x, y);
        t.liquid.get() > 200 && tile::liquid_type(g, t) as i32 == 3
    }))
}
fn right_world(g: &Game, worlds: &[(Seed, bool)]) -> bool {
    worlds.iter().all(|(w, so)| *so == match w {
        Seed::Remix => g.main.remix_world.get(),
        Seed::Zenith => g.main.zenith_world.get(),
        Seed::Worthy => g.main.get_good_world.get(),
    })
}
/// What a mod's recipe asks that vanilla's cannot.
pub fn may_make(g: &Game, r: Ref<recipe::Object>, p: Ref<player::Object>) -> bool {
    let asks = g.mods.asks.borrow().iter().find(|a| a.0.same(&r)).map(|a| (a.1, a.2.clone()));
    asks.is_none_or(|(shimmer, worlds)| right_world(g, &worlds) && (!shimmer || by_shimmer(g, p)))
}

fn condition(kind: u16) -> Ref<i_item_drop_rule_condition::Object> {
    let c = Ref::new(i_item_drop_rule_condition::Object::default());
    c.kind.set(kind);
    c
}

fn rule(g: &Game, w: &When) -> Ref<i_item_drop_rule_condition::Object> {
    match w {
        When::Vanilla(k) => condition(*k),
        When::Mark(name) => mod_hooks::when_marked(g, super::npcs::mark_number(g, name)),
    }
}
/// Whether it is so now.
pub fn holds(g: &Game, w: &When) -> bool {
    match w {
        When::Vanilla(k) => i_item_drop_rule_condition::v_can_drop(g, &condition(*k), Default::default()),
        When::Mark(name) => super::npcs::mark_holds(g, name),
    }
}

/// Takes an item out of a rule, also out of a choice and what hangs on it. True: nothing is left of the rule.
fn without(r: &Ref<i_item_drop_rule::Object>, item: i32, found: &Cell<bool>) -> bool {
    if r.is_null() {
        return false;
    }
    let gone = || {
        found.set(true);
        true
    };
    if r.common_drop_item_id.get() == item || r.drop_one_by_one_item_id.get() == item {
        return gone();
    }
    for ids in [&r.one_from_options_drop_rule_drop_ids, &r.one_from_options_not_scaled_with_luck_drop_rule_drop_ids, &r.from_options_without_repeats_drop_rule_drop_ids] {
        let all = if ids.get().is_null() { vec![] } else { (0..ids.get().len() as usize).map(|i| ids.get().at(i).get()).collect::<Vec<_>>() };
        if all.contains(&item) {
            found.set(true);
            let left: Vec<i32> = all.into_iter().filter(|i| *i != item).collect();
            if left.is_empty() {
                return true;
            }
            ids.set(Arr::from_vec(left));
        }
    }
    let options = r.one_from_rules_rule_options.get();
    if !options.is_null() {
        let (all, n) = ((0..options.len() as usize).map(|i| options.at(i).get()).collect::<Vec<_>>(), options.len());
        let left: Vec<_> = all.into_iter().filter(|o| !without(o, item, found)).collect();
        if left.is_empty() && n > 0 {
            return true;
        }
        if left.len() < n as usize {
            r.one_from_rules_rule_options.set(Arr::from_vec(left));
        }
    }
    if without(&r.drop_based_on_expert_mode_rule_for_normal_mode.get(), item, found) || without(&r.drop_based_on_expert_mode_rule_for_expert_mode.get(), item, found) {
        return true;
    }
    for chain in [
        &r.leading_condition_rule_chained_rules,
        &r.common_drop_chained_rules,
        &r.one_from_rules_rule_chained_rules,
        &r.one_from_options_drop_rule_chained_rules,
        &r.one_from_options_not_scaled_with_luck_drop_rule_chained_rules,
        &r.drop_based_on_expert_mode_chained_rules,
    ] {
        if !chain.get().is_null() {
            chain.get().remove_all(|c| {
                [&c.chains_try_if_succeeded_rule_to_chain, &c.chains_try_if_failed_random_roll_rule_to_chain, &c.chains_try_if_doesnt_fill_conditions_rule_to_chain].iter().any(|x| without(&x.get(), item, found))
            });
        }
    }
    false
}

/// At the end of `ItemDropDatabase.Populate`.
pub fn drops(g: &Game, d: Ref<item_drop_database::Object>) {
    let c = &g.mods.loaded.content;
    for &(npc, item) in &c.no_drops {
        let ids = match npc {
            0 => vec![],
            n => {
                let mut others = Default::default();
                let more = d.npc_net_ids_by_type.get().try_get_value(&n, &mut others);
                [vec![n], if more { others.to_vec() } else { vec![] }].concat()
            }
        };
        let mut lists: Vec<_> = ids.iter().filter(|i| d.entries_by_npc_net_id.get().contains_key(i)).map(|i| d.entries_by_npc_net_id.get().get(i)).collect();
        if npc == 0 {
            lists.push(d.global_entries.get());
        }
        let found = Cell::new(false);
        lists.iter().for_each(|l| drop(l.remove_all(|r| without(&r, item, &found))));
        if !found.get() {
            let who = if npc == 0 { "all".into() } else { npcid::search_name(npc).0.as_deref().unwrap_or_default().to_string() };
            note(g, format!("drops.toml: {who} has no rule for {}: nothing removed", name_of(g, item)));
        }
    }
    let mut tried: Vec<(i32, &str)> = vec![];
    for r in &c.drops {
        let ((num, of), (least, most)) = (r.chance, r.stack);
        let plain = |r: &super::content::Drop| common_drop::new(g, r.item, r.chance.1, r.stack.0, r.stack.1, r.chance.0);
        let several = r.group.as_ref().map(|(word, least)| {
            let new = !tried.contains(&(r.npc, word.as_str()));
            tried.push((r.npc, word));
            let all = || Arr::from_vec(c.drops.iter().filter(|o| o.npc == r.npc && o.group.as_ref().is_some_and(|w| w.0 == *word)).map(plain).collect());
            new.then(|| if *least { mod_hooks::at_least_one(g, all()) } else { one_from_rules_rule::new(g, 1, all()) })
        });
        // The rest of a group comes with its first.
        if let Some(None) = several {
            continue;
        }
        let rule = match &r.when {
            when if several.is_some() || r.hidden => {
                let what = several.flatten().unwrap_or_else(|| plain(r));
                match when {
                    None => what,
                    Some(when) => {
                        let first = leading_condition_rule::new(g, rule(g, when));
                        chains::on_success(g, first.clone(), what, r.hidden);
                        first
                    }
                }
            }
            None | Some(When::Vanilla(i_item_drop_rule_condition::KIND_CONDITIONS_IS_EXPERT)) if r.each => item_drop_rule::boss_bag(g, r.item),
            Some(k) if r.each => item_drop_rule::boss_bag_by_condition(g, rule(g, k), r.item),
            Some(k) => item_drop_rule::by_condition(g, rule(g, k), r.item, of, least, most, num),
            None => common_drop::new(g, r.item, of, least, most, num),
        };
        match r.npc {
            0 => item_drop_database::register_to_global(g, &d, rule),
            n => item_drop_database::register_to_npc(g, &d, n, rule),
        };
    }
    for &(npc, other) in &c.same_drops {
        if d.entries_by_npc_net_id.get().contains_key(&other) {
            d.entries_by_npc_net_id.get().get(&other).to_vec().into_iter().for_each(|r| drop(item_drop_database::register_to_npc(g, &d, npc, r)));
        }
    }
}

/// The first number vanilla's shops leave free (`NPCInteractions`).
pub const FIRST_SHOP: i32 = 26;

/// In `Chest.SetupShop`: `num` places are filled. Says how many are now.
pub fn shop(g: &Game, shop: Ref<chest::Object>, kind: i32, mut num: i32) -> i32 {
    // Those of the mods' own townspeople are called by the NPC here.
    let kind = usize::try_from(kind - FIRST_SHOP).ok().and_then(|n| super::shop_owners(g).get(n).copied()).unwrap_or(kind);
    let c = &g.mods.loaded.content;
    if c.sales.is_empty() && c.no_sales.is_empty() {
        return num;
    }
    let all = shop.item.get();
    for &(_, item) in c.no_sales.iter().filter(|s| s.0 == kind) {
        while let Some(at) = (0..num).find(|i| all.at(*i as usize).get().type_.get() == item) {
            // The tavernkeep's things lie in rows with gaps.
            if kind == 21 {
                all.at(at as usize).set(item::new(g));
                continue;
            }
            (at..num - 1).for_each(|i| all.at(i as usize).set(all.at(i as usize + 1).get()));
            num -= 1;
            all.at(num as usize).set(item::new(g));
        }
    }
    for s in c.sales.iter().filter(|s| s.shop == kind) {
        if !s.when.as_ref().is_none_or(|k| holds(g, k)) {
            continue;
        }
        if s.asks.as_ref().is_some_and(|(of, npc, n)| !g.mods.who(super::hooks::Of::Npc, *npc).iter().filter(|m| m.name() == of).all(|m| m.sells(g, *npc, *n))) {
            continue;
        }
        // The last place stays free, as in vanilla: things sold are bought back from there.
        let Some(at) = (0..39).find(|i| all.at(*i as usize).get().type_.get() == 0) else { break };
        let i = all.at(at as usize).get();
        crate::given::item_set_defaults(g, &i, s.item, Default::default());
        i.shop_custom_price.set(s.price);
        num = num.max(at + 1);
    }
    num
}

/// The classes have started: the lists of kinds are there.
pub fn sets(g: &Game) {
    let l = &g.mods.loaded;
    l.items().for_each(|(id, i)| same_sets(|f| g.item_id_sets.visit(f), id, i.like));
    l.projectiles().for_each(|(id, i)| same_sets(|f| g.projectile_id_sets.visit(f), id, i.like));
    l.npcs().for_each(|(id, i)| same_sets(|f| g.npcid_sets.visit(f), id, i.like));
    for (id, all) in &l.content.projectiles {
        for (name, v) in all.iter().filter_map(|(n, v)| Some((n, super::load::part(v).ok()?))) {
            let s = &g.projectile_id_sets;
            let list = match name.as_str() {
                "yoyo_seconds" => &s.yoyos_life_time_multiplier,
                "yoyo_range" => &s.yoyos_maximum_range,
                "yoyo_speed" => &s.yoyos_top_speed,
                _ => continue,
            };
            list.get().at(*id as usize).set(v);
        }
    }
    for (id, (mode, long)) in l.projectiles().filter_map(|(id, p)| Some((id as usize, p.trail?))) {
        g.projectile_id_sets.trailing_mode.get().at(id).set(mode);
        g.projectile_id_sets.trail_cache_length.get().at(id).set(long);
    }
    for (id, (mode, long)) in l.npcs().filter_map(|(id, n)| Some((id as usize, n.trail?))) {
        g.npcid_sets.trailing_mode.get().at(id).set(mode);
        g.npcid_sets.trail_cache_length.get().at(id).set(long);
    }
    for (n, (id, _)) in l.npcs().enumerate().filter(|(_, (_, i))| i.boss && i.head.is_some()) {
        g.npcid_sets.boss_head_textures.get().at(id as usize).set(modded::FIRST_HEAD + n as i32);
    }
    // `Main.Initialize` wants as many as there are kinds.
    let frames = &g.main.npc_frame_count;
    let mut all = frames.get().to_list().to_vec();
    all.extend(l.npcs().map(|(_, i)| if i.frames > 0 { i.frames } else { all[i.like as usize] }).collect::<Vec<_>>());
    frames.set(trs_worldgen::rt::Arr::from_vec(all));
    l.buffs().for_each(|(id, i)| same_sets(|f| g.buff_id_sets.visit(f), id, i.like));
    for (item, name, v) in &g.mods.loaded.content.sets {
        put_in_set(&g.item_id_sets, name, v, Some(*item)).expect("checked when it was read");
    }
    // Those of `Main` are filled later (`finish`): here they are not known.
    l.projectiles().for_each(|(id, i)| i.sets.iter().for_each(|(n, v)| drop(put_in_list(|f| g.projectile_id_sets.visit(f), n, v, Some(id)))));
    l.npcs().for_each(|(id, i)| i.sets.iter().for_each(|(n, v)| drop(put_in_list(|f| g.npcid_sets.visit(f), n, v, Some(id)))));
    l.buffs().for_each(|(id, i)| i.sets.iter().for_each(|(n, v)| drop(put_in_list(|f| g.buff_id_sets.visit(f), n, v, Some(id)))));
    super::gear::lists(g);
}

/// The game is ready: how many of each Journey wants, and what is to be told of the changes.
pub fn finish(g: &Game) {
    let l = &g.mods.loaded;
    let counts = g.creative_item_sacrifices_catalog.instance.get().sacrifice_count_needed_by_item_id.get();
    for (id, i) in l.items() {
        let mut n = 1;
        counts.try_get_value(&i.like, &mut n);
        counts.set(id, n.max(1));
    }
    // Vanilla fills these in `Main.Initialize`.
    let m = &g.main;
    for (id, p) in l.projectiles() {
        [&m.proj_hostile, &m.proj_hook, &m.proj_pet].iter().map(|a| a.get()).for_each(|a| a.at(id as usize).set(a.at(p.like as usize).get()));
        let frames = m.proj_frames.get();
        frames.at(id as usize).set(if p.image.is_some() { p.frames } else { frames.at(p.like as usize).get() });
    }
    for (id, n) in l.npcs() {
        let caught = m.npc_catchable.get();
        caught.at(id as usize).set(caught.at(n.like as usize).get());
    }
    for (id, b) in l.buffs() {
        let lists = [&m.pvp_buff, &m.persistent_buff, &m.vanity_pet, &m.light_pet, &m.melee_buff, &m.debuff, &m.buff_no_save, &m.buff_no_time_display, &m.buff_double_apply];
        lists.iter().map(|a| a.get()).for_each(|a| a.at(id as usize).set(a.at(b.like as usize).get()));
        for (list, own) in [(&m.debuff, b.debuff), (&m.buff_no_save, b.no_save), (&m.buff_no_time_display, b.no_time)] {
            own.into_iter().for_each(|v| list.get().at(id as usize).set(v));
        }
    }
    let own = l.projectiles().map(|(id, p)| (id, &p.sets)).chain(l.npcs().map(|(id, n)| (id, &n.sets))).chain(l.buffs().map(|(id, b)| (id, &b.sets)));
    own.for_each(|(id, all)| all.iter().filter(|(n, _)| OF_MAIN.contains(&n.as_str())).for_each(|(n, v)| drop(put_in_list(|f| m.visit(f), n, v, Some(id)))));
    for &(id, n) in &l.content.research {
        if n == 0 { drop(counts.remove(&id)) } else { counts.set(id, n) }
    }
    super::tiles::lists(g);
    super::gear::mounts(g);
    let notes = g.mods.notes.borrow();
    if !notes.is_empty() {
        l.tell_with(&g.save_path().0.as_deref().unwrap_or_default(), &notes);
    }
}

/// The texts that are no item's, by their keys.
pub fn plain_texts(g: &Game) -> Vec<(String, String)> {
    let language = g.language.borrow();
    let Some(l) = language.as_ref() else { return vec![] };
    let titles = g.mods.loaded.content.titles.iter().filter_map(|(what, s)| {
        let t = match what {
            Titled::Npc(i) => l.lang.npc_name(&l.manager, *i),
            Titled::Projectile(i) => l.lang.projectile_name(&l.manager, *i),
            _ => return None,
        };
        Some((t.key().to_string(), s.clone()))
    });
    titles.chain(g.mods.loaded.content.texts.iter().cloned()).collect()
}

/// `Main.recipe` as the window reads it.
fn recipe_rows(g: &Game) -> Vec<RecipeEntry> {
    let kinds = |v: Vec<Ref<item::Object>>| -> Vec<(i32, i32)> { v.iter().map(|i| (i.type_.get(), i.stack.get())).take_while(|i| i.0 > 0).collect() };
    let asks = g.mods.asks.borrow();
    (0..g.recipe.num_recipes.get() as usize).map(|n| {
        let r = g.main.recipe.get().at(n).get();
        let bits = [
            (r.need_honey.get(), flags::RECIPE_NEED_HONEY), (r.need_water.get(), flags::RECIPE_NEED_WATER), (r.need_lava.get(), flags::RECIPE_NEED_LAVA),
            (r.need_torch_gods_favor.get(), flags::RECIPE_NEED_TORCH_GODS_FAVOR), (r.alchemy.get(), flags::RECIPE_ALCHEMY), (r.need_snow_biome.get(), flags::RECIPE_NEED_SNOW_BIOME),
            (r.need_graveyard_biome.get(), flags::RECIPE_NEED_GRAVEYARD_BIOME), (r.need_mechdusa.get(), flags::RECIPE_NEED_MECHDUSA),
            (r.not_decraftable.get(), flags::RECIPE_NOT_DECRAFTABLE), (r.crimson.get(), flags::RECIPE_CRIMSON), (r.corruption.get(), flags::RECIPE_CORRUPTION),
        ];
        let made = r.create_item.get();
        let more = asks.iter().find(|a| a.0.same(&r)).map_or(0, |a| if a.1 { flags::RECIPE_NEED_SHIMMER } else { 0 } | if right_world(g, &a.2) { 0 } else { flags::RECIPE_ELSEWHERE });
        let shimmer = r.custom_shimmer_results.get();
        RecipeEntry {
            result: (made.type_.get(), made.stack.get()),
            ingredients: kinds(r.required_item.get().to_list().to_vec()),
            groups: r.accepted_groups.get().to_list().to_vec().into_iter().take_while(|g| *g >= 0).collect(),
            station: r.required_tile.get(),
            flags: bits.iter().filter(|b| b.0).map(|b| b.1).sum::<u16>() | more,
            shimmer: if shimmer.is_null() { vec![] } else { kinds(shimmer.to_vec()) },
        }
    }).collect()
}

/// What the bestiary says of a drop of a mod. Of vanilla's the window has its own words.
fn drop_note(g: &Game, c: &Ref<i_item_drop_rule_condition::Object>) -> Option<String> {
    use i_item_drop_rule_condition as rule;
    let key = match c.kind.get() {
        rule::KIND_MARK => {
            let name = super::npcs::mark_name(g, c.mark_mark.get());
            let boss = g.mods.loaded.npcs().find(|n| n.1.key == name)?.1;
            return Some(format!("After {}", boss.title));
        }
        rule::KIND_CONDITIONS_IS_EXPERT => "IsExpert",
        rule::KIND_CONDITIONS_NOT_EXPERT => "NotExpert",
        rule::KIND_CONDITIONS_IS_MASTER_MODE => "IsMasterMode",
        _ => return None,
    };
    crate::given::text(g, &Str::new(&format!("Bestiary_ItemDropConditions.{key}")), &[]).0.as_deref().map(str::to_string)
}

/// The pages of the bestiary that are not as vanilla's are.
fn pages(g: &Game) -> Vec<modded::Page> {
    let (l, c) = (&g.mods.loaded, &g.mods.loaded.content);
    let mut whom: Vec<i32> = l.npcs().map(|n| n.0).chain(c.npcs.keys().copied()).chain(c.drops.iter().map(|d| d.npc)).chain(c.no_drops.iter().map(|d| d.0)).filter(|n| *n != 0).collect();
    whom.sort_unstable();
    whom.dedup();
    let db = g.main.bestiary_db.get();
    if whom.is_empty() || db.is_null() {
        return vec![];
    }
    use i_bestiary_info_element as element;
    whom.into_iter().filter_map(|npc| {
        let mut e = Ref::default();
        db.by_npc_id.get().try_get_value(&npc, &mut e).then_some(())?;
        let mut p = modded::Page { npc, ..Default::default() };
        for i in e.info.get().to_vec() {
            match i.kind.get() {
                element::KIND_NPC_STATS_REPORT_INFO_ELEMENT => {
                    p.life_max = i.npc_stats_report_info_element_life_max.get();
                    p.defense = i.npc_stats_report_info_element_defense.get();
                    p.damage = i.npc_stats_report_info_element_damage.get();
                    p.knock_back = i.npc_stats_report_info_element_knockback_resist.get();
                    p.value = i.npc_stats_report_info_element_monetary_value.get();
                }
                element::KIND_ITEM_DROP_BESTIARY_INFO_ELEMENT => {
                    let d = i.item_drop_bestiary_info_element_droprate_info.get();
                    let all = if d.conditions.is_null() { vec![] } else { d.conditions.to_vec() };
                    let notes = all.iter().filter_map(|c| drop_note(g, c)).collect();
                    p.drops.push(modded::PageDrop { item: d.item_id, stack: (d.stack_min, d.stack_max), rate: d.drop_rate, notes });
                }
                _ => {}
            }
        }
        Some(p)
    }).collect()
}

/// What the window must know of the mods (kind 0x9A); nothing without them.
pub fn frame(g: &Game) -> Option<Vec<u8>> {
    let (l, c) = (&g.mods.loaded, &g.mods.loaded.content);
    let look = |id: i32| {
        let it = item::new(g);
        crate::given::item_set_defaults(g, &it, id, Default::default());
        let (c, mut r) = (it.color.get(), it.record());
        // The window sorts and names things by the tiles it knows.
        r.create_tile = l.tile(r.create_tile).map_or(r.create_tile, |t| t.like);
        r.mount_type = super::mount_like(g, r.mount_type);
        r.create_wall = l.wall(r.create_wall).map_or(r.create_wall, |w| w.like);
        (r, [c.r(), c.g(), c.b(), c.a()])
    };
    let file = |i: &Option<(std::path::PathBuf, (i32, i32))>| i.as_ref().map_or(String::new(), |p| p.0.to_string_lossy().into_owned());
    let mut all = modded::Mods { texts: plain_texts(g), ..Default::default() };
    all.projectiles = l.projectiles().map(|(_, p)| modded::ModProjectile { key: p.key.clone(), like: p.like, title: p.title.clone(), image: file(&p.image), frames: p.frames, glow: p.glow }).collect();
    all.buffs = l.buffs().map(|(_, b)| modded::ModBuff { key: b.key.clone(), like: b.like, title: b.title.clone(), tooltip: b.tooltip.clone(), image: file(&b.image) }).collect();
    all.npcs = l.npcs().map(|(_, n)| modded::ModNpc { key: n.key.clone(), like: n.like, title: n.title.clone(), image: file(&n.image), head: file(&n.head), boss: n.boss, frames: n.frames, frame_time: n.frame_time, glow: n.glow }).collect();
    all.pages = pages(g);
    let said = |p: &Option<std::path::PathBuf>| p.as_ref().map_or(String::new(), |p| p.to_string_lossy().into_owned());
    all.tiles = l.tiles().map(|(id, t)| modded::ModTile { key: t.key.clone(), like: t.like, title: t.title.clone(), image: file(&t.image), light: t.light, light_below: t.light_below, glow: said(&t.glow), pylon: super::pylons::kinds(l).find(|k| k.1 == id).map_or(0, |k| k.0), crystal: file(&t.crystal), crystal_size: t.crystal.as_ref().map_or([0; 2], |c| [c.1 .0, c.1 .1 / 8]), sign: said(&t.sign), item: super::tiles::left(g, super::load::What::Tile, id).max(0) }).collect();
    all.walls = l.walls().map(|(_, w)| modded::ModWall { key: w.key.clone(), like: w.like, image: file(&w.image) }).collect();
    let gear = &c.gear;
    all.worn = gear.worn.clone();
    all.mounts = gear.mounts.iter().map(|(m, buff)| modded::ModMount { buff: *buff, look: m.own_look.then(|| super::gear::look(g, *buff)), images: m.images.clone().map(|i| i.map_or(String::new(), |p| p.to_string_lossy().into_owned())) }).collect();
    all.prefixes = gear.prefixes.iter().map(|p| modded::ModPrefix { key: p.key.clone(), title: p.title.clone(), tooltip: p.tooltip.clone() }).collect();
    all.classes = gear.classes.iter().map(|c| c.title.clone()).collect();
    all.classed = gear.classed.iter().map(|(i, c)| (*i, *c)).collect();
    all.stations = l.stations.clone();
    let path = |p: &std::path::PathBuf| p.to_string_lossy().into_owned();
    all.music = l.music.iter().map(path).collect();
    all.pictures = l.pictures().map(|(k, p)| (k.clone(), path(p))).collect();
    all.shaders = l.shaders().cloned().collect();
    all.keys = super::settings::now(g);
    all.sounds = l.sounds.iter().map(|s| s.to_string_lossy().into_owned()).collect();
    all.items = l.items().map(|(id, i)| {
        let (record, color) = look(id);
        let image = file(&i.image);
        modded::ModItem { key: i.key.clone(), like: i.like, record, color, title: i.title.clone(), tooltip: i.tooltip.clone(), image, frames: i.frames, hold: i.hold }
    }).collect();
    let titled = c.titles.iter().filter_map(|t| match t.0 { Titled::Item(i) | Titled::Tooltip(i) => Some(i), _ => None });
    // What a new item names is among its own values already.
    let own = |i: &i32| l.item(*i).is_none();
    let mut changed: Vec<i32> = c.items.keys().copied().filter(own).chain(titled).collect();
    changed.sort_unstable();
    changed.dedup();
    let last = |what: Titled| c.titles.iter().rev().find(|t| t.0 == what).map(|t| t.1.clone());
    all.changed = changed.into_iter().map(|id| {
        let (record, color) = look(id);
        modded::Changed { id, record, color, title: last(Titled::Item(id)), tooltip: last(Titled::Tooltip(id)) }
    }).collect();
    if !(c.recipes.is_empty() && c.no_recipes.is_empty() && c.changes.is_empty() && c.groups.is_empty()) {
        all.recipes = recipe_rows(g);
        all.groups = (0..g.recipe_group.next_recipe_group_index.get()).map(|i| g.recipe_group.recipe_groups.get().get(&i).items.get().to_vec()).collect();
    }
    (all != modded::Mods::default()).then(|| modded::frame(&all))
}
