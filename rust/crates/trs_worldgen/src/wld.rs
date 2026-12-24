//! Writes the finished world as vanilla's world file (`WorldFile.SaveNewWorld`, release 326). What the generator does not have is at the value a
//! cleared world has. Checked byte by byte against vanilla's own files (tools/worldgen-seeds.sh).

use crate::generated::{statics::Gen, tile};
use crate::given::{self, townsperson};
use crate::rt::{Arr, Str, Var};
use crate::tile::{Tile, TileRef};

/// `Main.curRelease`.
pub const RELEASE: i32 = 326;
/// `WorldFileData.WorldGeneratorVersion` of a new world.
const GENERATOR: u64 = 1400159338497;

/// What the world file says about itself.
#[derive(Clone, Debug, Default)]
pub struct Header {
    pub name: String,
    /// The seed as the player typed it, secret seeds included.
    pub seed_text: String,
    /// `Guid.ToByteArray()`.
    pub id: [u8; 16],
    /// `DateTime.ToBinary()`: the local time it was made, and the UTC time it was saved.
    pub created: i64,
    pub saved: i64,
    /// `WorldManifest.Serialize()`.
    pub manifest: String,
}

struct Out(Vec<u8>);

macro_rules! number {
    ($($t:ident)*) => { $(fn $t(&mut self, v: $t) { self.0.extend(v.to_le_bytes()); })* };
}

impl Out {
    number!(u8 i16 u16 i32 u32 i64 u64 f32 f64);
    fn bool(&mut self, v: bool) {
        self.0.push(v as u8);
    }
    fn string(&mut self, s: &str) {
        let mut n = s.len();
        while n > 127 {
            self.0.push(n as u8 | 128);
            n >>= 7;
        }
        self.0.push(n as u8);
        self.0.extend(s.as_bytes());
    }
    fn array(&mut self, a: &Var<Arr<i32>>, n: usize) {
        (0..n).for_each(|i| self.i32(a.get().at(i).get()));
    }
    fn off(&mut self, n: usize) {
        self.0.resize(self.0.len() + n, 0);
    }
    fn here(&self) -> i32 {
        self.0.len() as i32
    }
}

/// The world's file. `text` turns a name's or sign's `<category>:<number>` or `<category>.<key>` into words of the player's language.
pub fn write(g: &Gen, h: &Header, text: &dyn Fn(&str) -> String) -> Vec<u8> {
    let mut o = Out(Vec::with_capacity(4 << 20));
    let important = g.main.tile_frame_important.get();
    o.i32(RELEASE);
    // `FileMetadata`: "relogic" and the kind of file, the first revision, no favourite.
    o.u64(0x6369676F6C6572 | 2 << 56);
    o.u32(1);
    o.u64(0);
    o.i16(11);
    let pointers = o.0.len();
    o.off(44);
    o.u16(important.len() as u16);
    for bits in (0..important.len() as usize).collect::<Vec<_>>().chunks(8) {
        o.u8(bits.iter().enumerate().map(|(b, &i)| (important.at(i).get() as u8) << b).sum());
    }
    let mut ends = vec![o.here()];
    let sections: [&dyn Fn(&mut Out); 10] = [
        &|o| header(o, g, h),
        &|o| tiles(o, g),
        &|o| chests(o, g),
        &|o| signs(o, g, text),
        &|o| people(o, g, text),
        // Tile entities: the generator makes none.
        &|o| o.i32(0),
        &|o| {
            let plates = g.pressure_plate_helper.pressure_plates_pressed.get().to_vec();
            o.i32(plates.len() as i32);
            plates.iter().for_each(|(p, _)| {
                o.i32(p.x);
                o.i32(p.y);
            });
        },
        // Rooms of the townsfolk; the bestiary's kills, sights and chats.
        &|o| o.i32(0),
        &|o| o.off(12),
        &|o| creative_powers(o),
    ];
    for s in sections {
        s(&mut o);
        ends.push(o.here());
    }
    o.bool(true);
    o.string(&h.name);
    o.i32(g.world_id.get());
    for (i, e) in ends.iter().enumerate() {
        o.0[pointers + 4 * i..][..4].copy_from_slice(&e.to_le_bytes());
    }
    o.0
}

fn header(o: &mut Out, g: &Gen, h: &Header) {
    let (m, w, n) = (&g.main, &g.world_gen, &g.npc);
    let (width, height) = (m.max_tiles_x.get(), m.max_tiles_y.get());
    o.string(&h.name);
    o.string(&h.seed_text);
    o.u64(GENERATOR);
    o.0.extend(h.id);
    o.i32(g.world_id.get());
    [0, width * 16, 0, height * 16, height, width, g.game_mode.get()].iter().for_each(|&v| o.i32(v));
    for v in [&m.drunk_world, &m.get_good_world, &m.tenth_anniversary_world, &m.dont_starve_world, &m.not_the_bees_world, &m.remix_world, &m.no_traps_world, &m.zenith_world, &m.skyblock_world] {
        o.bool(v.get());
    }
    o.i64(h.created);
    o.i64(h.saved);
    o.u8(m.moon_type.get() as u8);
    o.array(&m.tree_x, 3);
    o.array(&m.tree_style, 4);
    o.array(&m.cave_back_x, 3);
    o.array(&m.cave_back_style, 4);
    // `Main.spawnTileX`, ...
    for v in [&m.ice_back_style, &m.jungle_back_style, &m.hell_back_style, &m.spawn_tile_x, &m.spawn_tile_y] {
        o.i32(v.get());
    }
    o.f64(m.world_surface.get());
    o.f64(m.rock_layer.get());
    // `ResetTempsToDayTime`: a new world starts in the morning, or at night under a blood moon.
    let graveyard = g.world_gen_secret_seed.graveyard_bloodmoon_start.get().enabled.get();
    o.f64(if graveyard { 1.0 } else { 13500.0 });
    o.bool(!graveyard);
    o.i32(0);
    o.bool(graveyard);
    o.bool(false);
    o.i32(m.dungeon_x.get());
    o.i32(m.dungeon_y.get());
    o.bool(w.crimson.get());
    for v in [&n.downed_boss1, &n.downed_boss2, &n.downed_boss3, &n.downed_queen_bee] {
        o.bool(v.get());
    }
    // The mechanical bosses, one by one and any.
    o.off(4);
    for v in [&n.downed_plant_boss, &n.downed_golem_boss, &n.downed_slime_king] {
        o.bool(v.get());
    }
    // The goblin and the wizard; the mechanic.
    o.off(2);
    o.bool(n.saved_mech.get());
    // Goblins, clown, frost legion, pirates; orb smashed, meteor due, orbs (a byte), altars.
    o.off(4 + 2 + 1 + 4);
    o.bool(m.hard_mode.get());
    o.bool(m.after_party_of_doom.get());
    // The invasion: delay, size, kind, place.
    o.off(4 + 4 + 4 + 8);
    o.f64(m.slime_rain_time.get());
    o.u8(0);
    o.bool(m.raining.get());
    o.i32(m.rain_time.get());
    o.f32(m.max_raining.get());
    // Ores of hard mode, not chosen yet.
    (0..3).for_each(|_| o.i32(-1));
    for v in [&w.tree_bg1, &w.corrupt_bg, &w.jungle_bg, &w.snow_bg, &w.hallow_bg, &w.crimson_bg, &w.desert_bg, &w.ocean_bg] {
        o.u8(v.get() as u8);
    }
    o.i32(m.cloud_bg_active.get() as i32);
    o.i16(m.num_clouds.get() as i16);
    o.f32(m.wind_speed_target.get());
    let finished = m.angler_who_finished_today.get().to_vec();
    o.i32(finished.len() as i32);
    finished.iter().for_each(|s| o.string(s.0.as_deref().unwrap_or("")));
    o.bool(false);
    o.i32(m.angler_quest.get());
    o.bool(n.saved_stylist.get());
    o.bool(n.saved_tax_collector.get());
    o.bool(false);
    o.i32(0);
    // `CultistRitual.delay`.
    o.i32(86400);
    o.i16(BANNERS);
    o.off(4 * BANNERS as usize);
    o.i16(BANNERS);
    o.off(2 * BANNERS as usize);
    // The day passes faster; Duke Fishron to the pillars that stand and the Moon Lord's coming.
    o.off(1 + 9 + 4 + 5);
    // A party: started by hand, by itself, days until the next, who celebrates.
    o.bool(false);
    o.bool(m.tenth_anniversary_world.get() && !m.skyblock_world.get());
    o.i32(0);
    o.i32(0);
    // The sandstorm; the bartender; the Old One's Army.
    o.off(1 + 4 + 4 + 4 + 1 + 3);
    for v in [&w.mushroom_bg, &w.underworld_bg, &w.tree_bg2, &w.tree_bg3, &w.tree_bg4] {
        o.u8(v.get() as u8);
    }
    // The combat book; lantern night.
    o.off(1 + 4 + 3);
    let tops = w.tree_tops.get().variations.get();
    o.i32(tops.len());
    (0..tops.len() as usize).for_each(|i| o.i32(tops.at(i).get()));
    o.bool(m.force_halloween_for_today.get());
    o.bool(m.force_x_mas_for_today.get());
    let ores = &g.world_gen_saved_ore_tiers;
    [&ores.copper, &ores.iron, &ores.silver, &ores.gold].iter().for_each(|v| o.i32(v.get()));
    // Cat, dog.
    o.off(2);
    o.bool(n.bought_bunny.get());
    // Empress of Light, Queen Slime, Deerclops; the blue slime.
    o.off(4);
    for v in [&n.unlocked_merchant_spawn, &n.unlocked_demolitionist_spawn, &n.unlocked_party_girl_spawn] {
        o.bool(v.get());
    }
    // Dye trader, truffle, arms dealer, nurse.
    o.off(4);
    o.bool(n.unlocked_princess_spawn.get());
    // The second combat book, the peddler's satchel, the green and the old slime.
    o.off(4);
    o.bool(n.unlocked_slime_purple_spawn.get());
    o.bool(n.unlocked_slime_rainbow_spawn.get());
    // The red, yellow and copper slime; the night passes faster; the moondial.
    o.off(3 + 1 + 1);
    for v in [&m.force_halloween_forever, &m.force_x_mas_forever, &m.vampire_seed, &m.infected_seed] {
        o.bool(v.get());
    }
    // A meteor shower, a rain of coins.
    o.off(4 + 4);
    o.bool(m.team_based_spawns_seed.get());
    let spawns = g.extra_spawn_point_manager.extra_spawn_points.get();
    o.u8(spawns.len() as u8);
    for i in 0..spawns.len() as usize {
        o.i16(spawns.at(i).get().x as i16);
        o.i16(spawns.at(i).get().y as i16);
    }
    for v in [&m.dual_dungeons_seed, &m.more_lightning_seed, &m.no_lightning_seed] {
        o.bool(v.get());
    }
    o.string(&h.manifest);
}

/// `BannerSystem.MaxBannerTypes`.
const BANNERS: i16 = 293;

fn tiles(o: &mut Out, g: &Gen) {
    let important = g.main.tile_frame_important.get();
    let height = g.main.max_tiles_y.get() as usize;
    for x in 0..g.main.max_tiles_x.get() {
        let column = g.grid.column(x);
        let mut y = 0;
        while y < height {
            let t = &column[y];
            let kind = t.type_.get();
            let batched = !matches!(kind, 520 | 423 | 723 | 724);
            let same = column[y + 1..height].iter().take_while(|n| batched && the_same(g, t, n)).count();
            one_tile(o, g, t, important.at(kind as usize).get(), same);
            y += 1 + same;
        }
    }
}

/// `Tile.isTheSameAs`.
fn the_same(g: &Gen, t: &Tile, n: &Tile) -> bool {
    let (a, b) = (t.data(), n.data());
    let r = TileRef::new;
    a.header == b.header
        && (!tile::active(g, r(t)) || a.type_ == b.type_ && (!g.main.tile_frame_important.get().at(a.type_ as usize).get() || (a.frame_x, a.frame_y) == (b.frame_x, b.frame_y)))
        && (a.wall, a.liquid) == (b.wall, b.liquid)
        && if b.liquid == 0 { tile::wall_color(g, r(t)) == tile::wall_color(g, r(n)) && tile::wire4(g, r(t)) == tile::wire4(g, r(n)) } else { a.b1 == b.b1 }
        && looks(g, r(t)) == looks(g, r(n))
}

/// Echo coating of block and wall, illuminant coating of block and wall, as the file's fourth head byte.
fn looks(g: &Gen, t: TileRef) -> u8 {
    (tile::invisible_block(g, t) as u8) << 1 | (tile::invisible_wall(g, t) as u8) << 2 | (tile::fullbright_block(g, t) as u8) << 3 | (tile::fullbright_wall(g, t) as u8) << 4
}

fn one_tile(o: &mut Out, g: &Gen, tile: &Tile, important: bool, same: usize) {
    let (d, t) = (tile.data(), TileRef::new(tile));
    let mut body = Vec::with_capacity(16);
    let (mut h1, mut h2, mut h3, mut h4) = (0u8, 0u8, 0u8, looks(g, t));
    if tile::active(g, t) {
        h1 |= 2;
        body.push(d.type_ as u8);
        if d.type_ > 255 {
            body.push((d.type_ >> 8) as u8);
            h1 |= 0x20;
        }
        if important {
            body.extend(d.frame_x.to_le_bytes());
            body.extend(d.frame_y.to_le_bytes());
        }
        if tile::color(g, t) != 0 {
            h3 |= 8;
            body.push(tile::color(g, t));
        }
    }
    if d.wall != 0 {
        h1 |= 4;
        body.push(d.wall as u8);
        if tile::wall_color(g, t) != 0 {
            h3 |= 0x10;
            body.push(tile::wall_color(g, t));
        }
    }
    if d.liquid != 0 {
        if tile::shimmer(g, t) {
            h3 |= 0x80;
            h1 |= 8;
        } else if tile::lava(g, t) {
            h1 |= 0x10;
        } else {
            h1 |= if tile::honey(g, t) { 0x18 } else { 8 };
        }
        body.push(d.liquid);
    }
    h2 |= (tile::wire(g, t) as u8) << 1 | (tile::wire2(g, t) as u8) << 2 | (tile::wire3(g, t) as u8) << 3;
    h2 |= if tile::half_brick(g, t) { 16 } else if tile::slope(g, t) != 0 { (tile::slope(g, t) + 1) << 4 } else { 0 };
    h3 |= (tile::actuator(g, t) as u8) << 1 | (tile::in_active(g, t) as u8) << 2 | (tile::wire4(g, t) as u8) << 5;
    if d.wall > 255 {
        body.push((d.wall >> 8) as u8);
        h3 |= 0x40;
    }
    h3 |= (h4 != 0) as u8;
    h2 |= (h3 != 0) as u8;
    h1 |= (h2 != 0) as u8;
    if same > 0 {
        body.push(same as u8);
        h1 |= if same > 255 { 0x80 } else { 0x40 };
        if same > 255 {
            body.push((same >> 8) as u8);
        }
    }
    o.u8(h1);
    for h in [&mut h2, &mut h3, &mut h4] {
        if *h != 0 {
            o.u8(*h);
        }
    }
    o.0.extend(body);
}

fn chests(o: &mut Out, g: &Gen) {
    let (width, height) = (g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
    let all = g.main.chest.get();
    // A chest without its tiles (`Main.tileContainer`) is dropped.
    let whole = |x: i32, y: i32| {
        (x..=x + 1).all(|x| {
            (y..=y + 1).all(|y| x >= 0 && y >= 0 && x < width && y < height && tile::active(g, g.grid.at(x, y)) && matches!(g.grid.at(x, y).type_.get(), 21 | 467 | 88 | 470 | 475))
        })
    };
    let there: Vec<_> = (0..all.len() as usize).map(|i| all.at(i).get()).filter(|c| !c.is_null() && whole(c.x.get(), c.y.get())).collect();
    o.i16(there.len() as i16);
    for c in there {
        o.i32(c.x.get());
        o.i32(c.y.get());
        o.string(c.name.get().0.as_deref().unwrap_or(""));
        o.i32(c.max_items.get());
        for i in 0..c.max_items.get() as usize {
            let item = c.item.get().at(i).get();
            // `ItemsThatShouldNotBeInInventory`: hearts, stars and the like.
            if item.is_null() || matches!(item.type_.get(), 58 | 184 | 1734 | 1735 | 1867 | 1868 | 3453..=3455 | 4143 | 5013 | 6135 | 6136) {
                o.i16(0);
                continue;
            }
            let stack = if item.stack.get() < 0 { 1 } else { item.stack.get() };
            o.i16(stack as i16);
            if stack > 0 {
                o.i32(item.type_.get());
                o.u8(item.prefix.get());
            }
        }
    }
}

fn words(s: &Str, text: &dyn Fn(&str) -> String) -> String {
    match s.0.as_deref() {
        Some(s) if s.split_once([':', '.']).is_some_and(|(c, _)| given::is_category(c)) => text(s),
        Some(s) => s.to_string(),
        None => String::new(),
    }
}

fn signs(o: &mut Out, g: &Gen, text: &dyn Fn(&str) -> String) {
    let all = g.main.sign.get();
    let there: Vec<_> = (0..all.len() as usize).map(|i| all.at(i).get()).filter(|s| !s.is_null() && !s.text.get().is_null()).collect();
    o.i16(there.len() as i16);
    for s in there {
        o.string(&words(&s.text.get(), text));
        o.i32(s.x.get());
        o.i32(s.y.get());
    }
}

fn people(o: &mut Out, g: &Gen, text: &dyn Fn(&str) -> String) {
    // Nobody has been through shimmer yet.
    o.i32(0);
    for i in 0..g.townsfolk.count() {
        let (who, place) = (townsperson(g, i), g.npc_boxes.get().at(i as usize).get());
        if place.width == 0 || given::is_critter(who.kind.get()) {
            continue;
        }
        o.bool(true);
        o.i32(who.kind.get());
        o.string(&words(&who.given_name.get(), text));
        o.f32(place.x as f32);
        o.f32(place.y as f32);
        o.bool(who.homeless.get());
        o.i32(who.home_tile_x.get());
        o.i32(who.home_tile_y.get());
        // `townNPC`, with the variation.
        o.u8(1);
        o.i32(who.town_npc_variation_index.get());
        o.bool(false);
    }
    o.bool(false);
    // Those who are saved without being townsfolk (the pillars and others): none.
    o.bool(false);
}

/// The Journey powers kept per world, by number, at their values for a new world: time, wind, rain and the spread of infection not frozen, the difficulty
/// slider at 0, and the time's speed at 0.
fn creative_powers(o: &mut Out) {
    for (power, bytes) in [(0, 1), (8, 4), (9, 1), (10, 1), (12, 4), (13, 1)] {
        o.bool(true);
        o.u16(power);
        o.off(bytes);
    }
    o.bool(false);
}

/// `WorldFileData.WorldId` of a written file: its last four bytes.
pub fn world_id(file: &[u8]) -> i32 {
    file.last_chunk::<4>().map_or(0, |b| i32::from_le_bytes(*b))
}
