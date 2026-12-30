//! Plan 75, 15b-3: the Create button of the character screen writes the character's file (`trs_game::files`), in the save folder of the host.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use trs_game::figures::Asked;
use trs_game::files::{CharacterRow, NewCharacter, NewItem, Place};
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

/// His row for the list.
fn listed(r: CharacterRow) -> PlayerIn {
    eprintln!("[client] new character {:?}: {}", r.name, r.path);
    PlayerIn {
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
    }
}

/// The character and its file being made: by the game that shows the figures when it is there (`menu_figures.rs`), else by one started for it,
/// which takes half a second, longer with mods.
pub struct Writing {
    save_folder: PathBuf,
    new: NewCharacter,
    /// `None`: taken.
    answer: Option<Receiver<Result<CharacterRow, String>>>,
    came: Option<Result<CharacterRow, String>>,
}

impl Writing {
    pub fn start(save_folder: &Path, p: &PendingCharacter, kit: &StartingKit, game: Option<&Sender<Asked>>) -> Writing {
        let new = order(p, kit);
        let (tell, answer) = channel();
        let sent = game.is_some_and(|g| g.send(Asked::Character(Box::new(new.clone()), tell)).is_ok());
        let mut w = Writing { save_folder: save_folder.into(), new, answer: Some(answer), came: None };
        if !sent {
            w.on_its_own();
        }
        w
    }

    fn on_its_own(&mut self) {
        let (folder, new, (tell, answer)) = (self.save_folder.clone(), self.new.clone(), channel());
        let run = move || drop(tell.send(trs_game::files::new_character(&folder, &new)));
        if let Err(e) = std::thread::Builder::new().name("new character".into()).spawn(run) {
            self.came = Some(Err(e.to_string()));
        }
        self.answer = Some(answer);
    }

    pub fn is_done(&mut self) -> bool {
        if self.came.is_none() {
            match self.answer.as_ref().map(Receiver::try_recv) {
                Some(Ok(r)) => self.came = Some(r),
                // The game went home before it read the question.
                Some(Err(TryRecvError::Disconnected)) => self.on_its_own(),
                _ => {}
            }
        }
        self.came.is_some()
    }

    pub fn result(mut self) -> Result<PlayerIn, String> {
        self.answer = None;
        self.came.take().ok_or("no answer yet")?.map(listed)
    }
}

/// When the game is closed right after Create, the file is still written whole.
impl Drop for Writing {
    fn drop(&mut self) {
        if self.came.is_some() {
            return;
        }
        if let Some(Err(_)) = self.answer.take().map(|a| a.recv()) {
            let _ = trs_game::files::new_character(&self.save_folder, &self.new);
        }
    }
}
