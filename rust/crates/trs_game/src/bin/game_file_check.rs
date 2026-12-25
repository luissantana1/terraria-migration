//! Plan 75, 15b-3: the native load and save of a character and a world against vanilla's (tools/file-state.sh).
//!   game_file_check [--all] DIR...
//!   game_file_check --make STATE_DIR OUT.wld OUT.plr    the world of a state (tools/state-dump.sh) and a character who has something of everything,
//!                                                       saved natively, for tools/file-state.sh
//!   game_file_check --spoil DIR                         one wrong value at a time in what was loaded: each must be found
//! The state after each load is held against the host's, then the saved files byte by byte. Exit 0: only what is on `OWN` differs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use trs_game::files;
use trs_game::game::Game;
use trs_worldgen::dump::{State, Value};
use trs_worldgen::rt::{Rand, Ref, Str};

/// Values that are not the same on purpose, with the reason.
const OWN: [(&str, &str); 18] = [
    ("Terraria.Main._drawRand.", "a random stream seeded by the clock"),
    ("Terraria.Main._tempSeededRandom.", "a random stream seeded by the clock"),
    ("Terraria.Main.UnpausedUpdateSeed", "a new GUID, made with the window"),
    (".crackStyle", "a number of the stream of HitTile"),
    ("Terraria.GameContent.FlexibleTileWand.*._random.", "a random stream seeded by the clock"),
    ("Terraria.Cloud.rand.", "a random stream seeded by the clock"),
    ("Terraria.Projectile._context.Random.", "a random stream seeded by the clock"),
    ("Terraria.HitTile.rand.", "a random stream seeded by the clock"),
    ("Terraria.HitTile.lastCrack", "the first number of that stream"),
    ("Terraria.Main.TileFrameSeed", "a new GUID"),
    ("Terraria.Main.star[", "the stars: a random stream seeded by a new GUID"),
    ("Terraria.Main.numStars", "the same"),
    ("Terraria.Main.windCounter", "the same"),
    ("Terraria.Main.extremeWindCounter", "the same"),
    ("Terraria.Main.statusText", "the client: the words over the bar while a world loads"),
    ("Terraria.Main.travelShop", "15b-7: the travelling merchant's goods"),
    (".hermesStepSound.", "the client: vanilla works out the pose of a loaded character (PlayerFrame)"),
    ("Terraria.Main.rand.", "the character only: 15b-7, the numbers the goods draw. The world starts with a stream of its own, and it is held to it"),
];

fn main() {
    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(|| {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().is_some_and(|a| a == "--make") {
            return make(&args[1..]);
        }
        SPOIL.store(args.iter().any(|a| a == "--spoil"), std::sync::atomic::Ordering::Relaxed);
        let all = args.iter().any(|a| a == "--all");
        args.iter().filter(|a| !a.starts_with("--")).map(|d| check(Path::new(d), all)).max().expect("usage: game_file_check [--all] DIR...")
    });
    std::process::exit(code.unwrap().join().unwrap_or_else(|e| {
        use trs_worldgen::rt::{Exception, NotPorted};
        println!("the check ended: {}", e.downcast_ref::<Exception>().map(|e| e.0.as_str()).or(e.downcast_ref::<NotPorted>().map(|e| e.0)).unwrap_or("a panic"));
        101
    }));
}

static SPOIL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Every place an item can be in gets one, and every number the file holds its own value.
fn make(args: &[String]) -> i32 {
    let mut s = State::open(Path::new(&args[0])).expect("no state");
    while s.advance().is_ok() {}
    let folder = std::env::temp_dir().join(format!("game_file_check-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let g = Game::load(&s);
    g.main.world_path.set(Str::new(folder.to_str().unwrap()));
    g.main.active_world_file_data.get().path.set(Str::new(folder.join("world.wld").to_str().unwrap()));
    files::save_world(&g, false, false).expect("the world");
    std::fs::copy(folder.join("world.wld"), &args[1]).unwrap();
    // The character starts from a state without a world: his items need the start values.
    let g = Game::start(folder.to_str().unwrap());
    g.initialize(Rand::new(12345));
    let p = trs_game::state::player::new(&g);
    let r = Rand::new(4242);
    let give = |items: &trs_worldgen::rt::Arr<Ref<trs_game::state::item::Object>>| {
        for i in 0..items.len() as usize {
            let item = items.at(i).get();
            trs_game::given::item_set_defaults(&g, &item, 1 + r.next_i32(5000), Ref::default());
            item.stack.set(if item.max_stack.get() > 1 { 1 + r.next_i32(item.max_stack.get()) } else { 1 });
            if item.max_stack.get() == 1 {
                trs_game::given::item_prefix_i32(&g, &item, -1);
            }
            item.favorited.set(r.next_i32(2) == 0);
        }
    };
    p.name.set(Str::new("Ünï \u{1F980} test"));
    for a in [&p.inventory, &p.armor, &p.dye, &p.misc_equips, &p.misc_dyes] {
        give(&a.get());
    }
    for c in [&p.bank, &p.bank2, &p.bank3, &p.bank4] {
        give(&c.get().item.get());
    }
    for i in 0..p.loadouts.get().len() as usize {
        let l = p.loadouts.get().at(i).get();
        give(&l.armor.get());
        give(&l.dye.get());
        (0..l.hide.get().len() as usize).for_each(|k| l.hide.get().at(k).set(r.next_i32(2) == 0));
    }
    for i in 0..44 {
        p.buff_type.get().at(i).set(1 + 3 * i as i32);
        p.buff_time.get().at(i).set(100 + 77 * i as i32);
    }
    for i in 0..5 {
        p.sp_x.get().at(i).set(100 + i as i32);
        p.sp_y.get().at(i).set(200 + i as i32);
        p.sp_i.get().at(i).set(300 + i as i32);
        p.sp_n.get().at(i).set(Str::new(&format!("world {i}")));
    }
    (0..p.hide_visible_accessory.get().len() as usize).for_each(|k| p.hide_visible_accessory.get().at(k).set(k % 3 == 0));
    p.difficulty.set(3);
    p.stat_life_max.set(480);
    p.stat_life.set(333);
    p.stat_mana_max.set(180);
    p.stat_mana.set(77);
    p.extra_accessory.set(true);
    p.unlocked_biome_torches.set(true);
    p.unlocked_super_cart.set(true);
    p.enabled_super_cart.set(true);
    p.angler_quests_finished.set(41);
    p.golfer_score_accumulated.set(1234);
    p.bartender_quest_log.set(17);
    p.current_loadout_index.set(1);
    p.tax_money.set(98765);
    p.number_of_deaths_pve.set(12);
    p.number_of_deaths_pvp.set(3);
    let made = files::create_player(&g, &p).expect("the character");
    made.player_file_data_play_time.set(trs_worldgen::vals::TimeSpan { ticks: 123_456_789_012 });
    files::save_player(&g, &made).expect("the character");
    std::fs::copy(made.path.get().0.as_deref().unwrap(), &args[2]).unwrap();
    println!("made {} and {} ({})", args[1], args[2], made.path.get().0.as_deref().unwrap());
    std::fs::remove_dir_all(folder).unwrap();
    0
}

/// Spoils one thing at a time and looks whether the comparison says so.
fn spoiled(g: &Game, s: &State, world: bool) -> bool {
    let count = || g.differences(s).iter().filter(|d| !d.contains("tiles differ") && !d.contains("Main.star") && !d.contains("travelShop")).count();
    let was = count();
    let mut good = true;
    let mut found = |what: &str, spoil: &dyn Fn(), mend: &dyn Fn()| {
        spoil();
        let n = count();
        mend();
        good &= n == was + 1;
        println!("  {what} spoiled: {}", if n == was + 1 { "found".into() } else { format!("NOT FOUND ({n} for {was})") });
    };
    if !world {
        // The host writes a character in full only while no world is open.
        let me = g.main.active_player_file_data.get().player_file_data_player.get();
        let item = me.bank.get().item.get().at(3).get();
        let v = item.stack.get();
        found("a stack in the piggy bank", &|| item.stack.set(v + 1), &|| item.stack.set(v));
        let v = me.stat_life.get();
        found("the character's life", &|| me.stat_life.set(v + 1), &|| me.stat_life.set(v));
        let last = me.loadouts.get().at(2).get().dye.get().at(9).get();
        let v = last.type_.get();
        found("the last dye of the last loadout", &|| last.type_.set(v + 1), &|| last.type_.set(v));
        return good;
    }
    let t = g.grid.at(s.width / 2, s.height / 2);
    let wall = t.wall.get();
    found("a wall in the middle", &|| t.wall.set(wall ^ 1), &|| t.wall.set(wall));
    let seed = &g.main.active_world_file_data.get().world_file_data_seed;
    let v = seed.get();
    found("the seed", &|| seed.set(v ^ 1), &|| seed.set(v));
    good
}

fn compare(g: &Game, s: &State, what: &str, all: bool) -> bool {
    let world = s.width > 0;
    // The date of a file nothing was read from: the two copies were not made at the same time.
    let unread = world && g.world_gen.load_failed.get();
    let (d, missing) = g.compare(s);
    let own = |d: &str| unread && d.starts_with("Terraria.Main.ActiveWorldFileData.CreationTime.") || !(world && d.starts_with("Terraria.Main.rand.")) && OWN.iter().any(|(o, _)| match o.split_once('*') {
        Some((a, b)) => d.starts_with(a) && d.contains(b),
        None => d.starts_with(o) || o.starts_with('.') && d.contains(o),
    });
    let d: Vec<&String> = d.iter().filter(|d| !own(d)).collect();
    println!("  {what}: {}", if d.is_empty() { "the same state".into() } else { format!("{} DIFFERENCES", d.len()) });
    let mut by: BTreeMap<String, (usize, &String)> = BTreeMap::new();
    for x in &d {
        let key: String = x.split(':').next().unwrap_or("").chars().filter(|c| !c.is_ascii_digit()).collect();
        by.entry(key).or_insert((0, x)).0 += 1;
    }
    by.values().take(if all { usize::MAX } else { 40 }).for_each(|(n, x)| println!("    {n:6} {x:.200}"));
    missing.iter().for_each(|m| println!("    neither native nor on the list: {m}"));
    d.is_empty() && missing.is_empty()
}

fn check(dir: &Path, all: bool) -> i32 {
    println!("{}:", dir.display());
    let save = dir.join("save");
    let _ = std::fs::remove_dir_all(&save);
    for f in ["Worlds/world.wld", "Players/player.plr"] {
        std::fs::create_dir_all(save.join(f).parent().unwrap()).unwrap();
        std::fs::copy(dir.join("before").join(f), save.join(f)).unwrap();
    }
    let at = |f: &str| Str::new(save.join(f).to_str().unwrap());
    let mut s = State::open(dir).expect("no state; write it with tools/file-state.sh");
    let Some(Value::Str(_)) = s.static_field("Terraria.Main.PlayerPath") else { panic!("no player path") };
    let mut g = Game::start(save.to_str().unwrap());
    // The sort lists of the tiles go by the names, as the program starts them.
    let lang = std::path::Path::new(&std::env::var("HOME").unwrap()).join(".local/share/terraria-rs/lang/en-US");
    *g.language.borrow_mut() = Some(trs_lang::data::load_english(&lang).expect("the texts"));
    g.initialize(Rand::new(12345));
    s.advance().expect("state_001.bin");
    s.advance().expect("state_002.bin");
    let p = files::get_player_file(&g, &at("Players/player.plr"));
    g.main.active_player_file_data.set(p.clone());
    g.main.player.get().at(g.main.my_player.get() as usize).set(p.player_file_data_player.get());
    let mut good = compare(&g, &s, "the character loaded", all);
    let spoil = SPOIL.load(std::sync::atomic::Ordering::Relaxed);
    good &= !spoil || spoiled(&g, &s, false);
    s.advance().expect("state_003.bin");
    g.main.rand.set(Ref::new(Rand::new(777)));
    g.main.active_world_file_data.set(trs_game::state::world_file::get_all_metadata(&g, at("Worlds/world.wld"), false));
    let t = std::time::Instant::now();
    files::load_world(&mut g);
    println!("  the world loaded in {} ms{}", t.elapsed().as_millis(), g.load_error.borrow().as_ref().map_or(String::new(), |e| format!(", FAILED: {e}")));
    good &= compare(&g, &s, "the world loaded", all);
    good &= !spoil || spoiled(&g, &s, true);
    let character = files::save_player(&g, &p);
    let t = std::time::Instant::now();
    let saved = character.and_then(|_| files::save_world(&g, false, false));
    println!("  saved in {} ms", t.elapsed().as_millis());
    if let Err(e) = saved {
        // A broken character has no metadata, and vanilla's save stops at that too, before it writes.
        let theirs = std::fs::read_to_string(dir.join("host.log")).unwrap_or_default().contains(&format!("System.{e}"));
        println!("  the save ended with {e}, vanilla's {}", if theirs { "too" } else { "DID NOT" });
        return !(good && theirs) as i32;
    }
    let list = |d: &Path| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = ["Worlds", "Players"].iter().flat_map(|f| std::fs::read_dir(d.join(f)).unwrap()).map(|e| e.unwrap().path().strip_prefix(d).unwrap().to_path_buf()).filter(|p| d.join(p).is_file()).collect();
        v.sort();
        v
    };
    let (mine, theirs) = (list(&save), list(&dir.join("vanilla")));
    if mine != theirs {
        println!("  OTHER FILES: native {mine:?}, vanilla {theirs:?}");
        good = false;
    }
    for f in mine.iter().filter(|f| theirs.contains(f)) {
        let plain = |d: PathBuf| {
            let b = std::fs::read(d.join(f)).unwrap();
            if f.extension().is_some_and(|e| e == "plr") { trs_world::aes::decrypt_cbc(&b, b"h\x003\0y\0_\0g\0U\0y\0Z\0", b"h\x003\0y\0_\0g\0U\0y\0Z\0") } else { b }
        };
        let (a, b) = (plain(save.clone()), plain(dir.join("vanilla")));
        // Runs of differing bytes, those less than 8 apart as one.
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for i in (0..a.len().min(b.len())).filter(|i| a[*i] != b[*i]) {
            match runs.last_mut() {
                Some(r) if i - r.1 < 8 => r.1 = i,
                _ => runs.push((i, i)),
            }
        }
        // Only the clock may differ: at most two times, 8 bytes each.
        let ok = a.len() == b.len() && runs.len() <= 2 && runs.iter().all(|r| r.1 - r.0 < 8);
        println!("  {}: {} bytes, {}", f.display(), a.len(), if runs.is_empty() && ok { "the same".into() } else if ok { format!("the same but for the clock at {runs:?}") } else { format!("OTHER: vanilla {} bytes, {} runs {:?}", b.len(), runs.len(), &runs[..runs.len().min(12)]) });
        good &= ok;
    }
    !good as i32
}
