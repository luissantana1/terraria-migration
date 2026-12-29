//! What an item is: `Item.SetDefaults` and `Item.Prefix` for the chests of a new world. Both are the game's own native versions in `terraria_rs`.

use crate::generated::{item::Object, statics::Gen};
use crate::rt::{throw, Arr, Ref};
use terraria_rs::item::defaults_env::{self, Inputs};
use terraria_rs::item::native_lookups::{dye_armor, dye_hair};
use terraria_rs::item::{defaults_table::VANILLA_ITEM_COUNT, prefix::prefix_item, variant_table as v};

fn bytes(a: &Arr<bool>) -> Vec<u8> {
    (0..a.len() as usize).map(|i| a.at(i).get() as u8).collect()
}

/// `Item.SetDefaults(type)`.
pub fn set_defaults(g: &Gen, item: &Ref<Object>, type_: i32) {
    let m = &g.main;
    let mechdusa = m.remix_world.get() && m.get_good_world.get();
    let on = [(v::CONDITION_REMIX_WORLD, m.remix_world.get()), (v::CONDITION_GET_GOOD_WORLD, m.get_good_world.get()), (v::CONDITION_MECHDUSA_WORLD, mechdusa), (v::CONDITION_SKYBLOCK_WORLD, m.skyblock_world.get())];
    let (hook, material) = (bytes(&m.proj_hook.get()), bytes(&g.item_id_sets.is_a_material.get()));
    let inputs = Inputs {
        item_count: VANILLA_ITEM_COUNT,
        proj_hook: &hook,
        is_a_material: &material,
        conditions: on.iter().filter(|c| c.1).map(|c| 1 << (c.0 - 1)).sum(),
        infected_seed: m.infected_seed.get(),
        dye_types: [type_, type_],
        dye: [(dye_armor(type_), dye_hair(type_)); 2],
    };
    let mut r = item.record();
    if let Err(e) = defaults_env::set_defaults(&inputs, &mut r, type_, None) {
        throw(&format!("Item.SetDefaults({type_}): error {e}"));
    }
    item.set_record(&r);
}

/// `Item.Prefix(want)`; draws from the generator's stream.
pub fn prefix(g: &Gen, item: &Ref<Object>, want: i32) -> bool {
    let mut r = item.record();
    let (accessory, vanity) = (r.accessory != 0, r.vanity != 0);
    let done = g.rand.with(|s| prefix_item(&mut r, want, s, accessory, vanity, Default::default()));
    item.set_record(&r);
    done.unwrap_or_else(|_| throw("ArgumentOutOfRangeException: Next(max)")).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::item;
    use crate::start::{base, start, Choices};

    fn world(special: &[&str]) -> Gen {
        let special = special.iter().map(|s| s.to_string()).collect();
        start(&base(), &Choices { width: 4200, height: 1200, seed: 5, evil: 0, game_mode: 0, special, today: (6, 1) }, |_| ())
    }

    #[test]
    fn items_get_their_data_and_prefixes_draw_from_the_generator() {
        let g = world(&[]);
        let sword = item::new(&g);
        set_defaults(&g, &sword, 4);
        assert_eq!((sword.type_.get(), sword.stack.get(), sword.prefix.get()), (4, 1, 0));
        let before = g.rand.state();
        assert!(!prefix(&g, &sword, 0) && g.rand.state() == before);
        assert!(prefix(&g, &sword, -1) && g.rand.state() != before);
        // Dirt takes no prefix and draws nothing.
        let (dirt, before) = (item::new(&g), g.rand.state());
        set_defaults(&g, &dirt, 2);
        assert!(!prefix(&g, &dirt, -1) && g.rand.state() == before && dirt.prefix.get() == 0);
    }

    #[test]
    fn special_seeds_change_items() {
        // Item 112, the Flower of Fire, has a remix variant.
        let damage = |g: &Gen| {
            let i = item::new(g);
            set_defaults(g, &i, 112);
            i.damage.get()
        };
        assert_ne!(damage(&world(&[])), damage(&world(&["Remix"])));
    }
}
