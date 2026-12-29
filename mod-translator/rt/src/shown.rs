//! What `src/Shown.cs` writes for: what a mod draws in the world, at its place among vanilla's things.

use crate::*;
use std::collections::BTreeMap;

pub type Pictures = BTreeMap<i32, Pic>;
pub fn pictures(all: &[(i32, Pic)]) -> Pictures { all.iter().copied().collect() }
/// `Main.screenPosition`.
pub fn corner() -> V2 { V2(of_world(world::SCREEN_X) as f32, of_world(world::SCREEN_Y) as f32) }
/// `Lighting.GetColor`.
pub fn lit(x: i32, y: i32) -> Rgb { let c = light_at(x, y); Rgb(c[0], c[1], c[2], c[3]) }
pub fn lit_at(p: Pt) -> Rgb { lit(p.0, p.1) }
/// `Projectile.GetAlpha` and `NPC.GetAlpha`, where the mod says nothing: as much of the light as can be seen of it.
pub fn seen_through(c: Rgb, alpha: i32) -> Rgb { c * ((255 - alpha) as f32 / 255.0).clamp(0.0, 1.0) }
/// `GeneralDrawLayer`.
pub fn layer_place(layer: i32) -> i32 {
    match layer { 1 | 2 => place::BEHIND, 4 => place::UNDER_NPCS, 8 => place::OVER_NPCS, 16 => place::UNDER_PROJECTILES, 32 => place::OVER_PROJECTILES, _ => place::WORLD }
}

/// What a kind draws: `before` says whether the game draws it too; `cut`: something of it could not be translated.
#[derive(Clone, Copy)]
pub struct Shows { pub before: Option<fn(Npc, Rgb) -> bool>, pub cut: bool, pub after: Option<fn(Npc, Rgb)>, pub picture: Pic }
/// The same of a projectile, which may change the light for what follows.
#[derive(Clone, Copy)]
pub struct Shots { pub before: Option<fn(Projectile, &mut Rgb) -> bool>, pub cut: bool, pub after: Option<fn(Projectile, Rgb)>, pub picture: Pic }

fn near(at: V2) -> bool { let (c, w) = (corner(), V2(of_world(world::SCREEN_WIDTH) as f32, of_world(world::SCREEN_HEIGHT) as f32)); at.0 > c.0 - 2000.0 && at.1 > c.1 - 2000.0 && at.0 < c.0 + w.0 + 2000.0 && at.1 < c.1 + w.1 + 2000.0 }
fn light_of(at: V2) -> Rgb { lit((at.0 / 16.0) as i32, (at.1 / 16.0) as i32) }
/// Whether the game draws it as well: where nothing came of a drawing that is not whole, it does.
fn asked(place: i32, cut: bool, f: impl FnOnce() -> bool) -> bool { let n = drawn_so_far(); let mut game = true; in_place(place, || game = f()); game || cut && drawn_so_far() == n }

pub fn show_projectiles(own: &BTreeMap<i32, Shots>, all: &[Shots]) {
    for p in projectiles().filter(|p| p.is(projectile::ACTIVE)) {
        let mine = own.get(&p.kind()); if mine.is_none() && all.is_empty() { continue }
        let at = Thing::part(p, 0.5, 0.5); if !near(at) || p.is(projectile::HIDE) { continue }
        let mut c = light_of(at); let mut game = true;
        for s in all.iter().chain(mine) { if let (true, Some(f)) = (game, s.before) { game = asked(place::UNDER_PROJECTILES, s.cut, || f(p, &mut c)); } }
        if !game { hide_projectile(p); }
        for f in mine.into_iter().chain(all).filter_map(|s| s.after) { in_place(place::OVER_PROJECTILES, || f(p, c)); }
    }
}
pub fn show_npcs(own: &BTreeMap<i32, Shows>, all: &[Shows]) {
    for n in npcs().filter(|n| n.active()) {
        let mine = own.get(&n.kind()); if mine.is_none() && all.is_empty() { continue }
        let at = Thing::part(n, 0.5, 0.5); if !near(at) || n.is(npc::HIDE) { continue }
        let c = light_of(at); let mut game = true;
        // The game counts in pictures; what draws cuts them out of the sheet.
        let was = [npc::FRAME_X, npc::FRAME_Y, npc::FRAME_WIDTH, npc::FRAME_HEIGHT].map(|f| (f, n.whole(f)));
        if let Some(pic) = mine.map(|s| s.picture).filter(|p| !p.is_null()) {
            let high = pic.2 / (world_part(world_list::NPC_FRAME_COUNT, n.kind()) as i32).max(1); let wide = if was[2].1 < 0 { -was[2].1 } else { pic.1 };
            n.tell(npc::FRAME_Y, (was[1].1 * high) as f64); n.tell(npc::FRAME_WIDTH, wide as f64); n.tell(npc::FRAME_HEIGHT, high as f64);
        }
        for s in all.iter().chain(mine) { if let (true, Some(f)) = (game, s.before) { game = asked(place::UNDER_NPCS, s.cut, || f(n, c)); } }
        if !game { hide_npc(n); }
        for f in mine.into_iter().chain(all).filter_map(|s| s.after) { in_place(place::OVER_NPCS, || f(n, c)); }
        was.into_iter().for_each(|(f, v)| n.tell(f, v as f64));
    }
}
/// As `Main.DrawProj` draws a projectile that says nothing itself, in this color.
pub fn usual(p: Projectile, pic: Pic, c: Rgb) {
    let frames = (world_part(world_list::PROJ_FRAMES, p.kind()) as i32).max(1); let part = pic.frame(1, frames, 0, p.whole(projectile::FRAME), 0, 0); let s = p.get(projectile::SCALE);
    let middle = V2(pic.1 as f32 * 0.5, p.size().1 * 0.5);
    sprite_at(pic, p.position() - corner() + middle, Some(part), c, p.get(projectile::ROTATION), middle, V2(s, s), (p.whole(projectile::SPRITE_DIRECTION) == -1) as i32);
}
