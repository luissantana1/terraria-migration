//! The slider panels of the Journey powers (`ProvideSlider` of `CreativePowers.cs`): the panel, the bar, and the three texts or four
//! difficulty pictures beside it that set a fixed value.

use std::collections::HashMap;

use trs_ui::draw::Assets;
use trs_ui::input::MouseKind;
use trs_ui::style::StyleDimension as SD;
use trs_ui::tree::{ElementTree, NodeId};
use trs_ui::widgets::{self, Widget};
use trs_ui::{sliders, text};

use crate::creative_client::{POWER_DIFFICULTY, POWER_RAIN_STRENGTH, POWER_SPAWN_RATE, POWER_TIME_RATE, POWER_WIND_STRENGTH};

const ORANGE_RED: [u8; 4] = [255, 69, 0, 255];
const CORNFLOWER_BLUE: [u8; 4] = [100, 149, 237, 255];

/// Every language key the page shows; the page keeps their texts from the moment it opens.
pub const KEYS: [&str; 14] = [
    "CreativePowers.WindWest",
    "CreativePowers.WindNone",
    "CreativePowers.WindEast",
    "CreativePowers.WeatherMonsoon",
    "CreativePowers.WeatherDrizzle",
    "CreativePowers.WeatherClearSky",
    "UI.Creative",
    "UI.Normal",
    "UI.Expert",
    "UI.Master",
    "GameUI.EastWind",
    "GameUI.WestWind",
    "CreativePowers.NPCSpawnRateSliderEnemySpawnsDisabled",
    "CreativePowers.CantUsePowerBecauseOfNoPermissionFromServer",
];

/// One mark beside a bar: what it sets, and for the difficulty pictures the text under the pointer.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub node: NodeId,
    pub value: f32,
    pub hover: Option<&'static str>,
}

/// The parts of one slider panel.
#[derive(Clone, Debug)]
pub struct SliderPanel {
    pub power_id: u16,
    pub panel: NodeId,
    pub bar: NodeId,
    pub marks: Vec<Mark>,
}

/// Fills the menu's slider element (its place in the menu is set already) with the power's panel.
pub fn dress(tree: &mut ElementTree, assets: &Assets, panel: NodeId, power_id: u16, value: f32, texts: &HashMap<String, String>) -> SliderPanel {
    let width = match power_id {
        POWER_TIME_RATE => 87.0,
        POWER_DIFFICULTY => 82.0,
        POWER_SPAWN_RATE => 77.0,
        _ => 132.0,
    };
    let skin = widgets::new_panel(tree, assets, None);
    tree.get_mut(panel).widget = tree.get(skin).widget.clone();
    {
        let e = tree.get_mut(panel);
        e.width = SD::from_pixels(width);
        e.height = SD::from_pixels(180.0);
    }
    tree.set_padding(panel, 12.0);
    let bar = sliders::new_vertical_slider(tree, assets, value, false);
    {
        let e = tree.get_mut(bar);
        e.width = SD::from_pixels(12.0);
        e.height = SD::new(-10.0, 1.0);
        e.left = SD::from_pixels(6.0);
        e.v_align = 0.5;
        if let Widget::VerticalSlider(s) = &mut e.widget {
            (s.empty_color, s.filled_color) = (ORANGE_RED, CORNFLOWER_BLUE);
        }
    }
    tree.append(panel, bar);
    let mut marks = Vec::new();
    let listens = MouseKind::LeftClick.bit() | MouseKind::MouseOver.bit() | MouseKind::MouseOut.bit();
    if power_id == POWER_DIFFICULTY {
        for (at, value, name, hover) in [(0.0, 1.0, "Master", "UI.Master"), (1.0 / 3.0, 0.66, "Expert", "UI.Expert"), (2.0 / 3.0, 0.33, "Normal", "UI.Normal"), (1.0, 0.0, "Creative", "UI.Creative")] {
            let node = widgets::new_image(tree, assets, &format!("Images/UI/WorldCreation/IconDifficulty{name}"));
            let e = tree.get_mut(node);
            (e.h_align, e.v_align) = (1.0, at);
            (e.left, e.top) = (SD::from_pixels(4.0), SD::from_pixels(2.0));
            e.listens |= listens;
            if let Widget::Image(i) = &mut e.widget {
                i.remove_floating_points = true;
            }
            tree.append(panel, node);
            marks.push(Mark { node, value, hover: Some(hover) });
        }
    } else {
        let say = |k: &str| texts.get(k).cloned().unwrap_or_default();
        let words = match power_id {
            POWER_TIME_RATE => ["x24".into(), "x12".into(), "x1".into()],
            POWER_SPAWN_RATE => ["x10".into(), "x1".into(), "x0".into()],
            POWER_WIND_STRENGTH => [say(KEYS[0]), say(KEYS[1]), say(KEYS[2])],
            _ => [say(KEYS[3]), say(KEYS[4]), say(KEYS[5])],
        };
        for (word, (at, value)) in words.iter().zip([(0.0, 1.0), (0.5, 0.5), (1.0, 0.0)]) {
            let node = text::new_ui_text(tree, assets, word, 1.0, false);
            let e = tree.get_mut(node);
            (e.h_align, e.v_align) = (1.0, at);
            e.listens |= listens;
            tree.append(panel, node);
            marks.push(Mark { node, value, hover: None });
        }
    }
    SliderPanel { power_id, panel, bar, marks }
}

fn remap(v: f32, from: [f32; 2], to: [f32; 2]) -> f32 {
    to[0] + (to[1] - to[0]) * ((v - from[0]) / (from[1] - from[0])).clamp(0.0, 1.0)
}

/// `StrengthMultiplierToGiveNPCs` for a place on the difficulty bar.
pub fn difficulty(value: f32) -> f32 {
    let v = if value <= 0.33 { remap(value, [0.0, 0.33], [0.5, 1.0]) } else { remap(value, [0.33, 1.0], [1.0, 3.0]) };
    (v * 20.0).round_ties_even() / 20.0
}

/// The text over a bar (`UpdateSliderAndShowMultiplierMouseOver` and its likes). `wind` is the world's wind and `rain` its strongest rain.
pub fn bar_text(power_id: u16, value: f32, wind: f32, rain: f32, texts: &HashMap<String, String>) -> String {
    let say = |k: &str| texts.get(k).cloned().unwrap_or_default();
    match power_id {
        POWER_TIME_RATE => format!("x{}", remap(value, [0.0, 1.0], [1.0, 24.0]).round_ties_even() as i32),
        POWER_DIFFICULTY => format!("x{:.2}", difficulty(value)),
        POWER_WIND_STRENGTH => {
            let speed = (wind * 50.0) as i32;
            match speed.signum() {
                -1 => say("GameUI.EastWind").replace("{0}", &speed.abs().to_string()),
                1 => say("GameUI.WestWind").replace("{0}", &speed.to_string()),
                _ => String::new(),
            }
        }
        POWER_RAIN_STRENGTH => format!("{} %", (rain * 100.0).round() as i32),
        _ if value == 0.0 => say("CreativePowers.NPCSpawnRateSliderEnemySpawnsDisabled"),
        _ => format!("x{:.2}", if value < 0.5 { remap(value, [0.0, 0.5], [0.1, 1.0]) } else { remap(value, [0.5, 1.0], [1.0, 10.0]) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texts_follow_the_bars() {
        let t = HashMap::from([("GameUI.EastWind".to_string(), "{0} mph E".to_string())]);
        assert_eq!(bar_text(POWER_TIME_RATE, 1.0, 0.0, 0.0, &t), "x24");
        assert_eq!(bar_text(POWER_SPAWN_RATE, 0.5, 0.0, 0.0, &t), "x1.00");
        assert_eq!(bar_text(POWER_DIFFICULTY, 0.33, 0.0, 0.0, &t), "x1.00");
        assert_eq!(bar_text(POWER_WIND_STRENGTH, 0.0, -0.4, 0.0, &t), "20 mph E");
        assert_eq!(bar_text(POWER_RAIN_STRENGTH, 0.0, 0.0, 0.25, &t), "25 %");
    }
}
