//! The characters in the menu: in the list, and on the creation screen with its cloth styles and hair styles (`UICharacter`,
//! `UIHairStyleButton`). What each wears comes from a game that runs aside (`trs_game::figures`); how he looks on the creation screen is
//! put over it here, so that a colour changes as it is chosen.
//!
//! Left: the pet beside him (`DrawPets`); he stands aside for it already.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;

use terraria_rs::sim::snapshot::{EntitySnap, PlayerSnap, WorldSnap};
use trs_game::figures::{serve, Asked, Figure, Who, PATIENCE};
use trs_render::{Renderer, Sprite, TextureId};
use trs_ui::character_creation::{CharCreationScreen, PendingCharacter};
use trs_ui::character_list_item::PlayerIn;
use trs_ui::character_select::CharSelectScreen;

use crate::content::Content;
use crate::credits_stage::row;
use crate::players::{HairWorld, PlayerLayer};

/// The hair styles the first page of them shows, and a row more: they come up together.
const FIRST_HAIRS: usize = 40;

/// More than the list shows at once.
const SEEN: usize = 8;

const NOWHERE: HairWorld = HairWorld { world_surface: 0.0, rock_layer: 0.0, max_tiles_y: 0, disco: [0; 3] };

#[derive(Clone, Copy)]
struct Dressed {
    rows: (EntitySnap, PlayerSnap),
    beard: i32,
    has_pet: bool,
}

pub struct Figures {
    save_folder: PathBuf,
    ask: Option<(Sender<Asked>, Receiver<(Who, Option<Figure>)>)>,
    /// `None`: asked, or not to be had.
    known: HashMap<Who, Option<Dressed>>,
    /// Those asked for that have no answer yet.
    waiting: usize,
    last_asked: Instant,
    layer: PlayerLayer,
    /// The hair styles of the creation screen whose sheets are not there yet, in its order. `None`: nobody came near that screen.
    hairs: Option<Vec<i32>>,
}

/// `UpdateAnim`: the row of the sheet at this time; who is not animated stands.
fn frame(animated: bool, seconds: f32) -> i32 {
    if animated {
        ((seconds / 0.07) as i32 % 14 + 6) * 56
    } else {
        0
    }
}

/// `DrawPlayer_ScaleDrawData`: from the middle of his feet.
fn scaled(mut figure: Vec<Sprite>, size: [i32; 2], scale: f32) -> Vec<Sprite> {
    let feet = [size[0] as f32 * 0.5, size[1] as f32];
    for s in &mut figure {
        let d = s.dst;
        s.dst = [feet[0] + (d[0] - feet[0]) * scale, feet[1] + (d[1] - feet[1]) * scale, d[2] * scale, d[3] * scale];
        s.texture = trs_ui::draw::from_renderer(s.texture);
    }
    figure
}

fn looks(p: &mut PlayerSnap, c: &PendingCharacter, hair: i32) {
    (p.hair, p.hair_color, p.hair_color_raw) = (hair, c.hair_color, c.hair_color);
    (p.skin_color, p.eye_color, p.shirt_color) = (c.skin_color, c.eye_color, c.shirt_color);
    (p.under_shirt_color, p.pants_color, p.shoe_color) = (c.under_shirt_color, c.pants_color, c.shoe_color);
}

impl Figures {
    pub fn new(save_folder: &Path) -> Self {
        Figures { save_folder: save_folder.into(), ask: None, known: HashMap::new(), waiting: 0, last_asked: Instant::now(), layer: PlayerLayer::for_stage(), hairs: None }
    }

    fn hear(&mut self) {
        let Some((_, made)) = &self.ask else { return };
        for (who, f) in made.try_iter() {
            let d = f.and_then(|f| Some(Dressed { rows: (row(&f.entity)?, row(&f.side)?), beard: f.beard, has_pet: f.has_pet }));
            if d.is_none() {
                eprintln!("[menu] no figure of {who:?}");
            }
            self.waiting = self.waiting.saturating_sub(1);
            self.known.insert(who, d);
        }
    }

    fn of(&mut self, who: Who) -> Option<Dressed> {
        if let Some(d) = self.known.get(&who) {
            return *d;
        }
        self.ask(Asked::Figure(who.clone()))?;
        self.waiting += 1;
        self.known.insert(who, None);
        None
    }

    /// The game that answers goes home when nobody asks; then another is started.
    fn ask(&mut self, what: Asked) -> Option<()> {
        self.last_asked = Instant::now();
        let back = match &self.ask {
            Some((ask, _)) => ask.send(what).err().map(|e| e.0),
            None => Some(what),
        };
        if let Some(what) = back {
            let ((ask, asked), (tell, made)) = (channel(), channel());
            let folder = self.save_folder.to_string_lossy().into_owned();
            // The game's start needs more stack than a thread has.
            std::thread::Builder::new().name("figures".into()).stack_size(1 << 28).spawn(move || serve(&folder, &asked, &tell)).ok()?;
            ask.send(what).ok()?;
            self.ask = Some((ask, made));
            self.waiting = 0;
        }
        Some(())
    }

    /// The game that answers, kept from going home, for the creation screen's Create.
    pub fn game(&mut self) -> Option<Sender<Asked>> {
        if self.ask.is_none() || self.last_asked.elapsed() > PATIENCE / 4 {
            self.ask(Asked::Stay)?;
        }
        self.ask.as_ref().map(|a| a.0.clone())
    }

    fn body(&mut self, d: &Dressed, animated: bool, seconds: f32, scale: f32) -> Vec<Sprite> {
        let (mut e, mut p) = d.rows;
        e.frame = frame(animated, seconds);
        p.leg_frame[1] = e.frame as i16;
        let world = WorldSnap { global_time_wrapped_hourly: seconds, ..WorldSnap::default() };
        let mut out = Vec::new();
        self.layer.draw_on_stage(&world, (e, p), 1.0, d.beard, [1.0; 2], &NOWHERE, &mut out);
        self.layer.take_misc();
        scaled(out, [e.width, e.height], scale)
    }

    /// While another page is up: one of the figures the next pages begin with, in turn, so that its answer and its sheets are there by then.
    pub fn ahead(&mut self, players: &[PlayerIn], turn: usize) {
        let who = match players.get(turn % (players.len() + 1)) {
            Some(p) => Who::Saved(p.id.clone().into(), p.last_played),
            None => Who::New { cloth: 0, direction: 1, armor: [0; 3] },
        };
        if let Some(d) = self.of(who) {
            self.body(&d, false, 0.0, 1.0);
        }
    }

    /// Whether the list can be shown with everybody in it: the first ones are asked for, and their sheets.
    pub fn are_there(&mut self, players: &[PlayerIn], content: &Content) -> bool {
        for p in players.iter().take(SEEN) {
            if let Some(d) = self.of(Who::Saved(p.id.clone().into(), p.last_played)) {
                self.body(&d, false, 0.0, 1.0);
            }
        }
        self.waiting == 0 && self.layer.has_all(content)
    }

    /// The characters of the list.
    pub fn list(&mut self, s: &mut CharSelectScreen, players: &[PlayerIn], seconds: f32) {
        self.want_hairs();
        s.set_figures(&mut |ask| {
            let last_played = players.iter().find(|p| p.id == ask.id)?.last_played;
            let d = self.of(Who::Saved(ask.id.clone().into(), last_played))?;
            Some((self.body(&d, ask.animated, seconds, ask.scale), d.has_pet))
        });
    }

    /// The sheets of the hair styles come from the list on, so that they are there when their page opens.
    fn want_hairs(&mut self) {
        self.hairs.get_or_insert_with(crate::menu_client::creation_hairstyles);
    }

    /// Whether the head with this hair can be shown: whole, and not before the others of the first page.
    fn hair_is_there(&self, hair: i32) -> bool {
        let first = crate::menu_client::creation_hairstyles();
        self.hairs.as_ref().is_some_and(|left| !left.contains(&hair) && !first[..FIRST_HAIRS].iter().any(|h| left.contains(h)))
    }

    /// The new character, as he would look in every cloth style and with every hair.
    pub fn creation(&mut self, s: &mut CharCreationScreen, seconds: f32) {
        self.want_hairs();
        let who = s.player.clone();
        for b in s.bodies() {
            let Some(mut d) = self.of(Who::New { cloth: b.skin_variant, direction: b.direction, armor: b.armor }) else { continue };
            looks(&mut d.rows.1, &who, b.hair);
            let figure = self.body(&d, b.animated, seconds, b.scale);
            s.set_figure(&b.id, &figure);
        }
        let Some(mut d) = s.bodies().first().and_then(|b| self.of(Who::New { cloth: b.skin_variant, direction: b.direction, armor: b.armor })) else { return };
        s.set_heads(&mut |hair| {
            if !self.hair_is_there(hair) {
                return Vec::new();
            }
            looks(&mut d.rows.1, &who, hair);
            d.rows.1.head = -1;
            let mut head = self.layer.draw_head(d.rows, d.beard);
            head.iter_mut().for_each(|s| s.texture = trs_ui::draw::from_renderer(s.texture));
            head
        });
    }

    /// Before the draws of a frame: the answers, and the sheets the last frame lacked.
    pub fn prepare<R: Renderer>(&mut self, content: &mut Content, renderer: &mut R, size_of: fn(&R, TextureId) -> Option<(u32, u32)>) {
        self.hear();
        if let Some(left) = self.hairs.as_mut().filter(|l| !l.is_empty()) {
            left.retain(|hair| {
                let sheet = trs_present::player_body::hair_sheet(*hair);
                let there = content.texture(&sheet, renderer).is_some();
                if there {
                    self.layer.request_sheets([sheet.as_str()]);
                }
                !there && !content.failed_key(&sheet)
            });
        }
        self.layer.prepare_dyes(content, renderer);
        self.layer.prepare_misc(content, renderer);
        self.layer.prepare_body(content, renderer, &|id| size_of(renderer, id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walk_goes_from_the_sixth_to_the_nineteenth_row() {
        assert_eq!((frame(false, 5.0), frame(true, 0.0), frame(true, 0.071 * 13.0), frame(true, 0.071 * 14.0)), (0, 6 * 56, 19 * 56, 6 * 56));
    }

    #[test]
    fn the_first_page_of_hair_styles_comes_up_together() {
        let mut f = Figures::new(Path::new(""));
        let all = crate::menu_client::creation_hairstyles();
        assert!(!f.hair_is_there(all[0]), "nothing was asked for");
        f.want_hairs();
        // One of the first page is missing: none is shown. One further down: only that one waits.
        f.hairs = Some(vec![all[FIRST_HAIRS - 1]]);
        assert!(!f.hair_is_there(all[0]));
        f.hairs = Some(vec![all[FIRST_HAIRS]]);
        assert!(f.hair_is_there(all[0]) && !f.hair_is_there(all[FIRST_HAIRS]) && f.hair_is_there(all[FIRST_HAIRS + 1]));
        f.want_hairs();
        assert_eq!(f.hairs.map(|h| h.len()), Some(1), "asked for once");
    }

    /// Twice as large about (10, 42): what stood at his feet stays there.
    #[test]
    fn he_grows_from_his_feet() {
        let s = Sprite::solid(10.0, 42.0, 4.0, 6.0, [1.0; 4]);
        let t = Sprite::solid(0.0, 0.0, 4.0, 6.0, [1.0; 4]);
        let out = scaled(vec![s, t], [20, 42], 2.0);
        assert_eq!((out[0].dst, out[1].dst), ([10.0, 42.0, 8.0, 12.0], [-10.0, -42.0, 8.0, 12.0]));
    }
}
