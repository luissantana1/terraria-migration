//! Plan 82: the things of mods, which the game sends once (kind 0x9A, `terraria_rs::item::modded`): here come their pictures, sounds and texts. What
//! stands in the place of vanilla's files is read here at the start, so that it counts from the menu on.

use std::collections::HashMap;
use std::sync::OnceLock;
use terraria_rs::item::{defaults_table::VANILLA_ITEM_COUNT, modded};
use terraria_rs::projectile::PROJECTILE_TYPES;
use trs_assets::root::{set_instead, Instead};
use trs_lang::data::Localization;

static REPLACED: OnceLock<HashMap<String, Instead>> = OnceLock::new();

/// The files of mods in the place of vanilla's (`Replace/`), from the folder of the saves. Before anything is loaded.
pub fn replace(saves: &str) {
    let all = trs_game::mods::load::of(saves).replaced().map(|(k, f)| (k.clone(), Instead::File(f.clone()))).collect();
    set_instead(REPLACED.get_or_init(|| all).clone());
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
    let mut files = REPLACED.get().cloned().unwrap_or_default();
    files.extend((VANILLA_ITEM_COUNT..).zip(&all.items).map(|(id, i)| picture("Item", id, &i.image, i.like)));
    files.extend((PROJECTILE_TYPES as i32..).zip(&all.projectiles).map(|(id, p)| picture("Projectile", id, &p.image, p.like)));
    files.extend((modded::VANILLA_BUFFS..).zip(&all.buffs).map(|(id, b)| picture("Buff", id, &b.image, b.like)));
    files.extend((modded::VANILLA_TILES..).zip(&all.tiles).map(|(id, t)| picture("Tiles", id, &t.image, t.like)));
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
    // One of vanilla's pictures that stands for a mod's thing may itself be replaced.
    let own = REPLACED.get();
    files.values_mut().for_each(|v| {
        if let Instead::Key(k) = v {
            if let Some(f) = own.and_then(|o| o.get(k)) {
                *v = f.clone();
            }
        }
    });
    set_instead(files);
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
