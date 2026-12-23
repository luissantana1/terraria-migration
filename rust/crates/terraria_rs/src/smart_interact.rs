//! `Player.SmartInteractLookup` with the smart interact system (pristine Player.cs 17488 and GameContent/ObjectInteractions/: SmartInteractSystem, the potion
//! of return, projectile, NPC and tile providers, BlockBecauseYouAreOverAnImportantTile), plan 72 10b-5. The host packs the player's values and the few
//! rows the providers read; the tiles come from the native grid. Vanilla's only caller sets `FullInteraction`, so it is not an input.

/// `Rectangle` (XNA): x, y, width, height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn right(self) -> i32 {
        self.x.wrapping_add(self.w)
    }
    fn bottom(self) -> i32 {
        self.y.wrapping_add(self.h)
    }
    fn intersects(self, o: Rect) -> bool {
        o.x < self.right() && self.x < o.right() && o.y < self.bottom() && self.y < o.bottom()
    }
    /// `Utils.ClosestPointInRect`.
    fn closest(self, p: [f32; 2]) -> [f32; 2] {
        let axis = |v: f32, lo: i32, hi: i32| {
            let v = if v < lo as f32 { lo as f32 } else { v };
            if v > hi as f32 { hi as f32 } else { v }
        };
        [axis(p[0], self.x, self.right()), axis(p[1], self.y, self.bottom())]
    }
    /// `Utils.Distance(Rectangle, Vector2)`.
    fn distance(self, p: [f32; 2]) -> f32 {
        let (l, t, r, b) = (self.x as f32, self.y as f32, self.right() as f32, self.bottom() as f32);
        let (w, h) = (self.w as f32, self.h as f32);
        // `FloatIntersect` with an empty second rectangle.
        if !(l > p[0] || t > p[1] || l + w < p[0] || t + h < p[1]) {
            return 0.0;
        }
        if p[0] >= l && p[0] <= r {
            return if p[1] < t { t - p[1] } else { p[1] - b };
        }
        if p[1] >= t && p[1] <= b {
            return if p[0] < l { l - p[0] } else { p[0] - r };
        }
        let corner = [if p[0] < l { l } else { r }, if p[1] < t { t } else { b }];
        dist(p, corner)
    }
}

/// `Vector2.Distance`.
fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    let (x, y) = (a[0] - b[0], a[1] - b[1]);
    f64::from(x * x + y * y).sqrt() as f32
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub ty: i32,
    pub active: bool,
    pub fx: i32,
    pub fy: i32,
}

/// Tile kind bits, one byte per tile type.
pub mod kind {
    /// `Recipe.TileUsedInRecipes`, `TileID.Sets.CountsAsWaterForCrafting` or `Campfires`: always a target.
    pub const TARGET: u8 = 1;
    pub const CAMPFIRE: u8 = 2;
    /// `TileID.Sets.DisableSmartInteract`.
    pub const DISABLE: u8 = 4;
}

/// The facts word.
pub mod fact {
    /// `UILinkPointNavigator.InUse || (UsingGamepad && HoveringOverAnNPC)`: clears a list that the caller's clear has emptied already (kept for the record).
    pub const NAVIGATOR: i32 = 1;
    /// `PlayerInput.SettingsForUI.ShowGamepadHints`.
    pub const HINTS: i32 = 2;
    /// `Main.SmartCursorIsUsed`.
    pub const SMART_CURSOR: i32 = 4;
    /// `!Main.mouseItem.IsAir`.
    pub const MOUSE_ITEM: i32 = 8;
    /// `PotionOfReturnHelper.TryGetGateHitbox`.
    pub const GATE: i32 = 16;
    /// `Main.tile[tileTargetX, tileTargetY] == null`.
    pub const TARGET_NULL: i32 = 32;
    /// `HasItem(1293)` (the lihzahrd power cell) and `HasItem(949)` (a snowball).
    pub const POWER_CELL: i32 = 64;
    pub const SNOWBALL: i32 = 128;
    /// `!fastForwardTimeToDawn && (netMode == 1 || sundialCooldown == 0)`, and the moondial's.
    pub const SUNDIAL: i32 = 256;
    pub const MOONDIAL: i32 = 512;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Input {
    pub facts: i32,
    pub max_tiles: [i32; 2],
    /// `Player.tileRangeX`, `tileRangeY`.
    pub range: [i32; 2],
    pub target: [i32; 2],
    pub position: [f32; 2],
    pub size: [i32; 2],
    /// `ReverseGravitySupport(MouseScreen) + screenPosition`.
    pub mouse: [f32; 2],
    pub gate: Rect,
}

/// What wins, and the statics the lookup leaves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// `SmartInteractShowingGenuine`, `ShowingFake`, `PotionOfReturn`.
    pub genuine: bool,
    pub fake: bool,
    pub potion: bool,
    pub npc: i32,
    pub projectile: i32,
    /// `SmartInteractX`, `Y`.
    pub tile: [i32; 2],
    /// `TileInteractionLX`, `LY`, `HX`, `HY`.
    pub region: [i32; 4],
    pub coords: Vec<[i32; 2]>,
    pub selected: Vec<[i32; 2]>,
}

impl Default for Output {
    fn default() -> Self {
        Output { genuine: false, fake: false, potion: false, npc: -1, projectile: -1, tile: [-1; 2], region: [-1; 4], coords: Vec::new(), selected: Vec::new() }
    }
}

#[derive(Clone, Copy)]
enum Win {
    Potion,
    Projectile(i32),
    Npc(i32),
    Tile { strict: bool, at: [i32; 2] },
}

/// The tile types `FillPotentialTargetTiles` lists beside the recipe, water and campfire ones.
fn listed(ty: i32) -> bool {
    matches!(ty, 10 | 11 | 21 | 29 | 55 | 79 | 85 | 88 | 89 | 97 | 102 | 104 | 125 | 132 | 136 | 139 | 144 | 207 | 209 | 216 | 287 | 335 | 338 | 354 | 377
        | 386..=389 | 410 | 411 | 425 | 441 | 455 | 463 | 464 | 467 | 468 | 470 | 475 | 480 | 487 | 491 | 494 | 509..=511 | 573 | 597 | 621 | 657 | 658
        | 699 | 720 | 721 | 725 | 733)
}

/// Width, height (tiles) and the frame's extra pixels per style of an interactable tile; `None` for the others.
fn shape(ty: i32) -> Option<(i32, i32, i32)> {
    Some(match ty {
        136 | 144 | 494 => (1, 1, 0),
        216 | 338 => (1, 2, 2),
        15 | 497 => (1, 2, 4),
        10 => (1, 3, 0),
        388 | 389 => (1, 5, 2),
        16 | 18 | 29 | 134 | 387 => (2, 1, 2),
        21 | 55 | 85 | 94 | 96 | 97 | 125 | 132 | 172 | 287 | 335 | 386 | 411 | 425 | 441 | 467 | 468 | 573 | 621 | 622 => (2, 2, 2),
        79 | 139 | 510 | 511 => (2, 2, 0),
        11 | 356 | 410 | 470 | 480 | 509 | 657 | 658 | 663 | 720 | 721 | 725 => (2, 3, 0),
        207 => (2, 4, 0),
        104 => (2, 5, 2),
        88 => (3, 1, 0),
        14 | 17 | 26 | 77 | 86 | 89 | 114 | 133 | 217 | 218 | 237 | 377 | 469 => (3, 2, 2),
        106 | 220 | 228 | 243 | 247 | 283 | 300..=308 | 355 | 412 | 499 => (3, 3, 2),
        354 | 455 | 491 | 733 => (3, 3, 0),
        487 => (4, 2, 0),
        212 => (4, 3, 2),
        209 => (4, 3, 0),
        101 | 102 | 463 | 475 | 597 => (3, 4, 2),
        699 => (4, 4, 2),
        464 => (5, 4, 2),
        _ => return None,
    })
}

fn inside(p: [i32; 2], lo: [i32; 2], hi: [i32; 2]) -> bool {
    p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1]
}

/// The nearest row to the mouse and its distance; the first touching one ends the search. Rows are (index, hitbox).
fn nearest(rows: impl Iterator<Item = (i32, Rect)>, mouse: [f32; 2]) -> Option<(i32, f32)> {
    let mut best: Option<(i32, f32)> = None;
    for (i, r) in rows {
        let d = r.distance(mouse);
        if best.is_none_or(|b| b.1 > d) {
            best = Some((i, d));
        }
        if d == 0.0 {
            return Some((i, 0.0));
        }
    }
    best
}

/// `npcs`: the active town NPCs; `projectiles`: the active ones of `GetListOfProjectilesToInteractWithHack`, each in vanilla's order.
pub fn lookup(i: &Input, npcs: &[(i32, Rect)], projectiles: &[(i32, Rect)], kinds: &[u8], tile: &dyn Fn(i32, i32) -> Tile) -> Output {
    let mut out = Output::default();
    let is = |f: i32| i.facts & f != 0;
    if (!is(fact::HINTS) && !is(fact::SMART_CURSOR)) || is(fact::MOUSE_ITEM) {
        return out;
    }
    let kind_of = |ty: i32| usize::try_from(ty).ok().and_then(|k| kinds.get(k)).copied().unwrap_or(0);
    // `TileReachCheckSettings.Simple`: the reach is 20 at most.
    let reach = i.range.map(|r| r.min(20));
    let mut lo = [0; 2];
    let mut hi = [0; 2];
    for k in 0..2 {
        lo[k] = (i.position[k] / 16.0) as i32 - reach[k];
        hi[k] = f64::from((i.position[k] + i.size[k] as f32) / 16.0).ceil() as i32 - 1 + reach[k];
    }
    // `GetWorldRegion`, before the lookup's clamps.
    let world = Rect { x: lo[0] * 16, y: lo[1] * 16, w: hi[0] * 16 + 15 - lo[0] * 16, h: hi[1] * 16 + 15 - lo[1] * 16 };
    for k in 0..2 {
        let clamp = |v: i32| if v > i.max_tiles[k] - 10 { i.max_tiles[k] - 10 } else if v < 10 { 10 } else { v };
        (lo[k], hi[k]) = (clamp(lo[k]), clamp(hi[k]));
    }
    let strict = is(fact::HINTS) && !is(fact::SMART_CURSOR);
    let [tx, ty] = i.target;
    if tx < 10 || tx >= i.max_tiles[0] - 10 || ty < 10 || ty >= i.max_tiles[1] - 10 || is(fact::TARGET_NULL) {
        return out;
    }
    let t = tile(tx, ty);
    if t.active && kind_of(t.ty) & kind::DISABLE != 0 {
        return out;
    }

    let mut best: Option<(f32, Win)> = None;
    // Each provider in vanilla's order; a candidate at distance 0 ends the round, and the first of equal ones wins.
    let mut offer = |c: Option<(f32, Win)>| -> bool {
        let Some(c) = c else { return false };
        if best.is_none_or(|b| b.0 > c.0) {
            best = Some(c);
        }
        c.0 == 0.0
    };
    let gate = is(fact::GATE).then(|| i.gate.closest(i.mouse)).and_then(|p| {
        let at = [(p[0] as i32) >> 4, (p[1] as i32) >> 4];
        inside(at, lo, hi).then(|| (dist(p, i.mouse), Win::Potion))
    });
    let mut done = offer(gate);
    let touching = |c: Option<(i32, f32)>| c.filter(|c| !strict || c.1 == 0.0);
    done = done || offer(touching(nearest(projectiles.iter().copied(), i.mouse)).map(|c| (c.1, Win::Projectile(c.0))));
    done = done || offer(touching(nearest(npcs.iter().copied().filter(|n| n.1.intersects(world)), i.mouse)).map(|c| (c.1, Win::Npc(c.0))));
    if !done {
        offer(tiles(i, lo, hi, strict, &kind_of, tile, &mut out));
    }
    match best {
        None => {}
        Some((_, Win::Potion)) => (out.potion, out.genuine) = (true, true),
        Some((_, Win::Projectile(n))) => (out.projectile, out.genuine) = (n, true),
        Some((_, Win::Npc(n))) => (out.npc, out.genuine) = (n, true),
        Some((_, Win::Tile { strict, at })) => {
            out.tile = at;
            if strict {
                out.fake = !out.coords.is_empty();
            } else {
                out.genuine = true;
            }
            // The provider widens the region by 10, the winner by 10 again.
            out.region = [lo[0] - 20, lo[1] - 20, hi[0] + 20, hi[1] + 20];
        }
    }
    out
}

/// `TileSmartInteractCandidateProvider.ProvideCandidate`; fills `coords` and `selected` whoever wins.
fn tiles(i: &Input, lo: [i32; 2], hi: [i32; 2], strict: bool, kind_of: &dyn Fn(i32) -> u8, tile: &dyn Fn(i32, i32) -> Tile, out: &mut Output) -> Option<(f32, Win)> {
    let is = |f: i32| i.facts & f != 0;
    // `IsWithinSnappngRangeToTile(x, y, 40)`: from the tile's centre to (Center.X, Bottom.Y - 16).
    let feet = [i.position[0] + i.size[0] as f32 / 2.0, i.position[1] + i.size[1] as f32 - 16.0];
    let mut targets = Vec::new();
    for x in lo[0]..=hi[0] {
        for y in lo[1]..=hi[1] {
            let t = tile(x, y);
            let wanted = t.active
                && (kind_of(t.ty) & kind::TARGET != 0
                    || match t.ty {
                        15 | 497 => dist([(x * 16 + 8) as f32, (y * 16 + 8) as f32], feet) <= 40.0,
                        237 => is(fact::POWER_CELL),
                        212 => is(fact::SNOWBALL),
                        356 => is(fact::SUNDIAL),
                        663 => is(fact::MOONDIAL),
                        ty => listed(ty),
                    });
            if wanted {
                targets.push(([x, y], t));
            }
        }
    }
    // The last of the nearest targets.
    let mut near: Option<(f32, [i32; 2])> = None;
    for &(p, _) in &targets {
        let d = dist([p[0] as f32 * 16.0 + 8.0, p[1] as f32 * 16.0 + 8.0], i.mouse);
        if near.is_none_or(|n| d <= n.0) {
            near = Some((d, p));
        }
    }
    let aim = near.map(|n| n.1).filter(|&p| inside(p, lo, hi)).unwrap_or([-1; 2]);
    let point = i.mouse.map(|v| (v as i32) >> 4);
    let mut under = None;
    let mut found = false;
    let mut seen = std::collections::HashSet::new();
    for &(p, t) in &targets {
        let Some((w, h, extra)) = (if kind_of(t.ty) & kind::CAMPFIRE != 0 { Some((3, 2, shape(t.ty).map_or(2, |s| s.2))) } else { shape(t.ty) }) else { continue };
        let a = [p[0] - t.fx % (18 * w) / 18, p[1] - t.fy % (18 * h + extra) / 18];
        let b = [a[0] + w - 1, a[1] + h - 1];
        if inside(point, a, b) {
            under = Some(point);
        }
        let chosen = !found && inside(aim, a, b);
        for x in a[0]..=b[0] {
            for y in a[1]..=b[1] {
                if seen.insert([x, y]) {
                    if chosen {
                        out.selected.push([x, y]);
                    }
                    out.coords.push([x, y]);
                }
            }
        }
        found |= chosen;
    }
    if strict {
        return under.map(|at| (0.0, Win::Tile { strict, at }));
    }
    (aim != [-1; 2]).then(|| {
        let r = Rect { x: aim[0] * 16, y: aim[1] * 16, w: 16, h: 16 };
        (dist(r.closest(i.mouse), i.mouse), Win::Tile { strict, at: aim })
    })
}

/// The words before the two point lists: genuine, fake, potion, npc, projectile, x, y, LX, LY, HX, HY, coords count, selected count.
const HEAD: usize = 13;

/// The lookup over the native tile grid, or over `tiles` (type, active, frameX, frameY per tile, x-major, `max_tiles` in size) when it is not null.
/// Rows are five ints: index, x, y, width, height. Returns the words written, -1 bad argument, -2 no grid, -3 `out` too small.
///
/// # Safety
/// Each pointer is null with a count of 0, or points at that many values (`rows` at 5 per NPC, then 5 per projectile).
#[no_mangle]
pub unsafe extern "C" fn trs_smart_interact(input: *const Input, rows: *const i32, npcs: i32, projectiles: i32, kinds: *const u8, n_kinds: i32, tiles: *const i32, out: *mut i32, cap: i32) -> i32 {
    crate::guard(|| {
        if input.is_null() || out.is_null() || kinds.is_null() || n_kinds < 0 || npcs < 0 || projectiles < 0 || (rows.is_null() && npcs + projectiles > 0) || cap < HEAD as i32 {
            return -1;
        }
        // SAFETY: the caller's contract, checked for null above.
        let (i, rows, kinds, out) = unsafe {
            let n = 5 * (npcs + projectiles) as usize;
            let rows: &[i32] = if n == 0 { &[] } else { std::slice::from_raw_parts(rows, n) };
            (&*input, rows, std::slice::from_raw_parts(kinds, n_kinds as usize), std::slice::from_raw_parts_mut(out, cap as usize))
        };
        let rows: Vec<(i32, Rect)> = rows.chunks_exact(5).map(|r| (r[0], Rect { x: r[1], y: r[2], w: r[3], h: r[4] })).collect();
        let (n, p) = rows.split_at(npcs as usize);
        let r = if tiles.is_null() {
            let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
            let Some(g) = lock.as_ref() else { return -2 };
            lookup(i, n, p, kinds, &|x, y| {
                if x < 0 || y < 0 || y as usize >= g.height {
                    return Tile::default();
                }
                g.records.get(x as usize * g.height + y as usize).map_or(Tile::default(), |t| Tile {
                    ty: t.tile_type as i32,
                    active: t.present != 0 && t.s_header & 0x20 != 0,
                    fx: t.frame_x as i32,
                    fy: t.frame_y as i32,
                })
            })
        } else {
            let [w, h] = i.max_tiles;
            lookup(i, n, p, kinds, &|x, y| {
                if x < 0 || y < 0 || x >= w || y >= h {
                    return Tile::default();
                }
                // SAFETY: inside the caller's w x h table.
                let t = unsafe { std::slice::from_raw_parts(tiles.add(4 * (x * h + y) as usize), 4) };
                Tile { ty: t[0], active: t[1] != 0, fx: t[2], fy: t[3] }
            })
        };
        let len = HEAD + 2 * (r.coords.len() + r.selected.len());
        if len > out.len() {
            return -3;
        }
        let head = [r.genuine as i32, r.fake as i32, r.potion as i32, r.npc, r.projectile, r.tile[0], r.tile[1], r.region[0], r.region[1], r.region[2], r.region[3], r.coords.len() as i32, r.selected.len() as i32];
        for (o, v) in out.iter_mut().zip(head.into_iter().chain(r.coords.into_iter().flatten()).chain(r.selected.into_iter().flatten())) {
            *o = v;
        }
        len as i32
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> Input {
        Input { facts: fact::SMART_CURSOR, max_tiles: [400, 300], range: [5, 4], target: [100, 100], position: [1600.0, 1600.0], size: [20, 42], mouse: [1650.0, 1620.0], gate: Rect::default() }
    }

    /// A chest (type 21) with its top left at (103, 101).
    fn chest(x: i32, y: i32) -> Tile {
        if (103..=104).contains(&x) && (101..=102).contains(&y) {
            Tile { ty: 21, active: true, fx: 36 + (x - 103) * 18, fy: (y - 101) * 18 }
        } else {
            Tile::default()
        }
    }

    #[test]
    fn the_nearest_object_is_selected_whole() {
        let o = lookup(&input(), &[], &[], &[0; 760], &chest);
        assert_eq!((o.genuine, o.tile, o.selected.len(), o.coords.len()), (true, [103, 101], 4, 4));
        assert_eq!(o.region, [75, 76, 126, 126]);
    }

    #[test]
    fn an_npc_under_the_mouse_ends_the_round_before_the_tiles() {
        let o = lookup(&input(), &[(3, Rect { x: 1640, y: 1610, w: 20, h: 40 })], &[], &[0; 760], &chest);
        assert_eq!((o.npc, o.tile, o.coords.len()), (3, [-1, -1], 0));
    }

    #[test]
    fn the_hints_alone_need_the_mouse_on_the_object() {
        let i = Input { facts: fact::HINTS, ..input() };
        let o = lookup(&i, &[], &[], &[0; 760], &chest);
        assert_eq!((o.genuine, o.fake, o.tile, o.coords.len()), (false, true, [103, 101], 4));
        let o = lookup(&Input { mouse: [1500.0, 1500.0], ..i }, &[], &[], &[0; 760], &chest);
        assert_eq!((o.fake, o.tile, o.coords.len()), (false, [-1, -1], 4), "the lists stay filled without a winner");
    }

    #[test]
    fn a_carried_item_or_a_blocking_tile_stops_it() {
        assert_eq!(lookup(&Input { facts: fact::SMART_CURSOR | fact::MOUSE_ITEM, ..input() }, &[], &[], &[0; 760], &chest), Output::default());
        let mut k = [0; 760];
        k[21] = kind::DISABLE;
        assert_eq!(lookup(&Input { target: [103, 101], ..input() }, &[], &[], &k, &chest), Output::default());
    }
}
