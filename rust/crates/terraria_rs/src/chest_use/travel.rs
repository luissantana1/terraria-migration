//! `WorldGen.SpawnTravelNPC` (pristine WorldGen.cs): the Travelling Merchant arrives near a housed town NPC, out of every player's sight.
use super::wiring::intersects;
use super::*;

impl<E: Env> Do<'_, E> {
    /// Floor at (x, y) with three free rows above.
    fn standable(&mut self, x: i32, y: i32) -> bool {
        (self.ab(op::SOLID_TILE, x, y) != 0 || self.tile(x, y).solid_top)
            && (1..=3).all(|k| {
                let t = self.tile(x, y - k);
                !t.active || !t.solid || t.solid_top
            })
    }

    pub(super) fn spawn_travel_npc(&mut self) {
        if self.ab(op::TRAVEL_BLOCKED, 0, 0) != 0 {
            return;
        }
        let count = self.ab(op::MAX_NPCS, 0, 0);
        // Vanilla stops at the first merchant; every read here is free of effects.
        let mut npcs = Vec::with_capacity(count as usize);
        for i in 0..count {
            let mut a = [0; ARGS];
            let ty = self.0.op(op::NPC, i, 0, &mut a);
            if ty == 368 {
                return;
            }
            npcs.push((ty, a[0] & 1 != 0, a[0] & 2 != 0, (a[1], a[2])));
        }
        self.ab(op::TRAVEL_SHOP, 0, 0);
        npcs.retain(|n| n.0 != 0 && n.0 != 37 && n.1);
        let mut homes: Vec<(i32, i32)> = npcs.iter().filter(|n| !n.2).map(|n| n.3).collect();
        if homes.is_empty() {
            for n in &npcs {
                let mut a = [0; ARGS];
                if self.0.op(op::HAS_ROOM, n.0, 0, &mut a) != 0 {
                    homes.push((a[0], a[1]));
                }
            }
        }
        if homes.is_empty() {
            return;
        }
        let pick = self.ab(op::RAND_TO, homes.len() as i32, 0);
        let (home_x, best_y) = homes[pick as usize];
        let mut best_x = home_x;
        self.ab(op::SET_BEST, best_x, best_y);
        let (mut low, mut high) = (home_x, home_x);
        let mut x = home_x;
        while x > home_x - 10 && self.standable(x, best_y) {
            low = x;
            x -= 1;
        }
        x = home_x;
        while x < home_x + 10 && self.standable(x, best_y) {
            high = x;
            x += 1;
        }
        for m in 0..30 {
            let x = self.ab(op::RAND, low, high + 1);
            if if m < 20 { (x - home_x).abs() > 1 } else { x != home_x } {
                best_x = x;
                self.ab(op::SET_BEST, best_x, best_y);
                break;
            }
        }
        let (x, y) = self.out_of_sight(best_x, best_y);
        self.with(op::ARRIVE, x, y, &[best_x, best_y, (best_x - x).signum()]);
    }

    /// The nearest open floor above ground that no player's screen shows; without one, the last place looked at.
    fn out_of_sight(&mut self, best_x: i32, best_y: i32) -> (i32, i32) {
        let mut w = [0; ARGS];
        self.0.op(op::WORLD, 0, 0, &mut w);
        let surface = f64::from_bits(w[2] as u32 as u64 | (w[3] as u32 as u64) << 32);
        let (mut x, mut y) = (best_x, best_y);
        if f64::from(best_y) > surface {
            return (x, y);
        }
        for n in 20..500 {
            for side in [2, -2] {
                x = best_x + n * side;
                if x <= 10 || x >= w[0] - 10 {
                    continue;
                }
                let top = (best_y - n).max(10);
                // `(double)y < min(bestY + n, worldSurface)`
                let end = f64::from(best_y + n).min(surface).ceil() as i32;
                if top >= end {
                    continue;
                }
                let floor = self.with(op::FIRST_SOLID, x, top, &[end]);
                if floor == -1 {
                    y = end - 1;
                    continue;
                }
                y = floor;
                if (1..=3).any(|k| self.tile(x, y - k).liquid != 0) || self.with(op::SOLID_TILES, x - 1, x + 1, &[y - 3, y - 1]) != 0 {
                    continue;
                }
                let view = [x * 16 + 8 - w[4] / 2 - w[6], y * 16 + 8 - w[5] / 2 - w[7], w[4] + w[6] * 2, w[5] + w[7] * 2];
                let seen = (0..255).any(|p| {
                    let mut a = [0; ARGS];
                    self.0.op(op::PLAYER, p, 0, &mut a) != 0 && intersects([a[0], a[1], a[2], a[3]], view)
                });
                if !seen {
                    return (x, y);
                }
            }
        }
        (x, y)
    }
}
