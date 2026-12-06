//! The atlas packer (PLATFORM_ARCHITECTURE.md §6.4): shelves on square pages, tallest first per batch. Backend
//! independent; `trs_render_vk` keeps one per atlas. Textures arrive already padded (extruded) by the asset thread.

/// Where a texture went: its page and the top-left corner of its padded rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub page: u32,
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Debug)]
struct Shelf {
    y: u32,
    height: u32,
    x: u32,
}

/// Shelves per page, filled left to right; a new shelf opens below the last one when a texture does not fit on any
/// open shelf. Deterministic: the same sizes in the same order give the same placements.
#[derive(Clone, Debug)]
pub struct Packer {
    size: u32,
    pages: Vec<Vec<Shelf>>,
}

impl Packer {
    pub fn new(page_size: u32) -> Self {
        Self { size: page_size, pages: Vec::new() }
    }

    pub fn page_size(&self) -> u32 {
        self.size
    }

    pub fn page_count(&self) -> u32 {
        self.pages.len() as u32
    }

    /// Places one `w` × `h` rectangle (already padded). `None` when it is larger than a page.
    pub fn place(&mut self, w: u32, h: u32) -> Option<Placement> {
        if w == 0 || h == 0 || w > self.size || h > self.size {
            return None;
        }
        for (page, shelves) in self.pages.iter_mut().enumerate() {
            if let Some(p) = place_on(shelves, self.size, w, h) {
                return Some(Placement { page: page as u32, ..p });
            }
        }
        let mut shelves = Vec::new();
        let p = place_on(&mut shelves, self.size, w, h).expect("fits an empty page");
        self.pages.push(shelves);
        Some(Placement { page: self.pages.len() as u32 - 1, ..p })
    }

    /// Places a batch tallest first (better shelves), returning placements in the input order.
    pub fn place_batch(&mut self, sizes: &[(u32, u32)]) -> Vec<Option<Placement>> {
        let mut order: Vec<usize> = (0..sizes.len()).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(sizes[i].1), std::cmp::Reverse(sizes[i].0), i));
        let mut out = vec![None; sizes.len()];
        for i in order {
            out[i] = self.place(sizes[i].0, sizes[i].1);
        }
        out
    }
}

fn place_on(shelves: &mut Vec<Shelf>, size: u32, w: u32, h: u32) -> Option<Placement> {
    // The lowest shelf that is tall enough and has room, preferring the tightest fit.
    let mut best: Option<usize> = None;
    for (i, s) in shelves.iter().enumerate() {
        if s.height >= h && size - s.x >= w && best.is_none_or(|b| s.height < shelves[b].height) {
            best = Some(i);
        }
    }
    if let Some(i) = best {
        let s = &mut shelves[i];
        let p = Placement { page: 0, x: s.x, y: s.y };
        s.x += w;
        return Some(p);
    }
    let y = shelves.last().map_or(0, |s| s.y + s.height);
    if size - y < h {
        return None;
    }
    shelves.push(Shelf { y, height: h, x: w });
    Some(Placement { page: 0, x: 0, y })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps(a: (Placement, u32, u32), b: (Placement, u32, u32)) -> bool {
        a.0.page == b.0.page && a.0.x < b.0.x + b.1 && b.0.x < a.0.x + a.1 && a.0.y < b.0.y + b.2 && b.0.y < a.0.y + a.2
    }

    /// A small xorshift so the test needs no dependency.
    fn sizes(n: usize, seed: u64, max: u32) -> Vec<(u32, u32)> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                let mut next = || {
                    s ^= s << 13;
                    s ^= s >> 7;
                    s ^= s << 17;
                    (s % max as u64) as u32 + 1
                };
                (next(), next())
            })
            .collect()
    }

    #[test]
    fn no_overlap_and_in_bounds() {
        for seed in 1..20u64 {
            let sizes = sizes(300, seed, 300);
            let mut p = Packer::new(1024);
            let got = p.place_batch(&sizes);
            let placed: Vec<_> = got.iter().zip(&sizes).map(|(p, &(w, h))| (p.unwrap(), w, h)).collect();
            for (i, a) in placed.iter().enumerate() {
                assert!(a.0.x + a.1 <= 1024 && a.0.y + a.2 <= 1024, "out of bounds");
                for b in &placed[i + 1..] {
                    assert!(!overlaps(*a, *b), "overlap {a:?} {b:?}");
                }
            }
            assert!(p.page_count() >= 1);
        }
    }

    #[test]
    fn deterministic_and_rejects_too_big() {
        let s = sizes(200, 7, 500);
        let a = Packer::new(2048).place_batch(&s);
        let b = Packer::new(2048).place_batch(&s);
        assert_eq!(a, b);
        let mut p = Packer::new(64);
        assert_eq!(p.place(65, 1), None);
        assert_eq!(p.place(0, 1), None);
        assert_eq!(p.place(64, 64), Some(Placement { page: 0, x: 0, y: 0 }));
        assert_eq!(p.place(1, 1), Some(Placement { page: 1, x: 0, y: 0 }));
    }

    #[test]
    fn shelves_fill_before_new_pages() {
        let mut p = Packer::new(100);
        // Ten 10×10 on one shelf, then a second shelf.
        for i in 0..10 {
            assert_eq!(p.place(10, 10), Some(Placement { page: 0, x: i * 10, y: 0 }));
        }
        assert_eq!(p.place(10, 10), Some(Placement { page: 0, x: 0, y: 10 }));
        // A short one goes onto the tightest shelf with room.
        assert_eq!(p.place(5, 5), Some(Placement { page: 0, x: 10, y: 10 }));
    }
}
