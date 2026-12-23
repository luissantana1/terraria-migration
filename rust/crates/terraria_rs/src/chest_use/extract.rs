//! `ExtractinatorHelper.RollExtractinatorDrop` (pristine ExtractinatorHelper.cs, 525 lines): the extractinator's drop table, plan 72 10b-13. Every draw is a
//! `Main.rand` draw in vanilla's order, through the caller's closure (`next(lo, hi)` is `Main.rand.Next(lo, hi)`; `Next(n)` is `next(0, n)`).

/// The chlorophyte extractinator (tile 642).
const CHLOROPHYTE: i32 = 642;
/// `RollOreHardmode`; its first eight are `RollOreEarlymode`.
const ORES: [i32; 14] = [12, 11, 14, 13, 699, 700, 701, 702, 364, 1104, 365, 1105, 366, 1106];
/// The stack rolls of the gems, the amber and the ores.
const SMALL: [(i32, i32, i32); 5] = [(20, 0, 2), (30, 0, 3), (40, 0, 4), (50, 0, 5), (60, 0, 6)];

struct Roll<'a> {
    next: &'a mut dyn FnMut(i32, i32) -> i32,
    stack: i32,
}

impl Roll<'_> {
    fn one_in(&mut self, n: i32) -> bool {
        (self.next)(0, n) == 0
    }
    fn pick(&mut self, items: &[i32]) -> i32 {
        items[(self.next)(0, items.len() as i32) as usize]
    }
    /// One `if (Next(chance) == 0) stack += Next(lo, hi)` per row.
    fn grow(&mut self, rows: &[(i32, i32, i32)]) {
        for &(chance, lo, hi) in rows {
            if self.one_in(chance) {
                self.stack += (self.next)(lo, hi);
            }
        }
    }
    /// The two coin tables: the odds of platinum, gold and silver, the chance of each stack roll (platinum, gold, silver, copper), and platinum's rolls.
    fn coins(&mut self, odds: [i32; 3], chance: [i32; 4], platinum: (usize, i32)) -> i32 {
        if self.one_in(odds[0]) {
            self.grow(&vec![(chance[0], 0, platinum.1); platinum.0]);
            74
        } else if self.one_in(odds[1]) {
            let c = chance[1];
            self.grow(&[(c, 1, 21), (c, 1, 21), (c, 1, 21), (c, 1, 21), (c, 1, 20)]);
            73
        } else if self.one_in(odds[2]) {
            let c = chance[2];
            self.grow(&[(c, 5, 26), (c, 5, 26), (c, 5, 26), (c, 5, 25)]);
            72
        } else {
            let c = chance[3];
            self.grow(&[(c, 10, 26), (c, 10, 26), (c, 10, 26), (c, 10, 25)]);
            71
        }
    }
}

/// `(itemType, stack)` for the extraction mode of the item put in (`ItemID.Sets.ExtractinatorMode`) and the machine's tile type.
pub fn roll_drop(mode: i32, block: i32, hard_mode: bool, next: &mut dyn FnMut(i32, i32) -> i32) -> (i32, i32) {
    if mode == -1 {
        return (-1, 1);
    }
    let mut r = Roll { next, stack: 1 };
    // Modes 2 to 6 have one table each; the others (silt and slush 0, desert fossil 1) share the ore table.
    let ty = match mode {
        2 => {
            // The junk: `Next(n) != 1` each time.
            if (r.next)(0, 4) != 1 {
                2674
            } else if (r.next)(0, 3) != 1 {
                2006
            } else if (r.next)(0, 3) != 1 {
                2002
            } else {
                2675
            }
        }
        3 => {
            if block == CHLOROPHYTE && (r.next)(0, 10) == 1 {
                r.pick(&[4354, 4389, 4377, 5127, 4378])
            } else {
                r.pick(&[4349, 4350, 4351, 4352, 4353])
            }
        }
        // Mode 4 leaves the fossil chance (`num4`) at -1 as its case sets it.
        4 => {
            if r.one_in(50) {
                r.pick(&[62, 195, 194])
            } else {
                2
            }
        }
        5 => 1125,
        6 => 169,
        _ => ore_table(&mut r, mode == 1, block, hard_mode),
    };
    (ty, r.stack)
}

fn ore_table(r: &mut Roll, fossil: bool, block: i32, hard_mode: bool) -> i32 {
    if fossil && r.one_in(10) {
        r.grow(&[(5, 0, 2), (10, 0, 3), (15, 0, 4)]);
        return 3380;
    }
    if r.one_in(2) {
        return r.coins([12000, 800, 60], [14, 6, 4, 3], (3, 2));
    }
    if r.one_in(if fossil { 5000 / 3 } else { 5000 }) {
        return 1242;
    }
    if r.one_in(if fossil { 50 } else { 25 }) {
        let gem = r.pick(&[181, 180, 177, 179, 178, 182]);
        r.grow(&SMALL);
        return gem;
    }
    if r.one_in(if fossil { 20 } else { 50 }) {
        r.grow(&SMALL);
        return 999;
    }
    if r.one_in(3) {
        return r.coins([5000, 400, 30], [10, 5, 3, 2], (5, 3));
    }
    // Both ore draws happen for the chlorophyte extractinator in hard mode.
    let mut ore = r.pick(&ORES[..8]);
    if block == CHLOROPHYTE && hard_mode {
        ore = r.pick(&ORES);
    }
    r.grow(&SMALL);
    ore
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mode: i32, block: i32, hard: bool, script: &[i32]) -> ((i32, i32), Vec<(i32, i32)>) {
        let (mut k, mut asked) = (0, Vec::new());
        let out = roll_drop(mode, block, hard, &mut |lo, hi| {
            asked.push((lo, hi));
            k += 1;
            script.get(k - 1).copied().unwrap_or(hi - 1)
        });
        (out, asked)
    }

    #[test]
    fn no_mode_draws_nothing_and_the_fixed_modes_draw_nothing() {
        assert_eq!(run(-1, 219, false, &[]), ((-1, 1), vec![]));
        assert_eq!(run(5, 219, false, &[]), ((1125, 1), vec![]));
        assert_eq!(run(6, 219, false, &[]), ((169, 1), vec![]));
    }

    #[test]
    fn the_chlorophyte_machine_draws_both_ores_in_hard_mode() {
        let miss = [1, 1, 1, 1, 1, 7, 13];
        let (out, asked) = run(0, 642, true, &miss);
        assert_eq!(out, (1106, 1));
        assert_eq!(&asked[..7], &[(0, 2), (0, 5000), (0, 25), (0, 50), (0, 3), (0, 8), (0, 14)]);
        assert_eq!(run(0, 219, true, &miss[..6]).0, (702, 1));
    }

    #[test]
    fn the_desert_fossil_has_its_own_odds() {
        let (_, asked) = run(1, 219, false, &[]);
        assert_eq!(&asked[..5], &[(0, 10), (0, 2), (0, 1666), (0, 50), (0, 20)]);
        assert_eq!(run(1, 219, false, &[0, 0, 1, 0, 2, 0, 3]).0, (3380, 7));
    }
}
