//! Projectile drawing in the native client (plan 69, 7d1). Behind `TRS_PROJ=1`.
//!
//! The source is the projectile rows of the snapshot dump named by `TRS_SNAPSHOT_DUMP` (one held tick, as the NPC layer).
//! A row is drawn by `trs_present::proj_draw::draw` when its type is in [`PORTED_DRAW`] (generated from the projectile sweep,
//! `tools/gen-proj-ported-draw.py`: the types whose draw equals vanilla's in the sweep) and the snapshot has what its draw
//! reads; every other row keeps the entity stand-in box ([`Projs::stand_in_views`]).
//!
//! What the snapshot (version 9) gives a projectile row: type, previous and current position, velocity, size, direction,
//! spriteDirection, rotation, frame, `ai[0..3]`, alpha, scale, `timeLeft` (as `life`), `frameCounter`, `localAI[0..3]`,
//! `gfxOffY`, `hide`. What the draw reads and the snapshot lacks (7d2's job), and what the layer does meanwhile:
//! * `aiStyle`, `glowMask`, `bobber`, `usesOwnerLight`, `ownerHitCheck`: the SetDefaults values from the native defaults
//!   table (`terraria_rs::projectile::default_record`); a projectile whose AI changes them is drawn with the defaults;
//! * `owner` and the owner's `MountedCenter`, `direction`, `gravDir` (read by `usesOwnerLight` and by `ownerHitCheck` under
//!   reversed gravity): not in the snapshot, so rows of those types keep the stand-in box;
//! * `Main.GlobalTimeWrappedHourly` (the `PhoenixQuivered` sparkle): the dump's world clock, held.
//! The light is `Lighting.GetColor` at the centre from the presented light map (white when unlit), as the NPC layer reads it.

use std::collections::{BTreeMap, BTreeSet};

use terraria_rs::sim::snapshot::{EntitySnap, SNAP_PROJECTILE};
use trs_present::dust::DustWorld;
use trs_present::entity::EntityView;
use trs_present::interp;
use trs_present::proj_draw::{draw, ProjDraw, Route, Sheets};
use trs_render::{Renderer, Sprite, TextureId};

use crate::content::Content;
use crate::effects::{zoomed, Effects};
use crate::entities::view_of;
use crate::native_world::NativeWorld;
use crate::proj_ported_draw::{is_ported, PORTED_DRAW};
use crate::world_view::WorldView;

/// The per-type values the draw reads that the snapshot does not carry (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TypeDefaults {
    pub ai_style: i32,
    pub glow_mask: i32,
    pub bobber: bool,
    pub uses_owner_light: bool,
    pub owner_hit_check: bool,
}

/// The SetDefaults values of a type (`flags_0` bits: 2 `bobber`, 20 `usesOwnerLight`, 22 `ownerHitCheck`, as the bridge packs them).
pub fn type_defaults(t: i32) -> Option<TypeDefaults> {
    let r = terraria_rs::projectile::default_record(t)?;
    let flags = r.flags_0;
    Some(TypeDefaults {
        ai_style: r.ai_style,
        glow_mask: i32::from(r.glow_mask),
        bobber: flags & (1 << 2) != 0,
        uses_owner_light: flags & (1 << 20) != 0,
        owner_hit_check: flags & (1 << 22) != 0,
    })
}

/// Whether the layer draws a row of this type: ported, with defaults, and needing no owner state.
pub fn drawable(t: i32) -> bool {
    is_ported(t) && type_defaults(t).is_some_and(|d| !d.uses_owner_light && !d.owner_hit_check)
}

/// The counts of a frame or of the run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub drawn: u32,
    pub waiting: u32,
    pub hidden: u32,
    pub stand_in: u32,
}

pub struct Projs {
    rows: Vec<EntitySnap>,
    tex: BTreeMap<String, (TextureId, (i32, i32))>,
    global_time: f32,
    pub frame: Counts,
    pub total: Counts,
}

impl Projs {
    /// The layer when `TRS_PROJ=1`, else `None`.
    pub fn from_env() -> Option<Self> {
        if std::env::var("TRS_PROJ").ok().as_deref() != Some("1") {
            return None;
        }
        let snap = crate::entities::source_snapshot();
        let rows: Vec<EntitySnap> = snap.entities.iter().filter(|r| r.kind == SNAP_PROJECTILE).copied().collect();
        let n = rows.iter().filter(|r| drawable(r.type_)).count();
        eprintln!("[client] projectiles on (TRS_PROJ=1): {} rows, {} drawable ({} ported types)", rows.len(), n, PORTED_DRAW.len());
        Some(Self::new(rows, if snap.has_clocks { snap.world.global_time_wrapped_hourly } else { 0.0 }))
    }

    pub fn new(rows: Vec<EntitySnap>, global_time: f32) -> Self {
        Self { rows, tex: BTreeMap::new(), global_time, frame: Counts::default(), total: Counts::default() }
    }

    pub fn has_rows(&self) -> bool {
        !self.rows.is_empty()
    }

    fn names_of(t: i32) -> Vec<String> {
        let mut v = vec![format!("Images/Projectile_{t}")];
        if let Some(d) = type_defaults(t) {
            if d.glow_mask >= 0 {
                v.push(format!("Images/Glow_{}", d.glow_mask));
            }
            if d.ai_style == 1 {
                v.push("Images/Extra_91".to_string());
            }
        }
        v
    }

    /// Requests the sheets of the drawable rows (`Images/Projectile_<type>`, its glow mask, `Extra_91` for `aiStyle` 1).
    pub fn prepare(&mut self, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        self.frame = Counts::default();
        let types: BTreeSet<i32> = self.rows.iter().map(|r| r.type_).filter(|&t| drawable(t)).collect();
        for t in types {
            for name in Self::names_of(t) {
                if self.tex.contains_key(&name) {
                    continue;
                }
                if let Some(id) = content.texture(&name, renderer) {
                    if let Some((w, h)) = size_of(id) {
                        self.tex.insert(name, (id, (w as i32, h as i32)));
                    }
                }
            }
        }
    }

    pub fn draw(&mut self, v: &WorldView, px: (u32, u32), alpha: f32, out: &mut Vec<Sprite>) {
        let (cam, _, _) = Effects::screen(v, px);
        let nw = v.env.light.clone().map(|light| NativeWorld::new(&v.world, light));
        let mut frame = Counts::default();
        for r in self.rows.iter().filter(|r| drawable(r.type_)) {
            if r.hide != 0 {
                frame.hidden += 1;
                continue;
            }
            let ty = r.type_;
            let (ai, lai) = (r.ai, r.local_ai);
            let d = type_defaults(ty).unwrap_or_default();
            let Some(&(tex, size)) = self.tex.get(&format!("Images/Projectile_{ty}")) else {
                frame.waiting += 1;
                continue;
            };
            let glow = if d.glow_mask >= 0 { self.tex.get(&format!("Images/Glow_{}", d.glow_mask)).copied() } else { None };
            if d.glow_mask >= 0 && glow.is_none() {
                frame.waiting += 1;
                continue;
            }
            let position = interp::position([r.prev_x, r.prev_y], [r.x, r.y], alpha);
            let centre = [position[0] + r.width as f32 * 0.5, position[1] + r.height as f32 * 0.5];
            let light = match &nw {
                Some(nw) => {
                    let c = DustWorld::light_color(nw, (centre[0] / 16.0).floor() as i32, (centre[1] / 16.0).floor() as i32);
                    [c.r, c.g, c.b, c.a]
                }
                None => [255, 255, 255, 255],
            };
            let p = ProjDraw {
                proj_type: ty,
                ai_style: d.ai_style,
                position,
                width: r.width,
                height: r.height,
                velocity: [r.velocity_x, r.velocity_y],
                scale: r.scale,
                rotation: r.rotation,
                sprite_direction: i32::from(r.sprite_direction),
                direction: i32::from(r.direction),
                gfx_offset_y: r.gfx_offset_y,
                alpha: r.alpha,
                frame: r.frame,
                ai: [ai[0], ai[1], ai[2]],
                local_ai: [lai[0], lai[1], lai[2]],
                glow_mask: d.glow_mask,
                bobber: d.bobber,
                owner_hit_check: d.owner_hit_check,
                uses_owner_light: d.uses_owner_light,
                light,
                owner_light: light,
                owner_direction: 1,
                owner_grav: 1.0,
                screen: [cam.x, cam.y],
                global_time: self.global_time,
            };
            let sheets = Sheets { glow, extra91: self.tex.get("Images/Extra_91").copied() };
            let mut local = Vec::new();
            if draw(&p, tex, size, &sheets, &mut local) != Route::Generic {
                continue;
            }
            out.extend(zoomed(local, v.zoom));
            frame.drawn += 1;
        }
        self.frame.drawn = frame.drawn;
        self.frame.waiting = frame.waiting;
        self.frame.hidden = frame.hidden;
        self.total.drawn += frame.drawn;
        self.total.waiting += frame.waiting;
        self.total.hidden += frame.hidden;
    }

    /// The stand-in boxes of the rows the layer does not draw.
    pub fn stand_in_views(&mut self) -> Vec<EntityView> {
        let views: Vec<EntityView> = self.rows.iter().filter(|r| !drawable(r.type_)).filter_map(view_of).collect();
        self.frame.stand_in = views.len() as u32;
        self.total.stand_in += views.len() as u32;
        views
    }

    pub fn report(&self) -> String {
        let t = self.total;
        format!(
            "projectiles: drawn {}, waiting for a texture {} (frames), hidden {}, stand-in boxes {}, rows {} ({} drawable)",
            t.drawn,
            t.waiting,
            t.hidden,
            t.stand_in,
            self.rows.len(),
            self.rows.iter().filter(|r| drawable(r.type_)).count()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_probe_and_owner_types_are_held_back() {
        // Probe `[proj-type]` lines: 1 aiStyle 1 no glow; 57 (aiStyle 20) usesOwnerLight and ownerHitCheck; 427 glowMask >= 0.
        let d1 = type_defaults(1).unwrap();
        assert_eq!((d1.ai_style, d1.glow_mask, d1.bobber), (1, -1, false));
        let d57 = type_defaults(57).unwrap();
        assert!(d57.uses_owner_light && d57.owner_hit_check);
        assert!(is_ported(1) && drawable(1));
        assert!(is_ported(57) && !drawable(57));
    }
}
