//! Platform step 2 (PLATFORM_ARCHITECTURE §4.5): a uniform grid over NPC hitboxes for projectile × NPC collision.
//!
//! The grid is a sorted `(cell, slot)` array (no hash-map iteration), built by inserting slots in order, so the same
//! table always gives the same array. A query returns the slots whose hitbox shares a cell with the query rectangle, in
//! ascending slot order: the order of vanilla's serial `for (int i = 0; i < 200; i++)` loop, so immunity frames and
//! pierce counts behave the same when the caller visits only these slots.
//!
//! It is only a candidate filter: a slot it leaves out is one whose hitbox cannot intersect the rectangle. The caller
//! uses it only where collision is exactly "hitboxes intersect" (`damage_rect_only` in projectile.rs); every other
//! collider keeps the full scan.

/// Cell side in pixels (16 tiles): a little larger than most NPC hitboxes, so most NPCs sit in one to four cells.
pub const CELL: i32 = 256;

/// A rectangle `(x, y, width, height)` in pixels, as `DRect`.
pub type Rect = (i32, i32, i32, i32);

/// The grid of one NPC table.
#[derive(Clone, Debug, Default)]
pub struct NpcGrid {
    /// `(cell key, slot)`, sorted.
    entries: Vec<(u64, u16)>,
}

fn key(cx: i32, cy: i32) -> u64 {
    ((cx as u32 as u64) << 32) | (cy as u32 as u64)
}

/// The cells a rectangle covers (empty rectangles still cover their corner cell).
fn cells(r: Rect) -> (i32, i32, i32, i32) {
    let x1 = r.0 + r.2.max(1) - 1;
    let y1 = r.1 + r.3.max(1) - 1;
    (r.0.div_euclid(CELL), r.1.div_euclid(CELL), x1.div_euclid(CELL), y1.div_euclid(CELL))
}

impl NpcGrid {
    /// Build from `(slot, hitbox)` pairs, in slot order.
    pub fn build(boxes: impl IntoIterator<Item = (usize, Rect)>) -> Self {
        let mut entries = Vec::new();
        for (slot, r) in boxes {
            let (cx0, cy0, cx1, cy1) = cells(r);
            for cx in cx0..=cx1 {
                for cy in cy0..=cy1 {
                    entries.push((key(cx, cy), slot as u16));
                }
            }
        }
        entries.sort_unstable();
        NpcGrid { entries }
    }

    /// The slots that share a cell with `r`, ascending, each once.
    pub fn query(&self, r: Rect) -> Vec<usize> {
        let (cx0, cy0, cx1, cy1) = cells(r);
        let mut out = Vec::new();
        for cx in cx0..=cx1 {
            for cy in cy0..=cy1 {
                let k = key(cx, cy);
                let start = self.entries.partition_point(|e| e.0 < k);
                out.extend(self.entries[start..].iter().take_while(|e| e.0 == k).map(|e| e.1 as usize));
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// `Rectangle.Intersects` (strict: touching edges do not intersect).
pub fn intersects(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unified_random::UnifiedRandom;

    /// Generated corpus: for random NPC tables and query rectangles (negative coordinates, zero sizes and huge boxes
    /// included), every slot whose box intersects the query is a candidate, and candidates come out ascending.
    #[test]
    fn candidates_cover_brute_force() {
        let mut rng = UnifiedRandom::new(2024);
        let mut r = |lo: i32, hi: i32| rng.next_range(lo, hi).unwrap();
        for _ in 0..300 {
            let n = r(0, 200) as usize;
            let boxes: Vec<(usize, Rect)> = (0..n).map(|i| (i, (r(-2000, 20000), r(-2000, 20000), r(0, 600), r(0, 600)))).collect();
            let grid = NpcGrid::build(boxes.iter().copied());
            for _ in 0..50 {
                let q = (r(-2000, 20000), r(-2000, 20000), r(0, 1200), r(0, 1200));
                let got = grid.query(q);
                assert!(got.windows(2).all(|w| w[0] < w[1]));
                for &(i, b) in &boxes {
                    if intersects(q, b) {
                        assert!(got.binary_search(&i).is_ok(), "slot {i} box {b:?} query {q:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn same_table_same_grid() {
        let boxes = [(0, (10, 10, 20, 20)), (3, (300, 10, 20, 20)), (7, (255, 255, 2, 2))];
        let a = NpcGrid::build(boxes);
        let b = NpcGrid::build(boxes);
        assert_eq!(a.entries, b.entries);
        // A query returns every slot in the cells it touches: a superset, filtered later by the real intersection.
        assert_eq!(a.query((250, 250, 10, 10)), vec![0, 3, 7]);
        assert_eq!(a.query((600, 600, 10, 10)), Vec::<usize>::new());
        assert_eq!(a.query((300, 300, 10, 10)), vec![7]);
    }
}
