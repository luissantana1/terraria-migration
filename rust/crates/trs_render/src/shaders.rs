//! Plan 69, 7g1 d: the pixel-shader passes a sprite can be drawn with (vanilla's `PixelShader.xnb` passes, and the passes
//! mods add). A sprite names its pass by [`ShaderId`]. The built-in ids are fixed (a test pins them); every other pass is
//! looked up by name in a [`ShaderRegistry`], so a mod adds its passes by name and never depends on another pass's number
//! (PLATFORM_ARCHITECTURE.md §10). A backend draws a pass only when it has the pass's code: a sprite naming a pass the
//! backend lacks is not drawn, and the frame stats count it (`sprites_no_pass`).

/// The name of the built-in cloud stand-in pass (7g1). CORRECTION (7g4 s1, `tools/pixel-shader-passes.py`): the body it ports
/// (`PixelShader` header 62: texel x colour x the alpha of sampler 1 at (0.5, 0.5)) is vanilla's `LensFlare` pass, not
/// `HorizonClouds` (pass 58, a vertex pass that reads `uColor`, `uShaderSpecificData` and the vertex position: the misc pass
/// `misc_HorizonClouds`). The id and the sprite path are kept until the client moves the cloud draw to `misc_HorizonClouds`.
pub const HORIZON_CLOUDS: &str = "horizon_clouds";

/// vanilla's `MouseItem` pass for a sprite: the crafted item's glow (the misc pass of that name is for `Scene::misc` draws).
pub const ITEM_GLOW: &str = "item_glow";

/// The number of TileShader passes built in (vanilla's `TileShader` passes 0-43; pass 44 is unbound in vanilla, plan 69 7g2).
pub const TILE_PASSES: usize = 44;

/// The TileShader passes by name, in pass order: pass `i` is `tile_pass_NN` (its id is [`ShaderId::tile`]`(i)`).
pub const TILE_PASS_NAMES: [&str; TILE_PASSES] = [
    "tile_pass_00",
    "tile_pass_01",
    "tile_pass_02",
    "tile_pass_03",
    "tile_pass_04",
    "tile_pass_05",
    "tile_pass_06",
    "tile_pass_07",
    "tile_pass_08",
    "tile_pass_09",
    "tile_pass_10",
    "tile_pass_11",
    "tile_pass_12",
    "tile_pass_13",
    "tile_pass_14",
    "tile_pass_15",
    "tile_pass_16",
    "tile_pass_17",
    "tile_pass_18",
    "tile_pass_19",
    "tile_pass_20",
    "tile_pass_21",
    "tile_pass_22",
    "tile_pass_23",
    "tile_pass_24",
    "tile_pass_25",
    "tile_pass_26",
    "tile_pass_27",
    "tile_pass_28",
    "tile_pass_29",
    "tile_pass_30",
    "tile_pass_31",
    "tile_pass_32",
    "tile_pass_33",
    "tile_pass_34",
    "tile_pass_35",
    "tile_pass_36",
    "tile_pass_37",
    "tile_pass_38",
    "tile_pass_39",
    "tile_pass_40",
    "tile_pass_41",
    "tile_pass_42",
    "tile_pass_43",
];

/// The number of armour dye passes built in (plan 69, 7g3 c): vanilla's `PixelShader` passes that the 120 armour dye
/// items (and the basic colour dyes) use, 40 distinct.
pub const DYE_PASSES: usize = 40;

/// The dye passes by name, in dye-name order (`tools/gen-dye-glsl.py`'s order): pass `i` is `dye_<vanilla pass name>`
/// and its id is [`ShaderId::dye`]`(i)`.
pub const DYE_PASS_NAMES: [&str; DYE_PASSES] = [
    "dye_ArmorAcid",
    "dye_ArmorBrightnessColored",
    "dye_ArmorBrightnessGradient",
    "dye_ArmorBrightnessRainbow",
    "dye_ArmorColored",
    "dye_ArmorColoredAndBlack",
    "dye_ArmorColoredAndBlackGradient",
    "dye_ArmorColoredAndSilverTrim",
    "dye_ArmorColoredAndSilverTrimGradient",
    "dye_ArmorColoredGradient",
    "dye_ArmorColoredRainbow",
    "dye_ArmorFlow",
    "dye_ArmorFog",
    "dye_ArmorGel",
    "dye_ArmorHades",
    "dye_ArmorHallowBoss",
    "dye_ArmorHighContrastGlow",
    "dye_ArmorInvert",
    "dye_ArmorLivingFlame",
    "dye_ArmorLivingOcean",
    "dye_ArmorLivingRainbow",
    "dye_ArmorLoki",
    "dye_ArmorMartian",
    "dye_ArmorMidnightRainbow",
    "dye_ArmorMirage",
    "dye_ArmorMushroom",
    "dye_ArmorNebula",
    "dye_ArmorPhase",
    "dye_ArmorPolarized",
    "dye_ArmorReflective",
    "dye_ArmorReflectiveColor",
    "dye_ArmorShiftingPearlsands",
    "dye_ArmorShiftingSands",
    "dye_ArmorSolar",
    "dye_ArmorStardust",
    "dye_ArmorTwilight",
    "dye_ArmorVoid",
    "dye_ArmorVortex",
    "dye_ArmorWisp",
    "dye_ColorOnly",
];

/// The number of misc passes built in (plan 69, 7g4 s2): the passes of vanilla's 22 `MiscShaderData` registrations on
/// `PixelShader` (16 distinct names; `WaterDebugDraw` is a ScreenShader pass, 7g5).
pub const MISC_PASSES: usize = 16;

/// The misc passes by name, in name order (`tools/gen-misc-glsl.py`'s order): pass `i` is `misc_<vanilla pass name>` and its
/// id is [`ShaderId::misc`]`(i)`. Several registrations share a pass (`MagicMissile`, `FlameLash`, `RainbowRod` and
/// `LightDisc` are all `MagicMissile`; `FinalFractal` and `EmpressBlade` are `FinalFractalVertex`; `MaskedFade` and
/// `StardewValleyFade` are `MaskedFade`): the registration is the draw's parameter block, not a pass.
pub const MISC_PASS_NAMES: [&str; MISC_PASSES] = [
    "misc_Aurora",
    "misc_FinalFractalVertex",
    "misc_ForceField",
    "misc_HallowBoss",
    "misc_HorizonClouds",
    "misc_LensFlare",
    "misc_LitNature",
    "misc_MagicMissile",
    "misc_MaskedFade",
    "misc_MouseItem",
    "misc_QueenSlime",
    "misc_RainbowTownSlime",
    "misc_StormLightning",
    "misc_TitaniumStorm",
    "misc_WaterDistortionObject",
    "misc_WaterProcessor",
];

/// The ScreenShader passes the backend builds (plan 69, 7g5 s2/s4): the 23 passes bound by a registration, as (vanilla pass name,
/// vanilla pass index). A screen draw ([`crate::ScreenDraw`]) names its pass by the index. They are a separate namespace
/// from [`ShaderId`]: a screen pass is a full-screen pass over the captured frame, never a sprite's shader.
pub const SCREEN_PASS_COUNT: usize = 23;

/// The bound ScreenShader passes in pass-index order.
pub const SCREEN_PASSES: [(&str, u32); SCREEN_PASS_COUNT] = [
    ("FilterInvert", 3),
    ("FilterMoonLord", 4),
    ("FilterGraveyard", 5),
    ("FilterSepia", 6),
    ("FilterNoir", 7),
    ("FilterTower", 8),
    ("FilterBloodMoon", 10),
    ("FilterMiniTower", 11),
    ("FilterMoonLordShake", 12),
    ("FilterSandstormForeground", 13),
    ("FilterSandstormBackground", 14),
    ("FilterBlizzardForeground", 15),
    ("FilterBlizzardBackground", 16),
    ("FilterHeatDistortion", 17),
    ("FilterWaterDistortion", 18),
    ("WaterDebugDraw", 19),
    ("FilterCrystalDestructionColor", 20),
    ("FilterCrystalDestructionVortex", 21),
    ("FilterCrystalWin", 22),
    ("FilterTest", 23),
    ("FilterTest2", 24),
    ("FilterTest3", 25),
    ("FilterCRT", 26),
];

/// The vanilla pass index of a bound ScreenShader pass by name (`None` for the four unbound ones and unknown names).
pub fn screen_pass_index(name: &str) -> Option<u32> {
    SCREEN_PASSES.iter().find(|(n, _)| *n == name).map(|(_, i)| *i)
}

/// The built-in passes, in id order: `ShaderId(i + 1)` is `BUILTIN[i]`, the tile passes follow `BUILTIN`, then the dye passes, then
/// the misc passes.
pub const BUILTIN: [&str; 1] = [HORIZON_CLOUDS];

/// The first id of the dye passes: after the built-ins and the tile passes (`ShaderId::dye(0)`).
const DYE_BASE: u16 = 2 + TILE_PASSES as u16;

/// The first id of the misc passes: after the dye passes (`ShaderId::misc(0)`).
const MISC_BASE: u16 = DYE_BASE + DYE_PASSES as u16;

/// A pixel-shader pass. [`ShaderId::NONE`] is the plain sprite path (no pass; the blend is the sprite's own).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ShaderId(pub u16);

/// The first number of the shaders of others.
const OWN_BASE: u16 = 30_000;
/// The same among the screen passes.
pub const OWN_SCREEN: u32 = 30_000;

impl ShaderId {
    /// No pass: the plain sprite pipeline.
    pub const NONE: ShaderId = ShaderId(0);
    /// vanilla's `HorizonClouds`, the first built-in pass.
    pub const HORIZON_CLOUDS: ShaderId = ShaderId(1);
    /// The crafted item's glow, the id after the misc passes. `params`: the colour (0-2) and the saturation (3).
    pub const ITEM_GLOW: ShaderId = ShaderId(MISC_BASE + MISC_PASSES as u16);

    /// A lit block of the ground that the card cuts into its nine or four pieces (`block_corners`): the plain look of each.
    pub const BLOCK: ShaderId = ShaderId(OWN_BASE - 1);

    /// vanilla's `TileShader` pass `i` (0-43): the id after `HorizonClouds`. Panics for `i` outside 0-43.
    pub fn tile(i: u16) -> ShaderId {
        assert!((i as usize) < TILE_PASSES, "TileShader pass {i} is not built (0-43)");
        ShaderId(2 + i)
    }

    /// vanilla's armour dye pass `i` (0-39): the ids after the tile passes. Panics for `i` outside 0-39.
    pub fn dye(i: u16) -> ShaderId {
        assert!((i as usize) < DYE_PASSES, "dye pass {i} is not built (0-39)");
        ShaderId(DYE_BASE + i)
    }

    /// vanilla's misc pass `i` (0-15, in [`MISC_PASS_NAMES`] order): the ids after the dye passes. Panics for `i` outside 0-15.
    pub fn misc(i: u16) -> ShaderId {
        assert!((i as usize) < MISC_PASSES, "misc pass {i} is not built (0-15)");
        ShaderId(MISC_BASE + i)
    }

    /// One more misc pass, by its number of `Renderer::add_shader`.
    pub fn own(i: u16) -> ShaderId {
        ShaderId(OWN_BASE + i)
    }
    pub fn is_own(self) -> bool {
        self.0 >= OWN_BASE
    }

    /// Whether this id is one of the misc passes (the passes drawn through `Scene::misc`, not through sprites).
    pub fn is_misc(self) -> bool {
        (MISC_BASE..MISC_BASE + MISC_PASSES as u16).contains(&self.0)
    }

    /// Whether this id is one of the armour dye passes (the passes that read a dye block).
    pub fn is_dye(self) -> bool {
        (DYE_BASE..DYE_BASE + DYE_PASSES as u16).contains(&self.0)
    }
}

/// The passes by name. Starts with the built-ins; [`register`](Self::register) adds more (a mod's pass gets the next id).
#[derive(Clone, Debug)]
pub struct ShaderRegistry {
    names: Vec<String>,
}

impl Default for ShaderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ShaderRegistry {
    pub fn new() -> Self {
        Self { names: BUILTIN.iter().chain(TILE_PASS_NAMES.iter()).chain(DYE_PASS_NAMES.iter()).chain(MISC_PASS_NAMES.iter()).chain([ITEM_GLOW].iter()).map(|s| s.to_string()).collect() }
    }

    /// The id of `name`, adding it when it is new. `None` only when the ids run out (more than 65535 passes).
    pub fn register(&mut self, name: &str) -> Option<ShaderId> {
        if let Some(id) = self.id(name) {
            return Some(id);
        }
        if self.names.len() >= u16::MAX as usize {
            return None;
        }
        self.names.push(name.to_string());
        Some(ShaderId(self.names.len() as u16))
    }

    /// The id of a registered pass.
    pub fn id(&self, name: &str) -> Option<ShaderId> {
        self.names.iter().position(|n| n == name).map(|i| ShaderId(i as u16 + 1))
    }

    /// The name of a pass (`None` for [`ShaderId::NONE`] and unknown ids).
    pub fn name(&self, id: ShaderId) -> Option<&str> {
        (id.0 as usize).checked_sub(1).and_then(|i| self.names.get(i)).map(String::as_str)
    }

    /// The number of passes, the built-ins included.
    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_ids_are_fixed() {
        let r = ShaderRegistry::new();
        assert_eq!(r.id(HORIZON_CLOUDS), Some(ShaderId::HORIZON_CLOUDS));
        assert_eq!(r.name(ShaderId::HORIZON_CLOUDS), Some(HORIZON_CLOUDS));
        assert_eq!(r.name(ShaderId::NONE), None);
        assert_eq!(r.len(), BUILTIN.len() + TILE_PASSES + DYE_PASSES + MISC_PASSES + 1);
        assert_eq!(r.id(ITEM_GLOW), Some(ShaderId::ITEM_GLOW));
        // The dye passes follow the tile passes: dye 0 is id 46, dye 39 is id 85 (pinned).
        assert_eq!(ShaderId::dye(0), ShaderId(46));
        assert_eq!(ShaderId::dye(39), ShaderId(85));
        assert_eq!(r.id("dye_ArmorAcid"), Some(ShaderId::dye(0)));
        assert_eq!(r.name(ShaderId::dye(39)), Some(DYE_PASS_NAMES[39]));
        assert!(ShaderId::dye(0).is_dye() && !ShaderId::tile(43).is_dye() && !ShaderId::NONE.is_dye());
        assert_eq!(r.id("tile_pass_00"), Some(ShaderId::tile(0)));
        assert_eq!(r.name(ShaderId::tile(43)), Some("tile_pass_43"));
        assert_eq!(ShaderId::tile(0), ShaderId(2));
        // The misc passes follow the dye passes: misc 0 is id 86, misc 15 is id 101 (pinned).
        assert_eq!(ShaderId::misc(0), ShaderId(86));
        assert_eq!(ShaderId::misc(15), ShaderId(101));
        assert_eq!(r.id("misc_Aurora"), Some(ShaderId::misc(0)));
        assert_eq!(r.name(ShaderId::misc(15)), Some("misc_WaterProcessor"));
        assert!(ShaderId::misc(0).is_misc() && !ShaderId::dye(39).is_misc() && !ShaderId::misc(0).is_dye());
    }

    #[test]
    fn a_mod_pass_gets_the_next_id_and_registering_twice_is_stable() {
        let mut r = ShaderRegistry::new();
        let a = r.register("mod_glow").unwrap();
        assert_eq!(a, ShaderId(ShaderId::ITEM_GLOW.0 + 1));
        assert_eq!(r.register("mod_glow"), Some(a));
        assert_eq!(r.register(HORIZON_CLOUDS), Some(ShaderId::HORIZON_CLOUDS));
        assert_eq!(r.name(a), Some("mod_glow"));
        assert_eq!(r.len(), BUILTIN.len() + TILE_PASSES + DYE_PASSES + MISC_PASSES + 2);
    }
}
