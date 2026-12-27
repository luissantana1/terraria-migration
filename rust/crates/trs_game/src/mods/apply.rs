//! Plan 82, 14b: the mods' changes put into the game's tables. Called from the translated code (ModSource.cs) where vanilla has just made each.

use super::content::{group, npc_field, projectile_field, put_in_set, same_sets, Near, Titled};
use crate::game::Game;
use crate::state::*;
use terraria_rs::item::{modded, recipe::RecipeEntry, recipe_table as flags};
use trs_worldgen::rt::Ref;

/// In `NPC.SetDefaults`, before the difficulty; `id` also below 0.
pub fn npc_numbers(g: &Game, n: Ref<npc::Object>, id: i32) {
    let all = &g.mods.loaded.content.npcs;
    if !all.is_empty() {
        all.get(&id).into_iter().flatten().for_each(|(name, v)| npc_field(&n, name, v).expect("checked when it was read"));
    }
}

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
    for r in &c.recipes {
        let now = g.recipe.current_recipe.get();
        let put = |i: Ref<item::Object>, (kind, stack): (i32, i32)| {
            crate::given::item_set_defaults(g, &i, kind, Default::default());
            i.stack.set(stack);
        };
        put(now.create_item.get(), r.result);
        r.ingredients.iter().enumerate().for_each(|(n, i)| put(now.required_item.get().at(n).get(), *i));
        r.groups.iter().for_each(|name| drop(group(&g.recipe_groups, name, |r| recipe::require_group(g, &now, r))));
        now.required_tile.set(r.station);
        for n in &r.near {
            match n {
                Near::Water => now.need_water.set(true),
                Near::Honey => now.need_honey.set(true),
                Near::Lava => now.need_lava.set(true),
                Near::Snow => now.need_snow_biome.set(true),
                Near::Graveyard => now.need_graveyard_biome.set(true),
            }
        }
        recipe::add_recipe(g);
    }
}

fn condition(kind: u16) -> Ref<i_item_drop_rule_condition::Object> {
    let c = Ref::new(i_item_drop_rule_condition::Object::default());
    c.kind.set(kind);
    c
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
        // As tModLoader's `RemoveWhere`: a rule for this item alone, not one choice among several.
        let gone: i32 = lists.iter().map(|l| l.remove_all(|r| r.common_drop_item_id.get() == item)).sum();
        if gone == 0 {
            let who = if npc == 0 { "all".into() } else { npcid::search_name(npc).0.as_deref().unwrap_or_default().to_string() };
            note(g, format!("drops.toml: {who} has no rule for {} alone: nothing removed", name_of(g, item)));
        }
    }
    for r in &c.drops {
        let ((num, of), (least, most)) = (r.chance, r.stack);
        let rule = match r.when {
            Some(k) => item_drop_rule::by_condition(g, condition(k), r.item, of, least, most, num),
            None => common_drop::new(g, r.item, of, least, most, num),
        };
        match r.npc {
            0 => item_drop_database::register_to_global(g, &d, rule),
            n => item_drop_database::register_to_npc(g, &d, n, rule),
        };
    }
}

/// In `Chest.SetupShop`: `num` places are filled. Says how many are now.
pub fn shop(g: &Game, shop: Ref<chest::Object>, kind: i32, mut num: i32) -> i32 {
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
        if !s.when.is_none_or(|k| i_item_drop_rule_condition::v_can_drop(g, &condition(k), Default::default())) {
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
    l.buffs().for_each(|(id, i)| same_sets(|f| g.buff_id_sets.visit(f), id, i.like));
    for (item, name, v) in &g.mods.loaded.content.sets {
        put_in_set(&g.item_id_sets, name, v, Some(*item)).expect("checked when it was read");
    }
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
    for (id, b) in l.buffs() {
        let lists = [&m.pvp_buff, &m.persistent_buff, &m.vanity_pet, &m.light_pet, &m.melee_buff, &m.debuff, &m.buff_no_save, &m.buff_no_time_display, &m.buff_double_apply];
        lists.iter().map(|a| a.get()).for_each(|a| a.at(id as usize).set(a.at(b.like as usize).get()));
        for (list, own) in [(&m.debuff, b.debuff), (&m.buff_no_save, b.no_save), (&m.buff_no_time_display, b.no_time)] {
            own.into_iter().for_each(|v| list.get().at(id as usize).set(v));
        }
    }
    for &(id, n) in &l.content.research {
        if n == 0 { drop(counts.remove(&id)) } else { counts.set(id, n) }
    }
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
    (0..g.recipe.num_recipes.get() as usize).map(|n| {
        let r = g.main.recipe.get().at(n).get();
        let bits = [
            (r.need_honey.get(), flags::RECIPE_NEED_HONEY), (r.need_water.get(), flags::RECIPE_NEED_WATER), (r.need_lava.get(), flags::RECIPE_NEED_LAVA),
            (r.need_torch_gods_favor.get(), flags::RECIPE_NEED_TORCH_GODS_FAVOR), (r.alchemy.get(), flags::RECIPE_ALCHEMY), (r.need_snow_biome.get(), flags::RECIPE_NEED_SNOW_BIOME),
            (r.need_graveyard_biome.get(), flags::RECIPE_NEED_GRAVEYARD_BIOME), (r.need_mechdusa.get(), flags::RECIPE_NEED_MECHDUSA),
            (r.not_decraftable.get(), flags::RECIPE_NOT_DECRAFTABLE), (r.crimson.get(), flags::RECIPE_CRIMSON), (r.corruption.get(), flags::RECIPE_CORRUPTION),
        ];
        let made = r.create_item.get();
        let shimmer = r.custom_shimmer_results.get();
        RecipeEntry {
            result: (made.type_.get(), made.stack.get()),
            ingredients: kinds(r.required_item.get().to_list().to_vec()),
            groups: r.accepted_groups.get().to_list().to_vec().into_iter().take_while(|g| *g >= 0).collect(),
            station: r.required_tile.get(),
            flags: bits.iter().filter(|b| b.0).map(|b| b.1).sum(),
            shimmer: if shimmer.is_null() { vec![] } else { kinds(shimmer.to_vec()) },
        }
    }).collect()
}

/// What the window must know of the mods (kind 0x9A); nothing without them.
pub fn frame(g: &Game) -> Option<Vec<u8>> {
    let (l, c) = (&g.mods.loaded, &g.mods.loaded.content);
    let look = |id: i32| {
        let it = item::new(g);
        crate::given::item_set_defaults(g, &it, id, Default::default());
        let c = it.color.get();
        (it.record(), [c.r(), c.g(), c.b(), c.a()])
    };
    let file = |i: &Option<(std::path::PathBuf, (i32, i32))>| i.as_ref().map_or(String::new(), |p| p.0.to_string_lossy().into_owned());
    let mut all = modded::Mods { texts: plain_texts(g), ..Default::default() };
    all.projectiles = l.projectiles().map(|(_, p)| modded::ModProjectile { key: p.key.clone(), like: p.like, title: p.title.clone(), image: file(&p.image), frames: p.frames, glow: p.glow }).collect();
    all.buffs = l.buffs().map(|(_, b)| modded::ModBuff { key: b.key.clone(), like: b.like, title: b.title.clone(), tooltip: b.tooltip.clone(), image: file(&b.image) }).collect();
    all.sounds = l.sounds.iter().map(|s| s.to_string_lossy().into_owned()).collect();
    all.items = l.items().map(|(id, i)| {
        let (record, color) = look(id);
        let image = file(&i.image);
        modded::ModItem { key: i.key.clone(), like: i.like, record, color, title: i.title.clone(), tooltip: i.tooltip.clone(), image }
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
    if !(c.recipes.is_empty() && c.no_recipes.is_empty() && c.groups.is_empty()) {
        all.recipes = recipe_rows(g);
        all.groups = (0..g.recipe_group.next_recipe_group_index.get()).map(|i| g.recipe_group.recipe_groups.get().get(&i).items.get().to_vec()).collect();
    }
    (all != modded::Mods::default()).then(|| modded::frame(&all))
}
