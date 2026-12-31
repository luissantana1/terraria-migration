//! `Main.DrawWires` (Main.cs 59516-59718): the four wire colours and the actuators over the world, when the player holds a mechanical item
//! or wears the wire display accessory. The wire sheet is `Images/WiresNew`, the actuator `Images/Actuator`. Not ported: the special
//! rectangle of tile 423's third frame (`DrawWiresSpecialTiles`, `Utils.DrawRectangle`).

use super::{color_mul, Area, DrawCmd, DrawEnv, Tex};
use crate::{Tile, World};

/// What `DrawWires` reads from the player and the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireIn {
    /// `WiresUI.Settings.HideWires` (the held item is the wire hider, 3620): the actuators draw at half alpha, the wires not at all.
    pub hide_wires: bool,
    /// `builderAccStatus[4..=7]` (the four wires) and `[9]` (actuators), or 1 for all when `InfoAccMechShowWires` is off. 0 white,
    /// 1 lit, 2 half, 3 hidden.
    pub status: [i32; 5],
    /// `NPC.downedGolemBoss` (`CanShowWireStuffHere`).
    pub downed_golem: bool,
}

/// `Player.CanShowWireStuffHere`.
fn can_show(w: &World, i: &WireIn, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= w.width as i32 || y >= w.height as i32 {
        return false;
    }
    // `Main.dualDungeonsSeed` and the temple's window walls (`WallIsInStyle`) are not ported: only the lihzahrd wall hides wires.
    if !i.downed_golem && w.tile(x, y).wall == 87 {
        return false;
    }
    true
}

fn status_color(status: i32, c: [u8; 4]) -> [u8; 4] {
    match status {
        0 => [255, 255, 255, 255],
        2 => color_mul(c, 0.5),
        3 => [0, 0, 0, 0],
        _ => c,
    }
}

fn wire_bit(t: &Tile, ch: usize) -> bool {
    match ch {
        0 => t.wire(),
        1 => t.wire2(),
        2 => t.wire3(),
        _ => t.wire4(),
    }
}

/// Appends the wire and actuator draws of `area`.
pub fn draw_wires(w: &World, env: &DrawEnv, area: Area, i: &WireIn, out: &mut Vec<DrawCmd>) {
    let show_wires = !i.hide_wires;
    let actuator_alpha = if i.hide_wires { 0.5 } else { 1.0 };
    let cmd = |tex: Tex, src: [i32; 4], pos: [f32; 2], color: [u8; 4]| DrawCmd { pieces: None, paint: None, tex, src, pos, color, flip_x: false, corners: None, size: None };
    for y in area.y0..area.y1 {
        for x in area.x0..area.x1 {
            let t = w.tile(x, y);
            let (mut left, mut right, mut up, mut down) = (false, false, false, false);
            let mut num7 = 0.0f32;
            if show_wires && can_show(w, i, x, y) {
                let mut base = 0;
                if t.active() {
                    if t.tile_type == 424 {
                        base += match t.frame_x as i32 / 18 {
                            0 => 72,
                            1 => 144,
                            2 => 216,
                            _ => 0,
                        };
                    } else if t.tile_type == 445 {
                        base += 72;
                    }
                }
                let pos = [x as f32 * 16.0, y as f32 * 16.0];
                for ch in 0..4usize {
                    if !wire_bit(t, ch) {
                        continue;
                    }
                    num7 += 1.0;
                    let (mut l2, mut r2, mut u2, mut d2, mut joint) = (false, false, false, false, false);
                    let mut sx = 0;
                    if wire_bit(w.tile(x, y - 1), ch) {
                        sx += 18;
                        u2 = true;
                        if ch > 0 && up {
                            joint = true;
                        }
                    }
                    if wire_bit(w.tile(x + 1, y), ch) {
                        sx += 36;
                        r2 = true;
                        if ch > 0 && right {
                            joint = true;
                        }
                    }
                    if wire_bit(w.tile(x, y + 1), ch) {
                        sx += 72;
                        d2 = true;
                        if ch > 0 && down {
                            joint = true;
                        }
                    }
                    if wire_bit(w.tile(x - 1, y), ch) {
                        sx += 144;
                        l2 = true;
                        if ch > 0 && left {
                            joint = true;
                        }
                    }
                    if ch == 0 {
                        // The first wire sets the neighbour flags the later ones test, and draws plain.
                        up = u2;
                        right = r2;
                        down = d2;
                        left = l2;
                    } else if num7 > 1.0 {
                        joint = true;
                    }
                    let sy = base + 18 * ch as i32;
                    let c = status_color(i.status[ch], env.light(x, y));
                    if c == [0, 0, 0, 0] {
                        num7 -= 1.0;
                        continue;
                    }
                    if ch == 0 {
                        out.push(cmd(Tex::WireNew, [sx, sy, 16, 16], pos, c));
                    } else {
                        out.push(cmd(Tex::WireNew, [sx, sy, 16, 16], pos, color_mul(c, 1.0 / num7)));
                        if u2 {
                            if joint && !up {
                                out.push(cmd(Tex::WireNew, [18, sy, 16, 6], pos, c));
                            }
                            up = true;
                        }
                        if d2 {
                            if joint && !down {
                                out.push(cmd(Tex::WireNew, [72, sy + 10, 16, 6], [pos[0], pos[1] + 10.0], c));
                            }
                            down = true;
                        }
                        if r2 {
                            if joint && !right {
                                out.push(cmd(Tex::WireNew, [46, sy, 6, 16], [pos[0] + 10.0, pos[1]], c));
                            }
                            right = true;
                        }
                        if l2 {
                            if joint && !left {
                                out.push(cmd(Tex::WireNew, [144, sy, 6, 16], pos, c));
                            }
                            left = true;
                        }
                    }
                }
            }
            if t.actuator() {
                let light = env.light(x, y);
                if (light[0] as u32 + light[1] as u32 + light[2] as u32 > 0) || i.status[4] == 0 {
                    let c = status_color(i.status[4], light);
                    out.push(cmd(Tex::Actuator, [0, 0, 16, 16], [x as f32 * 16.0, y as f32 * 16.0], color_mul(c, actuator_alpha)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> WireIn {
        WireIn { hide_wires: false, status: [1; 5], downed_golem: true }
    }

    fn run(w: &World, i: &WireIn) -> Vec<DrawCmd> {
        let mut out = Vec::new();
        draw_wires(w, &DrawEnv::default(), Area { x0: 5, x1: 20, y0: 5, y1: 20 }, i, &mut out);
        out
    }

    #[test]
    fn a_red_wire_picks_its_sheet_cell_by_neighbours() {
        let mut w = World::new(100, 100);
        w.tile_mut(10, 10).set_wire(true);
        w.tile_mut(11, 10).set_wire(true);
        let out = run(&w, &input());
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].src, [36, 0, 16, 16], "the right neighbour adds 36");
        assert_eq!(out[1].src, [144, 0, 16, 16], "the left neighbour adds 144");
    }

    #[test]
    fn a_second_colour_draws_dimmed_by_the_wire_count() {
        let mut w = World::new(100, 100);
        w.tile_mut(10, 10).set_wire(true);
        w.tile_mut(10, 10).set_wire2(true);
        let out = run(&w, &input());
        assert_eq!(out.len(), 2);
        assert_eq!(out[1].src[1], 18);
        assert_eq!(out[1].color, [127, 127, 127, 127]);
    }

    #[test]
    fn the_hider_draws_actuators_at_half_and_no_wires() {
        let mut w = World::new(100, 100);
        w.tile_mut(10, 10).set_wire(true);
        w.tile_mut(12, 10).set_actuator(true);
        let mut i = input();
        i.hide_wires = true;
        let out = run(&w, &i);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].tex, Tex::Actuator);
        assert_eq!(out[0].color, [127, 127, 127, 127]);
    }

    #[test]
    fn a_hidden_status_draws_nothing() {
        let mut w = World::new(100, 100);
        w.tile_mut(10, 10).set_wire(true);
        let mut i = input();
        i.status[0] = 3;
        assert!(run(&w, &i).is_empty());
    }
}
