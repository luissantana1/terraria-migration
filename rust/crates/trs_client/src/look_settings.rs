//! The settings that only change how the game looks and sounds, as the drawing code reads them (`Main.qaStyle`, `BackgroundEnabled`, `ChildSafety`
//! and others are statics in the original). The frame writes them, the drawing threads read them.

use std::sync::RwLock;

use trs_ui::menu::MenuSettings;
use trs_world::light::LightMode;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// `Main.gfxQuality`: 1, or what the graphics quality setting says.
    pub quality: f32,
    /// `Lighting.Mode`.
    pub light: LightMode,
    /// `Main.MapScale`: the size of the minimap.
    pub map_scale: f32,
    pub backgrounds: bool,
    /// `ChildSafety.Disabled`: blood and gore are shown.
    pub gore: bool,
    pub wobble: bool,
    pub item_text: bool,
    pub boss_text: bool,
    pub flashy_interface: bool,
    pub flashy_world: bool,
    pub cave_parallax: f32,
    pub cursor: [u8; 4],
    pub cursor_border: [u8; 4],
    /// `Main.showFrameRate`.
    pub show_fps: bool,
}

const START: Look = Look {
    quality: 1.0,
    light: LightMode::Color,
    map_scale: 1.0,
    backgrounds: true,
    gore: true,
    wobble: true,
    item_text: true,
    boss_text: true,
    flashy_interface: true,
    flashy_world: true,
    cave_parallax: 0.88,
    cursor: [255, 50, 95, 255],
    cursor_border: [64, 64, 64, 64],
    show_fps: false,
};

static NOW: RwLock<Look> = RwLock::new(START);

pub fn now() -> Look {
    NOW.read().map_or(START, |l| *l)
}

pub fn set(s: &MenuSettings) {
    trs_ui::slot::highlight_new_items(s.highlight_new_items);
    let look = Look {
        quality: [1.0, 1.0, 0.5, 0.0][s.qa_style.clamp(0, 3) as usize],
        light: light_of(&s.light_mode_key),
        map_scale: s.map_scale.clamp(0.5, 1.0),
        backgrounds: s.background_enabled,
        gore: s.child_safety_disabled,
        wobble: s.miners_wobble,
        item_text: s.show_item_text,
        boss_text: s.boss_life_text,
        flashy_interface: s.flashy_effects_interface,
        flashy_world: s.flashy_effects_world,
        cave_parallax: s.cave_parallax,
        cursor: s.mouse_colour,
        cursor_border: s.mouse_border_colour,
        show_fps: s.show_fps,
    };
    if let Ok(mut l) = NOW.write() {
        *l = look;
    }
}

/// The mode a settings key names.
fn light_of(key: &str) -> LightMode {
    crate::config_file::LIGHT_MODE_KEYS.iter().position(|k| *k == key).map_or(LightMode::Color, |i| LightMode::ALL[i])
}

/// `Lighting.NextLightMode()`.
pub fn next_light_mode(s: &mut MenuSettings) {
    let i = LightMode::ALL.iter().position(|m| *m == light_of(&s.light_mode_key)).unwrap_or(3);
    s.light_mode_key = crate::config_file::LIGHT_MODE_KEYS[(i + 1) % 4].into();
}

impl Look {
    /// `Main.maxDustToDraw`.
    pub fn dust(&self) -> i32 {
        let mut n = (6000.0 * (self.quality * 0.7 + 0.3)) as i32;
        if self.quality < 0.9 {
            n = (n as f32 * self.quality) as i32;
        }
        n.max(1000)
    }

    pub fn gore_env(&self) -> trs_present::gore::GoreEnv {
        trs_present::gore::GoreEnv { gore_time: (600.0 * self.quality) as i32, child_safety_enabled: !self.gore, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quality_sets_the_dust_as_the_original_does() {
        assert_eq!(START.dust(), 6000);
        assert_eq!(Look { quality: 0.5, ..START }.dust(), 1949);
        assert_eq!(Look { quality: 0.0, ..START }.dust(), 1000);
        assert_eq!(Look { quality: 0.5, ..START }.gore_env().gore_time, 300);
    }
}
