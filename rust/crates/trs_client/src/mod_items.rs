//! Plan 82: the things of mods, which the game sends once (kind 0x9A, `terraria_rs::item::modded`): here come their pictures, sounds and texts. What
//! stands in the place of vanilla's files is read here when the menu turns to the games with mods, and all of it goes when it turns back (14e-1).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};
use terraria_rs::item::{defaults_table::VANILLA_ITEM_COUNT, modded};
use terraria_rs::projectile::PROJECTILE_TYPES;
use trs_assets::root::{set_instead, Instead};
use trs_lang::data::Localization;

static REPLACED: RwLock<Option<HashMap<String, Instead>>> = RwLock::new(None);
/// What was said last, and the keys that stand for something else since the last [`changed`].
static SHOWN: Mutex<(Option<HashMap<String, Instead>>, Vec<String>)> = Mutex::new((None, Vec::new()));
/// Goes up when a file changes: the sounds that were read before count no longer.
static TIMES: AtomicU64 = AtomicU64::new(0);

fn show(files: HashMap<String, Instead>) {
    let mut s = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let before = s.0.take().unwrap_or_default();
    s.1.extend(before.keys().chain(files.keys().filter(|k| !before.contains_key(*k))).filter(|k| before.get(*k) != files.get(*k)).cloned());
    set_instead(files.clone());
    s.0 = Some(files);
    TIMES.fetch_add(1, Ordering::SeqCst);
}

/// The keys whose file is another one now; what was made from the old ones has to go.
pub fn changed() -> Vec<String> {
    std::mem::take(&mut SHOWN.lock().unwrap_or_else(|e| e.into_inner()).1)
}
pub fn times() -> u64 {
    TIMES.load(Ordering::SeqCst)
}

/// For the games of this folder of saves: only the files of its mods in the place of vanilla's (`Replace/`), and nothing of mods from before. The mods
/// are read anew.
pub fn replace(saves: &str) {
    trs_game::mods::load::forget();
    let all: HashMap<_, _> = trs_game::mods::load::of(saves).replaced().map(|(k, f)| (k.clone(), Instead::File(f.clone()))).collect();
    *REPLACED.write().unwrap_or_else(|e| e.into_inner()) = Some(all.clone());
    show(all);
    modded::set(Default::default());
    modded::set_show(Default::default());
}

/// What the sound of a mod is called among the files.
pub fn sound_key(n: u32) -> String {
    format!("Mods/Sounds/{n}")
}

pub fn take(payload: &[u8]) -> Result<(), String> {
    let all = modded::decode(payload)?;
    let picture = |kind: &str, id: i32, image: &String, like: i32| {
        let instead = if image.is_empty() { Instead::Key(format!("Images/{kind}_{like}")) } else { Instead::File(image.clone().into()) };
        (format!("Images/{kind}_{id}"), instead)
    };
    let own = REPLACED.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
    let mut files = own.clone();
    files.extend((VANILLA_ITEM_COUNT..).zip(&all.items).map(|(id, i)| picture("Item", id, &i.image, i.like)));
    files.extend((PROJECTILE_TYPES as i32..).zip(&all.projectiles).map(|(id, p)| picture("Projectile", id, &p.image, p.like)));
    files.extend((modded::VANILLA_BUFFS..).zip(&all.buffs).map(|(id, b)| picture("Buff", id, &b.image, b.like)));
    files.extend((modded::VANILLA_TILES..).zip(&all.tiles).map(|(id, t)| picture("Tiles", id, &t.image, t.like)));
    files.extend((0..).zip(&all.tiles).filter(|(_, t)| !t.glow.is_empty()).map(|(n, t): (i32, _)| (format!("Images/Glow_{}", i32::from(trs_world::OWN_GLOWS) + n), Instead::File(t.glow.clone().into()))));
    for t in all.tiles.iter().filter(|t| t.pylon > 0) {
        for (what, file) in [("PylonCrystal", &t.crystal), ("PylonSign", &t.sign)] {
            files.insert(format!("Images/{what}_{}", t.pylon), if file.is_empty() { Instead::Key("Images/Extra_182".into()) } else { Instead::File(file.into()) });
        }
    }
    files.extend((modded::VANILLA_WALLS..).zip(&all.walls).map(|(id, w)| picture("Wall", id, &w.image, w.like)));
    for (n, i) in (0..).zip(&all.npcs) {
        files.insert(format!("Images/NPC_{}", modded::VANILLA_NPCS + n), picture("NPC", 0, &i.image, i.like).1);
        if !i.head.is_empty() {
            let kind = if i.boss { "NPC_Head_Boss" } else { "NPC_Head" };
            files.insert(format!("Images/{kind}_{}", modded::FIRST_HEAD + n), Instead::File(i.head.clone().into()));
        }
    }
    files.extend(all.worn.iter().map(|w| (modded::worn_key(w.at, w.own), Instead::File(w.image.clone().into()))));
    for m in &all.mounts {
        files.extend(m.images.iter().enumerate().filter(|i| !i.1.is_empty()).map(|(n, i)| (modded::mount_key(m.buff, n), Instead::File(i.into()))));
    }
    files.extend((0..).zip(&all.sounds).map(|(n, f)| (sound_key(n), Instead::File(f.into()))));
    files.extend(all.pictures.iter().map(|(k, f)| (crate::mod_show::picture_key(k), Instead::File(f.into()))));
    // One of vanilla's pictures that stands for a mod's thing may itself be replaced.
    files.values_mut().for_each(|v| {
        if let Instead::Key(k) = v {
            if let Some(f) = own.get(k) {
                *v = f.clone();
            }
        }
    });
    show(files);
    modded::set(all);
    Ok(())
}

/// Puts the names and tooltips into the client's texts when they are new. `seen` starts at 0.
pub fn name(texts: Option<&mut Localization>, seen: &mut u64) {
    let (Some(texts), (now, all)) = (texts, modded::all()) else { return };
    if now != *seen {
        *seen = now;
        for (id, i) in (VANILLA_ITEM_COUNT..).zip(all.items.iter()) {
            texts.lang.add_item(&mut texts.manager, id, &i.key, &i.title, &i.tooltip);
        }
        for (id, p) in (PROJECTILE_TYPES as i32..).zip(all.projectiles.iter()) {
            texts.lang.add_projectile(&mut texts.manager, id, &p.key, &p.title);
        }
        for (id, b) in (modded::VANILLA_BUFFS..).zip(all.buffs.iter()) {
            texts.lang.add_buff(&mut texts.manager, id, &b.key, &b.title, &b.tooltip);
        }
        for (id, n) in (modded::VANILLA_NPCS..).zip(all.npcs.iter()) {
            texts.lang.add_npc(&mut texts.manager, id, &n.key, &n.title);
        }
        for (id, p) in (terraria_rs::item::prefix::VANILLA_PREFIXES..).zip(all.prefixes.iter()) {
            texts.lang.add_prefix(&mut texts.manager, id, &p.key, &p.title);
        }
        for c in &all.changed {
            texts.lang.rename_item(&mut texts.manager, c.id, c.title.as_deref(), c.tooltip.as_deref());
        }
        all.texts.iter().for_each(|(k, t)| texts.manager.set_text(k, t));
    }
}
