//! `Main.DrawTileCracks` (Main.cs 62907-62998): the crack overlay of the local player's `hitTile` and `hitReplace` entries (damage >= 20),
//! for tiles (`crackType` 1, after the solid tiles) and walls (`crackType` 2, after the walls). The entries come from the host's
//! interact feed (plan 72, round 9).

use super::{DrawCmd, DrawEnv, Tex};
use crate::tables::{main, tile_sets};
use crate::World;

/// One `HitTile` entry that is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrackIn {
    pub x: i32,
    pub y: i32,
    pub damage: i32,
    pub crack_style: i32,
}

/// The cracks' rectangle in their sheet, when the tile or wall can show them.
fn crack_src(w: &World, env: &DrawEnv, e: &CrackIn, wall: bool) -> Option<[i32; 4]> {
    let (x, y, damage) = (e.x, e.y, e.damage);
    if damage < 20 {
        return None;
    }
    if x < 0 || y < 0 || x >= w.width as i32 || y >= w.height as i32 {
        return None;
    }
    let t = w.tile(x, y);
    let ok = if wall {
        t.wall != 0 && (env.show_invisible || !t.invisible_wall())
    } else {
        t.active() && (env.show_invisible || !t.invisible_block())
    };
    if !ok {
        return None;
    }
    let ty = t.tile_type as u32;
    let (mut solid_like, mut sheet_row_tree) = (false, false);
    if ty == 10 {
        solid_like = false;
    } else if main::TILE_SOLID.has(ty) && !main::TILE_SOLID_TOP.has(ty) {
        solid_like = true;
    } else if tile_sets::IS_A_TREE_TRUNK.has(ty) {
        sheet_row_tree = true;
        let num = t.frame_x as i32 / 22;
        let num2 = t.frame_y as i32 / 22;
        if num2 < 9 {
            solid_like = ((num != 1 && num != 2) || num2 < 6 || num2 > 8) && (num != 3 || num2 > 2) && (num != 4 || !(3..=5).contains(&num2)) && (num != 5 || !(6..=8).contains(&num2));
        }
    } else if ty == 72 {
        sheet_row_tree = true;
        if t.frame_x <= 34 {
            solid_like = true;
        }
    }
    if !(solid_like && t.slope() == 0 && !t.half_brick()) {
        return None;
    }
    let row = if damage >= 80 {
        3
    } else if damage >= 60 {
        2
    } else if damage >= 40 {
        1
    } else {
        0
    };
    let mut sx = e.crack_style * 18;
    if sheet_row_tree {
        sx = (4 + e.crack_style / 2) * 18;
    }
    Some([sx, row * 18, 16, 16])
}

/// Appends the cracks of `entries` (one `HitTile`, in its slot order) for `wall` (crack type 2) or tiles (type 1).
pub fn draw_cracks(w: &World, env: &DrawEnv, entries: &[CrackIn], wall: bool, out: &mut Vec<DrawCmd>) {
    for e in entries {
        let Some(src) = crack_src(w, env, e, wall) else { continue };
        let (x, y) = (e.x, e.y);
        out.push(DrawCmd { pieces: None, paint: None, tex: Tex::TileCrack, src, pos: [x as f32 * 16.0, y as f32 * 16.0], color: env.light(x, y), flip_x: false, corners: None, size: None });
    }
}

/// What was hit a moment ago jumps a little (`HitTile.DrawFreshAnimations`): each with the ticks since the hit. Only solid tiles do; a tree or a
/// wall just shows its cracks.
pub fn draw_fresh(w: &World, env: &DrawEnv, hits: &[(bool, CrackIn, u32)], out: &mut Vec<DrawCmd>) {
    for (_, e, age) in hits.iter().filter(|h| !h.0 && h.2 < 10) {
        let Some(crack) = crack_src(w, env, e, false) else { continue };
        let half = age % 5;
        let up = if *age >= 5 { 5 - half } else { half } as f32 / 5.0;
        let scale = 1.0 + up * 0.2;
        let t = w.tile(e.x, e.y);
        if !main::TILE_SOLID.has(t.tile_type as u32) {
            continue;
        }
        let colour = super::color_mul(env.light(e.x, e.y), 0.8);
        let pos = [e.x as f32 * 16.0 + 8.0 - 8.0 * scale, e.y as f32 * 16.0 + 8.0 - 8.0 * scale];
        let one = |tex, src: [i32; 4], color, paint| DrawCmd { pieces: None, paint, tex, src, pos, color, flip_x: false, corners: None, size: Some([src[2] as f32 * scale, src[3] as f32 * scale]) };
        out.push(one(Tex::Tile(w.look(e.x, e.y).0), [t.frame_x as i32, t.frame_y as i32, 16, 16], colour, super::paint::tile_paint(t.color(), t.tile_type as i32, 0)));
        let [r, g, b, _] = colour;
        out.push(one(Tex::TileCrack, [crack[0] + 2, crack[1] + 2, 12, 12], [r, g, b, 180], None));
    }
}

/// How long ago each crack last grew.
#[derive(Default)]
pub struct Wobble {
    seen: Vec<(bool, CrackIn, u32)>,
}

impl Wobble {
    pub fn see(&mut self, now: &[(bool, CrackIn)], ticks: u32) {
        self.seen = now
            .iter()
            .map(|&(wall, c)| match self.seen.iter().find(|(w, o, _)| *w == wall && (o.x, o.y) == (c.x, c.y)) {
                Some((_, o, age)) if o.damage >= c.damage => (wall, c, (age + ticks).min(10)),
                _ => (wall, c, 0),
            })
            .collect();
    }

    pub fn hits(&self) -> &[(bool, CrackIn, u32)] {
        &self.seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::main;

    fn world_with(ty: u16) -> World {
        let mut w = World::new(100, 100);
        let t = w.tile_mut(10, 10);
        t.set_active(true);
        t.tile_type = ty;
        w
    }

    fn solid_type() -> u16 {
        (0..700u16).find(|&t| main::TILE_SOLID.has(t as u32) && !main::TILE_SOLID_TOP.has(t as u32) && t != 10 && !crate::tables::tile_sets::IS_A_TREE_TRUNK.has(t as u32)).unwrap()
    }

    #[test]
    fn a_solid_tile_cracks_by_damage_row() {
        let w = world_with(solid_type());
        let env = DrawEnv::default();
        for (damage, row) in [(19, -1), (20, 0), (45, 1), (60, 2), (99, 3)] {
            let mut out = Vec::new();
            draw_cracks(&w, &env, &[CrackIn { x: 10, y: 10, damage, crack_style: 2 }], false, &mut out);
            if row < 0 {
                assert!(out.is_empty());
            } else {
                assert_eq!(out.len(), 1);
                assert_eq!(out[0].src, [36, row * 18, 16, 16]);
                assert_eq!(out[0].pos, [160.0, 160.0]);
            }
        }
    }

    #[test]
    fn only_solid_tiles_jump_when_hit() {
        let env = DrawEnv::default();
        let hit = CrackIn { x: 10, y: 10, damage: 50, crack_style: 0 };
        let drawn = |w: &World, wall: bool, age: u32| {
            let (mut cracks, mut fresh) = (Vec::new(), Vec::new());
            draw_cracks(w, &env, &[hit], wall, &mut cracks);
            draw_fresh(w, &env, &[(wall, hit, age)], &mut fresh);
            (cracks.len(), fresh.len())
        };
        assert_eq!(drawn(&world_with(solid_type()), false, 3), (1, 2), "the block and its cracks");
        assert_eq!(drawn(&world_with(solid_type()), false, 10), (1, 0), "it is over");
        assert_eq!(drawn(&world_with(5), false, 3), (1, 0), "a tree has cracks only");
        let mut w = world_with(solid_type());
        w.tile_mut(10, 10).wall = 4;
        assert_eq!(drawn(&w, true, 3), (1, 0), "and so has a wall");
    }

    #[test]
    fn walls_and_missing_tiles_are_skipped() {
        let w = world_with(solid_type());
        let env = DrawEnv::default();
        let mut out = Vec::new();
        draw_cracks(&w, &env, &[CrackIn { x: 10, y: 10, damage: 50, crack_style: 0 }], true, &mut out);
        assert!(out.is_empty(), "no wall behind the tile");
        draw_cracks(&w, &env, &[CrackIn { x: 11, y: 10, damage: 50, crack_style: 0 }], false, &mut out);
        assert!(out.is_empty(), "no tile at 11,10");
    }
}
