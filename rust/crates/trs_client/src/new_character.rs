//! Plan 75, 15b-3: the Create button of the character screen writes the character's file (`trs_game::files`), in the save folder of the host.

use std::path::Path;
use trs_game::files::{NewCharacter, NewItem, Place};
use trs_ui::character_creation::{PendingCharacter, StartingKit};
use trs_ui::character_list_item::{LoadStatus, PlayerIn};
use trs_ui::character_preview::BodyIn;

fn order(p: &PendingCharacter, kit: &StartingKit) -> NewCharacter {
    let one = |place, slot, item, random_prefix| NewItem { place, slot, item, random_prefix, stack: None };
    let mut items: Vec<NewItem> = kit.inventory.iter().map(|i| NewItem { stack: i.stack, ..one(Place::Inventory, i.slot, i.item, i.random_prefix) }).collect();
    items.extend(kit.armor3.map(|i| one(Place::Armor, 3, i, true)));
    items.extend(kit.misc3.map(|i| one(Place::Equipment, 3, i, false)));
    NewCharacter {
        name: p.name.clone(),
        difficulty: p.difficulty,
        hair: p.hair,
        skin_variant: p.skin_variant,
        voice_variant: p.voice_variant,
        voice_pitch_offset: p.voice_pitch_offset,
        colors: [p.hair_color, p.skin_color, p.eye_color, p.shirt_color, p.under_shirt_color, p.pants_color, p.shoe_color],
        life_and_mana: kit.life_and_mana,
        items,
        buff: kit.buff,
    }
}

/// Makes the character and its file; its row for the list.
pub fn make(save_folder: &Path, p: &PendingCharacter, kit: &StartingKit) -> Result<PlayerIn, String> {
    let r = trs_game::files::new_character(save_folder, &order(p, kit))?;
    eprintln!("[client] new character {:?}: {}", r.name, r.path);
    Ok(PlayerIn {
        id: r.path,
        name: r.name,
        file_name: r.file_name,
        is_favorite: false,
        last_played: r.last_played,
        difficulty: r.difficulty,
        play_time_secs: 0,
        life_max: r.life_max,
        mana_max: r.mana_max,
        load_status: LoadStatus::Ok,
        body: BodyIn { width: 20, height: 42, has_pet: false },
    })
}

/// [`make`] on a thread: it starts a game of its own, which takes half a second, longer with mods.
pub struct Writing(Option<std::thread::JoinHandle<Result<PlayerIn, String>>>);

impl Writing {
    pub fn start(save_folder: &Path, p: &PendingCharacter, kit: &StartingKit) -> Writing {
        let (folder, p, kit) = (save_folder.to_path_buf(), p.clone(), kit.clone());
        // The game's start needs more stack than a thread has.
        Writing(std::thread::Builder::new().name("new character".into()).stack_size(1 << 28).spawn(move || make(&folder, &p, &kit)).ok())
    }
    pub fn is_done(&self) -> bool {
        self.0.as_ref().is_none_or(|t| t.is_finished())
    }
    pub fn result(mut self) -> Result<PlayerIn, String> {
        self.0.take().ok_or("no thread for it")?.join().unwrap_or_else(|_| Err("the thread ended".into()))
    }
}

/// When the game is closed right after Create, the file is still written whole.
impl Drop for Writing {
    fn drop(&mut self) {
        if let Some(t) = self.0.take() {
            let _ = t.join();
        }
    }
}
