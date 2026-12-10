//! Plan 69 (7g3 g item 5): the dye of a dust. Vanilla's spawners set `Dust.shader` to `GameShaders.Armor.GetSecondaryShader(id, player)`
//! (`cWings`, `cShoe`, `cMount`, `cMinecart`, `cPet`, `cLight`, `cLeinShampoo`, `cFlameWaker`, `cYorai`, `cBody`, `cWaist`,
//! `ArmorSetDye()`, or item 2870 by `GetShaderFromItemId`), and `Main.DrawDust` (Main.cs 39679) applies it with
//! `dust.shader.Apply(null)`: no entity and no `DrawData`. [`ArmorShaderData.Apply`] with those two nulls sets:
//! - `uColor`, `uSaturation`, `uSecondaryColor`, `uOpacity` from the dye; `uTime` = `Main.GlobalTimeWrappedHourly` (the snapshot's);
//! - `uTargetPosition` = the dye object's stored value (the default (1, 1); a Twilight dye keeps the target of its last draw);
//! - `uSourceRect` and `uLegacyArmorSourceRect` = (0, 0, 4, 4), `uRotation` = 0;
//! - `uImageSize1` and sampler 1 when the dye has an image;
//! - `uLightSource` = (0, 0, 0) for a reflective dye (`entity == null`).
//!
//! It does NOT set `uDrawPosition`, `uImageSize0`, `uDirection` and `uLegacyArmorSheetSize`: they keep what the last `Apply` with
//! a `DrawData` left in the shared effect (the previous dyed draw, often a player's). The passes read `uImageSize0` (27 of the 40)
//! and `uDirection` (ArmorTwilight); the other two are not read by any pass. That leftover is a draw-order value the port does not
//! keep, so [`Residue`] carries it: the client passes the last dyed player quad's values, and [`Residue::stand_in`] (the dust
//! sheet's size, direction 1) when there was none. The stand-in is a user decision (plan 69, "7g3 close-out status (final)").
//!
//! Team armour (`TeamArmorShaderData`): the dust's shader is `dustShaderData[player.team]`, an object outside the registry (the
//! recorder writes -1), the plain "Default" pass for team 0 (every single-player draw); not wired, drawn plain (`team`).

use trs_render::shaders::ShaderId;

use crate::dye_table::armor_dye;
use crate::player_dye::{block_for, image_of, reads_sampler_1, Dye, QuadInputs};

/// The effect values `Apply(null)` leaves alone (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Residue {
    /// `uImageSize0`: the texture size of the last dyed draw.
    pub size: [f32; 2],
    /// `uDirection`: the entity direction of the last dyed draw.
    pub direction: f32,
}

impl Residue {
    /// The stand-in when no dyed draw came before: the dust sheet's own size and direction 1 (a user decision).
    pub fn stand_in(dust_sheet: [f32; 2]) -> Self {
        Self { size: dust_sheet, direction: 1.0 }
    }
}

/// What a dust dye resolves to.
#[derive(Clone, Copy, Debug)]
pub enum DustDye {
    /// No dye (index 0 or not in the registry).
    None,
    /// The pass id, its constant block and the image key (sampler 1).
    Drawn(ShaderId, [[f32; 4]; 16], Option<&'static str>),
    /// Team armour: the dust shader is the team's own object, drawn plain.
    Team,
    /// Not wired: the pass reads sampler 1 and the dye has no image (the open sampler-1 decision), or no pass.
    Unwired(&'static str),
}

/// The dye of a dust whose `Dust.shader` is the registry index `index` (`GetSecondaryShader(index, player)`).
pub fn dust_dye(index: u32, time: f32, residue: &Residue, images_loaded: &dyn Fn(&str) -> bool) -> DustDye {
    let Some(e) = armor_dye(index as u16) else { return DustDye::None };
    if e.class == "TeamArmorShaderData" {
        return DustDye::Team;
    }
    let dye = Dye::Armour(e);
    if reads_sampler_1(&dye) && !image_of(&dye).is_some_and(images_loaded) {
        return DustDye::Unwired("the pass samples sampler 1 and the dye has no (loaded) image");
    }
    // A Twilight dye keeps its stored target (1, 1): `block_for` adds the camera and the position, so those carry (1, 1) and 0.
    let q = QuadInputs {
        src: [0.0, 0.0, 4.0, 4.0],
        size: residue.size,
        position: [0.0, 0.0],
        rotation: 0.0,
        direction: residue.direction,
        time,
        camera: [1.0, 1.0],
    };
    match block_for(&dye, &q) {
        Some((id, block)) => DustDye::Drawn(id, block, image_of(&dye)),
        None => DustDye::Unwired("no pass"),
    }
}

/// The pass a registry index resolves to as a dust shader (the checker's side: [`ShaderId::NONE`] for none and for team).
pub fn dust_shader_id(index: u32) -> ShaderId {
    match dust_dye(index, 0.0, &Residue::stand_in([1.0, 1.0]), &|_| true) {
        DustDye::Drawn(id, ..) => id,
        _ => ShaderId::NONE,
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_colour_dye_is_drawn_with_apply_null_inputs() {
        let r = Residue::stand_in([8.0, 8.0]);
        let DustDye::Drawn(id, block, None) = dust_dye(1, 2.5, &r, &|_| true) else { panic!("1007 is wired") };
        assert_eq!(id, crate::player_dye::pass_id("ArmorColored").unwrap());
        assert!(block.iter().any(|row| row.iter().any(|v| *v != 0.0)));
    }

    #[test]
    fn reflective_and_team_dyes() {
        // 79 (3026) is ReflectiveArmorShaderData: uLightSource is zero for a dust, so it is wired.
        assert!(matches!(dust_dye(79, 0.0, &Residue::stand_in([8.0, 8.0]), &|_| true), DustDye::Drawn(..)));
        let team = crate::dye_table::ARMOR_DYES.iter().find(|d| d.class == "TeamArmorShaderData").unwrap();
        assert!(matches!(dust_dye(team.index as u32, 0.0, &Residue::stand_in([8.0, 8.0]), &|_| true), DustDye::Team));
        assert!(matches!(dust_dye(0, 0.0, &Residue::stand_in([8.0, 8.0]), &|_| true), DustDye::None));
    }

    #[test]
    fn residue_reaches_the_block_of_a_pass_that_reads_it() {
        // ArmorAcid reads uImageSize0 (27 of the 40 passes do): two residues give two blocks.
        let hades = crate::dye_table::ARMOR_DYES.iter().find(|d| d.pass == "ArmorAcid").unwrap().index as u32;
        let a = dust_dye(hades, 1.0, &Residue { size: [40.0, 56.0], direction: 1.0 }, &|_| true);
        let b = dust_dye(hades, 1.0, &Residue { size: [48.0, 56.0], direction: -1.0 }, &|_| true);
        let (DustDye::Drawn(_, x, _), DustDye::Drawn(_, y, _)) = (a, b) else { panic!("wired") };
        assert_ne!(x, y);
    }
}
