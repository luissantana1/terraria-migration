//! Plan 82, 14c-3b: what a mod's worn pieces and mounts look like. The drawing knows vanilla's numbers only: a piece of a mod is drawn as the one it is like,
//! and its own picture takes the place of that one's.

use crate::mount_data::MOUNT_ROWS;
use crate::player_body::BodyEnv;
use crate::player_quad::DrawData;
use terraria_rs::item::modded::{all, mount_key, worn_key, Mods, WORN};
use terraria_rs::sim::snapshot::PlayerSnap;

/// The picture of vanilla and the one in its place; an empty one: it is not drawn.
pub struct Instead(Vec<(String, String)>);

/// The player with the numbers of vanilla. `None`: he wears nothing of a mod.
pub fn like(p: &PlayerSnap, beard: &mut i32) -> Option<(PlayerSnap, Instead)> {
    let (_, mods) = all();
    if mods.worn.is_empty() && mods.mounts.is_empty() {
        return None;
    }
    let (mut q, mut names) = (*p, vec![]);
    macro_rules! places {
        ($($at:literal: $($f:ident)*;)*) => { $($(q.$f = piece(&mods, $at, q.$f, &mut names);)*)* };
    }
    places! {
        0: head; 1: body; 2: legs; 3: handon; 4: handoff; 5: back backpack tail; 6: front; 7: shoe; 8: waist; 9: wings; 10: shield; 11: neck;
        12: face face_head face_mask face_flower; 13: balloon balloon_front;
    }
    *beard = piece(&mods, 14, *beard, &mut names);
    mount(&mods, p, &mut names);
    (!names.is_empty()).then_some((q, Instead(names)))
}

/// The number of the one it is like.
fn piece(mods: &Mods, at: usize, own: i32, names: &mut Vec<(String, String)>) -> i32 {
    if own < WORN[at].count {
        return own;
    }
    let Some(w) = mods.worn.iter().find(|w| (w.at, w.own) == (at as i32, own)) else { return 0 };
    names.extend(WORN[at].pictures.iter().map(|p| (format!("Images/{p}_{}", w.like), worn_key(w.at, own))));
    w.like
}

fn mount(mods: &Mods, p: &PlayerSnap, names: &mut Vec<(String, String)>) {
    let (buff, kind) = (p.mount_buff, p.mount_type);
    let Some(m) = mods.mounts.iter().find(|m| buff > 0 && m.buff == buff) else { return };
    let Some(Some(row)) = usize::try_from(kind).ok().and_then(|k| MOUNT_ROWS.get(k)) else { return };
    let parts = [
        (row.back_texture, row.back_texture_glow), (row.front_texture, row.front_texture_glow), (row.back_texture_extra, row.back_texture_extra_glow),
        (row.front_texture_extra, row.front_texture_extra_glow),
    ];
    for (n, (picture, glow)) in parts.into_iter().enumerate().filter(|(n, _)| !m.images[*n].is_empty()) {
        // Both sides of some of vanilla's are one picture.
        let at = names.iter().position(|(v, _)| v == picture);
        if !picture.is_empty() && at.is_none() {
            names.push((picture.to_string(), mount_key(buff, n)));
        }
        if !glow.is_empty() {
            names.push((glow.to_string(), String::new()));
        }
    }
}

impl Instead {
    fn of<'a>(&'a self, name: &'a str) -> &'a str {
        self.0.iter().find(|n| n.0 == name).map_or(name, |n| &n.1)
    }
    /// Runs `draw` with the sizes of the own pictures.
    pub fn sized<R>(&self, env: &mut BodyEnv, draw: impl FnOnce(&mut BodyEnv) -> R) -> R {
        let theirs = env.size;
        let size = |name: &str| match self.of(name) {
            "" => (0, 0),
            own => theirs(own),
        };
        let mut own = BodyEnv {
            screen: env.screen,
            size: &size,
            rand: &mut *env.rand,
            global_time: env.global_time,
            wind: env.wind,
            liquid_alpha: env.liquid_alpha,
            time_for_visual_effects: env.time_for_visual_effects,
            mouse_text_color: env.mouse_text_color,
            dust: env.dust.as_mut().map(|d| &mut **d as &mut (dyn crate::player_shampoo::BodyDust + '_)),
            light: env.light,
            lit_colours: env.lit_colours,
            extra: env.extra,
        };
        draw(&mut own)
    }
    /// Puts the own picture into a part of the body. One that is not drawn has no picture then.
    pub fn put(&self, d: &mut DrawData) {
        if let Some(t) = &mut d.texture {
            match self.of(&t.name) {
                "" => d.texture = None,
                own if own != t.name => t.name = own.to_string(),
                _ => {}
            }
        }
    }
}
