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
use std::collections::HashMap;
use trs_worldgen::vals::{Color, Rectangle};

/// A sound, dust, gore or another thing only a client shows, by the C# method vanilla calls for it, with its numbers. On a server these calls do
/// nothing; the host will hand them to the client that draws them (15b-10).
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub what: &'static str,
    pub numbers: Vec<f64>,
    pub text: Option<Str>,
}

#[derive(Default)]
pub struct Effects(RefCell<Vec<Effect>>, RefCell<Ref<trs_worldgen::rt::Rand>>);

impl Effects {
    /// The effects since the last call, in their order.
    pub fn take(&self) -> Vec<Effect> {
        self.0.take()
    }
    /// Dust and gore are made from now on, from this stream.
    pub fn want(&self, stream: trs_worldgen::rt::Rand) {
        *self.1.borrow_mut() = Ref::new(stream);
    }
    pub fn stream(&self) -> Option<Ref<trs_worldgen::rt::Rand>> {
        Some(self.1.borrow().clone()).filter(|s| !s.is_null())
    }
}

pub fn note(g: &Game, what: &'static str, numbers: &[f64]) {
    // Displays for vanilla's own programmers, asked for at every pair of a shot and an NPC: 200,000 times a tick when both are many.
    if what.starts_with("Physics.CollisionVisualizer") || what.starts_with("TimeLogger") {
        return;
    }
    g.effects.0.borrow_mut().push(Effect { what, numbers: numbers.to_vec(), text: None });
}
pub fn note_text(g: &Game, what: &'static str, numbers: &[f64], text: Str) {
    g.effects.0.borrow_mut().push(Effect { what, numbers: numbers.to_vec(), text: Some(text) });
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

/// `Item.SetDefaults(type, variant)`: the native version, on the item's record. An item of a mod is the one of vanilla it is like, with its own changes.
pub fn item_set_defaults(g: &Game, item: &Ref<item::Object>, type_: i32, variant: Ref<item_variant::Object>) {
    if let Some(m) = g.mods.loaded.item(type_) {
        item_set_defaults(g, item, m.like, variant);
        let mut r = item.record();
        r.type_ = type_;
        r.material = g.item_id_sets.is_a_material.get().at(type_ as usize).get() as _;
        m.change(&mut r);
        change_item(g, &mut r, type_);
        r.max_stack = crate::quality::stack(g, type_, r.max_stack);
        item.set_record(&r);
        change_sound(g, item, type_);
        return;
    }
    let (m, v) = (&g.main, &g.item_variants);
    let known = [&v.stronger_variant, &v.weaker_variant, &v.rebalanced_variant, &v.enabled_variant, &v.disabled_boss_summon_variant];
    let wanted = if variant.is_null() { None } else { Some(known.iter().position(|k| k.get().same(&variant)).unwrap_or_else(|| throw("an item variant nobody knows")) as u8 + 1) };
    let mechdusa = m.remix_world.get() && m.get_good_world.get();
    let on = [m.remix_world.get(), m.get_good_world.get(), mechdusa, m.skyblock_world.get()];
    let (hook, material) = (m.proj_hook.get(), g.item_id_sets.is_a_material.get());
    // SAFETY: `run_defaults` only knows the item's record and these inputs.
    let (hook, material) = unsafe { (hook.bytes(), material.bytes()) };
    let mut asked = [type_, type_];
    let mut r = item.record();
    let (before, mut result) = (r, None);
    // A few items take the look of another one: the second run knows that one's dye too.
    for _ in 0..2 {
        r = before;
        let inputs = Inputs {
            item_count: VANILLA_ITEM_COUNT,
            proj_hook: hook,
            is_a_material: material,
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
    change_item(g, &mut r, type_);
    r.max_stack = crate::quality::stack(g, type_, r.max_stack);
    item.set_record(&r);
    item.variant.set(if done.variant == 0 { Ref::default() } else { known[done.variant as usize - 1].get() });
    item.use_sound.set(if done.sound_name.is_empty() { Ref::default() } else { sound_named(g, done.sound_name) });
    change_sound(g, item, type_);
    // The fields outside the record that `ResetStats` clears.
    item.bestiary_notes.set(Str::default());
    item.shop_custom_price.set(None);
    item.name_override.set(Str::default());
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

/// What mods change in an item (plan 82, 14b).
fn change_item(g: &Game, r: &mut terraria_rs::item_record::ItemRecord, type_: i32) {
    let all = &g.mods.loaded.content.items;
    if !all.is_empty() {
        all.get(&type_).into_iter().flatten().for_each(|(name, v)| crate::mods::load::field(r, name, v).expect("checked when it was read"));
    }
}

fn change_sound(g: &Game, item: &Ref<item::Object>, type_: i32) {
    if let Some(s) = g.mods.loaded.content.sounds.get(&type_) {
        item.use_sound.set(sound_of_number(g, *s).expect("found when it was read"));
    }
}

/// An item of vanilla as it always is; there is no game yet.
pub fn plain_item(type_: i32) -> Option<terraria_rs::item_record::ItemRecord> {
    let mut r = terraria_rs::item_record::ItemRecord::new_item();
    let inputs = Inputs { item_count: VANILLA_ITEM_COUNT, proj_hook: &[0; 2048], is_a_material: &[0; VANILLA_ITEM_COUNT as usize], conditions: 0, infected_seed: false, dye_types: [type_; 2], dye: [(0, 0); 2] };
    run_defaults(&inputs, &mut r, type_, None).0.ok()?;
    Some(r)
}
/// The tile it puts up.
pub fn tile_of_item(type_: i32) -> Option<i32> {
    Some(plain_item(type_)?.create_tile).filter(|t| *t >= 0)
}

/// The sound `SoundID.NAME`.
fn sound_named(g: &Game, name: &str) -> Ref<crate::state::sound_style::Object> {
    let short = name.strip_prefix("SoundID.").unwrap_or(name);
    sound_number(g, short).and_then(|n| sound_of_number(g, n)).unwrap_or_else(|| panic!("no sound {name}"))
}

type Sound = trs_worldgen::rt::Var<Ref<crate::state::sound_style::Object>>;

/// `SoundID`'s whole numbers, by their value: `PlaySound(SoundID.Dig)`, the kind's first sound.
#[rustfmt::skip]
const SOUND_KINDS: [&str; 70] = [
    "Dig", "PlayerHit", "Item", "NPCHit", "NPCKilled", "PlayerKilled", "Grass", "Grab", "DoorOpen", "DoorClosed",
    "MenuOpen", "MenuClose", "MenuTick", "Shatter", "ZombieMoan", "Roar", "DoubleJump", "Run", "Coins", "Splash",
    "FemaleHit", "Tink", "Unlock", "Drown", "Chat", "MaxMana", "Mummy", "Pixie", "Mech", "Zombie",
    "Duck", "Frog", "Bird", "Critter", "Waterfall", "Lavafall", "ForceRoar", "Meowmere", "CoinPickup", "Drip",
    "Camera", "MoonLord", "Trackable", "Thunder", "Seagull", "Dolphin", "Owl", "GuitarC", "GuitarD", "GuitarEm",
    "GuitarG", "GuitarBm", "GuitarAm", "DrumHiHat", "DrumTomHigh", "DrumTomLow", "DrumTomMid", "DrumClosedHiHat", "DrumCymbal1", "DrumCymbal2",
    "DrumKick", "DrumTamaSnare", "DrumFloorTom", "Research", "ResearchComplete", "QueenSlime", "Clown", "Cockatiel", "Macaw", "Toucan",
];

/// What mods call a sound of `SoundID` by: below 0, its place in the group; up to [`SOUND_KINDS`], a kind.
pub fn sound_number(g: &Game, name: &str) -> Option<i32> {
    sound_places(g, |all| all.get(name).map(|at| -1 - *at as i32)).or_else(|| SOUND_KINDS.iter().position(|k| *k == name).map(|k| k as i32)).or_else(|| styled(name).map(|(k, n)| STYLED - k * 1000 - n))
}
/// Below it: a kind and a style of it, for the names that tModLoader has for each of vanilla's files.
const STYLED: i32 = -1_000_000_000;
fn styled(name: &str) -> Option<(i32, i32)> {
    if name == "WormDig" {
        return Some((15, 1));
    }
    if let Some(n) = ["SplashWeak", "Shimmer1", "Shimmer2", "ShimmerWeak1", "ShimmerWeak2"].iter().position(|s| *s == name) {
        return Some((19, n as i32 + 1));
    }
    // The kind, and how many there are.
    [("Zombie", 29, 130), ("Item", 2, 210), ("NPCHit", 3, 57), ("NPCDeath", 4, 66)].iter().find_map(|(k, kind, most)| {
        let n = name.strip_prefix(k)?.parse().ok()?;
        (1..=*most).contains(&n).then_some((*kind, n))
    })
}
/// The sound of such a number, or a mod's (`load::FIRST_SOUND` and up).
pub fn sound_of_number(g: &Game, n: i32) -> Option<Ref<crate::state::sound_style::Object>> {
    if n >= 0 {
        let there = (n as usize) < SOUND_KINDS.len() || n >= crate::mods::load::FIRST_SOUND && n < crate::mods::load::FIRST_SOUND + g.mods.loaded.sounds.len() as i32;
        return there.then(|| crate::state::legacy_sound_style::new_i32_i32_sound_type_i32(g, n, 1, 0, 0));
    }
    if n <= STYLED {
        let of = STYLED - n;
        return Some(crate::state::legacy_sound_style::new_i32_i32_sound_type_i32(g, of / 1000, of % 1000, 0, 0));
    }
    let (at, base) = ((-1 - n) as usize, &g.sound_id as *const _ as usize);
    // SAFETY: the offset of a `Sound` in this very struct type, found by `sound_places`.
    sound_places(g, |all| all.values().any(|v| *v == at)).then(|| unsafe { &*((base + at) as *const Sound) }.get()).filter(|s| !s.is_null())
}

/// Where each sound is in the group `SoundID`: the same in every game.
fn sound_places<R>(g: &Game, f: impl FnOnce(&std::collections::HashMap<String, usize>) -> R) -> R {
    thread_local!(static PLACES: RefCell<std::collections::HashMap<String, usize>> = RefCell::default());
    let base = &g.sound_id as *const _ as usize;
    PLACES.with_borrow_mut(|places| {
        if places.is_empty() {
            g.sound_id.visit(&mut |n, f| {
                if let Some(v) = f.any().and_then(|v| v.downcast_ref::<Sound>()) {
                    places.insert(n.trim_start_matches("Terraria.ID.SoundID.").to_string(), v as *const Sound as usize - base);
                }
            });
        }
        f(places)
    })
}

/// `Item.Prefix(want, out top)`: the native version.
pub fn item_prefix_i32_ref_bool(g: &Game, item: &Ref<item::Object>, want: i32, top: &mut bool) -> bool {
    let mut r = item.record();
    let (accessory, vanity) = (r.accessory != 0, r.vanity != 0);
    // Which words fit goes by lists of vanilla's kinds: a mod's item gets those of the one it is like.
    let kind = r.type_;
    r.type_ = g.mods.loaded.item(kind).map_or(kind, |m| m.like);
    let done = g.rand().with(|s| prefix_item(&mut r, want, s, accessory, vanity, crate::mods::gear::words(g, kind))).unwrap_or_else(|_| throw("ArgumentOutOfRangeException: Next(max)"));
    r.type_ = kind;
    item.set_record(&r);
    *top = done.unwrap_or(false);
    done.is_some()
}

pub fn item_prefix_i32(g: &Game, item: &Ref<item::Object>, want: i32) -> bool {
    item_prefix_i32_ref_bool(g, item, want, &mut false)
}

/// For checks that must run the same way twice: what the clock and chance would say comes from this number (0: the real clock).
pub static FIXED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn fixed() -> Option<u64> {
    use std::sync::atomic::Ordering::Relaxed;
    (FIXED.load(Relaxed) != 0).then(|| FIXED.fetch_add(1, Relaxed))
}

/// `DateTime.Now.Ticks`: only seeds and "how long ago" use it.
pub fn clock_ticks() -> i64 {
    if let Some(n) = fixed() {
        return 639_000_000_000_000_000 + n as i64 * 10_000_019;
    }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64 / 100) + 621355968000000000
}

/// `new UnifiedRandom()`: seeded by the clock, as in vanilla (the cracks of a tile that is being dug).
pub fn clock_random() -> trs_worldgen::rt::Rand {
    trs_worldgen::rt::Rand::new((clock_ticks() / 10000) as i32 & i32::MAX)
}

/// `Language.RandomFromCategory(category, Main.rand).Value`. Without the game's texts: the text's category and number (`GuideNames:3`).
pub fn random_text(g: &Game, category: &Str) -> Str {
    random_from(g, category.clone(), &[])
}

/// `NPC.GiveTownUniqueDataToNPCsThatNeedIt` (NPC.cs:81826) with the profiles of `TownNPCProfiles`: a pet draws its looks and a name that goes with
/// them; everybody else with a profile draws a second name, and keeps that one.
pub fn town_npc_data(g: &Game, type_: i32, slot: i32) {
    let n = unsafe { g.main.npc.r() }.at(slot as usize).get();
    if !npc::get_is_like_a_town_npc(g, &n) {
        return;
    }
    if let Some(m) = g.mods.loaded.npc(type_) {
        let name = if m.names.is_empty() { "" } else { &m.names[g.rand().next_i32(m.names.len() as i32) as usize] };
        npc::set_given_name2(g, &n, Str::new(name));
        n.town_npc_variation_index.set(0);
        n.needs_unique_info_update.set(true);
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
    if let Some(m) = g.mods.loaded.npc(id) {
        return Str::new(&format!("NPCName.{}", m.key));
    }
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
    if let Some(n) = fixed() {
        return (n.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as i32;
    }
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
    crate::mods::gear::sets(g);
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

// ---- Texts. A text is what is read, in the game's language (`Game::language`, trs_lang). Without a language it is its key with its words behind it,
// so that checks can compare two games; the host gives the language (15b-9).

type Words<'a> = &'a [(&'a str, Str)];

fn shown(s: &Str) -> &str {
    s.0.as_deref().unwrap_or("")
}

thread_local!(static NAMES_KEPT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// Many texts at once, between which nothing of the game changes: what they can name ([`set_globals`]) is looked up once, not for each.
pub fn many_texts<T>(g: &Game, make: impl FnOnce() -> T) -> T {
    struct Kept;
    impl Drop for Kept {
        fn drop(&mut self) {
            NAMES_KEPT.set(false);
        }
    }
    set_globals(g);
    NAMES_KEPT.set(true);
    let _kept = Kept;
    make()
}

/// The text of a key, with the words put in: by their names, or by their numbers if they have none.
pub fn text(g: &Game, key: &Str, words: Words) -> Str {
    let t = text_in(g, key, words);
    if words.iter().all(|w| w.0.is_empty()) {
        crate::net::made(g, &t, 2, key, words.iter().map(|w| w.1.clone()).collect());
    }
    t
}
fn text_in(g: &Game, key: &Str, words: Words) -> Str {
    use trs_lang::format::Arg;
    if !NAMES_KEPT.get() && g.language.borrow().as_ref().is_some_and(|l| l.manager.find(shown(key)).is_some_and(|t| t.is_variable())) {
        set_globals(g);
    }
    let mut language = g.language.borrow_mut();
    let Some(l) = language.as_mut() else { return keyed(shown(key), words) };
    let key = shown(key);
    let named = words.iter().any(|w| !w.0.is_empty());
    let r = if words.is_empty() {
        l.manager.get_text_value(key)
    } else if named {
        l.manager.get_text_value_with(key, &|n| words.iter().find(|w| w.0 == n).map(|w| Arg::Str(shown(&w.1).to_string())))
    } else {
        l.manager.get_text_value_args(key, &words.iter().map(|w| Arg::Str(shown(&w.1).to_string())).collect::<Vec<_>>())
    };
    Str::new(&r.unwrap_or_else(|_| key.to_string()))
}

/// `Lang.InitGlobalSubstitutions`: what a text can name without being told. Which key does what is the client's to say (15b-10); until then it is the
/// keyboard as vanilla ships it.
fn set_globals(g: &Game) {
    use crate::state::{main, npc, player};
    use trs_lang::format::Arg;
    const FOLK: &[(&str, i32)] = &[
        ("Nurse", 18), ("Merchant", 17), ("ArmsDealer", 19), ("Dryad", 20), ("Demolitionist", 38), ("Clothier", 54), ("Guide", 22), ("Wizard", 108),
        ("GoblinTinkerer", 107), ("Mechanic", 124), ("Truffle", 160), ("Steampunker", 178), ("DyeTrader", 207), ("PartyGirl", 208), ("Cyborg", 209),
        ("Painter", 227), ("WitchDoctor", 228), ("Pirate", 229), ("Stylist", 353), ("TravelingMerchant", 368), ("Angler", 369), ("Bartender", 550),
        ("GolfGuy", 588), ("TaxCollector", 441),
    ];
    const KEYS: &[(&str, &str)] = &[
        ("InputTriggerUI_BuildFromInventory", "R"), ("InputTriggerUI_FavoriteItem", "LeftAlt"), ("InputTrigger_QuickEquip", "E"), ("InputTrigger_Grapple", "E"),
        ("InputTrigger_LockOn", ""), ("InputTrigger_RadialQuickbar", ""), ("InputTrigger_RadialHotbar", ""), ("InputTrigger_SmartCursor", "LeftControl"),
        ("InputTrigger_UseOrAttack", "Mouse1"), ("InputTrigger_Jump", "Space"), ("InputTrigger_InteractWithTile", "Mouse2"),
        ("InputTrigger_InteractWithTileUI", "Mouse2"), ("InputTrigger_ToggleOrOpen", "Mouse2"), ("InputTrigger_SmartSelect", "LeftShift"), ("InputTrigger_Mount", "R"),
        ("InputTrigger_Healing", "H"), ("InputTrigger_ManaHealing", "J"), ("InputTrigger_QuickBuff", "B"),
    ];
    let word = |s: Str| s.0.as_deref().map_or(Arg::Null, |s| Arg::Str(s.to_string()));
    let said = |k: &str| word(text(g, &Str::new(k), &[]));
    let mut all: std::collections::HashMap<String, Arg> = FOLK.iter().map(|(n, k)| (n.to_string(), word(npc::get_first_npc_name_or_null(g, *k)))).collect();
    all.extend(KEYS.iter().map(|(n, k)| (n.to_string(), Arg::Str(k.to_string()))));
    let (m, n, me) = (&g.main, &g.npc, main::get_local_player(g));
    for (name, on) in [
        ("Day", m.day_time.get()),
        ("BloodMoon", m.blood_moon.get()),
        ("Eclipse", m.eclipse.get()),
        ("MoonLordDefeated", n.downed_moonlord.get()),
        ("GolemDefeated", n.downed_golem_boss.get()),
        ("DukeFishronDefeated", n.downed_fishron.get()),
        ("FrostLegionDefeated", n.downed_frost.get()),
        ("MartiansDefeated", n.downed_martians.get()),
        ("PumpkingDefeated", n.downed_halloween_king.get()),
        ("IceQueenDefeated", n.downed_christmas_ice_queen.get()),
        ("HardMode", m.hard_mode.get()),
        ("Rain", m.raining.get()),
        ("InputTriggerUI_TrashEnabled", !g.item_slot_options.disable_quick_trash.get()),
    ] {
        all.insert(name.into(), Arg::Bool(on));
    }
    all.insert("WorldName".into(), word(m.world_name.get()));
    all.insert("InventoryKey".into(), word(m.c_inv.get()));
    if !me.is_null() {
        let talk = me.talk_npc.get();
        all.insert("Homeless".into(), Arg::Bool(talk >= 0 && m.npc.get().at(talk as usize).get().homeless.get()));
        all.insert("PlayerName".into(), word(me.name.get()));
        all.insert("Graveyard".into(), Arg::Bool(player::get_zone_graveyard(g, &me)));
        all.insert("AnglerCompletedQuestsCount".into(), Arg::Int(me.angler_quests_finished.get()));
        all.insert("TotalDeathsCount".into(), Arg::Int(me.number_of_deaths_pve.get()));
    }
    all.insert("WorldEvilStone".into(), said(if g.world_gen.crimson.get() { "Misc.Crimstone" } else { "Misc.Ebonstone" }));
    all.insert("InputTriggerUI_Trash".into(), said(if g.item_slot_options.disable_left_shift_trash_can.get() { "Controls.Control" } else { "Controls.Shift" }));
    all.insert("ToggleArmorSetBonusKey".into(), said(if m.reversed_up_down_armor_set_bonuses.get() { "Key.UP" } else { "Key.DOWN" }));
    if let Some(l) = g.language.borrow_mut().as_mut() {
        l.manager.globals = all;
    }
}

/// `Language.FindAll(Lang.CreateDialogFilter(prefix, conditions))`, as texts.
pub fn find_texts(g: &Game, prefix: &Str, conditions: bool) -> Arr<Str> {
    let keys = said_so(g, prefix, conditions);
    Arr::from_vec(keys.iter().map(|k| text(g, &Str::new(k), &[])).collect())
}
/// `Language.SelectRandom` with the same filter. It counts down: the last one is drawn by 0.
pub fn select_text(g: &Game, prefix: &Str, conditions: bool) -> Str {
    let keys = said_so(g, prefix, conditions);
    let n = g.rand().next_i32(keys.len() as i32) as usize;
    keys.iter().rev().nth(n).map_or(Str::new(""), |k| text(g, &Str::new(k), &[]))
}
fn said_so(g: &Game, prefix: &Str, conditions: bool) -> Vec<String> {
    set_globals(g);
    let language = g.language.borrow();
    let l = &language.as_ref().unwrap_or_else(|| throw("no language is loaded")).manager;
    let known = |n: &str| l.globals.get(n).cloned();
    l.find_all(&|k, t| k.starts_with(shown(prefix)) && (!conditions || t.conditions_met_with(&known)))
}
pub fn category_size(g: &Game, name: &Str) -> i32 {
    g.language.borrow().as_ref().map_or(0, |l| l.manager.category_size(shown(name)) as i32)
}
pub fn research_menu(g: &Game) -> bool {
    g.research_menu.get()
}
/// `QuickStacking.AddToListyArray`.
pub fn add_to_listy_array<T: Clone + Default>(all: &crate::state::Var<Arr<T>>, n: &crate::state::Var<i32>, new: T) {
    if n.get() == all.get().len() {
        all.set(all.get().resized(n.get() * 2));
    }
    all.get().at(n.get() as usize).set(new);
    n.set(n.get() + 1);
}
/// A `string[]` where an `object[]` is wanted: the words of a text.
pub fn words_array(words: &Arr<Str>) -> Arr<Str> {
    words.clone()
}
pub fn text_of_any(g: &Game, key: &Str, words: Arr<Str>) -> Str {
    let all: Vec<_> = (0..if words.is_null() { 0 } else { words.len() as usize }).map(|i| ("", words.at(i).get())).collect();
    text(g, key, &all)
}

fn keyed(key: &str, words: Words) -> Str {
    let mut s = key.to_string();
    for (n, w) in words {
        s += &format!("|{}{}{}", n, if n.is_empty() { "" } else { "=" }, shown(w));
    }
    Str::new(&s)
}

pub fn text_of(g: &Game, key: &Str, words: Arr<Str>) -> Str {
    let w: Vec<(&str, Str)> = if words.is_null() { vec![] } else { (0..words.len() as usize).map(|i| ("", words.at(i).get())).collect() };
    text(g, key, &w)
}

pub fn text_with(g: &Game, key: &Str, words: crate::entity::Any) -> Str {
    match words {
        crate::entity::Any::Words(w) => text(g, key, &w),
        _ => text(g, key, &[]),
    }
}

/// `string.Format`.
pub fn format(g: &Game, pattern: &Str, words: Words) -> Str {
    use trs_lang::format::{string_format, Arg};
    let args: Vec<Arg> = words.iter().map(|w| Arg::Str(shown(&w.1).to_string())).collect();
    let t = Str::new(&string_format(shown(pattern), &args).unwrap_or_else(|_| shown(&keyed(shown(pattern), words)).to_string()));
    crate::net::made(g, &t, 1, pattern, words.iter().map(|w| w.1.clone()).collect());
    t
}

/// The key of an entry of `Lang.misc`, `Lang.gen` and the other numbered tables.
pub fn lang_key(table: &str, n: i32) -> Str {
    let name = match table {
        "misc" => "Misc",
        "gen" => "WorldGen",
        "inter" => "Interface",
        "menu" => "Menu",
        "mp" => "Multiplayer",
        "tip" => "Tooltip",
        "chestType" => "ChestType",
        "chestType2" => "ChestType2",
        "dresserType" => "DresserType",
        _ => throw(&format!("no table of texts {table}")),
    };
    Str::new(&format!("Legacy{name}.{n}"))
}
pub fn lang(g: &Game, table: &str, n: i32) -> Str {
    text(g, &lang_key(table, n), &[])
}

/// `Lang.GetItemName`.
pub fn item_name(g: &Game, id: i32) -> Str {
    let language = g.language.borrow();
    let Some(l) = language.as_ref() else {
        return if id > 0 && id < VANILLA_ITEM_COUNT { join(&[&Str::new("ItemName."), &crate::state::item_id::search_name(id)]) } else { Str::new("") };
    };
    let t = l.lang.item_name(&l.manager, id);
    let r = Str::new(&l.manager.get_text_value(t.key()).unwrap_or_default());
    crate::net::made(g, &r, 2, &Str::new(t.key()), vec![]);
    r
}
/// `Lang.GetNPCName`.
pub fn npc_name(g: &Game, id: i32) -> Str {
    if id == 0 {
        return Str::new("");
    }
    text(g, &npc_name_key(g, id, crate::state::npcid::search_name, crate::state::npcid::from_net_id), &[])
}
/// `Lang.GetProjectileName`.
pub fn projectile_name(g: &Game, id: i32) -> Str {
    let language = g.language.borrow();
    let Some(l) = language.as_ref() else { return Str::new(&format!("ProjectileName:{id}")) };
    let t = l.lang.projectile_name(&l.manager, id);
    Str::new(&l.manager.get_text_value(t.key()).unwrap_or_default())
}

/// `NetworkText.FromKey(Language.RandomFromCategory(category).Key, words)`.
pub fn random_from(g: &Game, category: Str, words: Words) -> Str {
    let mut language = g.language.borrow_mut();
    let Some(l) = language.as_mut() else {
        drop(language);
        let n = if shown(&category) == "DeathTextGeneric" { DEATH_TEXTS } else { trs_worldgen::given::name_count(shown(&category)) };
        return keyed(&format!("{}:{}", shown(&category), g.rand().next_i32(n)), words);
    };
    let key = Str::new(l.manager.random_from_category(shown(&category), &mut |n| g.rand().next_i32(n)).key());
    drop(language);
    text(g, &key, words)
}

/// UTF-16 units, as C# counts.
pub fn length(s: &Str) -> i32 {
    s.0.as_ref().unwrap_or_else(|| throw("NullReferenceException")).encode_utf16().count() as i32
}
pub fn part(s: &Str, from: i32, n: i32) -> Str {
    let all: Vec<u16> = shown(s).encode_utf16().collect();
    if from < 0 || n < 0 || (from + n) as usize > all.len() {
        throw("ArgumentOutOfRangeException: Substring");
    }
    Str::new(&String::from_utf16_lossy(&all[from as usize..(from + n) as usize]))
}
pub fn char_at(s: &Str, i: i32) -> u16 {
    shown(s).encode_utf16().nth(i as usize).unwrap_or_else(|| throw("IndexOutOfRangeException: a text"))
}
pub fn to_lower(s: &Str) -> Str {
    Str::new(&shown(s).to_lowercase())
}
pub fn to_upper(s: &Str) -> Str {
    Str::new(&shown(s).to_uppercase())
}
/// `float.ToString()` and `double.ToString()`: 7 and 15 digits.
pub fn number_f32(v: f32) -> Str {
    number(v as f64, 7)
}
pub fn number_f64(v: f64) -> Str {
    number(v, 15)
}
fn number(v: f64, digits: usize) -> Str {
    let rounded: f64 = format!("{:.*e}", digits - 1, v).parse().unwrap();
    Str::new(&if rounded == 0.0 { "0".to_string() } else { format!("{rounded}") })
}

/// `DateTime.ToString("D")` and `("MMMM d, yyy")` in English, in UTC.
pub fn date(t: &trs_worldgen::vals::DateTime, how: Str) -> Str {
    let days = (t.data & 0x3FFF_FFFF_FFFF_FFFF) as i64 / 864_000_000_000;
    // From 0001-01-01, a Monday (Howard Hinnant's civil_from_days).
    let z = days + 306;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + (month <= 2) as i64;
    let name = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][month as usize - 1];
    let weekday = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][(days % 7) as usize];
    Str::new(&match shown(&how) {
        "D" => format!("{weekday}, {name} {day}, {year}"),
        "d MMMM yyyy" => format!("{day} {name} {year}"),
        _ => format!("{name} {day}, {year}"),
    })
}

pub fn compare_f32(a: f32, b: f32) -> i32 {
    // `float.CompareTo`: NaN is the smallest.
    a.partial_cmp(&b).map_or_else(|| b.is_nan() as i32 - a.is_nan() as i32, |o| o as i32)
}

// ---- The view of the player who sits at this computer. The host writes `Main.screenWidth`, `screenHeight` and `screenPosition` with the input; the zoom
// is the client's (its view arrives as the client sees the world).

pub fn screen_size(g: &Game) -> trs_worldgen::vals::Vector2 {
    trs_worldgen::vals::Vector2 { x: g.main.screen_width.get() as f32, y: g.main.screen_height.get() as f32 }
}
pub fn smaller_axis(g: &Game) -> f32 {
    let s = screen_size(g);
    if s.x < s.y { s.x } else { s.y }
}
/// `Main.BlackFadeDist`.
pub fn black_fade(g: &Game) -> f32 {
    screen_size(g).length() / 2.0 + 100.0
}
/// How bright a tile is, for a few choices the game makes: the light is the client's. It says how it is around the player and his Companion Cube
/// (`Tell::readings`); everywhere else it is bright.
pub fn light(g: &Game, x: i32, y: i32) -> trs_worldgen::vals::Vector3 {
    let near = |r: &&(i32, i32, bool)| (r.0 - x).abs().max((r.1 - y).abs());
    let v = match g.tell.readings.borrow().iter().min_by_key(near).filter(|r| near(r) <= 3) {
        Some((_, _, false)) => 0.0,
        _ => 1.0,
    };
    trs_worldgen::vals::Vector3 { x: v, y: v, z: v }
}
/// `Encoding.UTF8.GetBytes`.
pub fn utf8(s: &Str) -> Arr<u8> {
    Arr::from_vec(s.0.as_deref().unwrap_or("").as_bytes().to_vec())
}
/// `Main.gameTimeCache.TotalGameTime.TotalSeconds`.
pub fn game_seconds(g: &Game) -> f64 {
    g.main.game_update_count.get() as f64 / 60.0
}
/// A server's credits run as long as they may (`CreditsRollEvent.MAX_TIME_FOR_CREDITS_ROLL_IN_FRAMES`).
pub const CREDITS_TIME: i32 = 28800;
const DEATH_TEXTS: i32 = 77;

/// `TorchID.TorchColor`.
pub fn torch_color(g: &Game, id: i32, r: &mut f32, green: &mut f32, b: &mut f32) {
    let m = &g.main;
    let c = match id {
        0 => (1.0, 0.95, 0.8),
        1 => (0.0, 0.1, 1.3),
        2 => (1.0, 0.1, 0.1),
        3 => (0.0, 1.0, 0.1),
        4 => (0.9, 0.0, 0.9),
        5 => (1.4, 1.4, 1.4),
        6 => (0.9, 0.9, 0.0),
        7 => {
            let d = m.demon_torch.get();
            (0.5 * d + (1.0 - d), 0.3, d + 0.5 * (1.0 - d))
        }
        8 => (1.0, 1.6, 0.5),
        9 => (0.75, 0.85, 1.4),
        10 => (1.0, 0.5, 0.0),
        11 => (1.4, 1.4, 0.7),
        12 => (0.75, 1.349_999_9, 1.5),
        13 => (0.95, 0.75, 1.3),
        14 => (m.disco_r.get() as f32 / 255.0, m.disco_g.get() as f32 / 255.0, m.disco_b.get() as f32 / 255.0),
        15 => (1.0, 0.0, 1.0),
        16 => (1.4, 0.85, 0.55),
        17 => (0.25, 1.3, 0.8),
        18 => (0.95, 0.4, 1.4),
        19 => (1.4, 0.7, 0.5),
        20 => (1.25, 0.6, 1.2),
        21 => (0.75, 1.45, 0.9),
        22 => (0.3, 0.78, 1.2),
        23 => {
            let dark = (270 - m.mouse_text_color.get() as i32) as f32;
            let (a, c) = ((0.9 + dark / 900.0).clamp(0.0, 1.0), (0.9 + dark / 125.0).clamp(0.0, 1.0));
            (a * 0.9, c * 0.55, a * 1.2)
        }
        _ => (0.0, 0.0, 0.0),
    };
    (*r, *green, *b) = c;
}

/// `DungeonUtils.IsConsideredDungeonWall`: no dungeon of this run is known.
pub fn is_dungeon_wall(g: &Game, wall: i32, _all: bool) -> bool {
    wall > 0 && g.main.wall_dungeon.get().at(wall as usize).get()
}

/// `using (Item.DefaultAssignNewItemsToPlayer(plr))`.
pub fn assign_new_items(g: &Game, player: i32) -> impl Drop + '_ {
    let before = g.item.default_assign_items_to_new_player.get();
    g.item.default_assign_items_to_new_player.set(Some(player));
    finally(move || g.item.default_assign_items_to_new_player.set(before))
}

/// What a `finally` block does, whichever way the scope ends.
pub fn finally<F: FnMut()>(then: F) -> Finally<F> {
    Finally(then)
}
pub struct Finally<F: FnMut()>(F);
impl<F: FnMut()> Drop for Finally<F> {
    fn drop(&mut self) {
        (self.0)()
    }
}

/// `Utils.Shift`: every entry moves on, the first ones stay as they are.
pub fn shift<T: Clone>(a: &Arr<T>, by: i32) {
    if by <= 0 {
        throw("only shifts to the right are used");
    }
    for i in (by..a.len()).rev() {
        a.at(i as usize).set(a.at((i - by) as usize).get());
    }
}

/// `FinalFractalHelper.GetRandomProfileIndex`.
pub fn fractal_sword(g: &Game) -> i32 {
    let mut all: Vec<i32> = crate::effects::FRACTALS.iter().map(|f| f.0).collect();
    let mut i = g.rand().next_i32(all.len() as i32) as usize;
    if all[i] == 4956 {
        all.remove(i);
        i = g.rand().next_i32(all.len() as i32) as usize;
    }
    all[i]
}

/// `Player.GetCraftingFilterForTile`: a tile that opens the crafting window with its recipes. The client makes the filter from the place.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Station(Option<(i32, i32)>);
impl Station {
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
}
pub fn crafting_station(g: &Game, x: i32, y: i32) -> Station {
    let kind = g.grid.at(x, y).type_.get() as usize;
    let sets = &g.tile_id_sets;
    let opens = !sets.does_not_open_crafting_menu_on_interact.get().at(kind).get() && (g.recipe.tile_used_in_recipes.get().at(kind).get() || sets.counts_as_water_for_crafting.get().at(kind).get());
    Station(opens.then_some((x, y)))
}
/// `Player.InteractWithCraftingStation`: the client opens or closes the window (`crate::station`); either way the inventory is open then.
pub fn open_crafting(g: &Game, at: Station) {
    let (x, y) = at.0.expect("a station");
    crate::commands::room_for_crafting(g, &crate::state::main::get_local_player(g));
    note(g, "crafting window", &[x as f64, y as f64]);
}

/// `TeleportPylonsMapLayer.IsRevealed` asks the player's map, which the client has: it narrows the view itself.
pub fn pylon_revealed<T>(_: &Game, _: T) -> bool {
    true
}

/// `LanguageManager.IndexedFromCategory(category, n)`: the n-th text of a category, starting again after the last.
pub fn indexed_from(g: &Game, category: Str, n: i32) -> Str {
    let known = g.language.borrow_mut().as_mut().map(|l| Str::new(l.manager.indexed_from_category(shown(&category), n).key()));
    if let Some(key) = known {
        return text(g, &key, &[]);
    }
    let count = if trs_worldgen::given::is_category(shown(&category)) { trs_worldgen::given::name_count(shown(&category)) } else { 1 };
    text(g, &join(&[&category, &Str::new(&format!(".{}", n % count + 1))]), &[])
}

/// `Lang.chestType`, `chestType2`, `dresserType`: the texts of a whole table.
pub fn lang_table(g: &Game, table: &str) -> Arr<Str> {
    let n = match table {
        "chestType" => 54,
        "chestType2" => 38,
        _ => 65,
    };
    Arr::from_vec((0..n).map(|k| lang(g, table, k)).collect())
}

/// `string.Compare(a, b, StringComparison.OrdinalIgnoreCase)`: only the sign counts.
pub fn compare_words(a: &Str, b: &Str) -> i32 {
    let up = |s: &Str| shown(s).encode_utf16().map(|u| char::from_u32(u as u32).map_or(u, |c| c.to_uppercase().next().filter(|_| c.to_uppercase().count() == 1).map_or(u, |c| c as u32 as u16))).collect::<Vec<_>>();
    up(a).cmp(&up(b)) as i32
}

/// `ItemSortingLayer.Validate`: only what the layer's white list has.
pub fn validate_layer(g: &Game, layer: crate::state::Ref<crate::state::item_sorting_item_sorting_layer::Object>, indexes: &mut crate::state::List<i32>, inv: &crate::state::Arr<crate::state::Ref<item::Object>>) {
    let lists = g.item_sorting.layer_white_lists.get();
    if lists.contains_key(&layer.name.get()) {
        let list = lists.get(&layer.name.get());
        *indexes = indexes.filter(|i| list.contains(&inv.at(i as usize).get().type_.get()));
    }
}

/// `Language.GetText(key).GetValueIfConditionsMet(out text)`.
pub fn text_if(g: &Game, key: &Str) -> (bool, Str) {
    set_globals(g);
    let language = g.language.borrow();
    let Some(l) = language.as_ref() else { return (true, key.clone()) };
    match l.manager.find(shown(key)).map(|t| t.value_if_met(&l.manager.globals)) {
        Some(Ok(Some(t))) => (true, Str::new(&t)),
        Some(_) => (false, Str::default()),
        None => (true, key.clone()),
    }
}

/// `Item.GetDrawHitbox` and `Player.GetItemDrawFrame`: the picture of an item within its sheet, whose size is in item_sizes.txt (`trs_assets --example item_sizes`).
/// Nothing on a dedicated server.
pub fn item_frame(g: &Game, kind: i32) -> Rectangle {
    let own = g.mods.loaded.item(kind);
    static SIZES: std::sync::OnceLock<HashMap<i32, (i32, i32)>> = std::sync::OnceLock::new();
    if g.main.ded_serv.get() {
        return Rectangle::empty();
    }
    let sizes = SIZES.get_or_init(|| {
        include_str!("item_sizes.txt").lines().filter_map(|l| {
            let v: Vec<i32> = l.split(' ').filter_map(|w| w.parse().ok()).collect();
            Some((*v.first()?, (*v.get(1)?, *v.get(2)?)))
        }).collect()
    });
    if let Some((_, (width, height))) = own.and_then(|i| i.image.as_ref()) {
        return Rectangle { x: 0, y: 0, width: *width, height: *height };
    }
    let Some(&(width, height)) = sizes.get(&own.map_or(kind, |i| i.like)) else { return Rectangle::empty() };
    let kind = own.map_or(kind, |i| i.like);
    let moving = g.main.item_animations.get().at(kind as usize).get();
    // The frames of `DrawAnimationVertical` lie two pixels apart; there and back again with PingPong.
    if !moving.is_null() && !matches!(kind, 75) && !g.item_id_sets.is_food.get().at(kind as usize).get() && !matches!(kind, 520 | 521 | 547..=549 | 575 | 3453..=3455 | 3580 | 3581 | 4068..=4070) {
        let (frames, at) = (moving.frame_count.get().max(1), moving.frame.get());
        let at = if moving.draw_animation_vertical_ping_pong.get() && at >= frames { frames * 2 - 2 - at } else { at };
        return Rectangle { x: 0, y: height / frames * at, width, height: height / frames - 2 };
    }
    let (frames, frame) = match kind {
        _ if g.item_id_sets.is_food.get().at(kind as usize).get() => (3, 1),
        75 => (8, 0),
        520 | 521 | 547 | 548 | 549 | 575 | 3453 | 3454 | 3455 | 3580 | 3581 | 4068 | 4069 | 4070 => (4, 0),
        _ => (1, 0),
    };
    Rectangle { x: 0, y: height / frames * frame, width, height: height / frames }
}
