//! Plan 82, 14a: the items of mods, which the game sends once (kind 0x9A, `terraria_rs::item::modded`): here come their pictures and texts.

use terraria_rs::item::{defaults_table::VANILLA_ITEM_COUNT, modded};
use trs_assets::root::{set_instead, Instead};
use trs_lang::data::Localization;

pub fn take(payload: &[u8]) -> Result<(), String> {
    let items = modded::decode(payload)?;
    let picture = |(id, i): (i32, &modded::ModItem)| {
        let instead = if i.image.is_empty() { Instead::Key(format!("Images/Item_{}", i.like)) } else { Instead::File(i.image.clone().into()) };
        (format!("Images/Item_{id}"), instead)
    };
    set_instead((VANILLA_ITEM_COUNT..).zip(&items).map(picture).collect());
    modded::set(items);
    Ok(())
}

/// Puts the names and tooltips into the client's texts when they are new. `seen` starts at 0.
pub fn name(texts: Option<&mut Localization>, seen: &mut u64) {
    let (Some(texts), (now, items)) = (texts, modded::all()) else { return };
    if now != *seen {
        *seen = now;
        for (id, i) in (VANILLA_ITEM_COUNT..).zip(items.iter()) {
            texts.lang.add_item(&mut texts.manager, id, &i.key, &i.title, &i.tooltip);
        }
    }
}
