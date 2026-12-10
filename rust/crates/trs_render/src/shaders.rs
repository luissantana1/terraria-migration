//! Plan 69, 7g1 d: the pixel-shader passes a sprite can be drawn with (vanilla's `PixelShader.xnb` passes, and the passes
//! mods add). A sprite names its pass by [`ShaderId`]. The built-in ids are fixed (a test pins them); every other pass is
//! looked up by name in a [`ShaderRegistry`], so a mod adds its passes by name and never depends on another pass's number
//! (PLATFORM_ARCHITECTURE.md §10). A backend draws a pass only when it has the pass's code: a sprite naming a pass the
//! backend lacks is not drawn, and the frame stats count it (`sprites_no_pass`).

/// The name of vanilla's `HorizonClouds` pass (`PixelShader` pass 58; `shader-inventory-status.json`).
pub const HORIZON_CLOUDS: &str = "horizon_clouds";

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

/// The built-in passes, in id order: `ShaderId(i + 1)` is `BUILTIN[i]`, and the tile passes follow `BUILTIN`.
pub const BUILTIN: [&str; 1] = [HORIZON_CLOUDS];

/// A pixel-shader pass. [`ShaderId::NONE`] is the plain sprite path (no pass; the blend is the sprite's own).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ShaderId(pub u16);

impl ShaderId {
    /// No pass: the plain sprite pipeline.
    pub const NONE: ShaderId = ShaderId(0);
    /// vanilla's `HorizonClouds`, the first built-in pass.
    pub const HORIZON_CLOUDS: ShaderId = ShaderId(1);

    /// vanilla's `TileShader` pass `i` (0-43): the id after `HorizonClouds`. Panics for `i` outside 0-43.
    pub fn tile(i: u16) -> ShaderId {
        assert!((i as usize) < TILE_PASSES, "TileShader pass {i} is not built (0-43)");
        ShaderId(2 + i)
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
        Self { names: BUILTIN.iter().chain(TILE_PASS_NAMES.iter()).map(|s| s.to_string()).collect() }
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
        assert_eq!(r.len(), BUILTIN.len() + TILE_PASSES);
        assert_eq!(r.id("tile_pass_00"), Some(ShaderId::tile(0)));
        assert_eq!(r.name(ShaderId::tile(43)), Some("tile_pass_43"));
        assert_eq!(ShaderId::tile(0), ShaderId(2));
    }

    #[test]
    fn a_mod_pass_gets_the_next_id_and_registering_twice_is_stable() {
        let mut r = ShaderRegistry::new();
        let a = r.register("mod_glow").unwrap();
        assert_eq!(a, ShaderId(2 + TILE_PASSES as u16));
        assert_eq!(r.register("mod_glow"), Some(a));
        assert_eq!(r.register(HORIZON_CLOUDS), Some(ShaderId::HORIZON_CLOUDS));
        assert_eq!(r.name(a), Some("mod_glow"));
        assert_eq!(r.len(), BUILTIN.len() + TILE_PASSES + 1);
    }
}
