//! The items that lie in the world (plan 80, V-1): the snapshot's item rows drawn by `trs_present::item_world`.

use std::collections::BTreeMap;

use terraria_rs::sim::snapshot::{EntitySnap, Snapshot, SNAP_ITEM};
use trs_present::dust::{Color, DustWorld, Spawn, Vec2};
use trs_present::interp;
use trs_present::item_world::{glint, item_draw, textures_of, ItemDraw};
use trs_render::{Renderer, Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

use crate::content::Content;
use crate::effects::{zoomed, Effects};
use crate::host_link::HostVisual;
use crate::item_defaults::defaults_for;
use crate::looks::Looks;
use crate::native_world::NativeWorld;
use crate::world_view::WorldView;

const SEED: i32 = 39444;

pub struct Items {
    tex: BTreeMap<String, (TextureId, (i32, i32))>,
    /// `Main.itemFrameCounter`, by slot; it steps once per draw, as vanilla's does.
    steps: BTreeMap<i32, u32>,
    ticks: u64,
    /// `Main.essScale` and `essDir`.
    ess: (f32, f32),
    rand: UnifiedRandom,
}

impl Default for Items {
    fn default() -> Self {
        Self { tex: BTreeMap::new(), steps: BTreeMap::new(), ticks: 0, ess: (1.0, -1.0), rand: UnifiedRandom::new(SEED) }
    }
}

fn rows(snap: &Snapshot) -> impl Iterator<Item = &EntitySnap> {
    snap.entities.iter().filter(|r| r.kind == SNAP_ITEM && r.type_ > 0)
}

fn glow_of(t: i32) -> i32 {
    defaults_for(t).map_or(-1, |r| r.glow_mask as i32)
}

impl Items {
    pub fn tick(&mut self, n: u32) {
        self.ticks += n as u64;
    }

    /// What every picture of an item reads, whichever item.
    pub fn look(&self, snap: &Snapshot, visual: &HostVisual, v: &WorldView) -> ItemDraw {
        ItemDraw {
            global_time: snap.world.global_time_wrapped_hourly,
            ticks: self.ticks,
            ess: self.ess.0,
            disco: v.env.anim.disco,
            g_fade: visual.g_fade,
            mouse_text: v.env.anim.mouse_text_color,
            misc_counter: snap.players.iter().find(|p| p.index == 0).map_or(0, |p| p.misc_counter),
            ..ItemDraw::default()
        }
    }

    pub fn prepare(&mut self, snap: &Snapshot, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        for r in rows(snap) {
            let t = r.type_;
            for name in textures_of(t, glow_of(t)) {
                if self.tex.contains_key(&name) {
                    continue;
                }
                if let Some((id, (w, h))) = content.texture(&name, renderer).and_then(|id| Some((id, size_of(id)?))) {
                    self.tex.insert(name, (id, (w as i32, h as i32)));
                }
            }
        }
    }

    /// `DrawItems`. `steps`: the ticks this frame shows for the first time. Gives the glints to spawn.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, snap: &Snapshot, looks: Option<&Looks>, visual: &HostVisual, v: &WorldView, px: (u32, u32), between: f32, steps: u32, out: &mut Vec<Sprite>) -> Vec<Spawn> {
        // `DoDraw` (63636): the pulse of the souls.
        for _ in 0..steps {
            self.ess.0 += self.ess.1 * 0.01;
            if self.ess.0 > 1.0 {
                self.ess = (1.0, -1.0);
            } else if self.ess.0 < 0.7 {
                self.ess = (0.7, 1.0);
            }
        }
        let (cam, _, _) = Effects::screen(v, px);
        let nw = v.env.light.clone().map(|light| NativeWorld::new(&v.world, light));
        let misc_counter = snap.players.iter().find(|p| p.index == 0).map_or(0, |p| p.misc_counter);
        let (mut all, mut dust) = (Vec::new(), Vec::new());
        for r in rows(snap) {
            let (slot, t) = (r.index, r.type_);
            let n = self.steps.entry(slot).or_default();
            *n = n.wrapping_add(steps);
            let k = looks.and_then(|l| l.items.get(&slot)).copied().unwrap_or_default();
            // `oldPosition` of an item is never set: where it was follows from its speed.
            let position = interp::position([r.x - r.velocity_x, r.y - r.velocity_y], [r.x, r.y], between);
            let middle = [r.x + r.width as f32 * 0.5, r.y + r.height as f32 * 0.5];
            let light = match &nw {
                Some(nw) => {
                    let c = DustWorld::light_color(nw, (middle[0] / 16.0) as i32, (middle[1] / 16.0) as i32);
                    [c.r, c.g, c.b, c.a]
                }
                None => [255; 4],
            };
            let d = ItemDraw {
                item_type: t,
                position,
                velocity_x: r.velocity_x,
                width: r.width,
                height: r.height,
                alpha: r.alpha,
                scale: r.scale,
                color: r.color,
                glow_mask: glow_of(t),
                shimmered: k.shimmered,
                shimmer_time: k.shimmer_time,
                on_conveyor: k.on_conveyor,
                since_spawned: k.since_spawned,
                light,
                screen: [cam.x, cam.y],
                global_time: snap.world.global_time_wrapped_hourly,
                slot_steps: *n,
                ticks: self.ticks,
                ess: self.ess.0,
                disco: v.env.anim.disco,
                g_fade: visual.g_fade,
                mouse_text: v.env.anim.mouse_text_color,
                misc_counter,
            };
            let tex = &self.tex;
            item_draw(&d, &|name| tex.get(name).copied(), &mut all);
            for _ in 0..steps {
                if let Some((kind, alpha, white, scale)) = glint(t, light[0], [r.velocity_x, r.velocity_y], || self.rand.next_max(500)) {
                    let color = if white { Color { r: 255, g: 255, b: 255, a: 255 } } else { Color::default() };
                    dust.push(Spawn { width: r.width, height: r.height, alpha, color, scale, ..Spawn::at(Vec2::new(r.x, r.y), kind) });
                }
            }
        }
        out.extend(zoomed(all, v.zoom));
        dust
    }
}

/// `TrySparkling` (WaterfallManager.cs 922): the sparkles of the falls that the dice give this frame.
pub fn fall_sparkles(v: &WorldView, rand: &mut UnifiedRandom) -> Vec<Spawn> {
    let mut out = Vec::new();
    for &(x, y, dir, c) in &v.fall_sparkles {
        let most = c[0].max(c[1]).max(c[2]);
        if most > 20 && rand.next_max(20000) < most as i32 / 30 {
            let white = Color { r: 255, g: 255, b: 255, a: 255 };
            out.push(Spawn { width: 10, height: 8, alpha: 254, color: white, scale: 0.5, ..Spawn::at(Vec2::new((x * 16 - dir * 7) as f32, (y * 16 + 6) as f32), 43) });
        }
    }
    out
}
