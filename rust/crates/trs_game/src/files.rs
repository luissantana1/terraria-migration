//! Plan 75, 15b-3: the files of worlds and characters. What is in them is translated (`state/world_file.rs`, `state/player.rs`); here is what
//! vanilla does around that: the paths, the backups, the encryption, the order of a load and of a save. There is no Steam cloud (every `cloud`
//! of vanilla is false), and every write goes through `trs_saveguard`.

use crate::game::Game;
use crate::state::{cloud, favorites_file, file_data, file_metadata, liquid, main, npc, player, world_file, world_gen, world_gen_skyblock};
use std::path::{Path, PathBuf};
use trs_worldgen::io::Stream;
use trs_input::preferences::{read_json, write_json, Value};
use trs_input::triggers::OrderedMap;
use trs_worldgen::rt::{throw, Exception, Map, NotPorted, Rand, Ref, Str};
use trs_worldgen::vals::{DateTime, TimeSpan};

/// The version of the files this game writes.
pub const VERSION: i32 = 326;
/// `Player.ENCRYPTION_KEY`: "h3y_gUyZ" in UTF-16, the key and the start vector.
const KEY: [u8; 16] = *b"h\x003\0y\0_\0g\0U\0y\0Z\0";

fn path(s: &Str) -> &Path {
    Path::new(s.0.as_deref().unwrap_or_else(|| throw("ArgumentNullException")))
}

fn ok<T>(r: std::io::Result<T>) -> T {
    r.unwrap_or_else(|e| throw(if e.kind() == std::io::ErrorKind::NotFound { "FileNotFoundException" } else { "IOException" }))
}

/// `path + more`.
pub(crate) fn beside(p: &Path, more: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(more);
    s.into()
}

pub fn exists(p: &Str) -> bool {
    p.0.as_deref().is_some_and(|p| Path::new(p).is_file())
}

/// A file to read from.
pub fn open(p: &Str) -> Stream {
    Stream::from_vec(ok(std::fs::read(path(p))))
}

/// `FileUtilities.GetFileName`: what is after the last separator; the ending starts at the last dot, but a name is never only an ending.
pub fn get_file_name(p: &Str, ending: bool) -> Str {
    let p = p.0.as_deref().unwrap_or_else(|| throw("ArgumentNullException"));
    let name = p.rsplit(['/', '\\']).next().unwrap_or("");
    Str::new(match name.rfind('.') {
        Some(at) if at > 0 && !ending => &name[..at],
        _ => name,
    })
}

/// `File.GetCreationTime`: as Mono does it, the older of the last write and the last change of the file's data. A missing file: the year 1601.
pub fn get_creation_time(p: &Str) -> DateTime {
    let Ok(m) = std::fs::metadata(path(p)) else { return DateTime::missing_file() };
    #[cfg(not(unix))]
    return m.created().or(m.modified()).map_or(DateTime::missing_file(), DateTime::of_file).local();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let at = |s: i64, n: i64| std::time::UNIX_EPOCH + std::time::Duration::new(s.max(0) as u64, n as u32);
        DateTime::of_file(at(m.mtime(), m.mtime_nsec()).min(at(m.ctime(), m.ctime_nsec()))).local()
    }
}

pub fn get_last_write_time_utc(p: &Str) -> DateTime {
    std::fs::metadata(path(p)).and_then(|m| m.modified()).map_or(DateTime::missing_file(), DateTime::of_file)
}

/// `FileUtilities.Write`: the folder is made first.
fn write(p: &Path, bytes: &[u8]) {
    if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = trs_saveguard::create_dir_all(dir);
    }
    ok(trs_saveguard::write(p, bytes));
}

/// `GetPlayerPathFromName` and `GetWorldPathFromName`: letters a file name cannot have become `-`, spaces, dots and stars `_`; a name that is taken gets
/// a number from 2. Of the letters Linux forbids only `/` and the zero byte.
fn free_path(folder: Str, name: &Str, ending: &str) -> Str {
    let name = name.0.as_deref().unwrap_or_else(|| throw("NullReferenceException"));
    let name: String = name.chars().map(|c| match c { '/' | '\0' => '-', ' ' | '.' | '*' => '_', c => c }).collect();
    let folder = folder.0.as_deref().unwrap_or("").to_string();
    let at = |n: &str| Str::new(&format!("{folder}/{name}{n}{ending}"));
    std::iter::once(at("")).chain((2..).map(|n| at(&n.to_string()))).find(|p| !exists(p)).unwrap()
}

pub fn get_world_path_from_name(g: &Game, name: &Str) -> Str {
    free_path(g.main.world_path.get(), name, ".wld")
}

pub fn get_player_path_from_name(g: &Game, name: &Str) -> Str {
    free_path(g.main.player_path.get(), name, ".plr")
}

/// What an exception of the translated code says. A gap in the port is no exception of the game: it goes on up.
fn caught<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| match e.downcast::<Exception>() {
        Ok(e) => e.0,
        Err(e) if e.is::<NotPorted>() => std::panic::resume_unwind(e),
        Err(e) => std::panic::resume_unwind(e),
    })
}

fn seeded(g: &Game) {
    if g.main.rand.get().is_null() {
        g.main.rand.set(Ref::new(Rand::new(DateTime::now().ticks() as i32)));
    }
}

/// `WorldFile.LoadWorld` of the world `Main.ActiveWorldFileData` names. `WorldGen.loadFailed` and `Game::load_error` say how it went.
/// The grid is as large as the world, so it is made anew: no tile of the old one may still be held (`&mut` sees to that).
/// A world that is not there is made by the caller (`trs_worldgen::create`); vanilla does it here.
pub fn load_world(g: &mut Game) {
    seeded(g);
    g.main.lock_menu_bg_change.set(true);
    main::check_x_mas(g);
    main::check_halloween(g);
    let data = g.main.active_world_file_data.get();
    let file = data.path.get();
    let r = caught(|| {
        let s = open(&file);
        let version = s.read_int32();
        s.set_position(0);
        (s, version, size_of(g, &file, version))
    });
    let r = r.and_then(|(s, version, size)| {
        if (g.grid.width(), g.grid.height()) != size {
            g.grid = trs_worldgen::tile::Grid::new(size.0, size.1);
        }
        caught(|| read_world(g, &data, &file, s, version))
    });
    if let Err(e) = r {
        *g.load_error.borrow_mut() = Some(e);
        g.world_gen.load_failed.set(true);
    }
}

/// The size in the world's header.
fn size_of(g: &Game, file: &Str, version: i32) -> (i32, i32) {
    if !(1..=VERSION).contains(&version) {
        return (0, 0);
    }
    let d = world_file::get_all_metadata(g, file.clone(), false);
    let (w, h) = (d.world_file_data_world_size_x.get(), d.world_file_data_world_size_y.get());
    // Vanilla's own array: a larger world does not load there either.
    if (1..=8401).contains(&w) && (1..=2401).contains(&h) { (w, h) } else { throw("a world of an impossible size") }
}

fn read_world(g: &Game, data: &Ref<file_data::Object>, file: &Str, s: Stream, _: i32) {
    g.world_gen.load_failed.set(false);
    let version = s.read_int32();
    g.world_file.version_number.set(version);
    let status = match version {
        ..=0 => g.status_id.unknown_error.get(),
        1..=87 => world_file::load_world_version1_old_before_release88(g, s),
        88..=VERSION => world_file::load_world_version2(g, s),
        _ => g.status_id.later_version.get(),
    };
    if version < 141 {
        data.world_file_data_creation_time.set(get_creation_time(file));
    }
    if status != g.status_id.ok.get() {
        std::panic::panic_any(Exception(format!("LoadWorld failed with status: {status}")));
    }
    crate::mods::saves::world_loaded(g, path(file));
    world_file::check_saved_ore_tiers(g);
    world_file::convert_old_tile_entities(g);
    world_file::clear_temp_tiles(g);
    g.world_gen.is_generating_or_loading_world.set(true);
    g.water_line.set(g.main.max_tiles_y.get());
    liquid::quick_water(g, 2, -1, -1);
    world_gen::water_check(g);
    g.liquid.quick_settle.set(true);
    let mut rounds = 0;
    while g.liquid.num_liquid.get() > 0 && rounds < 100000 {
        rounds += 1;
        liquid::update_liquid(g);
    }
    g.liquid.quick_settle.set(false);
    g.main.weather_counter.set(g.rand().next_i32_i32(3600, 18000));
    cloud::reset_clouds(g);
    world_gen::water_check(g);
    g.world_gen.is_generating_or_loading_world.set(false);
    npc::set_fire_fly_chance(g);
    world_gen_skyblock::scan_tiles(g);
    if g.main.slime_rain_time.get() > 0.0 {
        main::start_slime_rain(g, false);
    }
    npc::set_world_specific_monsters_by_world_id(g);
    crate::mods::tiles::spread(g);
    crate::mods::pylons::find(g);
}

/// `WorldFile.SaveWorld`. Vanilla lets one save run at a time; the state belongs to one thread, so there is only ever one here. An error is shown to
/// the player by the caller.
pub fn save_world(g: &Game, reset_time: bool, use_temps: bool) -> Result<(), String> {
    caught(|| {
        if g.main.world_name.get() == Str::new("") {
            g.main.world_name.set(Str::new("World"));
        }
        let _ = trs_saveguard::create_dir_all(path(&g.main.world_path.get()));
        if !use_temps {
            world_file::set_temp_to_ongoing(g);
        }
        if reset_time {
            world_file::reset_temps_to_day_time(g);
        }
        let file = g.main.active_world_file_data.get().path.get();
        if file.is_null() {
            return;
        }
        let s = Stream::new();
        let (mods, _) = crate::mods::saves::world_without(g, || world_file::save_world_version2(g, s.clone()));
        let file = path(&file);
        let old = std::fs::read(file).ok();
        write(file, &s.to_vec());
        // What was written must read back; if not, the old world takes its place again.
        let good = !g.main.validate_saves.get() || world_file::validate_world(g, Stream::from_vec(ok(std::fs::read(file))));
        let Some(old) = old else { return keep_mods(file, mods, 0) };
        if good {
            keep_mods(file, mods, g.main.world_rolling_backups_count_to_keep.get());
            rolling_backups(file, g.main.world_rolling_backups_count_to_keep.get());
            write(&beside(file, ".bak"), &old);
        } else {
            write(file, &old);
        }
    })
}

/// Writes what mods have in a save (`mods::saves`) beside it. The backups go with the save's own.
fn keep_mods(save: &Path, now: Option<String>, backups: i32) {
    let file = crate::mods::saves::beside_of(save);
    let bak = beside(&file, ".bak");
    let old = std::fs::read(&file).ok();
    if old.is_none() && now.is_none() && !bak.is_file() {
        return;
    }
    rolling_backups(&file, backups);
    match old {
        Some(o) => write(&bak, &o),
        None => remove(&bak),
    }
    match now {
        Some(t) => write(&file, t.as_bytes()),
        None => remove(&file),
    }
}
/// The backup of a save takes its place: so does that of what is beside it.
fn restore_mods(save: &Path) {
    let file = crate::mods::saves::beside_of(save);
    let bak = beside(&file, ".bak");
    if bak.is_file() {
        rename(&bak, &file);
    }
}

/// `DoRollingBackups`: `.bak` becomes `.bak2`, that one `.bak3`, up to the number to keep (at most 9). For a world that was not there before vanilla
/// looks for files named "1", "2" ... in the current folder; here nothing happens.
fn rolling_backups(world: &Path, keep: i32) {
    let name = |n: i32| beside(world, &if n == 1 { ".bak".to_string() } else { format!(".bak{n}") });
    let have = (1..keep.min(9)).take_while(|n| name(*n).is_file()).count() as i32;
    for n in (1..=have).rev() {
        rename(&name(n), &name(n + 1));
    }
}

/// `FileUtilities.Move`.
fn rename(from: &Path, to: &Path) {
    ok(trs_saveguard::rename(from, to));
}

/// `Player.InternalSavePlayerFile`: the character's file, the one before it as `.bak`.
pub fn save_player(g: &Game, data: &Ref<file_data::Object>) -> Result<(), String> {
    caught(|| {
        let file = data.path.get();
        if data.player_file_data_server_side_character.get() || file.0.as_deref().unwrap_or("").is_empty() {
            return;
        }
        let s = Stream::new();
        s.write_i32(VERSION);
        file_metadata::write(g, &data.metadata.get(), s.clone());
        let p = data.player_file_data_player.get();
        let (mods, _) = crate::mods::saves::player_without(g, path(&file), &p, || player::serialize(g, data.clone(), p.clone(), s.clone()));
        let file = path(&file);
        keep_mods(file, mods, 0);
        if file.is_file() {
            ok(trs_saveguard::copy(file, &beside(file, ".bak")));
        }
        write(file, &trs_world::aes::encrypt_cbc(&s.to_vec(), &KEY, &KEY));
    })
}

/// `new PlayerFileData(path, false)`.
fn player_file(g: &Game, file: &Str) -> Ref<file_data::Object> {
    let data = Ref::new(file_data::Object::default());
    data.kind.set(file_data::KIND_PLAYER_FILE_DATA);
    file_data::init_string_string_bool(g, &data, Str::new("Player"), file.clone(), false);
    data
}

/// `PlayerFileData.Player = `: the file takes the character's name.
fn set_player(data: &Ref<file_data::Object>, p: &Ref<player::Object>) {
    data.player_file_data_player.set(p.clone());
    data.name.set(p.name.get());
}

/// `PlayerFileData.CreateAndSave`: a new character gets a file of its name.
pub fn create_player(g: &Game, p: &Ref<player::Object>) -> Result<Ref<file_data::Object>, String> {
    let data = caught(|| {
        let data = player_file(g, &get_player_path_from_name(g, &p.name.get()));
        data.metadata.set(file_metadata::from_current_settings(g, 3));
        set_player(&data, p);
        data
    })?;
    save_player(g, &data)?;
    Ok(data)
}

/// What the player chose on the creation screen, and the things a new character starts with.
#[derive(Clone, Debug, Default)]
pub struct NewCharacter {
    pub name: String,
    pub difficulty: u8,
    pub hair: i32,
    pub skin_variant: i32,
    pub voice_variant: i32,
    pub voice_pitch_offset: f32,
    /// Hair, skin, eyes, shirt, undershirt, trousers, shoes.
    pub colors: [[u8; 4]; 7],
    pub life_and_mana: Option<(i32, i32)>,
    pub items: Vec<NewItem>,
    /// The kind and the time.
    pub buff: Option<(i32, i32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Inventory,
    Armor,
    Equipment,
}

#[derive(Clone, Copy, Debug)]
pub struct NewItem {
    pub place: Place,
    pub slot: usize,
    pub item: i32,
    pub random_prefix: bool,
    pub stack: Option<i32>,
}

/// A character's row in the menu.
#[derive(Clone, Debug, PartialEq)]
pub struct CharacterRow {
    pub path: String,
    pub name: String,
    pub file_name: String,
    /// Ticks of .NET.
    pub last_played: i64,
    pub difficulty: u8,
    pub life_max: i32,
    pub mana_max: i32,
}

/// `UICharacterCreation.FinishCreatingCharacter`: makes the character and its file in the save folder. The game has started (`Game::initialize`).
pub fn finish_character(g: &Game, new: &NewCharacter) -> Result<CharacterRow, String> {
    let p = player::new(g);
    p.name.set(Str::new(new.name.trim()));
    p.difficulty.set(new.difficulty);
    p.hair.set(new.hair);
    p.skin_variant.set(new.skin_variant);
    p.voice_variant.set(new.voice_variant);
    p.voice_pitch_offset.set(new.voice_pitch_offset);
    let places = [&p.hair_color, &p.skin_color, &p.eye_color, &p.shirt_color, &p.under_shirt_color, &p.pants_color, &p.shoe_color];
    places.iter().zip(new.colors).for_each(|(to, c)| to.set(trs_worldgen::vals::Color { packed: u32::from_le_bytes(c) }));
    if let Some((life, mana)) = new.life_and_mana {
        p.stat_life.set(life);
        p.stat_life_max.set(life);
        p.stat_mana.set(mana);
        p.stat_mana_max.set(mana);
    }
    for i in &new.items {
        let of = match i.place {
            Place::Inventory => &p.inventory,
            Place::Armor => &p.armor,
            Place::Equipment => &p.misc_equips,
        };
        let item = of.get().at(i.slot).get();
        crate::given::item_set_defaults(g, &item, i.item, Ref::default());
        if i.random_prefix {
            crate::given::item_prefix_i32(g, &item, -1);
        }
        if let Some(n) = i.stack {
            item.stack.set(n);
        }
    }
    // What mods give a new character comes after what vanilla does.
    for &(kind, stack) in &g.mods.loaded.content.starts {
        if let Some(i) = (0..50).map(|n| p.inventory.get().at(n).get()).find(|i| i.type_.get() == 0) {
            crate::given::item_set_defaults(g, &i, kind, Ref::default());
            i.stack.set(stack);
        }
    }
    if let Some((kind, time)) = new.buff {
        p.buff_type.get().at(0).set(kind);
        p.buff_time.get().at(0).set(time);
    }
    p.saved_per_player_fields_that_arent_in_the_player_class.set(Ref::new(Default::default()));
    crate::state::creative_power_manager::reset_data_for_new_player(g, &g.creative_power_manager.instance.get(), p.clone());
    let made = create_player(g, &p)?;
    // The menu reads its list from the files again: only there is the time of the save, which puts a new character first.
    let data = get_player_file(g, &made.path.get());
    let p = data.player_file_data_player.get();
    if p.load_status.get() != g.status_id.ok.get() {
        return Err(format!("{}: the new file does not load", path(&made.path.get()).display()));
    }
    let text = |s: Str| s.0.as_deref().unwrap_or("").to_string();
    Ok(CharacterRow {
        path: text(data.path.get()),
        name: text(p.name.get()),
        file_name: text(get_file_name(&data.path.get(), false)),
        last_played: DateTime::from_binary(p.last_time_player_was_saved.get()).ticks(),
        difficulty: new.difficulty,
        life_max: p.stat_life_max.get(),
        mana_max: p.stat_mana_max.get(),
    })
}

/// The same from outside the game, in a thread of its own (about a tenth of a second): `save_folder` holds `Players`.
pub fn new_character(save_folder: &Path, new: &NewCharacter) -> Result<CharacterRow, String> {
    let (folder, new) = (save_folder.to_str().ok_or("a folder whose name is no text")?.to_string(), new.clone());
    let run = move || {
        let g = Game::start(&folder);
        g.initialize(crate::given::clock_random());
        finish_character(&g, &new)
    };
    std::thread::Builder::new().name("new character".into()).stack_size(1 << 28).spawn(run).map_err(|e| e.to_string()).and_then(|t| told(t.join()))
}

/// What stopped a game, in words.
pub(crate) fn told<T>(r: std::thread::Result<Result<T, String>>) -> Result<T, String> {
    r.unwrap_or_else(|e| {
        let gap = e.downcast_ref::<NotPorted>().map(|n| format!("not ported: {}", n.0));
        Err(gap.or(e.downcast_ref::<Exception>().map(|e| e.0.clone())).unwrap_or("the thread ended".to_string()))
    })
}

/// A character's file, decrypted.
#[cfg(test)]
pub(crate) fn plain(file: &Path) -> Vec<u8> {
    trs_world::aes::decrypt_cbc(&std::fs::read(file).unwrap(), &KEY, &KEY)
}

/// `Player.LoadPlayer`: a file that does not load gives a character with only a name and the status `UnknownError`.
/// Vanilla also calls `PlayerFrame` here: the pose of the picture in the menu, which the client's menus work out themselves.
pub fn load_player(g: &Game, file: &Str) -> Ref<file_data::Object> {
    let data = player_file(g, file);
    seeded(g);
    let p = player::new(g);
    let mut named = false;
    let r = caught(|| {
        let s = Stream::from_vec(trs_world::aes::decrypt_cbc(&ok(std::fs::read(path(file))), &KEY, &KEY));
        let version = s.read_int32();
        let kind = 3;
        data.metadata.set(if version >= 135 { file_metadata::read_binary_reader_file_type(g, s.clone(), kind) } else { file_metadata::from_current_settings(g, kind) });
        if version > VERSION {
            p.load_status.set(g.status_id.later_version.get());
            p.name.set(s.read_string());
            return;
        }
        player::deserialize(g, data.clone(), p.clone(), s, version, &mut named);
        if p.last_time_player_was_saved.get() == 0 {
            p.last_time_player_was_saved.set(get_last_write_time_utc(file).to_binary());
        }
        p.load_status.set(g.status_id.ok.get());
    });
    if r.is_ok() {
        if p.load_status.get() == g.status_id.ok.get() {
            crate::mods::saves::player_loaded(g, path(file), &p);
        }
        set_player(&data, &p);
        return data;
    }
    let bare = player::new(g);
    bare.load_status.set(g.status_id.unknown_error.get());
    let name = p.name.get();
    bare.name.set(if named && name.0.as_deref().unwrap_or("").encode_utf16().count() <= 20 {
        name
    } else {
        Str::new(path(file).to_str().unwrap_or("").rsplit(['/', '\\']).next().unwrap_or("").split('.').next().unwrap_or(""))
    });
    set_player(&data, &bare);
    data
}

/// `Player.GetFileData`: a file that does not load is replaced by its backup, once.
pub fn get_player_file(g: &Game, file: &Str) -> Ref<file_data::Object> {
    let data = load_player(g, file);
    let status = data.player_file_data_player.get().load_status.get();
    if status == g.status_id.ok.get() || status == g.status_id.later_version.get() {
        return data;
    }
    let bak = beside(path(file), ".bak");
    if bak.is_file() {
        rename(&bak, path(file));
        restore_mods(path(file));
    }
    load_player(g, file)
}

/// `PlayerFileData.GetPlayTime`. Only the active character's clock ever runs.
pub fn get_play_time(g: &Game, data: &Ref<file_data::Object>) -> TimeSpan {
    let since = g.play_timer.get().filter(|_| data.same(&g.main.active_player_file_data.get())).map_or(0, |t| (t.elapsed().as_nanos() / 100) as i64);
    TimeSpan { ticks: data.player_file_data_play_time.get().ticks + since }
}

/// `PlayerFileData.UpdatePlayTimer`: the active character's time runs or stands still.
pub fn update_play_timer(g: &Game, runs: bool) {
    let data = g.main.active_player_file_data.get();
    if runs == g.play_timer.get().is_some() || data.is_null() {
        return;
    }
    data.player_file_data_play_time.set(get_play_time(g, &data));
    data.player_file_data_is_timer_active.set(runs);
    g.play_timer.set(runs.then(std::time::Instant::now));
}

/// `FavoritesFile.Save`.
pub fn save_favorites(f: &Ref<favorites_file::Object>) {
    let mut all = OrderedMap::new();
    for kind in f.data.get().to_list().to_vec() {
        let mut files = OrderedMap::new();
        kind.value.to_list().to_vec().into_iter().for_each(|e| files.set(e.key.0.as_deref().unwrap_or(""), Value::Bool(e.value)));
        all.set(kind.key.0.as_deref().unwrap_or(""), Value::Object(files));
    }
    write(path(&f.path.get()), write_json(&Value::Object(all)).as_bytes());
}

/// `FavoritesFile.Load`: without a file there are none; one that does not read changes nothing.
pub fn load_favorites(f: &Ref<favorites_file::Object>) {
    let file = f.path.get();
    if !exists(&file) {
        f.data.get().clear();
        return;
    }
    let read = || -> Option<Map<Str, Map<Str, bool>>> {
        let text = String::from_utf8_lossy(&std::fs::read(path(&file)).ok()?).trim_start_matches('\u{feff}').to_string();
        let all = Map::new();
        // `null` and an empty file: none.
        let Value::Object(kinds) = (if text.trim().is_empty() { Value::Null } else { read_json(&text).ok()? }) else { return Some(all) };
        for (kind, files) in kinds.iter() {
            let Value::Object(files) = files else { return None };
            let of = Map::new();
            for (name, on) in files.iter() {
                let Value::Bool(on) = on else { return None };
                of.set(Str::new(name), *on);
            }
            all.set(Str::new(kind), of);
        }
        Some(all)
    };
    match read() {
        Some(all) => f.data.set(all),
        None => eprintln!("Unable to load favorites.json file ({})", path(&file).display()),
    }
}

/// What a dedicated server's `-config` file says (`Main.LoadDedConfig`): one `name=value` a line, the names in any case. What is not there is `None`; a
/// value that is no number, or out of its range, is passed over. A later line wins.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerConfig {
    pub world: Option<String>,
    pub port: Option<i32>,
    pub rollbacks_to_keep: Option<i32>,
    pub max_players: Option<i32>,
    pub priority: Option<i32>,
    pub password: Option<String>,
    pub motd: Option<String>,
    /// `lang=`: the number of a language; `language=`: its name.
    pub language_number: Option<i32>,
    pub language: Option<String>,
    pub world_path: Option<String>,
    pub world_name: Option<String>,
    pub seed: Option<String>,
    pub ban_list: Option<String>,
    pub difficulty: Option<i32>,
    /// 0 none, 1 small, 2 medium, 3 large.
    pub auto_create: Option<i32>,
    pub secure: bool,
    pub no_upnp: bool,
    pub slow_liquids: bool,
    pub npc_stream: Option<i32>,
    /// `journeypermission_NAME=0..2`.
    pub permissions: Vec<(String, i32)>,
    /// `seed_NAME=0..1`: the special seeds a new world gets.
    pub seed_options: Vec<(String, bool)>,
}

impl ServerConfig {
    pub fn parse(text: &str) -> ServerConfig {
        let mut c = ServerConfig::default();
        for line in text.lines() {
            // `Substring(0, n).ToLower() == name`; an empty value does not count but for the last three.
            let after = |name: &str| line.get(..name.len()).filter(|s| s.eq_ignore_ascii_case(name)).map(|_| &line[name.len()..]);
            let text = |name: &str| after(name).filter(|v| !v.is_empty());
            let number = |name: &str| text(name).and_then(|v| v.trim().parse::<i32>().ok());
            let set = |to: &mut Option<String>, v: Option<&str>| if let Some(v) = v { *to = Some(v.to_string()) };
            let put = |to: &mut Option<i32>, v: Option<i32>| if v.is_some() { *to = v };
            set(&mut c.world, text("world=").map(expand).as_deref());
            put(&mut c.port, number("port="));
            put(&mut c.rollbacks_to_keep, number("worldrollbackstokeep="));
            put(&mut c.max_players, number("maxplayers=").filter(|n| (1..=255).contains(n)));
            // Vanilla asks for more than 11 letters, so that "priority=1" does nothing; "priority=001" does.
            put(&mut c.priority, number("priority=").filter(|n| (0..=5).contains(n) && line.encode_utf16().count() > 11));
            c.password = text("password=").map(unescape).or(c.password);
            set(&mut c.motd, text("motd="));
            put(&mut c.language_number, number("lang="));
            set(&mut c.language, text("language="));
            set(&mut c.world_path, after("worldpath=").map(expand).as_deref());
            set(&mut c.world_name, after("worldname="));
            set(&mut c.seed, after("seed="));
            set(&mut c.ban_list, text("banlist=").map(expand).as_deref());
            if let Some(v) = text("difficulty=") {
                c.difficulty = ["0", "1", "2", "3"].iter().position(|d| *d == v).map(|d| d as i32);
            }
            put(&mut c.auto_create, text("autocreate=").and_then(|v| ["0", "1", "2", "3"].iter().position(|d| *d == v)).map(|d| d as i32));
            c.secure |= text("secure=") == Some("1");
            c.no_upnp |= text("upnp=").is_some_and(|v| v != "1");
            c.slow_liquids |= text("slowliquids=") == Some("1");
            put(&mut c.npc_stream, number("npcstream="));
            let pair = |v: &str| {
                let mut p = v.split('=');
                match (p.next(), p.next(), p.next()) {
                    (Some(a), Some(b), None) => b.trim().parse::<i32>().ok().map(|n| (a.trim().to_lowercase(), n)),
                    _ => None,
                }
            };
            c.permissions.extend(after("journeypermission_").and_then(pair).map(|(n, v)| (n, v.clamp(0, 2))));
            c.seed_options.extend(after("seed_").and_then(pair).map(|(n, v)| (n, v.clamp(0, 1) == 1)));
        }
        c
    }

    /// Puts into the state what is a part of it. The port, the password, the bans, `secure`, `upnp`, the priority, the language and the making of a new
    /// world are for whoever starts the server.
    pub fn apply(&self, g: &Game) {
        use crate::state::i_creative_power as power;
        let m = &g.main;
        let text = |to: &trs_worldgen::rt::Var<Str>, v: &Option<String>| if let Some(v) = v { to.set(Str::new(v)) };
        let number = |to: &trs_worldgen::rt::Var<i32>, v: Option<i32>| if let Some(v) = v { to.set(v) };
        number(&m.world_rolling_backups_count_to_keep, self.rollbacks_to_keep);
        number(&m.max_net_players, self.max_players);
        number(&m.npc_stream_speed, self.npc_stream);
        text(&m.motd, &self.motd);
        text(&m.world_path, &self.world_path);
        text(&m.world_name, &self.world_name);
        text(&m.autogen_seed_name, &self.seed);
        text(&m.auto_gen_file_location, &self.world);
        if self.slow_liquids {
            m.setting_use_reduced_max_liquids.set(true);
        }
        if let Some(world) = &self.world {
            let world = Str::new(world);
            let d = if exists(&world) { world_file::get_all_metadata(g, world, false) } else { crate::state::world_file_data::new_string_bool(g, world, false) };
            m.active_world_file_data.set(d);
        }
        // A property of the world, so after it.
        if let Some(d) = self.difficulty {
            main::set_game_mode(g, d);
        }
        for (name, level) in &self.permissions {
            let mut p = Ref::default();
            if g.creative_power_manager.instance.get().powers_by_name.get().try_get_value(&Str::new(name), &mut p) {
                power::v_set_default_permission_level(g, &p, *level);
                power::v_set_current_permission_level(g, &p, *level);
            }
        }
    }
}

/// `Environment.ExpandEnvironmentVariables`: `%NAME%`; one that is not set stays as it is.
fn expand(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('%') {
        out += before;
        match after.split_once('%').and_then(|(name, more)| Some((std::env::var(name).ok().filter(|_| !name.is_empty() && !name.contains(['=', '\0']))?, more))) {
            Some((value, more)) => {
                out += &value;
                rest = more;
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

/// `Uri.UnescapeDataString`.
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()));
        match hex {
            Some(h) => {
                out.push(u8::from_str_radix(h, 16).unwrap());
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("trs_game-files-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_server_config_reads_as_vanilla_reads_it() {
        let c = ServerConfig::parse(
            "#world=/no.wld\nWORLD=/a/b.wld\nport=7778\nport=x\nmaxplayers=300\nmaxplayers=16\npriority=1\npassword=a%20b%zz\nmotd=\ndifficulty=3\nautocreate=2\n\
             secure=1\nupnp=0\nseed=abc\nseed_drunk=1\nseed_remix = 0\njourneypermission_Godmode=7\nworldrollbackstokeep=4\nnpcstream=60\nlanguage=en-US",
        );
        let some = |s: &str| Some(s.to_string());
        let want = ServerConfig {
            world: some("/a/b.wld"),
            port: Some(7778),
            max_players: Some(16),
            password: some("a b%zz"),
            difficulty: Some(3),
            auto_create: Some(2),
            secure: true,
            no_upnp: true,
            seed: some("abc"),
            seed_options: vec![("drunk".into(), true), ("remix".into(), false)],
            permissions: vec![("godmode".into(), 2)],
            rollbacks_to_keep: Some(4),
            npc_stream: Some(60),
            language: some("en-US"),
            ..Default::default()
        };
        assert_eq!(c, want);
    }

    #[test]
    fn paths_take_variables() {
        let home = std::env::var("HOME").unwrap();
        assert_eq!(expand("%HOME%/a%20b/%NO_SUCH_NAME%/50%"), format!("{home}/a%20b/%NO_SUCH_NAME%/50%"));
    }

    #[test]
    fn backups_roll_up_to_the_number_to_keep() {
        let d = folder("backups");
        let w = d.join("w.wld");
        for n in 1..=5 {
            rolling_backups(&w, 3);
            std::fs::write(beside(&w, ".bak"), n.to_string()).unwrap();
        }
        let read = |e: &str| std::fs::read_to_string(beside(&w, e)).ok();
        assert_eq!([read(".bak"), read(".bak2"), read(".bak3"), read(".bak4")], [Some("5".into()), Some("4".into()), Some("3".into()), None]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_new_character_has_a_file_that_loads_and_favourites_are_kept() {
        let d = folder("character");
        let new = NewCharacter {
            name: "An. na".into(),
            hair: 5,
            colors: [[1, 2, 3, 255]; 7],
            items: vec![NewItem { place: Place::Inventory, slot: 0, item: 3507, random_prefix: true, stack: None }, NewItem { place: Place::Armor, slot: 3, item: 4978, random_prefix: false, stack: None }],
            buff: Some((216, 3600)),
            life_and_mana: Some((100, 20)),
            difficulty: 3,
            ..Default::default()
        };
        let row = new_character(&d, &new).unwrap();
        assert_eq!((row.file_name.as_str(), row.life_max, row.mana_max), ("An__na", 100, 20));
        assert!(row.last_played > 630_000_000_000_000_000, "saved now, not never");
        assert_eq!(new_character(&d, &new).unwrap().file_name, "An__na2");
        let d2 = d.clone();
        std::thread::Builder::new().stack_size(1 << 28).spawn(move || {
            let g = Game::start(d2.to_str().unwrap());
            g.initialize(Rand::new(1));
            let f = get_player_file(&g, &Str::new(&row.path));
            let p = f.player_file_data_player.get();
            assert_eq!(p.load_status.get(), g.status_id.ok.get());
            assert_eq!((p.inventory.get().at(0).get().type_.get(), p.armor.get().at(3).get().type_.get(), p.buff_type.get().at(0).get(), p.hair.get()), (3507, 4978, 216, 5));
            // A broken file gives way to its backup.
            save_player(&g, &f).unwrap();
            std::fs::write(&row.path, b"broken").unwrap();
            assert_eq!(get_player_file(&g, &Str::new(&row.path)).player_file_data_player.get().name.get(), Str::new("An. na"));
            let v = g.main.local_favorite_data.get();
            file_data::set_favorite(&g, &f, true, true);
            let text = std::fs::read_to_string(path(&v.path.get())).unwrap();
            assert_eq!(text, "{\n  \"Player\": {\n    \"An__na.plr\": true\n  }\n}");
            v.data.get().clear();
            load_favorites(&v);
            assert!(favorites_file::is_favorite(&g, &v, f));
        }).unwrap().join().unwrap();
        std::fs::remove_dir_all(d).unwrap();
    }
}

// ---- the lists of the menu

/// The files of a folder with this ending, by name.
fn listed(folder: &Str, ending: &str) -> Vec<Str> {
    let mut all: Vec<String> = std::fs::read_dir(path(folder)).into_iter().flatten().flatten().filter_map(|e| e.path().to_str().map(String::from)).filter(|p| p.ends_with(ending)).collect();
    all.sort();
    all.iter().take(1000).map(|p| Str::new(p)).collect()
}
/// `Main.LoadPlayers`.
pub fn players(g: &Game) -> Vec<Ref<file_data::Object>> {
    listed(&g.main.player_path.get(), ".plr").iter().map(|f| get_player_file(g, f)).collect()
}
/// `Main.LoadWorlds`.
pub fn worlds(g: &Game) -> Vec<Ref<file_data::Object>> {
    listed(&g.main.world_path.get(), ".wld").iter().map(|f| world_file::get_all_metadata(g, f.clone(), false)).collect()
}
/// `PlayerFileData.LastPlayed`, in ticks.
pub fn last_played(d: &Ref<file_data::Object>) -> i64 {
    DateTime::from_binary(d.player_file_data_player.get().last_time_player_was_saved.get()).ticks()
}
fn remove(p: &Path) {
    if p.is_file() {
        ok(trs_saveguard::remove_file(p));
    }
}
fn erase_mods(save: &Path) {
    let file = crate::mods::saves::beside_of(save);
    remove(&file);
    remove(&beside(&file, ".bak"));
    (2..=9).for_each(|n| remove(&beside(&file, &format!(".bak{n}"))));
}
/// `Main.ErasePlayer`: the character, the backup and the folder with the maps.
pub fn erase_player(file: &Str) -> Result<(), String> {
    caught(|| {
        let p = path(file);
        remove(p);
        remove(&beside(p, ".bak"));
        erase_mods(p);
        let maps = p.with_extension("");
        if maps != p && maps.is_dir() {
            ok(trs_saveguard::remove_dir_all(&maps));
        }
    })
}
/// `Main.EraseWorld`: the world and its backups.
pub fn erase_world(file: &Str) -> Result<(), String> {
    caught(|| {
        let p = path(file);
        remove(p);
        remove(&beside(p, ".bak"));
        (2..=9).for_each(|n| remove(&beside(p, &format!(".bak{n}"))));
        erase_mods(p);
    })
}
/// `WorldGen.serverLoadWorldCallBack`: a world that does not load is tried again, then its backup takes its place.
pub fn load_world_or_backup(g: &mut Game) -> Result<(), String> {
    let file = g.main.active_world_file_data.get().path.get();
    let bak = beside(path(&file), ".bak");
    for from_backup in [false, false, true, true] {
        if from_backup && bak.is_file() {
            trs_saveguard::rename(&bak, path(&file)).map_err(|e| e.to_string())?;
            caught(|| restore_mods(path(&file)))?;
        }
        g.world_gen.load_failed.set(false);
        load_world(g);
        if !g.world_gen.load_failed.get() {
            return Ok(());
        }
    }
    Err(g.load_error.borrow().clone().unwrap_or_default())
}
