//! What a mod asks of the game as a list of whole numbers (`facts` of the mod API): about one recipe, item, NPC, one of vanilla's lists, or what is near the
//! one who plays here. How each list is laid out stands at its arm; a mod built for one version reads only what it knows, so new numbers go to the end.

use super::reach::a_player;
use crate::game::Game;
use crate::state::*;
use trs_worldgen::check::Field;
use trs_worldgen::rt::{Arr, Ref, Var};
use trs_worldgen::vals::Color;

fn color(c: Color) -> i32 {
    c.packed as i32
}
/// The mod whose thing has this key (`mod:name`), by its place among the mods; vanilla's: -1.
fn mod_of(g: &Game, key: Option<&str>) -> i32 {
    let Some((of, _)) = key.and_then(|k| k.split_once(':')) else { return -1 };
    g.mods.loaded.mods.iter().position(|m| m.name == of).map_or(-1, |n| n as i32)
}
fn mod_of_item(g: &Game, id: i32) -> i32 {
    mod_of(g, g.mods.loaded.item(id).map(|i| i.key.as_str()))
}
fn held(all: Arr<Ref<item::Object>>) -> Vec<i32> {
    all.to_list().to_vec().iter().flat_map(|i| if i.is_null() { [0; 3] } else { [i.type_.get(), i.stack.get(), i.prefix.get() as i32] }).collect()
}
/// The townsperson who sells what `Chest.SetupShop` has under each number, from 1 on.
const KEEPERS: [i32; 25] = [17, 19, 20, 38, 54, 107, 108, 124, 142, 160, 178, 207, 208, 209, 227, 228, 229, 353, 368, 453, 550, 588, 633, 663, 227];

/// What vanilla's groups are called, in the order `Recipe.SetupRecipeGroups` makes them.
const GROUPS: [&str; 34] = ["NPCName.Bird", "NPCName.Scorpion", "NPCName.Squirrel", "LegacyMisc.85", "LegacyMisc.86", "LegacyMisc.87", "LegacyMisc.88", "LegacyMisc.95", "LegacyMisc.105", "NPCName.Turtle", "Misc.Macaw", "Misc.Cockatiel", "Misc.CloudBalloon", "Misc.BlizzardBalloon", "Misc.SandstormBalloon", "Misc.CritterGuides", "Misc.NatureGuides", "Misc.Seashells", "Misc.Fruit", "Misc.Balloon", "ItemName.CobaltBar", "ItemName.MythrilBar", "ItemName.AdamantiteBar", "Misc.GemCritter", "ItemName.MagicMirror", "ItemName.Wood", "ItemName.StoneBlock", "ItemName.SandBlock", "ItemName.IronBar", "ItemName.SilverBar", "ItemName.GoldBar", "LegacyMisc.51", "LegacyMisc.38", "Misc.Jellyfish"];
fn any_of(g: &Game, n: i32, group: &recipe_group::Object) -> String {
    let name = match GROUPS.get(n as usize) {
        Some(key) => text(g, key).unwrap_or_default(),
        None => group.items.get().to_vec().first().map(|i| crate::given::item_name(g, *i).0.map_or(String::new(), |s| s.to_string())).unwrap_or_default(),
    };
    crate::given::text(g, &trs_worldgen::rt::Str::new("CombineFormat.RecipeGroup"), &[("", trs_worldgen::rt::Str::new(&name))]).0.map_or(name, |s| s.to_string())
}
/// Whether the bestiary shows what falls under this condition (`CanShowItemDropInUI`).
fn said_of(g: &Game, c: &Ref<i_item_drop_rule_condition::Object>) -> bool {
    use i_item_drop_rule_condition::*;
    let (expert, hard, remix, crimson) = (main::get_expert_mode(g), g.main.hard_mode.get(), g.main.remix_world.get(), g.world_gen.crimson.get());
    match c.kind.get() {
        KIND_CONDITIONS_IS_EXPERT | KIND_CONDITIONS_LEGACY_HACK_IS_BOSS_AND_EXPERT => expert,
        KIND_CONDITIONS_NOT_EXPERT | KIND_CONDITIONS_LEGACY_HACK_IS_BOSS_AND_NOT_EXPERT => !expert,
        KIND_CONDITIONS_IS_MASTER_MODE => main::get_master_mode(g),
        KIND_CONDITIONS_NOT_MASTER_MODE => !main::get_master_mode(g),
        KIND_CONDITIONS_RED_HAT_SKELETRON => main::get_difficulty(g) >= 4.0,
        KIND_CONDITIONS_DROP_EXTRA_GEL => special_seed_features::get_should_drop_extra_gel(g),
        KIND_CONDITIONS_NOT_DROP_EXTRA_GEL => !special_seed_features::get_should_drop_extra_gel(g),
        KIND_CONDITIONS_MECHDUSA_KILL => special_seed_features::get_mechdusa(g),
        KIND_CONDITIONS_IS_CRIMSON => crimson,
        KIND_CONDITIONS_IS_CORRUPTION => !crimson,
        KIND_CONDITIONS_IS_CRIMSON_AND_NOT_EXPERT => crimson && !expert,
        KIND_CONDITIONS_IS_CORRUPTION_AND_NOT_EXPERT => !crimson && !expert,
        KIND_CONDITIONS_EASYMODE => !hard,
        KIND_CONDITIONS_REMIX_SEED => remix,
        KIND_CONDITIONS_NOT_REMIX_SEED => !remix,
        KIND_CONDITIONS_REMIX_SEED_EASYMODE => remix && !hard,
        KIND_CONDITIONS_REMIX_SEED_HARDMODE => remix && hard,
        KIND_CONDITIONS_NOT_REMIX_SEED_EASYMODE => !remix && !hard,
        KIND_CONDITIONS_NOT_REMIX_SEED_HARDMODE => !remix && hard,
        KIND_CONDITIONS_TENTH_ANNIVERSARY_IS_UP => g.main.tenth_anniversary_world.get(),
        KIND_CONDITIONS_TENTH_ANNIVERSARY_IS_NOT_UP => !g.main.tenth_anniversary_world.get(),
        KIND_CONDITIONS_DONT_STARVE_IS_UP => g.main.dont_starve_world.get(),
        KIND_CONDITIONS_DONT_STARVE_IS_NOT_UP => !g.main.dont_starve_world.get(),
        KIND_CONDITIONS_SKYBLOCK_IS_UP => g.world_gen_skyblock.low_tiles.get(),
        KIND_CONDITIONS_SKYBLOCK_IS_NOT_UP => !g.world_gen_skyblock.low_tiles.get(),
        KIND_CONDITIONS_SKYBLOCK_IS_UP_NO_SICKLE | KIND_CONDITIONS_EYE_OF_CTHULHU_DEFEATED_AND_NO_ALTARS_IN_WORLD => false,
        _ => true,
    }
}

/// One of vanilla's lists of numbers or of yes and no, by its name (`Main.tileSolid`, `ItemID.Sets.ExtractinatorMode`).
fn list(g: &Game, list: &str) -> Vec<i32> {
    let name = match list.split_once(".Sets.") {
        Some((of, n)) => format!("Terraria.ID.{of}+Sets{}{n}", if n.contains('.') { "+" } else { "." }),
        None => format!("Terraria.{list}"),
    };
    let mut found = None;
    let mut look = |n: &str, v: &dyn Field| {
        let Some(v) = v.any().filter(|_| n == name) else { return };
        found = if let Some(a) = v.downcast_ref::<Var<Arr<bool>>>() {
            Some(a.get()).filter(|a| !a.is_null()).map(|a| a.to_list().to_vec().into_iter().map(i32::from).collect())
        } else if let Some(a) = v.downcast_ref::<Var<Arr<i32>>>() {
            Some(a.get()).filter(|a| !a.is_null()).map(|a| a.to_list().to_vec())
        } else {
            None
        };
    };
    match list.split('.').next().unwrap_or_default() {
        "Main" => g.main.visit(&mut look),
        "TileID" if list.contains(".RoomNeeds.") => g.tile_id_sets_room_needs.visit(&mut look),
        "TileID" => g.tile_id_sets.visit(&mut look),
        "WallID" => g.wall_id_sets.visit(&mut look),
        "ItemID" => g.item_id_sets.visit(&mut look),
        "NPCID" => g.npcid_sets.visit(&mut look),
        "ProjectileID" => g.projectile_id_sets.visit(&mut look),
        "BuffID" => g.buff_id_sets.visit(&mut look),
        "MountID" => g.mount_id_sets.visit(&mut look),
        _ => {}
    }
    found.unwrap_or_else(|| {
        println!("[MODS] there is no list {list}: it counts as empty");
        vec![]
    })
}

fn recipe_at(g: &Game, n: i32) -> Option<Ref<recipe::Object>> {
    (0..g.recipe.num_recipes.get()).contains(&n).then(|| g.main.recipe.get().at(n as usize).get()).filter(|r| !r.is_null())
}
fn needs(r: &recipe::Object) -> i32 {
    let all = [&r.need_water, &r.need_honey, &r.need_lava, &r.need_snow_biome, &r.need_graveyard_biome, &r.need_torch_gods_favor, &r.need_mechdusa, &r.alchemy, &r.corruption, &r.crimson, &r.not_decraftable];
    all.iter().enumerate().fold(0, |n, (i, v)| n | (v.get() as i32) << i)
}

fn of_item(g: &Game, n: i32) -> Option<Vec<i32>> {
    let all = g.content_samples.items_by_type.get();
    if !all.contains_key(&n) {
        return None;
    }
    let i = all.get(&n);
    let class = [&i.melee, &i.ranged, &i.magic, &i.summon].iter().position(|c| c.get()).map_or(0, |c| c as i32 + 1);
    let sorted = g.content_samples.item_creative_sorting_id.get();
    let (group, order) = if sorted.contains_key(&n) { let s = sorted.get(&n); (s.group, s.order_in_group) } else { (0, n) };
    let mut wants = 0;
    creative_item_sacrifices_catalog::try_get_sacrifice_count_cap_to_unlock_infinite_items(g, &g.creative_item_sacrifices_catalog.instance.get(), n, &mut wants);
    Some(vec![
        i.damage.get(), i.defense.get(), i.use_ammo.get(), i.ammo.get(), i.pick.get(), i.axe.get(), i.hammer.get(), i.create_tile.get(), i.create_wall.get(), i.place_style.get(),
        i.accessory.get() as i32, i.head_slot.get(), i.body_slot.get(), i.leg_slot.get(), i.wing_slot.get() as i32, i.vanity.get() as i32, i.consumable.get() as i32, i.heal_life.get(), i.heal_mana.get(), i.buff_type.get(),
        i.bait.get(), i.fishing_pole.get(), i.dye.get() as i32, i.hair_dye.get() as i32, i.make_npc.get() as i32, i.mount_type.get(), i.material.get() as i32, i.quest_item.get() as i32, i.sentry.get() as i32, i.shoot.get(),
        i.expert.get() as i32, 0, i.rare.get(), i.value.get(), i.max_stack.get(), i.not_ammo.get() as i32, class, color(i.color.get()), i.alpha.get(), (i.use_style.get() == 9) as i32,
        i.shop_special_currency.get(), i.width.get(), i.height.get(), i.use_style.get(), i.use_time.get(), i.use_animation.get(), i.crit.get(), i.mana.get(), i.knock_back.get().to_bits() as i32, i.tile_boost.get(),
        group, order, wants, mod_of_item(g, n), i.expert_only.get() as i32,
    ])
}
fn of_npc(g: &Game, n: i32) -> Option<Vec<i32>> {
    let all = g.content_samples.npcs_by_net_id.get();
    if !all.contains_key(&n) {
        return None;
    }
    let (i, sorted, stars) = (all.get(&n), g.content_samples.npc_bestiary_sorting_id.get(), g.content_samples.npc_bestiary_rarity_stars.get());
    let t = i.type_.get();
    let frames = g.main.npc_frame_count.get();
    Some(vec![
        t, i.net_id.get(), i.life_max.get(), i.damage.get(), i.defense.get(), color(i.color.get()), i.alpha.get(), if (0..frames.len()).contains(&t) { frames.at(t as usize).get() } else { 1 }, i.town_npc.get() as i32, i.boss.get() as i32,
        i.friendly.get() as i32, if sorted.contains_key(&n) { sorted.get(&n) } else { -1 }, if stars.contains_key(&n) { stars.get(&n) } else { 0 }, npc::type_to_default_head_index(g, t), i.width.get(), i.height.get(), i.value.get().to_bits() as i32,
        mod_of(g, g.mods.loaded.npc(t).map(|i| i.key.as_str())), i.knock_back_resist.get().to_bits() as i32,
    ])
}

/// The slots of a player by what a mod calls them.
fn slots(g: &Game, p: &Ref<player::Object>, of: &str) -> Result<Arr<Ref<item::Object>>, String> {
    let bank = |b: &Var<Ref<chest::Object>>| if b.get().is_null() { Arr::from_vec(vec![]) } else { b.get().item.get() };
    Ok(match of {
        "inventory" => p.inventory.get(),
        "armor" => p.armor.get(),
        "dye" => p.dye.get(),
        "miscEquips" => p.misc_equips.get(),
        "miscDyes" => p.misc_dyes.get(),
        "bank" => bank(&p.bank),
        "bank2" => bank(&p.bank2),
        "bank3" => bank(&p.bank3),
        "bank4" => bank(&p.bank4),
        "mouse" => Arr::from_vec(vec![g.main.mouse_item.get()]),
        _ => return Err(format!("a player holds nothing called {of}")),
    })
}
/// An item as it comes out of nothing; `kind` 0: none.
fn made(g: &Game, kind: i32, stack: i32, prefix: i32) -> Ref<item::Object> {
    let i = item::new(g);
    if kind > 0 {
        crate::given::item_set_defaults(g, &i, kind, Default::default());
        if prefix > 0 {
            crate::given::item_prefix_i32(g, &i, prefix);
        }
        i.stack.set(stack.clamp(1, i.max_stack.get().max(1)));
    }
    i
}

/// The list `name`, of number `n`; empty when there is none.
pub fn facts(g: &Game, name: &str, n: i32) -> Result<Vec<i32>, String> {
    let me = || a_player(g, g.main.my_player.get());
    let whole = |v: Option<Vec<i32>>| Ok(v.unwrap_or_default());
    if let Some(of) = name.strip_prefix("list:") {
        return Ok(list(g, of));
    }
    // The number of a thing of kind `n` (`names` of the API); nothing where nobody knows it, as when its mod is not there.
    if let Some(of) = name.strip_prefix("number:") {
        return Ok(super::wasm::number(g, "", n, of).into_iter().collect());
    }
    if let Some(of) = name.strip_prefix("held:") {
        let p = a_player(g, n)?;
        let bank = |b: &Var<Ref<chest::Object>>| if b.get().is_null() { vec![] } else { held(b.get().item.get()) };
        return Ok(match of {
            "inventory" => held(p.inventory.get()),
            "armor" => held(p.armor.get()),
            "dye" => held(p.dye.get()),
            "miscEquips" => held(p.misc_equips.get()),
            "miscDyes" => held(p.misc_dyes.get()),
            "bank" => bank(&p.bank),
            "bank2" => bank(&p.bank2),
            "bank3" => bank(&p.bank3),
            "bank4" => bank(&p.bank4),
            "mouse" => held(Arr::from_vec(vec![g.main.mouse_item.get()])),
            _ => return Err(format!("a player holds nothing called {of}")),
        });
    }
    // `give:item:stack:prefix`: he gets it, what finds no room lies before him. `hold:…`: it hangs on his pointer now.
    if let Some((what, of)) = name.split_once(':').filter(|w| matches!(w.0, "give" | "hold")) {
        let v: Vec<i32> = of.split(':').filter_map(|v| v.parse().ok()).collect();
        let (&[kind, stack, prefix], 0) = (&v[..], g.main.net_mode.get()) else { return Ok(vec![]) };
        let (p, i) = (me()?, item::new(g));
        if kind > 0 {
            crate::given::item_set_defaults(g, &i, kind, Default::default());
            if prefix > 0 {
                crate::given::item_prefix_i32(g, &i, prefix);
            }
            i.stack.set(stack.clamp(1, i.max_stack.get().max(1)));
        }
        if what == "hold" {
            g.main.mouse_item.set(i);
            return Ok(vec![1]);
        }
        if kind > 0 {
            let left = player::get_item(g, &p, i, g.get_item_settings.item_created_from_item_usage.get());
            if left.stack.get() > 0 {
                super::reach::drop_item(g, p.position.get().x + 10.0, p.position.get().y + 20.0, kind, left.stack.get())?;
            }
        }
        return Ok(vec![1]);
    }
    // Item `n` (as the API numbers them) is this now: `becomes:item:stack:prefix`, or as another one: `like:NUMBER`. `swap:NUMBER`: each lies where the other did.
    if let Some((what, of)) = name.split_once(':').filter(|w| matches!(w.0, "becomes" | "like" | "swap" | "room")) {
        let v: Vec<i32> = of.split(':').filter_map(|v| v.parse().ok()).collect();
        match (what, &v[..]) {
            ("becomes", &[kind, stack, prefix]) => super::reach::put_item(g, n, made(g, kind, stack, prefix))?,
            ("like", &[from]) => {
                let was = super::reach::item_at(g, from)?;
                let i = made(g, if was.stack.get() > 0 { was.type_.get() } else { 0 }, was.stack.get(), was.prefix.get() as i32);
                i.favorited.set(was.favorited.get());
                super::reach::put_item(g, n, i)?;
            }
            ("swap", &[from]) => {
                let (a, b) = (super::reach::item_at(g, n)?, super::reach::item_at(g, from)?);
                super::reach::put_item(g, n, b)?;
                super::reach::put_item(g, from, a)?;
            }
            // Whether player `n` has room for that item outside the void bag.
            ("room", &[from]) => {
                let s = player::item_space_item(g, &a_player(g, n)?, super::reach::item_at(g, from)?);
                return Ok(vec![(s.can_take_item && !s.item_is_going_to_void_vault) as i32]);
            }
            _ => return Err(format!("{name:?} lacks a number")),
        }
        return Ok(vec![1]);
    }
    if let Some(of) = name.strip_prefix("slots:") {
        let p = a_player(g, n)?;
        return Ok(slots(g, &p, of)?.to_list().to_vec().iter().flat_map(|i| if i.is_null() || i.type_.get() <= 0 || i.stack.get() <= 0 { [0; 4] } else { [i.type_.get(), i.stack.get(), i.prefix.get() as i32, i.favorited.get() as i32] }).collect());
    }
    // What only the game itself changes, where one plays alone.
    let alone = g.main.net_mode.get() == 0;
    let numbers = |of: &str| of.split(':').filter_map(|v| v.parse::<i32>().ok()).collect::<Vec<_>>();
    // `put:LIST:SLOT:item:stack:prefix:favorite`: this lies in that slot of player `n` now.
    if let Some((of, v)) = name.strip_prefix("put:").and_then(|v| v.split_once(':')).filter(|_| alone) {
        let (p, v) = (a_player(g, n)?, numbers(v));
        let &[slot, kind, stack, prefix, favorite] = &v[..] else { return Err(format!("{name}: not a slot and an item")) };
        let i = made(g, kind, stack, prefix);
        i.favorited.set(favorite != 0 && kind > 0);
        if of == "mouse" {
            g.main.mouse_item.set(i.clone());
            if player::get_selected_item(g, &p) == 58 {
                p.inventory.get().at(58).set(i);
            }
            return Ok(vec![1]);
        }
        let all = slots(g, &p, of)?;
        if !(0..all.len()).contains(&slot) {
            return Err(format!("{of} has no slot {slot}"));
        }
        all.at(slot as usize).set(i);
        return Ok(vec![1]);
    }
    // `into:item:stack:prefix:favorite`: into the bag of player `n`; how much finds no room.
    if let Some(of) = name.strip_prefix("into:").filter(|_| alone) {
        let (p, v) = (a_player(g, n)?, numbers(of));
        let &[kind, stack, prefix, favorite] = &v[..] else { return Err(format!("{name}: not an item")) };
        if kind <= 0 {
            return Ok(vec![0]);
        }
        let i = made(g, kind, stack, prefix);
        i.favorited.set(favorite != 0);
        let left = player::get_item(g, &p, i, g.get_item_settings.quick_transfer_from_slot.get());
        return Ok(vec![if left.type_.get() > 0 { left.stack.get() } else { 0 }]);
    }
    if let Some((what, of)) = name.split_once(':').filter(|w| alone && matches!(w.0, "chest" | "sign" | "talk")) {
        let (p, v) = (a_player(g, n)?, of.parse::<i32>().map_err(|_| format!("{name}: no number"))?);
        match what {
            "chest" => p.chest.set(v),
            "sign" => p.sign.set(v),
            _ => player::set_talk_npc(g, &p, v.clamp(-1, 199)),
        }
        return Ok(vec![1]);
    }
    // `lay:x:y:which:value`: the kind (0) of the tile there or its place in the picture (1, 2).
    if let Some(of) = name.strip_prefix("lay:").filter(|_| alone) {
        let v = numbers(of);
        let &[x, y, which, value] = &v[..] else { return Err(format!("{name}: not a tile")) };
        let Some(t) = super::reach::tile_at(g, x, y) else { return Ok(vec![]) };
        match which {
            0 if (0..g.tile_id.count.get() as i32).contains(&value) => t.type_.set(value as u16),
            1 => t.frame_x.set(value as i16),
            2 => t.frame_y.set(value as i16),
            _ => return Err(format!("{name}: not a value of a tile")),
        }
        return Ok(vec![1]);
    }
    if let Some(of) = name.strip_prefix("frame:") {
        let v = numbers(of);
        if let &[x, y] = &v[..] {
            super::reach::frame_tile(g, x, y)?;
        }
        return Ok(vec![]);
    }
    if let Some(of) = name.strip_prefix("later:") {
        let s = &g.shimmer_transforms_recipe_sets;
        let all = if of == "golem" { s.post_golem.get() } else { s.post_skeletron.get() };
        return Ok(if all.is_null() { vec![] } else { all.to_list().to_vec().iter().enumerate().filter(|v| *v.1).map(|v| v.0 as i32).collect() });
    }
    // What a mod lets count for player `n` as if he wore it: `prefix`, `armor` or `equip`, then the item and its prefix.
    if let Some(of) = name.strip_prefix("wear:") {
        let mut v = of.split(':');
        let (how, kind, prefix) = (v.next().unwrap_or_default(), v.next().and_then(|v| v.parse().ok()).unwrap_or(0), v.next().and_then(|v| v.parse().ok()).unwrap_or(0));
        if kind <= 0 {
            return Ok(vec![]);
        }
        let (p, i) = (a_player(g, n)?, item::new(g));
        crate::given::item_set_defaults(g, &i, kind, Default::default());
        if prefix > 0 {
            crate::given::item_prefix_i32(g, &i, prefix);
        }
        match how {
            "prefix" => player::grant_prefix_benefits(g, &p, i),
            "armor" => player::grant_armor_benefits(g, &p, i),
            "equip" => {
                // It is shown: what is set for the place it borrows does not hide it.
                let hides = p.hide_visible_accessory.get();
                let was = hides.at(3).get();
                hides.at(3).set(false);
                player::apply_equip_functional(g, &p, 3, i);
                hides.at(3).set(was);
            }
            _ => return Err(format!("nothing is worn as {how}")),
        }
        return Ok(vec![1]);
    }
    // With numbers as the bits of an `f32`: `light:r:g:b` on every tile; `slope:x:y:vx:vy:w:h:down` gives place and speed; `hurts:x:y:w:h`; `flash:style:x:y:w:h`.
    if let Some((what, of)) = name.split_once(':').filter(|w| matches!(w.0, "light" | "slope" | "hurts" | "flash")) {
        let v: Vec<i32> = of.split(':').filter_map(|v| v.parse().ok()).collect();
        let f = |i: usize| f32::from_bits(v[i] as u32);
        let at = |i: usize| trs_worldgen::vals::Vector2 { x: f(i), y: f(i + 1) };
        return Ok(match (what, v.len()) {
            ("light", 3) => {
                super::show::light(g, [f(0), f(1), f(2)]);
                vec![1]
            }
            ("slope", 7) => {
                let r = collision::slope_collision(g, at(0), at(2), f(4) as i32, f(5) as i32, f(6), false, false);
                [r.x, r.y, r.z, r.w].map(|v| v.to_bits() as i32).into()
            }
            ("hurts", 4) => vec![collision::any_hurting_tiles(g, at(0), f(2) as i32, f(3) as i32) as i32],
            ("flash", 5) => {
                let r = trs_worldgen::vals::Rectangle { x: f(1) as i32, y: f(2) as i32, width: f(3) as i32, height: f(4) as i32 };
                main::teleport_effect(g, r, f(0) as i32, 0, 1.0, 0, Default::default());
                vec![1]
            }
            _ => return Err(format!("{name:?} lacks a number")),
        });
    }
    match name {
        // The tiles of a whole column from the top, -1 where there is none.
        "column" => Ok((0..g.main.max_tiles_y.get()).map(|y| super::reach::tile(g, n, y)).collect()),
        // How many there are: items, NPCs, tiles, projectiles, recipes, words (prefixes), mods, the place of the mod's own is not said.
        "tile" => Ok(super::reach::tile_at(g, n & 0xffff, n >> 16).filter(|t| super::tiles::active(*t)).map_or(vec![], |t| vec![super::objects::own_kind(g, n & 0xffff, n >> 16), t.frame_x.get() as i32, t.frame_y.get() as i32])),
        "shimmer" => {
            let i = made(g, n, 1, 0);
            i.stack.set(i.max_stack.get().max(1));
            Ok(vec![item::can_shimmer(g, &i) as i32, item::get_shimmer_equivalent_type(g, &i, false), shimmer_transforms::get_decrafting_recipe_index(g, item::get_shimmer_equivalent_type(g, &i, true)), item::find_decraft_amount(g, &i)])
        }
        "counts" => {
            let l = &g.mods.loaded;
            let most = |vanilla: i32, ids: &mut dyn Iterator<Item = i32>| ids.fold(vanilla, |m, i| m.max(i + 1));
            Ok(vec![
                most(6196, &mut l.items().map(|i| i.0)), most(697, &mut l.npcs().map(|i| i.0)), g.main.tile_solid.get().len(), most(g.projectile_id.count.get() as i32, &mut l.projectiles().map(|i| i.0)),
                g.recipe.num_recipes.get(), g.prefix_id.count.get() as i32, l.mods.len() as i32,
            ])
        }
        "item" => whole(of_item(g, n)),
        "npc" => whole(of_npc(g, n)),
        // Result, how many, station, what must be near (bits), the result's mod, the number of ingredients, each with how many, the groups that may stand for them.
        "recipe" => whole(recipe_at(g, n).map(|r| {
            let result = r.create_item.get();
            let with: Vec<_> = r.required_item.get().to_list().to_vec().into_iter().filter(|i| !i.is_null() && i.type_.get() > 0).map(|i| [i.type_.get(), i.stack.get()]).collect();
            let mut v = vec![result.type_.get(), result.stack.get(), r.required_tile.get(), needs(&r), mod_of_item(g, result.type_.get()), with.len() as i32];
            let all = g.recipe_group.recipe_groups.get();
            v.extend(with.into_iter().flatten());
            v.extend(r.accepted_groups.get().to_list().to_vec().into_iter().filter(|n| *n >= 0 && all.contains_key(n)));
            v
        })),
        "groups" => {
            let all = g.recipe_group.recipe_groups.get();
            Ok((0..=g.recipe_group.next_recipe_group_index.get()).filter(|i| all.contains_key(i)).collect())
        }
        // The one it is shown as, then all.
        "group" => {
            let all = g.recipe_group.recipe_groups.get();
            whole(all.contains_key(&n).then(|| {
                let items = all.get(&n).items.get().to_vec();
                items.first().copied().into_iter().chain(items.iter().copied()).collect()
            }))
        }
        // What an NPC leaves: item, the least, the most, how likely (the bits of an `f32`), whether the bestiary says it.
        "drops" => {
            let d = g.main.item_drops_db.get();
            let all = trs_worldgen::rt::List::new();
            if !d.is_null() {
                for r in item_drop_database::get_rules_for_npcid(g, &d, n, false).to_vec() {
                    i_item_drop_rule::v_report_droprates(g, &r, all.clone(), drop_rate_info_chain_feed::new(g, 1.0));
                }
            }
            Ok(all.to_vec().into_iter().flat_map(|i: drop_rate_info::Struct| {
                let said = i.conditions.is_null() || i.conditions.to_vec().iter().all(|c| said_of(g, c));
                [i.item_id, i.stack_min, i.stack_max, i.drop_rate.to_bits() as i32, said as i32]
            }).collect())
        }
        // Water, honey, lava, snow, graveyard, then the stations.
        "near" => {
            let p = me()?;
            let mut v: Vec<i32> = [p.adj_water_source.get(), p.adj_honey.get(), p.adj_lava.get(), player::get_zone_snow(g, &p), player::get_zone_graveyard(g, &p)].map(i32::from).into();
            v.extend(p.adj_tile.get().to_list().to_vec().iter().enumerate().filter(|t| *t.1).map(|t| t.0 as i32));
            Ok(v)
        }
        // The recipes he can make now.
        "available" => {
            let p = me()?;
            Ok((0..g.recipe.num_recipes.get()).filter(|i| {
                let r = g.main.recipe.get().at(*i as usize).get();
                // Asked for each recipe, but only the first counts what he has.
                if *i == 0 { host_write::can_craft(g, p.clone(), r, true, g.player_settings.craft_from_nearby_chests.get()); return makes(g, &p, *i); }
                makes(g, &p, *i)
            }).collect())
        }
        // Takes what one of it needs from him; what comes of it the mod gives him. One who has joined must ask the server, which a mod does not.
        "craft" => {
            let p = me()?;
            let Some(r) = recipe_at(g, n).filter(|_| g.main.net_mode.get() == 0) else { return Ok(vec![]) };
            if !super::may_make(g, r.clone(), p.clone()) || !host_write::can_craft(g, p.clone(), r.clone(), true, true) && !makes(g, &p, n) {
                return Ok(vec![]);
            }
            let (chests, with) = (g.recipe.recipe_chests.get(), trs_worldgen::rt::List::new());
            recipe::get_ingredients_for_one_craft(g, &r, p, with.clone());
            for i in with.to_vec() {
                crafting_requests::consume(g, i, chests.clone(), Default::default(), true);
            }
            Ok(vec![1])
        }
        // What is at the pointer in vanilla's own windows.
        "hover" => Ok(super::show::hovered(g).into()),
        // Journey: how many were given, how many are wanted.
        "research" => {
            let (mut have, mut wants) = (0, 0);
            let known = items_sacrificed_unlocks_tracker::try_get_sacrifice_numbers(g, &me()?.creative_tracker.get().item_sacrifices.get(), n, &mut have, &mut wants);
            Ok(if known { vec![have, wants] } else { vec![] })
        }
        // How much the bestiary tells of it: 0 nothing, 4 all.
        "bestiary" => {
            let b = g.main.bestiary_db.get();
            let known = !b.is_null() && b.by_npc_id.get().contains_key(&n);
            whole(known.then(|| bestiary_database::find_entry_by_npcid(g, &b, n).ui_info_provider.get()).filter(|p| !p.is_null()).map(|p| vec![i_bestiary_ui_collection_info_provider::v_get_entry_ui_collection_info(g, &p).unlock_state]))
        }
        // How long they fly, then two bits of `f32`: the speed and how fast it is reached.
        "wings" => {
            let all = g.armor_i_ds_wing_sets.stats.get();
            whole((!all.is_null() && (0..all.len()).contains(&n)).then(|| all.at(n as usize).get()).map(|w| vec![w.fly_time, w.acc_run_speed_override.to_bits() as i32, w.acc_run_acceleration_mult.to_bits() as i32]))
        }
        "loose" => Ok(vec![super::reach::loose_item(g)]),
        // The kind of a mount; the last five are the bits of an `f32`.
        "mount" => {
            let all = g.mount.mounts.get();
            whole((!all.is_null() && (0..all.len()).contains(&n)).then(|| all.at(n as usize).get()).filter(|m| !m.is_null()).map(|m| {
                let f = |v: &Var<f32>| v.get().to_bits() as i32;
                vec![m.flight_time_max.get(), m.fatigue_max.get(), m.height_boost.get(), m.jump_height.get(), m.total_frames.get(), m.buff.get(), f(&m.acceleration), f(&m.run_speed), f(&m.dash_speed), f(&m.jump_speed), f(&m.fall_damage)]
            }))
        }
        // `n`: the tile and 65536 times its style. Width, height, what lies between two parts of the picture.
        "object" => {
            let o = tile_object_data::get_tile_data_i32_i32_i32(g, n & 0xffff, n >> 16, 0);
            whole((!o.is_null()).then(|| vec![tile_object_data::get_width(g, &o), tile_object_data::get_height(g, &o), tile_object_data::get_coordinate_padding(g, &o)]))
        }
        // Each: its number, where it stands, whether it is locked.
        "chests" => Ok(g.main.chest.get().to_list().to_vec().iter().enumerate().filter(|c| !c.1.is_null()).flat_map(|(i, c)| {
            let (x, y) = (c.x.get(), c.y.get());
            [i as i32, x, y, chest::is_locked_i32_i32(g, x, y) as i32]
        }).collect()),
        "chest" => {
            let all = g.main.chest.get();
            whole((0..all.len()).contains(&n).then(|| all.at(n as usize).get()).filter(|c| !c.is_null()).map(|c| held(c.item.get())))
        }
        // What is sold now, by the number of the shop: the townsperson, then each item with what it costs.
        "shop" => {
            let Some(who) = usize::try_from(n - 1).ok().and_then(|n| KEEPERS.get(n)) else { return Ok(vec![]) };
            let shop = chest::create_shop(g);
            chest::setup_shop(g, &shop, n);
            let all = shop.item.get().to_list().to_vec();
            Ok([*who].into_iter().chain(all.iter().filter(|i| !i.is_null() && i.type_.get() > 0).flat_map(|i| [i.type_.get(), i.shop_custom_price.get().unwrap_or(i.value.get()), i.shop_special_currency.get()])).collect())
        }
        _ => Err(format!("nobody knows a list called {name:?}")),
    }
}
/// As `host_write::can_craft`, with what was counted there before.
fn makes(g: &Game, p: &Ref<player::Object>, n: i32) -> bool {
    let Some(r) = recipe_at(g, n).filter(|r| r.create_item.get().type_.get() != 0) else { return false };
    let t = r.required_tile.get();
    !(t >= 0 && !p.adj_tile.get().at(t as usize).get()
        || r.need_water.get() && !p.adj_water_source.get()
        || r.need_honey.get() && !p.adj_honey.get()
        || r.need_lava.get() && !p.adj_lava.get()
        || r.need_snow_biome.get() && !player::get_zone_snow(g, p)
        || r.need_graveyard_biome.get() && !player::get_zone_graveyard(g, p)
        || r.need_mechdusa.get() && !special_seed_features::get_mechdusa(g)
        || r.need_torch_gods_favor.get() && !p.unlocked_biome_torches.get())
        && super::may_make(g, r.clone(), p.clone())
        && recipe::collected_enough_items_to_craft_recipe(g, r)
}

/// A text of the game or of any mod by its key; what the lists above mean by a number has one too: `group:N`, `station:N`, `mod:N`, `title:N`, `inner:N`.
pub fn text(g: &Game, key: &str) -> Option<String> {
    if let Some((of, Ok(n))) = key.split_once(':').map(|(o, n)| (o, n.parse::<i32>())) {
        let l = &g.mods.loaded;
        return match of {
            "group" => {
                let all = g.recipe_group.recipe_groups.get();
                all.contains_key(&n).then(|| any_of(g, n, &all.get(&n)))
            }
            "world" => g.main.world_name.get().0.map(|s| s.to_string()),
            "station" => trs_lang::map_legend::built_in().and_then(|m| m.name(n & 0xffff, n >> 16)).map(str::to_string),
            "mod" => l.mods.get(usize::try_from(n).ok()?).map(|m| m.name.clone()),
            "title" => l.mods.get(usize::try_from(n).ok()?).map(|m| l.title_of(&m.name).to_string()),
            _ => None,
        };
    }
    if let Some(of) = key.strip_prefix("key:") {
        if let Some(k) = terraria_rs::item::modded::all().1.keys.iter().find(|k| k.0 == of) {
            return Some(k.1.clone());
        }
        return g.mods.loaded.keys().find(|k| k.key == of).map(|k| super::settings::key_title(&k.default));
    }
    let known = g.language.borrow().as_ref().is_some_and(|l| l.manager.find(key).is_some());
    known.then(|| crate::given::text(g, &trs_worldgen::rt::Str::new(key), &[])).and_then(|t| t.0.map(|s| s.to_string()))
}
