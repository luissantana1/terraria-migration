//! The NPCs in the boxes of the bestiary (`UIBestiaryEntryIcon`): each is posed by a game that runs aside (`trs_game::dummies`) and drawn by the
//! layer that draws the world's NPCs, in full light.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use terraria_rs::sim::snapshot::EntitySnap;
use trs_game::dummies::{serve, Asked, Dummy, TICKS};
use trs_render::{Renderer, Sprite, TextureId};
use trs_ui::bestiary_screen::PictureSlot;

use crate::content::Content;
use crate::credits_stage::row;
use crate::npcs::{Npcs, Part, Row};
use crate::world_view::WorldView;

pub struct BestiaryPictures {
    save_folder: PathBuf,
    ask: Option<(Sender<Asked>, Receiver<(Asked, Option<Dummy>)>)>,
    /// `None`: asked, or not to be had.
    known: HashMap<Asked, Option<Dummy>>,
    layer: Npcs,
    /// Whom the pointer is on, and for how many ticks.
    hover: (Option<Asked>, usize),
}

/// Where the NPC's top left lies in a box of this size (`UpdatePosition`).
fn place(d: &Dummy, size: [f32; 2], npc: [f32; 2]) -> [f32; 2] {
    let at = if d.hangs { [size[0] / 2.0 - npc[0] / 2.0, size[1] / 2.0 - npc[1] / 2.0] } else { [size[0] / 2.0 - npc[0] / 2.0, size[1] - 8.0 - npc[1]] };
    [(at[0] + d.offset[0]).floor(), (at[1] + d.offset[1]).floor()]
}

impl BestiaryPictures {
    pub fn new(save_folder: PathBuf) -> Self {
        Self { save_folder, ask: None, known: HashMap::new(), layer: Npcs::for_pictures(), hover: (None, 0) }
    }

    fn want(&mut self, who: Asked) {
        if self.known.contains_key(&who) {
            return;
        }
        // The game that answers goes home when nobody asks; then another is started.
        if !self.ask.as_ref().is_some_and(|(ask, _)| ask.send(who).is_ok()) {
            let ((ask, asked), (tell, made)) = (channel(), channel());
            let folder = self.save_folder.to_string_lossy().into_owned();
            // The game's start needs more stack than a thread has.
            let started = std::thread::Builder::new().name("bestiary".into()).stack_size(1 << 28).spawn(move || serve(&folder, &asked, &tell));
            if started.is_err() || ask.send(who).is_err() {
                return;
            }
            self.ask = Some((ask, made));
        }
        self.known.insert(who, None);
    }

    /// The pictures of the boxes that are on the page now, from each box's top left. `ticks`: how many have passed since the last frame.
    pub fn draw(&mut self, slots: &[PictureSlot], ticks: usize, v: &WorldView, px: (u32, u32), content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) -> Vec<Vec<Sprite>> {
        if let Some((_, made)) = &self.ask {
            for (who, d) in made.try_iter() {
                if d.is_none() {
                    eprintln!("[bestiary] no picture of {who:?}");
                }
                self.known.insert(who, d);
            }
        }
        let over = slots.iter().find(|s| s.hovered).map(|s| (s.npc, s.portrait));
        self.hover = if over == self.hover.0 { (over, self.hover.1 + ticks) } else { (over, 0) };
        let tl = v.top_left(px);
        let cam = [tl[0].floor(), tl[1].floor()];
        slots
            .iter()
            .map(|s| {
                let who = (s.npc, s.portrait);
                self.want(who);
                let Some(Some(d)) = self.known.get(&who) else { return Vec::new() };
                let mut out = Vec::new();
                if let Some(name) = &d.picture {
                    let sheet = content.texture(name, renderer).and_then(|id| size_of(id).map(|z| (id, z)));
                    if let Some((id, (w, h))) = sheet {
                        let (w, h) = (w as f32, h as f32);
                        let npc = d.rows.first().and_then(|r| row::<EntitySnap>(r)).map_or([0.0; 2], |e| [e.width as f32, e.height as f32]);
                        let at = place(d, s.size, npc);
                        out.push(trs_present::npc_draw::sprite(id, [0.0, 0.0, w, h], [at[0] + npc[0] / 2.0, at[1] + npc[1] / 2.0], [255; 4], 0.0, [w / 2.0, h / 2.0], d.scale, false));
                    }
                } else {
                    let k = if s.portrait || s.hovered { self.hover_tick(s) } else { 0 };
                    let Some(mut e) = d.rows.get(k % d.rows.len().max(1)).and_then(|r| row::<EntitySnap>(r)) else { return out };
                    let at = place(d, s.size, [e.width as f32, e.height as f32]);
                    (e.x, e.y) = (cam[0] + at[0], cam[1] + at[1]);
                    (e.prev_x, e.prev_y) = (e.x, e.y);
                    self.layer.show(vec![Row::of(&e)]);
                    self.layer.prepare(content, renderer, size_of);
                    self.layer.draw(v, px, 1.0, None, Part::Usual, &mut out);
                    self.layer.take_misc();
                    out.iter_mut().for_each(|s| s.dst = s.dst.map(|x| x / v.zoom));
                }
                out.iter_mut().for_each(|s| s.texture = trs_ui::draw::from_renderer(s.texture));
                out
            })
            .collect()
    }

    /// The large picture always moves; a small one from the moment the pointer came.
    fn hover_tick(&self, s: &PictureSlot) -> usize {
        if s.portrait {
            (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis()) * 60 / 1000) as usize % TICKS
        } else {
            self.hover.1 % TICKS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_stands_on_the_floor_and_what_hangs_is_in_the_middle() {
        let d = |hangs| Dummy { hangs, offset: [1.0, -2.0], scale: 1.0, picture: None, rows: Vec::new() };
        assert_eq!(place(&d(false), [68.0, 68.0], [18.0, 40.0]), [26.0, 18.0]);
        assert_eq!(place(&d(true), [68.0, 68.0], [18.0, 40.0]), [26.0, 12.0]);
    }
}
