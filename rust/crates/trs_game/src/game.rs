//! The state of the running game. Everything is C#'s: static fields by class (`state/`), objects behind shared references, the tiles in one grid.
//!
//! Like the generator's state it is always shared and never `&mut` (trs_worldgen's rt.rs says why), and it belongs to one thread. The native gameplay
//! modules work on plain records; the host copies an object into its record and back around them, as the host does today.

use crate::state::conditional_dialogue::KIND_CONDITIONAL_DIALOGUE_FREE_CAKE_DIALOGUE;
use crate::state::statics::Statics;
use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Deref;
use trs_worldgen::check::{Checker, Loader};
use trs_worldgen::dump::State;
use trs_worldgen::rt::{Arr, Ref, Var};
use trs_worldgen::tile::Grid;

pub struct Game {
    pub grid: Grid,
    pub statics: Statics,
    /// The lines of the chat at this computer.
    pub sync: crate::sync::SyncEvents,
    /// The messages to and from other computers.
    pub net: crate::net::Net,
    /// Sounds, dust and the like, for the client that draws them.
    pub effects: crate::given::Effects,
    /// What the client is told of the tick.
    pub tell: crate::tell::Tell,
    /// What the loaded mods listen to.
    pub mods: crate::mods::Mods,
    /// Tiles that are not in the world (`new Tile()`).
    pub loose: trs_worldgen::tile::LooseTiles,
    save_path: String,
    /// `WorldGen.Manifest`: what each pass of the generation did, as the JSON text of the world's file.
    manifest: RefCell<trs_worldgen::rt::Str>,
    /// `GenVars.waterLine` and `lavaLine`, which the settling of a loaded world's water reads.
    pub water_line: std::cell::Cell<i32>,
    pub lava_line: std::cell::Cell<i32>,
    /// `PlayerFileData._timer` of the active character: since when it runs.
    pub play_timer: std::cell::Cell<Option<std::time::Instant>>,
    /// The game's texts. Without them a text is its key (given.rs).
    pub language: RefCell<Option<trs_lang::data::Localization>>,
    /// `Main.instance.ChumBucketProjectileHelper`, `shop` and `Main.Achievements`.
    pub chum: Var<Ref<crate::state::chum_bucket_projectile_helper::Object>>,
    /// `Main.DiscoStyle`: which colour the disco lights go to.
    pub disco_style: Var<i32>,
    /// The research page of the Journey menu is open (`CreativeUI.IsShowingResearchMenu`): the client's window.
    pub research_menu: std::cell::Cell<bool>,
    /// The keyboard locks on to an enemy: the client is told where they are (`looks::targets`).
    pub lock_on: std::cell::Cell<bool>,
    /// The player holds a shift or a control key (`Main.keyState`): the client's keyboard.
    pub shift_key: std::cell::Cell<bool>,
    pub control_key: std::cell::Cell<bool>,
    pub spelunker: Var<Ref<crate::state::spelunker_projectile_helper::Object>>,
    pub shop: Var<Arr<Ref<crate::state::chest::Object>>>,
    pub achievements: Var<Ref<crate::state::achievement_manager::Object>>,
    /// `WorldFile.LastThrownLoadException` as text.
    pub load_error: RefCell<Option<String>>,
    /// The classes that have started (their C# names).
    started: RefCell<HashSet<&'static str>>,
    /// Start values that could not be made: C# name and reason.
    pub unstarted: RefCell<Vec<(&'static str, String)>>,
}

impl Deref for Game {
    type Target = Statics;
    fn deref(&self) -> &Statics {
        &self.statics
    }
}

impl Game {
    /// `Main.rand`, which `WorldGen.genRand` also is.
    pub fn rand(&self) -> trs_worldgen::rt::Ref<trs_worldgen::rt::Rand> {
        self.statics.main.rand.get()
    }

    /// An empty world; every static field is zero or null.
    pub fn new(width: i32, height: i32) -> Game {
        Game { grid: Grid::new(width, height), statics: Statics::default(), disco_style: Default::default(), research_menu: Default::default(), lock_on: Default::default(), shift_key: Default::default(), control_key: Default::default(), spelunker: Default::default(), sync: Default::default(), net: Default::default(), effects: Default::default(), tell: Default::default(), mods: Default::default(), loose: Default::default(), save_path: String::new(), manifest: Default::default(), water_line: Default::default(), lava_line: Default::default(), play_timer: Default::default(), language: Default::default(), chum: Var::new(Ref::new(Default::default())), shop: Var::new(Arr::new(100)), achievements: Var::new(Ref::new(Default::default())), load_error: Default::default(), started: Default::default(), unstarted: Default::default() }
    }

    /// The game without a world: every class has started (plan 75, 15b-2a).
    pub fn start(save_path: &str) -> Game {
        let mut g = Game::new(0, 0);
        g.save_path = save_path.to_string();
        g.mods.loaded = crate::mods::load::of(save_path);
        g.main.ded_serv.set(true);
        crate::state::starts::start(&g);
        crate::mods::start(&g);
        g
    }

    /// `Program.SavePath`: the folder of the saves.
    pub fn save_path(&self) -> trs_worldgen::rt::Str {
        trs_worldgen::rt::Str::new(&self.save_path)
    }

    /// `WorldGen.Manifest.Serialize()`.
    pub fn manifest(&self) -> trs_worldgen::rt::Str {
        if self.manifest.borrow().is_null() {
            self.set_manifest(Default::default());
        }
        self.manifest.borrow().clone()
    }

    /// `WorldManifest.Deserialize`: what is no manifest becomes an empty one.
    pub fn set_manifest(&self, json: trs_worldgen::rt::Str) {
        let fits = json.0.as_deref().is_some_and(|j| j.starts_with('{') && j.ends_with('}'));
        *self.manifest.borrow_mut() = if fits { json } else { trs_worldgen::rt::Str::new(r#"{"GenPassResults":[],"Version":null,"GitSHA":null,"FinalHash":null}"#) };
    }

    /// What `Main.DedServ` does up to vanilla's `Main.Initialize`, and that. Stages that belong to a later step are listed in `unstarted`.
    pub fn initialize(&self, rand: trs_worldgen::rt::Rand) {
        self.main.unpaused_update_seed.set(crate::given::new_hash() as i64 as u64);
        self.main.rand.set(trs_worldgen::rt::Ref::new(rand));
        self.main.show_splash.set(false);
        // What vanilla's window object makes for itself (`Main.shop` and the two helpers), and `PlayerInput.Initialize`.
        use crate::state::{chest, player_input_profile::Object as Profile};
        use trs_worldgen::rt::{Map, Ref, Set};
        let (chum, ore) = (self.chum.get(), Ref::new(crate::state::spelunker_projectile_helper::Object::default()));
        chum.chum_counts_from_last_frame.set(Map::new());
        chum.chum_counts_pending_for_this_frame.set(Map::new());
        ore.positions_checked.set(Set::new());
        ore.tiles_checked.set(Set::new());
        self.spelunker.set(ore);
        let profile = Ref::new(Profile::default());
        profile.hotbar_radial_hold_time_required.set(16);
        self.player_input.current_profile.set(profile);
        (0..100).for_each(|i| self.shop.get().at(i).set(chest::create_shop(self)));
        self.starting("Terraria.Main.Initialize", || crate::state::main::initialize(self, &trs_worldgen::rt::Cut));
        crate::mods::apply::finish(self);
    }

    /// Whether a class is used for the first time.
    pub fn first_use(&self, class: &'static str) -> bool {
        self.started.borrow_mut().insert(class)
    }

    /// Makes one start value. One that reaches code of a later step stays empty and is listed.
    pub fn starting(&self, name: &'static str, make: impl FnOnce()) {
        if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make)) {
            let why = e.downcast_ref::<trs_worldgen::rt::NotPorted>().map(|n| n.0.to_string());
            let why = why.or_else(|| e.downcast_ref::<String>().cloned()).or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
            self.unstarted.borrow_mut().push((name, why.unwrap_or_else(|| "an exception".into())));
        }
        if name == "Terraria.Recipe.maxRecipes" {
            // A recipe for a wall or a platform makes a second one, back.
            self.recipe.max_recipes.set(self.recipe.max_recipes.get() + 2 * self.mods.loaded.content.recipes.len() as i32);
        }
        // Every table of items (projectiles, buffs) is made after this, as long as the number says.
        if name == "Terraria.ID.ItemID.Count" {
            self.item_id.count.set(self.item_id.count.get() + self.mods.loaded.items().count() as i16);
        }
        if name == "Terraria.ID.ProjectileID.Count" {
            self.projectile_id.count.set(self.projectile_id.count.get() + self.mods.loaded.projectiles().count() as i16);
        }
        if name == "Terraria.ID.NPCID.Count" {
            self.npcid.count.set(self.npcid.count.get() + self.mods.loaded.npcs().count() as i16);
        }
        if name == "Terraria.ID.TileID.Count" {
            self.tile_id.count.set(self.tile_id.count.get() + self.mods.loaded.tiles().count() as u16);
        }
        if name == "Terraria.ID.WallID.Count" {
            self.wall_id.count.set(self.wall_id.count.get() + self.mods.loaded.walls().count() as u16);
        }
        let gear = &self.mods.loaded.content.gear;
        macro_rules! worn {
            ($($name:literal => ($at:literal, $class:ident, $t:ty);)*) => {
                match name {
                    $($name => self.$class.count.set(self.$class.count.get() + gear.worn_at($at) as $t),)*
                    _ => {}
                }
            };
        }
        if name.starts_with("Terraria.ID.ArmorIDs+") {
            worn! {
                "Terraria.ID.ArmorIDs+Head.Count" => (0, armor_i_ds_head, i32);
                "Terraria.ID.ArmorIDs+Body.Count" => (1, armor_i_ds_body, i32);
                "Terraria.ID.ArmorIDs+Legs.Count" => (2, armor_i_ds_legs, i32);
                "Terraria.ID.ArmorIDs+HandOn.Count" => (3, armor_i_ds_hand_on, i32);
                "Terraria.ID.ArmorIDs+HandOff.Count" => (4, armor_i_ds_hand_off, i32);
                "Terraria.ID.ArmorIDs+Back.Count" => (5, armor_i_ds_back, i32);
                "Terraria.ID.ArmorIDs+Front.Count" => (6, armor_i_ds_front, i32);
                "Terraria.ID.ArmorIDs+Shoe.Count" => (7, armor_i_ds_shoe, i32);
                "Terraria.ID.ArmorIDs+Waist.Count" => (8, armor_i_ds_waist, i32);
                "Terraria.ID.ArmorIDs+Wing.Count" => (9, armor_i_ds_wing, i32);
                "Terraria.ID.ArmorIDs+Shield.Count" => (10, armor_i_ds_shield, i32);
                "Terraria.ID.ArmorIDs+Neck.Count" => (11, armor_i_ds_neck, i32);
                "Terraria.ID.ArmorIDs+Face.Count" => (12, armor_i_ds_face, i8);
                "Terraria.ID.ArmorIDs+Balloon.Count" => (13, armor_i_ds_balloon, i32);
                "Terraria.ID.ArmorIDs+Beard.Count" => (14, armor_i_ds_beard, i8);
            }
        }
        if name == "Terraria.ID.MountID.Count" {
            self.mount_id.count.set(self.mount_id.count.get() + gear.mounts.len() as i32);
        }
        if name == "Terraria.ID.PrefixID.Count" {
            self.prefix_id.count.set(self.prefix_id.count.get() + gear.prefixes.len() as i32);
        }
        if name == "Terraria.ID.BuffID.Count" {
            self.buff_id.count.set(self.buff_id.count.get() + self.mods.loaded.buffs().count() as i32);
        }
    }

    /// The same for a value the code goes on with.
    pub fn trying<T: Default>(&self, name: &'static str, make: impl FnOnce() -> T) -> T {
        let mut v = T::default();
        self.starting(name, || v = make());
        v
    }

    /// Stands in a static constructor for a statement that is not translated.
    pub fn unmade<T: Default>(&self, why: &'static str) -> T {
        self.unstarted.borrow_mut().push(("a static constructor", why.to_string()));
        T::default()
    }

    /// Every static field, and the fields of `Main.instance` that are part of the state.
    fn visit(&self, f: &mut dyn FnMut(&str, &dyn trs_worldgen::check::Field)) {
        self.statics.visit(f);
        f("Terraria.Main.instance.ChumBucketProjectileHelper", &self.chum);
        f("Terraria.Main.instance.SpelunkerProjectileHelper", &self.spelunker);
        f("Terraria.Main.instance.shop", &self.shop);
        f("Terraria.Main.instance._achievements", &self.achievements);
    }

    /// The state the recorder wrote.
    pub fn load(s: &State) -> Game {
        let g = Game::new(s.width, s.height);
        for x in 0..s.width {
            let from = &s.tiles[(x * s.height) as usize..][..s.height as usize];
            g.grid.column(x).iter().zip(from).for_each(|(t, v)| trs_worldgen::tile::TileRef::new(t).set_data(*v));
        }
        let mut l = Loader::new(s);
        l.find = Some(crate::state::delegates::find);
        g.visit(&mut |name, field| {
            if let Some(v) = s.static_field(name) {
                field.load(&v, &mut l);
            }
        });
        // The state file leaves the slots closed where nobody plays. Vanilla has a player there who is not active.
        let players = g.main.player.get();
        let cracks = (g.hit_tile.rand.get(), g.hit_tile.last_crack.get());
        for i in (0..if players.is_null() { 0 } else { players.len() }).filter(|i| players.at(*i as usize).get().is_null()) {
            let p = crate::state::player::new(&g);
            p.who_am_i.set(i);
            players.at(i as usize).set(p);
        }
        g.hit_tile.rand.set(cracks.0);
        g.hit_tile.last_crack.set(cracks.1);
        // The one dialogue there is (`ConditionalDialogue.Init`) holds a function written inside its constructor, which the file cannot name.
        let dialogues = g.conditional_dialogue.registry.get();
        for list in (0..if dialogues.is_null() { 0 } else { dialogues.len() }).map(|i| dialogues.at(i as usize).get()).filter(|l| !l.is_null()) {
            for d in list.to_vec().iter().filter(|d| d.kind.get() == KIND_CONDITIONAL_DIALOGUE_FREE_CAKE_DIALOGUE) {
                d.conditions_met.set(crate::state::conditional_dialogue_free_cake_dialogue::new(&g).conditions_met.get());
            }
        }
        g
    }

    /// Where this state differs from the one the recorder wrote.
    pub fn differences(&self, s: &State) -> Vec<String> {
        self.compare(s).0
    }

    /// The differences, and the fields of the host's objects that the native classes do not have.
    pub fn compare(&self, s: &State) -> (Vec<String>, Vec<String>) {
        self.compare_without(s, &[])
    }

    /// The same without some static fields: they are not walked either, so an object they share with the rest is compared where the rest has it (a dust
    /// can point at a projectile).
    pub fn compare_without(&self, s: &State, skip: &[&str]) -> (Vec<String>, Vec<String>) {
        let mut c = Checker::new(s);
        c.find = Some(crate::state::delegates::find);
        self.visit(&mut |name, field| match s.static_field(name) {
            _ if skip.contains(&name) => {}
            Some(v) => field.check(&v, &mut c, name),
            // Without an instance of `Main`.
            None if name.starts_with("Terraria.Main.instance.") => {}
            // Our own (HostWrite.cs), not vanilla's.
            None if name.starts_with("Terraria.Host.") => {}
            None => c.differ(name, "a field", "not in the state file"),
        });
        let left: std::collections::HashSet<&str> = LEFT_OUT.lines().filter_map(|l| l.split('\t').next()).collect();
        let mut missing = Vec::new();
        let all = s.classes();
        for (class, known) in c.compared() {
            missing.extend(all[class].iter().filter(|f| !known.contains(*f)).map(|f| format!("{class}.{f}")).filter(|f| !left.contains(f.as_str())));
        }
        missing.sort();
        let mut d = c.differences;
        trs_worldgen::check::check_tiles(&self.grid, s, &mut d);
        (d, missing)
    }
}

/// The fields of vanilla the state leaves out, with the reason: tables behind interfaces, delegates, locks, drawing (written by the translator).
pub const LEFT_OUT: &str = include_str!("state/left_out.txt");
