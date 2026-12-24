//! What the translated gameplay code finds outside itself. The translator names these functions (`PlaySpecial` in Translate.cs).

use crate::game::Game;
use crate::state::{item, item_variant, npc, point16, tile_entity, tile_object_data};
use std::cell::RefCell;
use terraria_rs::item::defaults::{ColorSource, ColorValue};
use terraria_rs::item::defaults_env::{run_defaults, Inputs, ERR_DYE_REQUEST};
use terraria_rs::item::{defaults_table::VANILLA_ITEM_COUNT, prefix::prefix_item};
use terraria_rs::item::native_lookups::{dye_armor, dye_hair};
use trs_worldgen::rt::{throw, Arr, Ref, Str};
use trs_worldgen::tile::TileRef;
use trs_worldgen::vals::Color;

/// A sound, dust, gore or another thing only a client shows, by the C# method vanilla calls for it, with its numbers. On a server these calls do
/// nothing; the host will hand them to the client that draws them (15b-10).
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub what: &'static str,
    pub numbers: Vec<f64>,
}

#[derive(Default)]
pub struct Effects(RefCell<Vec<Effect>>);

impl Effects {
    /// The effects since the last call, in their order.
    pub fn take(&self) -> Vec<Effect> {
        self.0.take()
    }
}

pub fn note(g: &Game, what: &'static str, numbers: &[f64]) {
    g.effects.0.borrow_mut().push(Effect { what, numbers: numbers.to_vec() });
}

/// `TileEntityType<T>.EntityTypeID`: the order of `TileEntitiesManager.RegisterAll`.
pub mod entity_id {
    pub const TE_TRAINING_DUMMY: i32 = 0;
    pub const TE_ITEM_FRAME: i32 = 1;
    pub const TE_LOGIC_SENSOR: i32 = 2;
    pub const TE_DISPLAY_DOLL: i32 = 3;
    pub const TE_WEAPONS_RACK: i32 = 4;
    pub const TE_HAT_RACK: i32 = 5;
    pub const TE_FOOD_PLATTER: i32 = 6;
    pub const TE_TELEPORTATION_PYLON: i32 = 7;
    pub const TE_DEAD_CELLS_DISPLAY_JAR: i32 = 8;
    pub const TE_KITE_ANCHOR: i32 = 9;
    pub const TE_CRITTER_ANCHOR: i32 = 10;
}

/// `TileEntity.TryGetAt<T>`.
pub fn tile_entity_at(g: &Game, x: i32, y: i32, result: &mut Ref<tile_entity::Object>, is: fn(&Ref<tile_entity::Object>) -> bool) -> bool {
    *result = Ref::default();
    let mut found = Ref::default();
    if g.tile_entity.by_position.get().try_get_value(&point16::Struct { x: x as i16, y: y as i16 }, &mut found) && is(&found) {
        *result = found;
    }
    !result.is_null()
}

/// `TileEntityType<T>.Find`.
pub fn find_tile_entity(g: &Game, x: i32, y: i32, is: fn(&Ref<tile_entity::Object>) -> bool) -> i32 {
    let mut found = Ref::default();
    if tile_entity_at(g, x, y, &mut found, is) { found.id.get() } else { -1 }
}

/// `TileEntity.TryGet<T>`.
pub fn tile_entity_by_id(g: &Game, id: i32, result: &mut Ref<tile_entity::Object>, is: fn(&Ref<tile_entity::Object>) -> bool) -> bool {
    *result = Ref::default();
    let mut found = Ref::default();
    if g.tile_entity.by_id.get().try_get_value(&id, &mut found) && is(&found) {
        *result = found;
    }
    !result.is_null()
}

/// `Item.SetDefaults(type, variant)`: the native version, on the item's record.
pub fn item_set_defaults(g: &Game, item: &Ref<item::Object>, type_: i32, variant: Ref<item_variant::Object>) {
    let (m, v) = (&g.main, &g.item_variants);
    let known = [&v.stronger_variant, &v.weaker_variant, &v.rebalanced_variant, &v.enabled_variant, &v.disabled_boss_summon_variant];
    let wanted = if variant.is_null() { None } else { Some(known.iter().position(|k| k.get().same(&variant)).unwrap_or_else(|| throw("an item variant nobody knows")) as u8 + 1) };
    let mechdusa = m.remix_world.get() && m.get_good_world.get();
    let on = [m.remix_world.get(), m.get_good_world.get(), mechdusa, m.skyblock_world.get()];
    let bytes = |a: &Arr<bool>| (0..a.len() as usize).map(|i| a.at(i).get() as u8).collect::<Vec<u8>>();
    let (hook, material) = (bytes(&m.proj_hook.get()), bytes(&g.item_id_sets.is_a_material.get()));
    let mut asked = [type_, type_];
    let mut r = item.record();
    let (before, mut result) = (r, None);
    // A few items take the look of another one: the second run knows that one's dye too.
    for _ in 0..2 {
        r = before;
        let inputs = Inputs {
            item_count: VANILLA_ITEM_COUNT,
            proj_hook: &hook,
            is_a_material: &material,
            conditions: on.iter().enumerate().filter(|c| *c.1).map(|c| 1 << c.0).sum(),
            infected_seed: m.infected_seed.get(),
            dye_types: asked,
            dye: asked.map(|t| (dye_armor(t), dye_hair(t))),
        };
        match run_defaults(&inputs, &mut r, type_, wanted) {
            (Err(ERR_DYE_REQUEST), Some(other)) => asked[1] = other,
            (Err(e), _) => throw(&format!("Item.SetDefaults({type_}): error {e}")),
            (Ok(done), _) => {
                result = Some(done);
                break;
            }
        }
    }
    let done = result.unwrap_or_else(|| throw("Item.SetDefaults: a third dye"));
    item.set_record(&r);
    item.variant.set(if done.variant == 0 { Ref::default() } else { known[done.variant as usize - 1].get() });
    let me = || g.main.player.get().at(g.main.my_player.get() as usize).get();
    item.color.set(match done.color {
        ColorValue::Default => Color::default(),
        ColorValue::Literal(r, g, b, a) => Color::new_i32_i32_i32_i32(r, g, b, a),
        ColorValue::Player(ColorSource::Hair) => me().hair_color.get(),
        ColorValue::Player(ColorSource::Pants) => me().pants_color.get(),
        ColorValue::Player(ColorSource::Shirt) => me().shirt_color.get(),
        ColorValue::Player(ColorSource::Skin) => me().skin_color.get(),
    });
}

/// `Item.Prefix(want, out top)`: the native version.
pub fn item_prefix_i32_ref_bool(g: &Game, item: &Ref<item::Object>, want: i32, top: &mut bool) -> bool {
    let mut r = item.record();
    let (accessory, vanity) = (r.accessory != 0, r.vanity != 0);
    let done = g.rand().with(|s| prefix_item(&mut r, want, s, accessory, vanity)).unwrap_or_else(|_| throw("ArgumentOutOfRangeException: Next(max)"));
    item.set_record(&r);
    *top = done.unwrap_or(false);
    done.is_some()
}

pub fn item_prefix_i32(g: &Game, item: &Ref<item::Object>, want: i32) -> bool {
    item_prefix_i32_ref_bool(g, item, want, &mut false)
}

/// `DateTime.Now.Ticks`: only seeds and "how long ago" use it.
pub fn clock_ticks() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64 / 100) + 621355968000000000
}

/// `new UnifiedRandom()`: seeded by the clock, as in vanilla (the cracks of a tile that is being dug).
pub fn clock_random() -> trs_worldgen::rt::Rand {
    trs_worldgen::rt::Rand::new((clock_ticks() / 10000) as i32 & i32::MAX)
}

/// `Language.RandomFromCategory(category, Main.rand).Value`: the text's category and number (`GuideNames:3`). The words come with the texts (15b-7).
pub fn random_text(g: &Game, category: &Str) -> Str {
    let category = category.0.as_deref().unwrap_or("");
    Str::new(&format!("{category}:{}", g.rand().next_i32(trs_worldgen::given::name_count(category))))
}

/// `NPC.GiveTownUniqueDataToNPCsThatNeedIt` (NPC.cs:81826) with the profiles of `TownNPCProfiles`: a pet draws its looks and a name that goes with
/// them; everybody else with a profile draws a second name, and keeps that one.
pub fn town_npc_data(g: &Game, type_: i32, slot: i32) {
    let n = unsafe { g.main.npc.r() }.at(slot as usize).get();
    if !npc::get_is_like_a_town_npc(g, &n) {
        return;
    }
    npc::set_given_name2(g, &n, npc::get_new_npc_name(g, type_));
    let pet = match type_ {
        637 => Some(("Cat", ["Siamese", "Black", "OrangeTabby", "RussianBlue", "Silver", "White"])),
        638 => Some(("Dog", ["Labrador", "PitBull", "Beagle", "Corgi", "Dalmation", "Husky"])),
        656 => Some(("Bunny", ["White", "Angora", "Dutch", "Flemish", "Lop", "Silver"])),
        _ => None,
    };
    if let Some((base, looks)) = pet {
        let look = g.rand().next_i32(6);
        n.town_npc_variation_index.set(look);
        npc::set_given_name2(g, &n, random_text(g, &Str::new(&format!("{base}Names_{}", looks[look as usize]))));
    } else if matches!(type_, 17..=20 | 22 | 37 | 38 | 54 | 107 | 108 | 124 | 142 | 160 | 178 | 207..=209 | 227..=229 | 353 | 368 | 369 | 441 | 453 | 550 | 588 | 633 | 663 | 670 | 678..=684) {
        n.town_npc_variation_index.set(0);
        npc::set_given_name2(g, &n, npc::get_new_npc_name(g, n.type_.get()));
    }
    if unsafe { g.npc.shimmered_town_np_cs.r() }.at(type_ as usize).get() {
        n.town_npc_variation_index.set(1);
    }
    n.needs_unique_info_update.set(true);
}

/// `SetFactory.CreateCustomSet`: a table with one value everywhere, then the values of single entries.
pub fn custom_set<T: Clone + Default>(f: &Ref<crate::state::set_factory::Object>, usual: T, own: Vec<(usize, T)>) -> Arr<T> {
    let mut v = vec![usual; f.size.get() as usize];
    own.into_iter().for_each(|(i, x)| v[i] = x);
    Arr::from_vec(v)
}

/// `Enumerable.Range`.
pub fn range(from: i32, count: i32) -> trs_worldgen::rt::List<i32> {
    trs_worldgen::rt::List::from_vec((from..from + count).collect())
}

/// A sum of strings; null counts as empty.
pub fn join(parts: &[&Str]) -> Str {
    Str::new(&parts.iter().map(|p| p.0.as_deref().unwrap_or("")).collect::<String>())
}

/// `Lang.GetNPCName(id).Key`: the names of `NPCID` (`Lang.FillNameCacheArray`); some of the negative kinds have a name of their own.
pub fn npc_name_key(g: &Game, id: i32, name: fn(i32) -> Str, from_net_id: impl Fn(&Game, i32) -> i32) -> Str {
    let own = match id {
        -1 => "Slimeling",
        -2 => "Slimer2",
        -3 => "GreenSlime",
        -4 => "Pinky",
        -5 => "BabySlime",
        -6 => "BlackSlime",
        -7 => "PurpleSlime",
        -8 => "RedSlime",
        -9 => "YellowSlime",
        -10 => "JungleSlime",
        -54 => "SmallRainZombie",
        -55 => "BigRainZombie",
        _ => return join(&[&Str::new("NPCName."), &name(if id < 0 { from_net_id(g, id) } else { id })]),
    };
    Str::new(&format!("NPCName.{own}"))
}

/// `Language.Exists` for the bestiary's texts: `keys` has one a line.
pub fn text_exists(key: &Str, keys: &str) -> bool {
    let key = key.0.as_deref().unwrap_or("");
    keys.lines().any(|k| k == key)
}

/// The Journey power of a class (`PowerTypeStorage<T>.Power`), null before the powers are registered.
pub fn power(this: &Ref<crate::state::creative_power_manager::Object>, is: impl Fn(&Ref<crate::state::i_creative_power::Object>) -> bool) -> Ref<crate::state::i_creative_power::Object> {
    this.powers_by_id.get().to_vec().into_iter().map(|(_, p)| p).find(|p| is(p)).unwrap_or_default()
}

/// `string.Replace(old, new)`.
pub fn replace(s: &Str, old: &Str, new: &Str) -> Str {
    Str::new(&s.0.as_deref().unwrap_or_else(|| throw("NullReferenceException")).replace(old.0.as_deref().unwrap_or(""), new.0.as_deref().unwrap_or("")))
}

/// `string.IndexOf(char)`, in UTF-16 units.
pub fn index_of(s: &Str, c: u16) -> i32 {
    s.0.as_deref().unwrap_or("").encode_utf16().position(|x| x == c).map_or(-1, |i| i as i32)
}

/// `string.Substring(from)`, in UTF-16 units.
pub fn substring(s: &Str, from: i32) -> Str {
    let v: Vec<u16> = s.0.as_deref().unwrap_or("").encode_utf16().collect();
    Str::new(&String::from_utf16_lossy(v.get(from as usize..).unwrap_or_else(|| throw("ArgumentOutOfRangeException"))))
}

/// One letter as a string.
pub fn letter(c: u16) -> Str {
    Str::new(&String::from_utf16_lossy(&[c]))
}

/// `Guid.NewGuid().GetHashCode()`: a number nobody can know before.
pub fn new_hash() -> i32 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish() as i32
}

/// What `Array.Copy` takes: `T[]` and `T[,]`.
pub trait Cells {
    fn copy_first(&self, to: &Self, n: usize);
}
impl<T: Clone> Cells for Arr<T> {
    fn copy_first(&self, to: &Self, n: usize) {
        (0..n).for_each(|i| to.at(i).set(self.at(i).get()));
    }
}
impl<T: Clone + Default> Cells for trs_worldgen::rt::Arr2<T> {
    fn copy_first(&self, to: &Self, n: usize) {
        let (w, tw) = (self.get_length(1) as usize, to.get_length(1) as usize);
        (0..n).for_each(|i| to.at((i / tw) as i32, (i % tw) as i32).set(self.at((i / w) as i32, (i % w) as i32).get()));
    }
}

/// `Array.Copy(from, to, n)`.
pub fn copy_array<A: Cells>(from: &A, to: &A, n: i32) {
    from.copy_first(to, n as usize);
}

/// Runs a part of a very long method. Not inlined: the compiler takes the parts one by one.
#[inline(never)]
pub fn apart(part: impl FnOnce()) {
    part()
}

/// `Utils.MapArray`.
pub fn map_array<T: Clone, R: Clone>(a: &Arr<T>, f: impl Fn(T) -> R) -> Arr<R> {
    Arr::from_vec((0..a.len() as usize).map(|i| f(a.at(i).get())).collect())
}

/// `GameShaders.Armor.GetShaderIdFromItemId`: the shaders themselves are the client's.
pub fn dye_id(item: i32) -> i32 {
    dye_armor(item)
}

/// `GameShaders.Hair.GetShaderIdFromItemId`.
pub fn hair_dye_id(item: i32) -> i16 {
    dye_hair(item) as i16
}

/// `DyeInitializer.Load`, without the shaders.
pub fn load_dyes(g: &Game) {
    g.team_armor_shader_data.is_initialized.set(true);
    // The dyes up to this one have colours to choose from.
    let colorful = Arr::from_vec(vec![true; dye_id(3530) as usize + 1]);
    let plain = g.item_id_sets.non_colorful_dye_items.get();
    (0..plain.count()).for_each(|i| colorful.at(dye_id(plain.get(i)) as usize).set(false));
    g.item_id_sets.colorful_dye_values.set(colorful);
}

/// `ItemVariants.VariantEntry.AnyConditionMet`: the conditions are lambdas on the world's seed flags.
pub fn variant_wanted(g: &Game, entry: &Ref<crate::state::item_variants_variant_entry::Object>) -> bool {
    let (m, v, list) = (&g.main, &g.item_variants, entry.conditions.get());
    let known = [
        (&v.remix_world, m.remix_world.get()),
        (&v.get_good_world, m.get_good_world.get()),
        (&v.mechdusa_world, m.remix_world.get() && m.get_good_world.get()),
        (&v.skyblock_world, m.skyblock_world.get()),
    ];
    (0..list.count()).any(|i| known.iter().find(|k| k.0.get().same(&list.get(i))).unwrap_or_else(|| throw("a variant condition nobody knows")).1)
}

/// `ContentSamples.CreativeHelper.SetCreativeMenuOrder`: the items by group, in the order of their numbers within one.
pub fn set_creative_menu_order(
    g: &Game,
    place: impl Fn(&Game, Ref<item::Object>) -> crate::state::content_samples_creative_helper_item_group_and_order_in_group::Struct,
) {
    let mut all: Vec<_> = (1..g.item_id.count.get() as i32)
        .map(|i| {
            let item = item::new(g);
            item_set_defaults(g, &item, i, Default::default());
            place(g, item)
        })
        .collect();
    all.sort_by_key(|x| x.group);
    all.into_iter().for_each(|x| g.content_samples.item_creative_sorting_id.get().set(x.item_type, x));
}

/// `CreativeItemSacrificesCatalog.Initialize`: how many of an item journey mode wants, from the game's own table of names and letters.
pub fn research_counts(this: &Ref<crate::state::creative_item_sacrifices_catalog::Object>, table: &str, id: impl Fn(&str) -> Option<i32>) {
    let counts = this.sacrifice_count_needed_by_item_id.get();
    counts.clear();
    for line in table.split(['\r', '\n']).filter(|l| !l.starts_with("//")) {
        let cells: Vec<&str> = line.split('\t').collect();
        let Some(item) = (cells.len() >= 3).then(|| id(cells[0])).flatten() else { continue };
        let count = match cells[1].to_lowercase().as_str() {
            "" | "a" => 50,
            "b" => 25,
            "c" => 5,
            "d" => 1,
            "e" => continue,
            "f" => 2,
            "g" => 3,
            "h" => 10,
            "i" => 15,
            "j" => 30,
            "k" => 99,
            "l" => 100,
            "m" => 200,
            "n" => 20,
            "o" => 400,
            other => throw(&format!("There is no category for this item: {}, category: {other}", cells[0])),
        };
        counts.set(item, count);
    }
}

/// `ArmorSetBonuses.BuildLookup`: the sets each item belongs to. An item that is found as a head and as a body keeps the later list, as in vanilla.
pub fn build_set_lookup(g: &Game) {
    let (none, all) = (Arr::from_vec(Vec::new()), g.armor_set_bonuses.all.get().to_vec());
    let table = Arr::from_vec(vec![none.clone(); g.item_id.count.get() as usize]);
    for part in 0..3 {
        let item = |s: &Ref<crate::state::armor_set_bonus::Object>| [s.head.get(), s.body.get(), s.legs.get()][part];
        let mut groups: std::collections::BTreeMap<i32, Vec<_>> = Default::default();
        all.iter().for_each(|s| groups.entry(item(s)).or_default().push(s.clone()));
        groups.into_iter().for_each(|(i, sets)| table.at(i as usize).set(Arr::from_vec(sets)));
    }
    table.at(0).set(none);
    g.armor_set_bonuses.sets_containing.set(table);
}

/// `string.Split(char)`.
pub fn split(s: &Str, c: u16) -> Arr<Str> {
    let c = char::from_u32(c as u32).unwrap_or_else(|| throw("half a letter"));
    Arr::from_vec(s.0.as_deref().unwrap_or_else(|| throw("NullReferenceException")).split(c).map(Str::new).collect())
}

/// `Utils.Count(array, value)`.
pub fn count<T: Clone + PartialEq>(a: &Arr<T>, value: T) -> i32 {
    (0..a.len() as usize).filter(|i| a.at(*i).get() == value).count() as i32
}

/// `Utils.TrimUserString`: the first `length` UTF-16 units; a letter that needs two is not cut in half.
pub fn trim_user_string(s: Str, length: i32) -> Str {
    let mut left = length.max(0) as usize;
    let text = s.0.as_deref().unwrap_or_else(|| throw("NullReferenceException"));
    let fits = |c: &char| {
        let n = c.len_utf16();
        let ok = left >= n;
        left = if ok { left - n } else { 0 };
        ok
    };
    Str::new(&text.chars().take_while(fits).collect::<String>())
}

/// `WorldFileData.TranslateSeed`: the number a seed text stands for.
pub fn translate_seed(text: Str) -> i32 {
    terraria_rs::secret_seed::translate_seed(text.0.as_deref().unwrap_or(""))
}

/// `SecretSeed.Check`: whether a word of the seed text is this secret seed.
pub fn is_secret_seed(seed: &Ref<crate::state::world_gen_secret_seed::Object>, code: &Str) -> bool {
    use terraria_rs::secret_seed::{normalise, to_secret};
    let word = normalise(code.0.as_deref().unwrap_or(""));
    !word.is_empty() && seed.code.get().0.as_deref() == Some(to_secret(&word).as_str())
}

/// `ItemSlot.CanEquipInArmorSlot`: of the body slots vanilla looks at the player of this computer (`Main.LocalPlayer`), of the accessories at `player`.
pub fn can_equip_in_armor_slot(g: &Game, player: &Ref<crate::state::player::Object>, item: &Ref<item::Object>, slot: i32) -> bool {
    use crate::state::player as pl;
    let incompatible = |t: i32| g.item_id_sets.accessory_incompatibility_type.get().at(t as usize).get();
    let same = |of: &Ref<pl::Object>, slots: std::ops::Range<usize>| {
        !item::get_is_air(g, item) && {
            let mine = incompatible(item.type_.get());
            slots.into_iter().any(|i| {
                let other = of.armor.get().at(i).get().type_.get();
                other == item.type_.get() || mine != -1 && mine == incompatible(other)
            })
        }
    };
    let functional = slot < 10;
    if slot % 10 < 3 {
        let fits = match slot % 10 {
            0 => item.head_slot.get() >= 0,
            1 => item.body_slot.get() >= 0,
            _ => item.leg_slot.get() >= 0,
        };
        let me = g.main.player.get().at(g.main.my_player.get() as usize).get();
        return fits && (g.item_id_sets.dual_equip_armor.get().at(item.type_.get() as usize).get() || !same(&me, if functional { 10..13 } else { 0..3 }));
    }
    let (own, other) = if functional { (3..10, 13..20) } else { (13..20, 3..10) };
    let taken = own.into_iter().find(|i| !crate::state::item_slot::can_equip_both_accessories(g, player.armor.get().at(*i).get(), item.clone(), !functional));
    item.accessory.get() && taken.is_none_or(|i| i as i32 == slot) && !same(player, other)
}

/// `Rain.GetRainFallVelocity`.
pub fn rain_velocity(g: &Game) -> trs_worldgen::vals::Vector2 {
    trs_worldgen::vals::Vector2 { x: g.main.wind_speed_current.get() * 18.0, y: 14.0 }
}

/// `WorldGen.TransformWorldOnBackgroundThread`: vanilla's thread has a stream from the clock.
pub fn transform_world(g: &Game, transform: trs_worldgen::rt::Fun<dyn for<'x> Fn(&'x Game)>, then: trs_worldgen::rt::Fun<dyn for<'x> Fn(&'x Game)>) {
    {
        let _own = g.swapped_for(Ref::new(clock_random()));
        transform.f()(g);
    }
    if !then.is_null() {
        then.f()(g);
    }
}

/// `DungeonUtils.IsConsideredDungeonTile` in a world that was loaded: no dungeon of this run is known.
pub fn is_dungeon_tile(g: &Game, tile: i32) -> bool {
    tile > 0 && g.main.tile_dungeon.get().at(tile as usize).get()
}

/// `EmergencyStacking.Group.Contains`: the conditions the class gives its six groups.
pub fn stack_group_has(
    g: &Game,
    this: &Ref<crate::state::emergency_stacking_group::Object>,
    item: &Ref<item::Object>,
    only_one: for<'a> fn(&'a Game, &Ref<item::Object>) -> bool,
) -> bool {
    let s = &g.emergency_stacking_group;
    let is = |o: &trs_worldgen::rt::Var<Ref<crate::state::emergency_stacking_group::Object>>| o.get().same(this);
    let kind = item.type_.get();
    if is(&s.fallen_stars) {
        kind == 75
    } else if is(&s.copper_coins) {
        kind == 71
    } else if is(&s.silver_coins) {
        kind == 72
    } else if is(&s.rare_currency) {
        matches!(kind, 73 | 74 | 3822)
    } else if is(&s.equipment) {
        only_one(g, item)
    } else {
        true
    }
}

/// `Lang.GetNPCNameValue`: which name it is; whoever shows it looks the text up.
pub fn npc_name(id: i32) -> Str {
    Str::new(&format!("NPCName:{id}"))
}
