//! What is left of the sky: the ground is drawn over it and hides most of it, under the ground all of it. The sprites of the sky are cut to
//! the smallest box around the cells of the view that let it through; without such a cell none of it is drawn. The picture is the same.

use trs_render::Sprite;
use trs_world::draw::{DrawCmd, Tex};

/// Where a sheet of tiles or walls hides all that is behind: for each place (in steps of two texels) whether the 16 by 16 texels from there on are solid.
pub struct Solid {
    row: usize,
    whole: Vec<bool>,
}

impl Solid {
    /// `alpha` is asked for each texel of a sheet of this size.
    pub fn new(w: usize, h: usize, alpha: impl Fn(usize, usize) -> u8) -> Solid {
        let (row, rows) = (w / 2, h / 2);
        // How many solid pairs of texels lie to the right, then how many such rows of eight lie below.
        let mut right = vec![0u8; row * rows];
        for y in 0..rows {
            let mut n = 0u8;
            for x in (0..row).rev() {
                let solid = (0..4).all(|k| alpha(x * 2 + k % 2, y * 2 + k / 2) == 255);
                n = if solid { (n + 1).min(8) } else { 0 };
                right[y * row + x] = n;
            }
        }
        let mut whole = vec![false; row * rows];
        for x in 0..row {
            let mut n = 0;
            for y in (0..rows).rev() {
                n = if right[y * row + x] == 8 { n + 1 } else { 0 };
                whole[y * row + x] = n >= 8;
            }
        }
        Solid { row, whole }
    }

    /// Whether the 16 by 16 texels at a place are solid; a place between two steps counts as not.
    pub fn at(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x % 2 != 0 || y % 2 != 0 || x as usize / 2 >= self.row {
            return false;
        }
        self.whole.get(y as usize / 2 * self.row + x as usize / 2).copied().unwrap_or(false)
    }
}

/// The cells of a view, and which of them something solid lies over.
struct Cells {
    first: [i32; 2],
    size: [i32; 2],
    hidden: Vec<bool>,
}

impl Cells {
    fn hide(&mut self, x: i32, y: i32) {
        let (x, y) = (x - self.first[0], y - self.first[1]);
        if (0..self.size[0]).contains(&x) && (0..self.size[1]).contains(&y) {
            self.hidden[(y * self.size[0] + x) as usize] = true;
        }
    }

    /// Hides the cells that lie wholly under this draw, as far as its texture is solid there.
    fn draw(&mut self, c: &DrawCmd, solid: &dyn Fn(i32, i32) -> bool) {
        let [w, h] = c.size.unwrap_or([c.src[2] as f32, c.src[3] as f32]);
        let (x1, y1) = (((c.pos[0] + w) / 16.0).floor() as i32, ((c.pos[1] + h) / 16.0).floor() as i32);
        let from = |k: usize| ((c.pos[k] / 16.0).ceil() as i32).max(self.first[k]);
        let (x0, y0) = (from(0), from(1));
        for y in y0..y1.min(self.first[1] + self.size[1]) {
            for x in x0..x1.min(self.first[0] + self.size[0]) {
                let (dx, dy) = (x as f32 * 16.0 - c.pos[0], y as f32 * 16.0 - c.pos[1]);
                if dx.fract() == 0.0 && dy.fract() == 0.0 && solid(dx as i32, dy as i32) {
                    self.hide(x, y);
                }
            }
        }
    }
}

/// The box around what is seen of the sky, in pixels of the view as drawn; empty when nothing is. `cam` is the world's pixel at the top left, `view`
/// the size in the world's pixels, `black` from where to where a black ground lies over the sky (in the world's pixels from the top).
pub fn seen<'a>(cmds: &[DrawCmd], solid_of: &dyn Fn(Tex) -> Option<&'a Solid>, cam: [f32; 2], view: [f32; 2], zoom: f32, black: Option<[f32; 2]>) -> [f32; 4] {
    let first = cam.map(|v| (v / 16.0).floor() as i32);
    let size = [0, 1].map(|k| ((cam[k] + view[k]) / 16.0).ceil() as i32 - first[k]);
    if size[0] <= 0 || size[1] <= 0 {
        return [0.0, 0.0, view[0] * zoom, view[1] * zoom];
    }
    let mut cells = Cells { first, size, hidden: vec![false; (size[0] * size[1]) as usize] };
    let mut same: Option<(Tex, Option<&Solid>)> = None;
    for c in cmds {
        // A painted one, or one seen through, may leave something of the sky.
        let through = c.paint.is_some() || c.pieces.is_none() && (c.color[3] != 255 || c.corners.is_some_and(|cs| cs.iter().any(|k| k[3] != 255)));
        if through {
            continue;
        }
        if c.tex == Tex::BlackTile {
            cells.draw(c, &|_, _| true);
            continue;
        }
        if !matches!(c.tex, Tex::Tile(_) | Tex::Wall(_)) || c.size.is_some() {
            continue;
        }
        let solid = match same {
            Some((t, s)) if t == c.tex => s,
            _ => same.insert((c.tex, solid_of(c.tex))).1,
        };
        let Some(solid) = solid else { continue };
        let [sx, sy, sw, _] = c.src;
        cells.draw(c, &|dx, dy| solid.at(if c.flip_x { sx + sw - 16 - dx } else { sx + dx }, sy + dy));
    }
    let mut open: Option<[i32; 4]> = None;
    for (i, _) in cells.hidden.iter().enumerate().filter(|(_, h)| !**h) {
        let (x, y) = (i as i32 % size[0], i as i32 / size[0]);
        let top = ((first[1] + y) * 16) as f32 - cam[1];
        if black.is_some_and(|[from, to]| top.max(0.0) >= from && (top + 16.0).min(view[1]) <= to) {
            continue;
        }
        open = Some(open.map_or([x, y, x, y], |[a, b, c, d]| [a.min(x), b.min(y), c.max(x), d.max(y)]));
    }
    let Some([x0, y0, x1, y1]) = open else { return [0.0; 4] };
    // A pixel more on each side: the renderer rounds.
    let at = |k: usize, cell: i32, more: f32| ((((first[k] + cell) * 16) as f32 - cam[k]) * zoom + more).clamp(0.0, view[k] * zoom);
    let (l, t, r, b) = (at(0, x0, -1.0), at(1, y0, -1.0), at(0, x1 + 1, 1.0), at(1, y1 + 1, 1.0));
    [l, t, r - l, b - t]
}

/// Cuts the sky's sprites to the box ([`seen`]).
pub fn cut(sprites: &mut [Sprite], to: [f32; 4]) {
    sprites.iter_mut().for_each(|s| s.clip = Some(to));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(tex: Tex, x: i32, y: i32, src: [i32; 4]) -> DrawCmd {
        let back = if matches!(tex, Tex::Wall(_)) { 8.0 } else { 0.0 };
        DrawCmd { tex, src, pos: [x as f32 * 16.0 - back, y as f32 * 16.0 - back], color: [255; 4], flip_x: false, corners: None, size: None, paint: None, pieces: None }
    }

    #[test]
    fn the_sky_is_cut_to_the_cells_that_let_it_through() {
        // A sheet with a solid tile at (0, 0) and one with a hole in it at (18, 0); all of the wall's is solid.
        let tile = Solid::new(36, 18, |x, y| if (x, y) == (20, 5) { 0 } else { 255 });
        let wall = Solid::new(36, 36, |_, _| 255);
        let of = |t: Tex| match t {
            Tex::Tile(_) => Some(&tile),
            Tex::Wall(_) => Some(&wall),
            _ => None,
        };
        let see = |cmds: &[DrawCmd], black| seen(cmds, &of, [160.0, 160.0], [64.0, 48.0], 1.0, black);
        let mut all: Vec<DrawCmd> = (0..12).map(|i| cmd(Tex::Tile(0), 10 + i % 4, 10 + i / 4, [0, 0, 16, 16])).collect();
        assert_eq!(see(&all, None), [0.0; 4], "all solid: nothing of the sky is seen");
        all[5].src = [18, 0, 16, 16];
        assert_eq!(see(&all, None), [15.0, 15.0, 18.0, 18.0], "one cell with a hole");
        assert_eq!(see(&all, Some([16.0, 48.0])), [0.0; 4], "the black ground lies behind the hole");
        assert_eq!(see(&all, Some([20.0, 48.0])), [15.0, 15.0, 18.0, 18.0], "it hides only a part of the cell");
        all.push(cmd(Tex::Wall(1), 11, 11, [0, 0, 32, 32]));
        assert_eq!(see(&all, None), [0.0; 4], "a wall behind it");
        all[12].color[3] = 200;
        assert_eq!(see(&all, None), [15.0, 15.0, 18.0, 18.0], "a wall that is seen through");
        assert_eq!(see(&[], None), [0.0, 0.0, 64.0, 48.0], "open sky");
    }
}
