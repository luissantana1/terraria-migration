//! Plan 69 (7g3 f): the dye of a player draw. Vanilla `DataStructures/PlayerDrawHelper.cs` `SetShaderForData` picks the dye
//! at draw time from the packed id a quad carries (`PackShader`: `local + type * 1000`, types `ArmorShader` 0, `HairShader` 1,
//! `TileShader` 2, `TilePaintID` 3):
//! - `ArmorShader`: `Hair.Apply(0)` then `Armor.Apply(local)`: the armour dye `local` (1-based registry index, 0 = none);
//! - `HairShader`: when `player.head == 0`, `Hair.Apply(0)` then `Armor.Apply(cHead)` (the head dye); else `Armor.Apply(0)`
//!   then `Hair.Apply(local)` (the hair dye `local`).
//!
//! This module is that rule, on the port's side: [`dye_of`] resolves a packed id to the registry entry that vanilla applies,
//! [`shader_id`] to the pass id ([`ShaderId::dye`]), and [`block_for`] builds the pass's constants from the quad's own data.
//! The uniforms follow `ArmorShaderData.Apply(entity, drawData)` (`Graphics/Shaders/ArmorShaderData.cs`): `uSourceRect` (the
//! source rectangle, or the whole texture), `uImageSize0` (the texture size), `uDrawPosition` (the draw's position), `uRotation`
//! (the rotation, negated when flipped), `uDirection` (`entity.direction`), `uTime` (`Main.GlobalTimeWrappedHourly`, the
//! snapshot's value), and for the Twilight entries `uTargetPosition` (`Main.screenPosition + position`).
//!
//! Sampler 1 (plan 69, 7g3 e): a dye with an image (`UseImage`: `Images/Misc/noise`, `Images/Extra_156`) binds it as the pass's
//! sampler 1 ([`image_of`]; the client holds the image, `trs_client` `players.rs`). A pass that samples sampler 1 for a dye with
//! no image is not wired: the open sampler-1 decision (not acted on).
//!
//! Not wired (plan 69 "7g3 f status"): a dye whose pass reads `uLightSource` (the reflective light sample), one whose entry is
//! `TeamArmorShaderData` (`player.team`, not in the snapshot row), the sampler-1 passes with no image, and a hair dye with no
//! GPU pass (`LegacyHairShaderData`: slice h).
//! Tile types 2 and 3 are not player draws in the probe; they resolve to no pass.

use trs_render::shaders::{ShaderId, DYE_PASS_NAMES};

use crate::dye_draw::{dye_block, dye_pass, DyeDraw};
use crate::dye_program::DyePass;
use crate::dye_table::{armor_dye, hair_dye, ArmorDye, HairDye, ARMOR_DYES, HAIR_DYES};

/// `ShaderConfiguration` values of `PackShader`.
pub const ARMOR_SHADER: i32 = 0;
pub const HAIR_SHADER: i32 = 1;
pub const TILE_SHADER: i32 = 2;
pub const TILE_PAINT_ID: i32 = 3;

/// The dye a draw uses after vanilla's rule.
#[derive(Clone, Copy, Debug)]
pub enum Dye {
    /// No dye: the plain sprite path.
    None,
    /// An armour dye (`ArmorShaderData`) that the port wires.
    Armour(&'static ArmorDye),
    /// A hair dye with a GPU pass that the port wires (3259, `TwilightHairDyeShaderData`).
    Hair(&'static HairDye),
    /// A dye the port does not wire yet: the pass id vanilla uses (`id`, `NONE` when there is no pass) and the reason.
    Unwired { id: ShaderId, why: &'static str },
}

/// The asset keys of the dye images (`UseImage`) of the armour and hair dyes, each once, in table order.
pub fn image_keys() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for k in ARMOR_DYES.iter().filter_map(|d| d.image).chain(HAIR_DYES.iter().filter_map(|h| h.image)) {
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// The pass id of a dye pass name (`ArmorColored` is `dye_ArmorColored`): `ShaderId::dye(i)` for its position in the 40.
pub fn pass_id(pass: &str) -> Option<ShaderId> {
    let full = format!("dye_{pass}");
    DYE_PASS_NAMES.iter().position(|n| *n == full).map(|i| ShaderId::dye(i as u16))
}

/// Vanilla's `SetShaderForData` for one packed id. `head` is `player.head`, `c_head` the head dye (`cHead`).
pub fn dye_of(packed: i32, head: i32, c_head: i32) -> Dye {
    if packed < 0 {
        return Dye::None;
    }
    let (kind, local) = (packed / 1000, packed % 1000);
    match kind {
        ARMOR_SHADER => armour(local),
        HAIR_SHADER if head == 0 => armour(c_head),
        HAIR_SHADER => hair(local),
        _ => Dye::Unwired { id: ShaderId::NONE, why: "tile shader and paint passes (7g2): not a player draw in the probe" },
    }
}

/// The pass id a packed id resolves to (`ShaderId::NONE` for no dye and for a dye the port does not wire with no pass).
/// The checker compares this on both sides (the record's packed id and the port's).
pub fn shader_id(packed: i32, head: i32, c_head: i32) -> ShaderId {
    match dye_of(packed, head, c_head) {
        Dye::None => ShaderId::NONE,
        Dye::Armour(e) => pass_id(e.pass).unwrap_or(ShaderId::NONE),
        Dye::Hair(h) => h.pass.and_then(pass_id).unwrap_or(ShaderId::NONE),
        Dye::Unwired { id, .. } => id,
    }
}

fn armour(local: i32) -> Dye {
    if local <= 0 {
        return Dye::None;
    }
    let Some(e) = armor_dye(local as u16) else { return Dye::None };
    match unwired_pass(e.pass, e.class, e.image.is_some()) {
        Some(why) => Dye::Unwired { id: pass_id(e.pass).unwrap_or(ShaderId::NONE), why },
        None => Dye::Armour(e),
    }
}

fn hair(local: i32) -> Dye {
    if local <= 0 {
        return Dye::None;
    }
    let Some(h) = hair_dye(local as u16) else { return Dye::None };
    let Some(pass) = h.pass else {
        return Dye::Unwired { id: ShaderId::NONE, why: "a legacy hair dye (LegacyHairShaderData: a CPU colour, no GPU pass): slice h" };
    };
    match unwired_pass(pass, h.class, h.image.is_some()) {
        Some(why) => Dye::Unwired { id: pass_id(pass).unwrap_or(ShaderId::NONE), why },
        None => Dye::Hair(h),
    }
}

/// Why a dye of this pass and class is not wired (`None` when the port has every input it reads).
fn unwired_pass(pass: &str, class: &str, has_image: bool) -> Option<&'static str> {
    let Some(p) = dye_pass(pass) else { return Some("the pass is not one of the 40 dye passes") };
    if class == "TeamArmorShaderData" {
        return Some("TeamArmorShaderData reads player.team (not in the snapshot row)");
    }
    if reads(p, "uLightSource") {
        return Some("the reflective light sample (uLightSource, Lighting.GetSubLight): not wired");
    }
    if samples_sampler_1(p) && !has_image {
        return Some("the pass samples sampler 1 and the dye has no image (the open sampler-1 decision): not acted on");
    }
    None
}

/// The image a dye binds as sampler 1 (`UseImage`), by its asset key; `None` for a dye with no image and for no dye.
pub fn image_of(dye: &Dye) -> Option<&'static str> {
    match *dye {
        Dye::Armour(e) => e.image,
        Dye::Hair(h) => h.image,
        Dye::None | Dye::Unwired { .. } => None,
    }
}

/// Whether the dye's pass reads sampler 1 (its body has a `texld` of `s1`). A dye that reads it must have its image bound.
pub fn reads_sampler_1(dye: &Dye) -> bool {
    let pass = match *dye {
        Dye::Armour(e) => e.pass,
        Dye::Hair(h) => match h.pass {
            Some(p) => p,
            None => return false,
        },
        Dye::None | Dye::Unwired { .. } => return false,
    };
    dye_pass(pass).is_some_and(samples_sampler_1)
}

fn reads(p: &DyePass, name: &str) -> bool {
    p.uniforms.iter().any(|(_, n)| *n == name) || p.pre_inputs.iter().any(|(n, _, _)| *n == name)
}

/// A `texld` whose sampler is `s1` (the body's own texture read, not a declaration).
fn samples_sampler_1(p: &DyePass) -> bool {
    p.body.lines().map(str::trim).any(|l| {
        l.starts_with("texld") && l.split(|c: char| c == ',' || c.is_whitespace()).any(|t| t == "s1" || t.starts_with("s1."))
    })
}

/// The per-quad inputs of a dye draw (the quad's own data, and the entity's direction and the snapshot clock).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadInputs {
    /// `uSourceRect`: the source rectangle (x, y, w, h), the whole texture when the draw has none.
    pub src: [f32; 4],
    /// `uImageSize0`: the texture's size.
    pub size: [f32; 2],
    /// `uDrawPosition`: the draw's position.
    pub position: [f32; 2],
    /// `uRotation`: the draw's rotation, negated when the draw is flipped horizontally.
    pub rotation: f32,
    /// `uDirection`: `entity.direction` (1 or -1).
    pub direction: f32,
    /// `uTime`: `Main.GlobalTimeWrappedHourly`, the snapshot's value.
    pub time: f32,
    /// The camera's top left (`Main.screenPosition`), for the Twilight entries' `uTargetPosition`.
    pub camera: [f32; 2],
}

/// The pass and its constants for one dyed draw: `None` for no dye and for an unwired dye (the caller draws it plain and
/// counts it). The block is `trs_present::dye_draw::dye_block` of the draw's values.
pub fn block_for(dye: &Dye, q: &QuadInputs) -> Option<(ShaderId, [[f32; 4]; 16])> {
    let (pass, tint, twilight) = match *dye {
        Dye::Armour(e) => (e.pass, (e.color, e.secondary, e.saturation, e.opacity), e.class.contains("Twilight")),
        Dye::Hair(h) => (h.pass?, (h.color, h.secondary, h.saturation, h.opacity), h.class.contains("Twilight")),
        Dye::None | Dye::Unwired { .. } => return None,
    };
    let p = dye_pass(pass)?;
    let (color, secondary, saturation, opacity) = tint;
    let mut draw = DyeDraw::default();
    let set = |d: &mut DyeDraw, name: &str, v: [f32; 4]| d.set(name, v).expect("a dye parameter name");
    set(&mut draw, "uColor", [color[0], color[1], color[2], 0.0]);
    set(&mut draw, "uSecondaryColor", [secondary[0], secondary[1], secondary[2], 0.0]);
    set(&mut draw, "uSaturation", [saturation, 0.0, 0.0, 0.0]);
    set(&mut draw, "uOpacity", [opacity, 0.0, 0.0, 0.0]);
    set(&mut draw, "uTime", [q.time, 0.0, 0.0, 0.0]);
    set(&mut draw, "uSourceRect", q.src);
    set(&mut draw, "uImageSize0", [q.size[0], q.size[1], 0.0, 0.0]);
    set(&mut draw, "uDrawPosition", [q.position[0], q.position[1], 0.0, 0.0]);
    set(&mut draw, "uRotation", [q.rotation, 0.0, 0.0, 0.0]);
    set(&mut draw, "uDirection", [q.direction, 0.0, 0.0, 0.0]);
    // `UseTargetPosition(Main.screenPosition + drawData.position)` (TwilightDyeShaderData); the default is (1, 1).
    let target = if twilight { [q.camera[0] + q.position[0], q.camera[1] + q.position[1]] } else { [1.0, 1.0] };
    set(&mut draw, "uTargetPosition", [target[0], target[1], 0.0, 0.0]);
    let block = dye_block(p, &draw).ok()?;
    Some((pass_id(pass)?, block))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(pass: &str) -> ShaderId {
        pass_id(pass).expect("pass")
    }

    #[test]
    fn no_dye_and_out_of_range_are_plain() {
        assert_eq!(shader_id(0, 26, 0), ShaderId::NONE);
        assert_eq!(shader_id(1000, 26, 0), ShaderId::NONE);
        assert_eq!(shader_id(1999, 26, 0), ShaderId::NONE);
        assert_eq!(shader_id(999, 26, 0), ShaderId::NONE);
        assert_eq!(shader_id(-1, 26, 0), ShaderId::NONE);
    }

    #[test]
    fn armour_index_is_the_local_id() {
        // 1007 is registry index 1 (ArmorColored); the packed id 1 is that dye.
        assert_eq!(shader_id(1, 26, 0), id("ArmorColored"));
        assert!(matches!(dye_of(1, 26, 0), Dye::Armour(e) if e.item == 1007));
        // 1031 is index 58 (ArmorColoredGradient), 1066 is index 73 (ArmorColoredRainbow).
        assert_eq!(shader_id(58, 26, 0), id("ArmorColoredGradient"));
        assert_eq!(shader_id(73, 26, 0), id("ArmorColoredRainbow"));
    }

    #[test]
    fn hair_type_uses_the_head_dye_when_there_is_no_head() {
        // head 0: the packed hair id's local is ignored and cHead applies.
        assert_eq!(shader_id(1012, 0, 1), id("ArmorColored"));
        assert_eq!(shader_id(1012, 0, 0), ShaderId::NONE);
        assert_eq!(shader_id(1001, 0, 58), id("ArmorColoredGradient"));
        // head set: the hair dye (12 = 3259, the Twilight hair dye with the ArmorTwilight pass) applies, cHead does not.
        assert_eq!(shader_id(1012, 26, 1), shader_id(1012, 26, 0));
    }

    #[test]
    fn legacy_hair_dye_has_no_pass() {
        // index 1 is 1977 (LegacyHairShaderData): no GPU pass, slice h.
        assert_eq!(shader_id(1001, 26, 0), ShaderId::NONE);
        assert!(matches!(dye_of(1001, 26, 0), Dye::Unwired { why, .. } if why.contains("slice h")));
    }

    #[test]
    fn image_dyes_bind_their_image_and_the_sampler_1_passes_need_one() {
        // 117 is ArmorNebula with the noise image; its pass reads sampler 1, so the image is bound and the dye is wired.
        let nebula = dye_of(117, 26, 0);
        assert_eq!(image_of(&nebula), Some("Images/Misc/noise"));
        assert!(reads_sampler_1(&nebula));
        assert!(matches!(nebula, Dye::Armour(_)), "an image dye with a sampler-1 pass is wired");
        // 104 is ArmorHallowBoss with Extra_156: its pass reads sampler 1 (7g4 s1: the pass-to-body binding is by pass index; the
        // earlier body was the next pass's, which read none), so the image is bound and the dye is wired.
        assert_eq!(image_of(&dye_of(104, 26, 0)), Some("Images/Extra_156"));
        assert!(reads_sampler_1(&dye_of(104, 26, 0)));
        // With the pass-to-body binding by pass index (7g4 s1), every dye pass that reads sampler 1 has a registration with an image:
        // no dye is left in the "sampler 1 with no image" case (tools/pixel-shader-passes.py, check C8, is the same fact by name).
        let orphan = crate::dye_table::ARMOR_DYES.iter().find(|d| d.image.is_none() && dye_pass(d.pass).is_some_and(samples_sampler_1));
        assert!(orphan.is_none(), "{:?} reads sampler 1 without an image", orphan.map(|d| d.pass));
    }

    #[test]
    fn block_of_a_plain_colour_dye_is_built() {
        let q = QuadInputs { src: [0.0, 0.0, 4.0, 4.0], size: [8.0, 8.0], position: [10.0, 20.0], rotation: 0.0, direction: 1.0, time: 1.5, camera: [0.0, 0.0] };
        let (sid, block) = block_for(&dye_of(1, 26, 0), &q).expect("wired");
        assert_eq!(sid, id("ArmorColored"));
        assert!(block.iter().any(|r| r.iter().any(|v| *v != 0.0)));
        assert!(block_for(&dye_of(0, 26, 0), &q).is_none());
    }
}
