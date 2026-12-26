//! The Wall of Flesh (`Main.DrawWoF`, Main.cs 39217-39370; plan 80, V-2): the wall itself, the ropes to the Hungry and the tongues to the players.
//! The game's own row of it (113) is only its mouth.

use terraria_rs::sim::snapshot::{Snapshot, SNAP_NPC, SNAP_PLAYER};
use trs_present::dust::DustWorld;
use trs_present::interp;
use trs_render::{Renderer, Sprite, TextureId};

use crate::content::Content;
use crate::effects::{zoomed, Effects};
use crate::looks::Looks;
use crate::native_world::NativeWorld;
use crate::npcs::{Npcs, Row};
use crate::world_view::WorldView;

const SHEETS: [&str; 3] = ["Images/WallOfFlesh", "Images/Chain12", "Images/Chain4"];
const HUNGRY_STYLE: i32 = 29;

#[derive(Default)]
pub struct Wof {
    tex: [Option<(TextureId, (i32, i32))>; 3],
    /// `Main.wofDrawFrameIndex`: a step per drawn frame, 18 in all.
    frame: i32,
}

/// The links of a chain from `from` to `to`: where each is and how much of it shows. `links` long each; the last one is cut where `end` pixels are left.
fn hungry_links(from: [f32; 2], to: [f32; 2], scale: f32) -> (f32, Vec<([f32; 2], i32)>) {
    let mut at = from;
    let mut d = [to[0] - at[0], to[1] - at[1]];
    let rot = f64::from(d[1]).atan2(f64::from(d[0])) as f32 - 1.57;
    let near = (40.0 * scale) as i32;
    let mut out = Vec::new();
    loop {
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        let last = len < near as f32;
        let height = if last { len as i32 - near + 28 } else { 28 };
        let k = 28.0 * scale / len;
        at = [at[0] + d[0] * k, at[1] + d[1] * k];
        d = [to[0] - at[0], to[1] - at[1]];
        out.push((at, height));
        // Vanilla has no end for a chain that never comes near; the world is not that wide.
        if last || out.len() > 4000 {
            return (rot, out);
        }
    }
}

impl Wof {
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, snap: &Snapshot, looks: &Looks, npcs: &Npcs, v: &WorldView, px: (u32, u32), between: f32, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>, out: &mut Vec<Sprite>) {
        let Some(wall) = npcs.rows().iter().find(|r| r.index as i32 == looks.wof && r.snap.life > 0) else { return };
        for (slot, name) in self.tex.iter_mut().zip(SHEETS) {
            if slot.is_none() {
                *slot = content.texture(name, renderer).and_then(|id| size_of(id).map(|(w, h)| (id, (w as i32, h as i32))));
            }
        }
        let [Some((body, body_size)), Some((chain, chain_size)), Some((_, rope_size))] = self.tex else { return };
        let (cam, _, screen_h) = Effects::screen(v, px);
        let nw = v.env.light.clone().map(|light| NativeWorld::new(&v.world, light));
        let light = |x: i32, y: i32| match &nw {
            Some(nw) => {
                let c = DustWorld::light_color(nw, x, y);
                [c.r, c.g, c.b, c.a].map(|v| v as f32 / 255.0)
            }
            None => [1.0; 4],
        };
        let light_at = |p: [f32; 2]| light(p[0] as i32 / 16, (p[1] / 16.0) as i32);
        let mut all = Vec::new();
        let mut put = |tex: TextureId, src: [f32; 4], at: [f32; 2], rot: f32, origin: [f32; 2], scale: f32, flip: bool, color: [f32; 4]| {
            let mut s = Sprite::image(tex, at[0] - cam.x, at[1] - cam.y, src[2] * scale, src[3] * scale);
            (s.src, s.rot, s.origin, s.flip_x, s.color) = (src, rot, origin, flip, color);
            all.push(s);
        };
        let place = |r: &Row| interp::position(r.prev, r.cur, between);
        let at = place(wall);

        // The tongues.
        let (cw, ch) = (chain_size.0 as f32, chain_size.1 as f32);
        let mouth = [at[0] + (wall.width / 2) as f32, at[1] + (wall.height / 2) as f32];
        for p in snap.entities.iter().filter(|e| e.kind == SNAP_PLAYER && looks.players.get(&{ e.index }).is_some_and(|l| l.tongued)) {
            if terraria_rs::sim::snapshot::player_of(&snap.players, p.index).is_some_and(|p| p.dead != 0) {
                continue;
            }
            let pos = interp::position([p.prev_x, p.prev_y], [p.x, p.y], between);
            let mut c = [pos[0] + p.width as f32 * 0.5, pos[1] + p.height as f32 * 0.5];
            let mut d = [mouth[0] - c[0], mouth[1] - c[1]];
            let rot = f64::from(d[1]).atan2(f64::from(d[0])) as f32 - 1.57;
            for _ in 0..4000 {
                let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
                if len < 40.0 {
                    break;
                }
                c = [c[0] + d[0] * ch / len, c[1] + d[1] * ch / len];
                d = [mouth[0] - c[0], mouth[1] - c[1]];
                put(chain, [0.0, 0.0, cw, ch], c, rot, [cw * 0.5, ch * 0.5], 1.0, false, light_at(c));
            }
        }
        // The ropes.
        let [top, bottom] = looks.wof_area;
        for r in npcs.rows().iter().filter(|r| r.snap.kind == SNAP_NPC && r.snap.ai_style == HUNGRY_STYLE) {
            let p = place(r);
            let from = [p[0] + r.width as f32 / 2.0, p[1] + r.height as f32 - r.height as f32 * 0.5 * r.scale];
            let to = [at[0] + (wall.width / 2) as f32, top as f32 + (bottom - top) as f32 * r.ai[0]];
            let (rot, links) = hungry_links(from, to, r.scale);
            let mut flip = npcs.frame_counter(r.index) > 7.0;
            let (w, h) = (rope_size.0 as f32, rope_size.1 as f32);
            for (c, height) in links {
                if height > 0 {
                    put(chain, [0.0, 0.0, w, height as f32], c, rot, [w * 0.5, h * 0.5], r.scale, flip, light_at(c));
                }
                flip = !flip;
            }
        }
        // The wall, in strips of a tile.
        let cell = body_size.1 / 3;
        let first = ((top as f32 - cam.y) / cell as f32) as i32 + 1;
        if first <= 12 {
            let mut y0 = top as f32;
            if first * cell > 0 {
                y0 -= (first * cell) as f32;
            }
            let end = cam.y + screen_h as f32;
            let x = at[0] - if wall.direction > 0 { 80.0 } else { 0.0 };
            let frame = self.frame / 6 * cell;
            self.frame = (self.frame + 1) % 18;
            let mut i = y0 as i32;
            while (i as f32) < end {
                let shown = (end - i as f32).min(cell as f32);
                let mut j = 0;
                while (j as f32) < shown {
                    let color = light((x + (body_size.0 / 2) as f32) as i32 / 16, (i + j) / 16);
                    put(body, [0.0, (frame + j) as f32, body_size.0 as f32, 16.0], [x, (i + j) as f32], 0.0, [0.0; 2], 1.0, wall.sprite_direction == 1, color);
                    j += 16;
                }
                i += cell;
            }
        }
        out.extend(zoomed(all, v.zoom));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By hand: 100 pixels to go, links of 28: at 28, 56 and 84 (28 left before it: under 40), the last cut to 100 - 56 - 40 + 28 = 32.
    #[test]
    fn a_rope_ends_at_the_wall() {
        let (rot, l) = hungry_links([0.0, 0.0], [100.0, 0.0], 1.0);
        assert_eq!(rot, -1.57);
        assert_eq!(l.iter().map(|l| (l.0[0].round(), l.1)).collect::<Vec<_>>(), [(28.0, 28), (56.0, 28), (84.0, 28), (112.0, 4)]);
    }
}
