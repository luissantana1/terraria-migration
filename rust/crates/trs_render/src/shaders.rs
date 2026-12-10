//! Plan 69, 7g1 d: the pixel-shader passes a sprite can be drawn with (vanilla's `PixelShader.xnb` passes, and the passes
//! mods add). A sprite names its pass by [`ShaderId`]. The built-in ids are fixed (a test pins them); every other pass is
//! looked up by name in a [`ShaderRegistry`], so a mod adds its passes by name and never depends on another pass's number
//! (PLATFORM_ARCHITECTURE.md §10). A backend draws a pass only when it has the pass's code: a sprite naming a pass the
//! backend lacks is not drawn, and the frame stats count it (`sprites_no_pass`).

/// The name of vanilla's `HorizonClouds` pass (`PixelShader` pass 58; `shader-inventory-status.json`).
pub const HORIZON_CLOUDS: &str = "horizon_clouds";

/// The built-in passes, in id order: `ShaderId(i + 1)` is `BUILTIN[i]`.
pub const BUILTIN: [&str; 1] = [HORIZON_CLOUDS];

/// A pixel-shader pass. [`ShaderId::NONE`] is the plain sprite path (no pass; the blend is the sprite's own).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ShaderId(pub u16);

impl ShaderId {
    /// No pass: the plain sprite pipeline.
    pub const NONE: ShaderId = ShaderId(0);
    /// vanilla's `HorizonClouds`, the first built-in pass.
    pub const HORIZON_CLOUDS: ShaderId = ShaderId(1);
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
        Self { names: BUILTIN.iter().map(|s| s.to_string()).collect() }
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
        assert_eq!(r.len(), BUILTIN.len());
    }

    #[test]
    fn a_mod_pass_gets_the_next_id_and_registering_twice_is_stable() {
        let mut r = ShaderRegistry::new();
        let a = r.register("mod_glow").unwrap();
        assert_eq!(a, ShaderId(2));
        assert_eq!(r.register("mod_glow"), Some(a));
        assert_eq!(r.register(HORIZON_CLOUDS), Some(ShaderId::HORIZON_CLOUDS));
        assert_eq!(r.name(a), Some("mod_glow"));
        assert_eq!(r.len(), 2);
    }
}
