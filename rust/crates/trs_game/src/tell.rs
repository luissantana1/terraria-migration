//! What the game tells the client every tick, as far as it is no plain copy of the state (state/host_write.rs packs that): the dust, gore and floating
//! texts of the tick, the light the game asks for, and the few things the translated packing leaves to Rust. The layouts are those of
//! trs_client/src/host_link.rs.

use crate::game::Game;
use crate::state::achievement_condition::{KIND_CUSTOM_FLOAT_CONDITION, KIND_CUSTOM_INT_CONDITION};
use crate::state::*;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use trs_worldgen::rt::{Arr, List, Ref, Str};
use trs_worldgen::vals::{Color, Rectangle, Vector2, Vector3};

const DUSTS: usize = 1024;
const GORES: usize = 128;
const TEXTS: usize = 32;
const POPUPS: usize = 64;
/// The slot vanilla gives when there is no room: nobody looks at it.
const SPARE_DUST: i32 = 6000;
const SPARE_GORE: i32 = 600;

/// A gore as `NewGore` was asked for it, and as it left it. What the caller changed afterwards is told besides.
struct Made {
    slot: usize,
    at: Vector2,
    velocity: Vector2,
    kind: i32,
    scale: f32,
    left: (Vector2, Vector2, i32, i32, f32, bool),
}

fn look(o: &gore::Object) -> (Vector2, Vector2, i32, i32, f32, bool) {
    (o.position.get(), o.velocity.get(), o.alpha.get(), o.time_left.get(), o.scale.get(), o.sticky.get())
}

pub struct Tell {
    /// A client listens. Without one nothing is collected.
    pub on: Cell<bool>,
    /// Inside `NPC.FindFrame`: the client frames the NPCs itself and makes that dust and gore.
    muted: Cell<bool>,
    hidden: RefCell<HashSet<i32>>,
    gore: RefCell<Vec<Made>>,
    lights: RefCell<Vec<u8>>,
    popups: RefCell<Vec<Vec<u8>>>,
    dropped: Cell<u16>,
    /// For every NPC whether `FindFrame` ran in this tick, and from what: `localAI` and, for the emotes, both speakers' numbers.
    pub ran: Arr<bool>,
    pub emote: Arr<f32>,
    pub frame: Arr<f32>,
    /// Where the client says it is bright or not: tile and answer.
    pub readings: RefCell<Vec<(i32, i32, bool)>>,
    /// The key of each bonus's text, in the order of `ArmorSetBonuses.All`.
    set_keys: RefCell<Vec<Str>>,
}

impl Default for Tell {
    fn default() -> Self {
        Tell { on: Default::default(), muted: Default::default(), hidden: Default::default(), gore: Default::default(), lights: Default::default(), popups: Default::default(), dropped: Default::default(), ran: Arr::new(256), emote: Arr::new(1024), frame: Arr::new(1024), readings: Default::default(), set_keys: Default::default() }
    }
}

impl Tell {
    /// Before a tick.
    pub fn clear(&self) {
        self.muted.set(false);
        self.hidden.borrow_mut().clear();
        self.gore.borrow_mut().clear();
        self.lights.borrow_mut().clear();
        self.ran.clear_range(0, self.ran.len());
    }
    pub fn popup(&self, make: impl FnOnce(List<u8>)) {
        if !self.on.get() {
            return;
        }
        if self.popups.borrow().len() >= POPUPS {
            return self.dropped.set(self.dropped.get() + 1);
        }
        let b = List::new();
        make(b.clone());
        self.popups.borrow_mut().push(b.to_vec());
    }
    /// The light rows of the tick (`terraria_rs::sim::snapshot`): how many, and the bytes.
    pub fn light_rows(&self) -> Vec<u8> {
        let rows = self.lights.borrow();
        [&(rows.len() as u32 / 20).to_le_bytes()[..], &rows].concat()
    }
    /// The popups since the last call (kind 0x86).
    pub fn popup_frame(&self) -> Vec<u8> {
        let all = self.popups.take();
        let mut b = vec![0x86];
        b.extend((all.len() as u16).to_le_bytes());
        b.extend(self.dropped.take().to_le_bytes());
        all.iter().for_each(|r| b.extend(r));
        b
    }
}

fn many_floats(b: &mut Vec<u8>, all: &[f32]) {
    all.iter().for_each(|v| b.extend(v.to_le_bytes()));
}
fn ints(b: &mut Vec<u8>, all: &[i32]) {
    all.iter().for_each(|v| b.extend(v.to_le_bytes()));
}
fn color(b: &mut Vec<u8>, c: Color) {
    b.extend([c.r(), c.g(), c.b(), c.a()]);
}
pub fn four(_: &Game, b: List<u8>, v: i32) {
    b.append(&v.to_le_bytes());
}
pub fn nothing(_: &Game, b: List<u8>, count: i32) {
    b.append(&vec![0; count.max(0) as usize]);
}
pub fn floats(_: &Game, b: List<u8>, all: Arr<f32>) {
    let mut out = [0; 16];
    for (k, to) in out.chunks_exact_mut(4).enumerate() {
        to.copy_from_slice(&all.at(k).get().to_le_bytes());
    }
    b.append(&out);
}
pub fn letters(_: &Game, b: List<u8>, all: Arr<u16>) {
    let mut out = [0; 64];
    for (k, to) in out.chunks_exact_mut(2).enumerate() {
        to.copy_from_slice(&all.at(k).get().to_le_bytes());
    }
    b.append(&out);
}
/// UTF-16 units behind their number.
pub fn units(b: &mut Vec<u8>, text: &str, most: usize) {
    let all: Vec<u16> = text.encode_utf16().take(most).collect();
    b.extend((all.len() as u16).to_le_bytes());
    all.iter().for_each(|c| b.extend(c.to_le_bytes()));
}

// ---- called from effects.rs

/// A dust was made.
pub fn dust(g: &Game, slot: i32) {
    if !g.tell.on.get() {
        return;
    }
    if g.tell.muted.get() {
        g.tell.hidden.borrow_mut().insert(slot);
    } else {
        g.tell.hidden.borrow_mut().remove(&slot);
    }
}

/// A gore was made.
pub fn gore(g: &Game, slot: i32, at: Vector2, velocity: Vector2, kind: i32, scale: f32) {
    if !g.tell.on.get() || g.tell.muted.get() || slot < 0 || slot >= SPARE_GORE || g.tell.gore.borrow().len() >= GORES {
        return;
    }
    let left = look(&g.main.gore.get().at(slot as usize).get());
    g.tell.gore.borrow_mut().push(Made { slot: slot as usize, at, velocity, kind, scale, left });
}

/// What was hit, broken and splashed in the tick (kind 0x93). `texts` are the calls of `CombatText.NewText`.
pub fn hit_frame(g: &Game, texts: &[(Rectangle, Color, Str, bool, bool)]) -> Vec<u8> {
    let (all, hidden) = (g.main.dust.get(), g.tell.hidden.borrow());
    let dust: Vec<_> = (0..all.len().min(SPARE_DUST)).filter(|i| !hidden.contains(i)).map(|i| all.at(i as usize).get()).filter(|d| !d.is_null() && d.active.get()).collect();
    let p = g.main.player.get().at(g.main.my_player.get() as usize).get();
    let eye = player::entity_get_center(g, &p);
    // The client's screen is not known here, so all of it goes, what is near the player first.
    let (near, far): (Vec<_>, Vec<_>) = dust.into_iter().partition(|d| {
        let at = d.position.get();
        (at.x - eye.x).abs() <= 1360.0 && (at.y - eye.y).abs() <= 1000.0
    });
    let dust: Vec<_> = near.into_iter().chain(far).take(DUSTS).collect();
    let gores = g.tell.gore.borrow();
    let texts = &texts[..texts.len().min(TEXTS)];
    let mut b = vec![0x93, 0];
    [dust.len(), gores.len(), texts.len()].map(|n| b.extend((n as u16).to_le_bytes()));
    for d in &dust {
        let (at, v, f) = (d.position.get(), d.velocity.get(), d.frame.get());
        many_floats(&mut b, &[at.x, at.y, v.x, v.y, d.fade_in.get(), d.scale.get(), d.rotation.get()]);
        let flags = [&d.no_gravity, &d.no_light, &d.no_light_emittance, &d.full_bright, &d.first_frame];
        b.push(flags.iter().enumerate().map(|(i, f)| (f.get() as u8) << i).sum());
        ints(&mut b, &[d.type_.get()]);
        color(&mut b, d.color.get());
        ints(&mut b, &[d.alpha.get(), f.x, f.y, f.width, f.height]);
    }
    for m in gores.iter() {
        let now = look(&g.main.gore.get().at(m.slot).get());
        let was = m.left;
        let changed = [now.1 != was.1, now.0 != was.0, now.2 != was.2, now.3 != was.3, now.4 != was.4, now.5 != was.5, now.5];
        many_floats(&mut b, &[m.at.x, m.at.y, m.velocity.x, m.velocity.y]);
        ints(&mut b, &[m.kind]);
        many_floats(&mut b, &[m.scale]);
        let changed = if changed[5] { changed } else { [changed[0], changed[1], changed[2], changed[3], changed[4], false, false] };
        b.push(changed.iter().enumerate().map(|(i, f)| (*f as u8) << i).sum());
        many_floats(&mut b, &[now.1.x, now.1.y, now.0.x - was.0.x, now.0.y - was.0.y]);
        ints(&mut b, &[now.2, now.3]);
        many_floats(&mut b, &[now.4]);
    }
    for (place, c, text, dramatic, dot) in texts {
        ints(&mut b, &[place.x, place.y, place.width, place.height]);
        color(&mut b, *c);
        b.extend([*dramatic as u8, *dot as u8]);
        units(&mut b, text.0.as_deref().unwrap_or(""), 64);
    }
    b
}

/// A popup with words of its own (record type 1).
pub fn popup_text(g: &Game, what: &advanced_popup_request::Struct, at: Vector2) {
    g.tell.popup(|out| {
        let mut b = vec![1];
        many_floats(&mut b, &[at.x, at.y]);
        units(&mut b, what.text.0.as_deref().unwrap_or(""), 256);
        many_floats(&mut b, &[what.velocity.x, what.velocity.y]);
        color(&mut b, what.color);
        ints(&mut b, &[what.duration_in_frames]);
        out.add_range(List::from_vec(b));
    });
}

// ---- called from the translated code (the rules `mark` and the functions of HostWrite.cs)

/// `Lighting.AddLight`: the client lights the world.
pub fn light(g: &Game, x: i32, y: i32, c: Vector3) {
    if !g.tell.on.get() {
        return;
    }
    let mut b = g.tell.lights.borrow_mut();
    ints(&mut b, &[x, y]);
    many_floats(&mut b, &[c.x, c.y, c.z]);
}

/// Until it is dropped nothing `NPC.FindFrame` makes is told.
pub struct Muted<'a>(Option<&'a Tell>);
impl Drop for Muted<'_> {
    fn drop(&mut self) {
        self.0.inspect(|t| t.muted.set(false));
    }
}
/// `NPC.FindFrame` begins.
pub fn frame<'a>(g: &'a Game, n: &Ref<npc::Object>) -> Muted<'a> {
    let (t, who) = (&g.tell, n.who_am_i.get());
    let real = (0..200).contains(&who) && g.main.npc.get().at(who as usize).get().same(n);
    if !t.on.get() || t.muted.get() || !real {
        return Muted(None);
    }
    let (at, own) = (who as usize, n.local_ai.get());
    t.ran.at(at).set(true);
    (0..4).for_each(|k| t.frame.at(at * 4 + k).set(own.at(k).get()));
    let (ai, mut e) = (n.ai.get(), [0.0; 4]);
    if [16.0, 17.0].contains(&ai.at(0).get()) {
        let other = ai.at(2).get() as i32;
        [e[0], e[1]] = [own.at(2).get(), own.at(3).get()];
        if (0..200).contains(&other) {
            let o = g.main.npc.get().at(other as usize).get().local_ai.get();
            [e[2], e[3]] = [o.at(2).get(), o.at(3).get()];
        }
    }
    (0..4).for_each(|k| t.emote.at(at * 4 + k).set(e[k]));
    t.muted.set(true);
    Muted(Some(t))
}

/// `ArmorSetBonus.Builder.Add` makes one bonus for each of its sets: all have this text.
pub fn texts_of_sets(g: &Game, b: &Ref<armor_set_bonus_builder::Object>) {
    let n = b.sets.get().count() as usize;
    g.tell.set_keys.borrow_mut().extend(std::iter::repeat_n(b.text_key.get(), n));
}
/// `ArmorSetBonus.Description`.
pub fn set_description(g: &Game, a: Ref<armor_set_bonus::Object>) -> Str {
    let at = g.armor_set_bonuses.all.get().to_vec().iter().position(|b| b.same(&a));
    let key = at.and_then(|i| g.tell.set_keys.borrow().get(i).cloned());
    key.map_or(Str::new(""), |k| crate::given::text(g, &k, &[]))
}

/// `Item.AffixName()`.
pub fn affix_name(g: &Game, item: Ref<item::Object>) -> Str {
    let language = g.language.borrow();
    let own = item.name_override.get();
    match language.as_ref() {
        Some(l) => Str::new(&l.lang.affix_name(&l.manager, item.type_.get(), item.prefix.get() as i32, own.0.as_deref()).unwrap_or_default()),
        None => crate::given::item_name(g, item.type_.get()),
    }
}

/// `Main.UnpausedUpdateSeed = Utils.RandomNextSeed(Main.UnpausedUpdateSeed)`.
pub fn next_seed(g: &Game) {
    let v = &g.main.unpaused_update_seed;
    v.set(v.get().wrapping_mul(25214903917).wrapping_add(11) & 0xFFFF_FFFF_FFFF);
}

// ---- achievements

fn achievements(g: &Game) -> Vec<Ref<achievement::Object>> {
    g.achievements.get().achievements.get().to_vec().into_iter().map(|(_, a)| a).collect()
}
pub fn achievement_count(g: &Game) -> i32 {
    achievements(g).len() as i32
}

/// The achievements with a bar (`Achievement.UseTrackerFromCondition`, `UseConditionsCompletedTracker` in `AchievementInitializer.Load`).
const TRACKED: [(&str, Option<&str>); 10] = [
    ("BUCKETS_OF_BOLTS", None),
    ("GELATIN_WORLD_TOUR", None),
    ("BULLDOZER", Some("Pick")),
    ("FREQUENT_FLYER", Some("Pay")),
    ("MARATHON_MEDALIST", Some("Move")),
    ("GOOD_LITTLE_SLAVE", Some("Finish")),
    ("TROUT_MONKEY", Some("Finish")),
    ("FAST_AND_FISHIOUS", Some("Finish")),
    ("SUPREME_HELPER_MINION", Some("Finish")),
    ("SLAYER_OF_WORLDS", None),
];
fn tracked(a: &Ref<achievement::Object>) -> Option<Option<&'static str>> {
    let name = a.name.get();
    TRACKED.iter().find(|t| name.0.as_deref() == Some(t.0)).map(|t| t.1)
}

/// Which are done, a bit each; with `names` the list itself.
pub fn achievement_rows(g: &Game, out: List<u8>, names: bool) {
    let all: Vec<_> = achievements(g).into_iter().take(1024).collect();
    let done = |a: &Ref<achievement::Object>| a.completed_count.get() == a.conditions.get().count();
    let mut b: Vec<u8> = all.chunks(8).map(|c| c.iter().enumerate().map(|(k, a)| (done(a) as u8) << k).sum()).collect();
    for a in all.iter().filter(|_| names) {
        let name = a.name.get();
        let name = name.0.as_deref().unwrap_or("").as_bytes();
        let name = &name[..name.len().min(64)];
        b.push(name.len() as u8);
        b.extend(name);
        b.push(a.category.get() as u8);
        b.extend((achievement_manager::get_icon_index(g, &g.achievements.get(), a.name.get()).clamp(0, 0xFFFF) as u16).to_le_bytes());
        b.push(tracked(a).is_some() as u8);
    }
    out.add_range(List::from_vec(b));
}

/// The bars: which achievement, 0 for whole numbers, how far, of how many.
fn bars(g: &Game) -> Vec<(usize, u16, u32, u32)> {
    let mut all = Vec::new();
    for (i, a) in achievements(g).iter().enumerate() {
        let Some(from) = tracked(a) else { continue };
        let conditions = a.conditions.get();
        let (kind, value, max) = match from.map(|c| conditions.get(&Str::new(c))) {
            None => (0u16, a.completed_count.get() as u32, conditions.count() as u32),
            Some(c) if c.kind.get() == KIND_CUSTOM_INT_CONDITION => (0, c.custom_int_condition_value.get() as u32, c.custom_int_condition_max_value.get() as u32),
            Some(c) if c.kind.get() == KIND_CUSTOM_FLOAT_CONDITION => (1, c.custom_float_condition_value.get().to_bits(), c.custom_float_condition_max_value.get().to_bits()),
            // "Finish" of an achievement that has no number: nothing to show.
            Some(_) => continue,
        };
        all.push((i, kind, value, max));
    }
    all
}
pub fn achievement_trackers(g: &Game, out: List<u8>) {
    let all = bars(g);
    let mut b = (all.len() as u16).to_le_bytes().to_vec();
    for (i, kind, value, max) in all {
        b.extend((i as u16).to_le_bytes());
        b.extend(kind.to_le_bytes());
        b.extend(value.to_le_bytes());
        b.extend(max.to_le_bytes());
    }
    out.add_range(List::from_vec(b));
}

/// An achievement as the title's page shows it, before a world runs.
pub struct StoredAchievement {
    pub name: String,
    pub category: i8,
    pub icon: u16,
    pub done: bool,
    /// How far, of how many; `true`: as floats' bits.
    pub bar: Option<(bool, u32, u32)>,
}

/// The achievements with what `achievements.dat` of the save folder says (`AchievementInitializer.Load`).
pub fn stored_achievements(save_folder: &str) -> Vec<StoredAchievement> {
    let g = Game::start(save_folder);
    g.initialize(crate::given::clock_random());
    // A game that has just started is a server.
    g.main.net_mode.set(0);
    g.main.ded_serv.set(false);
    crate::achievements::load(&g);
    crate::achievements::load_file(&g);
    let bars = bars(&g);
    let row = |(i, a): (usize, Ref<achievement::Object>)| StoredAchievement {
        name: a.name.get().0.as_deref().unwrap_or("").to_string(),
        category: a.category.get() as i8,
        icon: achievement_manager::get_icon_index(&g, &g.achievements.get(), a.name.get()).clamp(0, 0xFFFF) as u16,
        done: a.completed_count.get() == a.conditions.get().count(),
        bar: bars.iter().find(|b| b.0 == i).map(|b| (b.1 != 0, b.2, b.3)),
    };
    achievements(&g).into_iter().enumerate().map(row).collect()
}

/// The shots `Projectile.Colliding` asks more of than whether the two rectangles meet: every `type ==` in it.
const SPECIAL: [bool; 1200] = {
    let all = [
        76, 77, 78, 85, 121, 122, 123, 124, 125, 126, 294, 301, 452, 454, 455, 461, 464, 466, 537, 554, 580, 597, 598, 607,
        611, 614, 623, 632, 636, 642, 661, 684, 686, 687, 697, 698, 699, 707, 711, 756, 758, 802, 842, 871, 872, 877, 878, 879,
        919, 923, 927, 932, 933, 938, 939, 940, 941, 942, 943, 944, 945, 961, 963, 965, 973, 974, 985, 1041, 1093, 1100, 1106, 1112,
        1115, 1116, 1117, 1118, 1124, 1125, 1127,
    ];
    let (mut b, mut i) = ([false; 1200], 0);
    while i < all.len() {
        b[all[i]] = true;
        i += 1;
    }
    b
};

/// The first NPC from `from` on that a shot may touch, or how many there are: `Damage_PVE` goes from one to the next (a rule in NetSource.cs), since most
/// pairs are far apart. Only what surely ends at `Colliding` without having changed anything is left out; that is asked again after each that was not.
pub fn next_in_reach(g: &Game, shot: Ref<projectile::Object>, from: i32, hit: Rectangle) -> i32 {
    let (kind, way) = (shot.type_.get() as usize, shot.ai_style.get());
    let all = SPECIAL.get(kind) != Some(&false) || matches!(way, 15 | 19 | 137 | 190 | 203) || g.projectile_id_sets.is_a_whip.get().at(kind).get();
    let most = g.main.max_np_cs.get();
    // SAFETY: nothing here writes, so neither the list nor its places change while they are looked at.
    let npcs = unsafe { g.main.npc.r() };
    (from..most)
        .find(|i| {
            let n = unsafe { npcs.at(*i as usize).r() };
            // One NPC (414) is hit 8 further out.
            n.active.get() && (all || meets(npc::get_rect(g, n), hit, 8) || n.net_offset.get() != Vector2::zero())
        })
        .unwrap_or(from.max(most))
}
fn meets(r: Rectangle, hit: Rectangle, out: i32) -> bool {
    r.x - out < hit.x + hit.width && hit.x < r.x + r.width + out && r.y - out < hit.y + hit.height && hit.y < r.y + r.height + out
}
