//! Mannequins, hat racks, and the critters and kites on anchors (plan 80, V-5). The game sends them as the snapshot's own rows (`Looks::furniture`); here
//! they go through the same draws as living players, NPCs and projectiles. Items on furniture are drawn with the tiles (`trs_world::draw::specials`).

use std::collections::BTreeSet;

use terraria_rs::sim::snapshot::{Snapshot, WorldSnap, SNAP_NPC};
use trs_render::{Sprite, TextureId};

use crate::content::Content;
use crate::effects::{zoomed, Effects};
use crate::looks::Looks;
use crate::npcs::{self, Npcs};
use crate::players::{HairWorld, PlayerLayer};
use crate::projectiles::{self, MiscOwned, Projs};
use crate::world_view::WorldView;

/// `TextureAssets.Gore[413]`.
const BUBBLE: &str = "Images/Gore_413";

pub struct Furniture {
    /// The rows, as a snapshot of their own.
    snap: Snapshot,
    bubbles: BTreeSet<i32>,
    critters: Npcs,
    shots: Projs,
    kites: Vec<i32>,
    bubble: Option<(TextureId, (u32, u32))>,
}

impl Default for Furniture {
    fn default() -> Self {
        Self { snap: Snapshot::default(), bubbles: BTreeSet::new(), critters: Npcs::for_critters(), shots: Projs::new(Vec::new(), 0.0), kites: Vec::new(), bubble: None }
    }
}

impl Furniture {
    /// The rows of a new tick.
    pub fn feed(&mut self, looks: Option<&Looks>, world: &WorldSnap) {
        let f = looks.map(|l| l.furniture.clone()).unwrap_or_default();
        self.snap = Snapshot { world: *world, entities: f.entities, players: f.players, trail_rows: f.trails, trail_points: f.points, has_clocks: true, ..Snapshot::default() };
        self.bubbles = f.bubbles;
        self.critters.feed_snapshot(&self.snap);
        self.shots.feed_snapshot(&self.snap);
        self.kites = f.kites.keys().copied().collect();
        self.shots.tie(&f.kites);
    }

    pub fn prepare(&mut self, content: &mut Content, renderer: &mut trs_render_vk::VulkanRenderer) {
        if self.snap.entities.is_empty() {
            return;
        }
        self.critters.prepare(content, renderer, &|id| renderer.texture_size(id));
        self.shots.prepare(content, renderer, &|id| renderer.texture_size(id));
        self.shots.prepare_misc(content, renderer);
        if self.bubble.is_none() && !self.bubbles.is_empty() {
            self.bubble = content.texture(BUBBLE, renderer).and_then(|id| Some((id, renderer.texture_size(id)?)));
        }
    }

    /// `DrawEntities_HatRacks` and `DrawEntities_DisplayDolls`: right after the solid tiles.
    pub fn draw_dolls(&mut self, v: &WorldView, px: (u32, u32), players: &mut PlayerLayer, hair: &HairWorld, out: &mut Vec<Sprite>, misc: &mut Vec<MiscOwned>) {
        if self.snap.players.is_empty() {
            return;
        }
        let (cam, _, _) = Effects::screen(v, px);
        let shots = &mut self.shots;
        // The mannequin's own index names what it holds: its row says "held" with the slot the game lent it.
        let mut held = |slot: i32, at: usize| held_by(shots, v, px, 1.0, None, slot, at, misc);
        players.draw_dolls(&self.snap, [px.0 as f32, px.1 as f32], [cam.x, cam.y], out, v.env.light.as_ref(), hair, v.zoom, &mut held);
    }

    /// `LeashedEntity.DrawEntities`: before the NPCs.
    pub fn draw_leashed(&mut self, v: &WorldView, px: (u32, u32), alpha: f32, out: &mut Vec<Sprite>) {
        for &k in &self.kites {
            self.shots.draw(v, px, alpha, None, projectiles::Part::Held(k), out);
        }
        self.critters.draw(v, px, alpha, None, npcs::Part::Usual, out);
        // `LeashedCritter.DrawBubble`.
        let Some((tex, (w, h))) = self.bubble else { return };
        let (cam, _, _) = Effects::screen(v, px);
        let (w, h) = (w as f32, h as f32);
        let mut all = Vec::new();
        for r in self.snap.entities.iter().filter(|r| r.kind == SNAP_NPC && self.bubbles.contains(&{ r.index })) {
            let centre = [r.x + (r.width / 2) as f32, r.y + (r.height / 2) as f32];
            let light = v.env.light((centre[0] / 16.0) as i32, (centre[1] / 16.0) as i32);
            let size = self.critters.frame_size(r.type_).unwrap_or([0.0; 2]);
            let scale = (size[0] * r.scale / (w - 8.0)).max(size[1] * r.scale / (h - 8.0)).max(1.0);
            all.push(trs_present::npc_draw::sprite(tex, [0.0, 0.0, w, h], [centre[0] - cam.x, centre[1] - cam.y], light, 0.0, [w / 2.0, h / 2.0], scale, false));
        }
        out.extend(zoomed(all, v.zoom));
    }
}

/// What a player holds in front of him, drawn for the place `at` of the picture's list ([`crate::players::HeldDraw`]).
#[allow(clippy::too_many_arguments)]
pub fn held_by(shots: &mut Projs, v: &WorldView, px: (u32, u32), alpha: f32, looks: Option<&Looks>, slot: i32, at: usize, misc: &mut Vec<MiscOwned>) -> Vec<Sprite> {
    let mut out = Vec::new();
    shots.draw(v, px, alpha, looks, projectiles::Part::Held(slot), &mut out);
    let mut all = shots.take_misc();
    all.iter_mut().for_each(|m| m.shift(at));
    misc.append(&mut all);
    out
}
