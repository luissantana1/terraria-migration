//! Plan 69, 7g3 g item 3: `Main.GetProjectileDesiredShader` (Main.cs 22448-22482), the dye id a projectile is drawn with.
//!
//! Vanilla takes the owner's `cMinion`, `cGrapple`, `cPet` and `cLight` (the resolved dye ids) by the projectile's flags, then
//! the type rules (818 and 623/1020/1105). The rule feeds `Main.CurrentDrawnEntityShader`, which `EntitySpriteDraw` applies to the
//! draws it makes (a direct `SpriteBatch.Draw` in the projectile's code is not dyed; the recorder rows show the same split).

use crate::proj_shader_table::PROJ_SHADER_FLAGS;

/// The owner's dye ids: `Player.cMinion`, `cGrapple`, `cPet`, `cLight` (0 with no dye).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnerDyes {
    pub c_minion: i32,
    pub c_grapple: i32,
    pub c_pet: i32,
    pub c_light: i32,
}

/// The per-type flags of the rule (`projHook`, `projPet`, `LightPet`, `minion` from SetDefaults) and the projectile's damage.
pub fn type_flags(t: i32) -> (bool, bool, bool, bool, i32) {
    PROJ_SHADER_FLAGS.get(t as usize).copied().unwrap_or((false, false, false, false, 0))
}

/// `Main.GetProjectileDesiredShader`: `owner` is `None` for an owner-less projectile (`owner == 255`, the result is 0).
/// `minion` and `damage` are the projectile's (`proj.minion`, `proj.damage`).
pub fn desired_shader(t: i32, minion: bool, damage: i32, owner: Option<OwnerDyes>) -> i32 {
    let Some(o) = owner else { return 0 };
    let (hook, pet, light_pet, _, _) = type_flags(t);
    let mut result = 0;
    if minion {
        result = o.c_minion;
    }
    if hook {
        result = o.c_grapple;
    }
    if pet && !minion && damage == 0 && !light_pet {
        result = o.c_pet;
    }
    if !minion && damage == 0 && light_pet {
        result = o.c_light;
    }
    match t {
        623 | 1020 | 1105 => result = o.c_pet,
        818 => result = o.c_minion,
        _ => {}
    }
    result
}

/// The draws of a projectile's code that are direct `SpriteBatch.Draw` calls (not `EntitySpriteDraw`), so vanilla does not dye
/// them: (type, state suffix, row index in the state's draws). Found by the recorder (7g3 g item 3): these are the only rows that
/// carry shader 0 inside a state whose other rows carry the owner's dye (the `sa` AI state of 1093, 1094, 1112, 1113, 1118).
/// The port's emitters do not tell the two apart yet; this list is the per-site split for the sweep states.
pub const DIRECT_DRAW_ROWS: &[(i32, &str, usize)] = &[(1093, "sa", 1), (1094, "sa", 0), (1112, "sa", 1), (1113, "sa", 0), (1118, "sa", 1)];

/// The shader of row `index` of a projectile's state (`state` is the label suffix: `s0`, `sm`, `sl`, `sa`, ...): the owner's
/// dye, except for the direct draws of `DIRECT_DRAW_ROWS`.
pub fn row_shader(t: i32, state: &str, index: usize, shader: i32) -> i32 {
    if DIRECT_DRAW_ROWS.iter().any(|&(dt, ds, di)| dt == t && ds == state && di == index) {
        0
    } else {
        shader
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: OwnerDyes = OwnerDyes { c_minion: 1, c_grapple: 2, c_pet: 3, c_light: 4 };

    #[test]
    fn owner_less_projectiles_have_no_dye() {
        assert_eq!(desired_shader(818, true, 10, None), 0);
    }

    #[test]
    fn the_type_rules_pick_the_owner_slot() {
        assert_eq!(desired_shader(818, false, 0, Some(OWNER)), 1);
        assert_eq!(desired_shader(623, false, 0, Some(OWNER)), 3);
    }

    #[test]
    fn a_grapple_type_takes_cgrapple() {
        let hook = (0..PROJ_SHADER_FLAGS.len() as i32).find(|&t| type_flags(t).0).expect("a hook type");
        assert_eq!(desired_shader(hook, false, 0, Some(OWNER)), 2);
    }
}
