//! The buff tooltip (plan 70, 8e1g): vanilla's `MouseText_DrawBuffTooltip` (Main.cs 21569-21715). It draws the buff's description
//! above the mouse text (five passes: four black copies one pixel out in x and y, then the text in the pulse grey), and, when a
//! banner is under the mouse (`bannerMouseOver`), the names of the NPCs whose banners the player has.
//!
//! The layout is a pure function (`plan_buff_tooltip`): the positions, the clamp to the screen and the colours, with the text
//! measure as a closure. `draw_buff_tooltip` draws the plan. The position after the clamp is the new `X` and `Y` that
//! `MouseTextInner` passes on to the plain box (`mouse_text::draw_mouse_text_inner`).
//!
//! Caller inputs (`BuffIn`): `bannerMouseOver`, the banner NPC names in `BannerSystem` order (only the banners the local player
//! has, names resolved by the caller from `trs_lang`), and the ellipsis string (`UI.Ellipsis`). `buffTime` is NOT read here: it
//! belongs to the buff draw hook (8c2), not to this function.
//!
//! Gaps (named in the 8e1g status): the text draw is the plain `DrawString` (no chat tags, as vanilla); a two-line buff string is
//! drawn as one string, as vanilla's `DrawString` does, and the layout of its second line depends on the font's line spacing.

use trs_render::ui::UiBatch;

use crate::chat::Rgba;
use crate::mouse_text::{BoxEnv, MouseTextError};
use crate::textdraw::{self, FontId, TextFonts};

/// The banner part of the buff tooltip: the caller's values.
#[derive(Clone, Copy, Debug)]
pub struct BuffIn<'a> {
    /// `Main.bannerMouseOver`: the mouse is over a banner (the names are drawn only then).
    pub banner_mouse_over: bool,
    /// The NPC names of the banners the local player has, in `BannerSystem` order (`Lang.GetNPCNameValue`).
    pub names: &'a [String],
    /// `Language.GetTextValue("UI.Ellipsis")`: the text of the last banner that does not fit.
    pub ellipsis: &'a str,
}

/// What the buff tooltip draws: the final position (`X`, `Y` after the clamp) and every text draw in vanilla's order, as
/// (position, text, colour).
#[derive(Clone, Debug, PartialEq)]
pub struct BuffPlan {
    pub pos: [i32; 2],
    pub draws: Vec<([i32; 2], String, Rgba)>,
}

/// The four black copies' offsets (`case 0..3`), then the text itself (`default`).
const OFFSETS: [(i32, i32); 5] = [(-2, 0), (2, 0), (0, -2), (0, 2), (0, 0)];

/// `MouseText_DrawBuffTooltip` (Main.cs 21569-21715) as a plan. `origin` is `(X, Y)` as `MouseTextInner` passes them;
/// `mouse_text_size` is `MeasureString(cursorText)`; `pulse` is `mouseTextColor`; `measure` is `MeasureString` of a string.
#[allow(clippy::too_many_arguments)]
pub fn plan_buff_tooltip(
    buff: &str,
    origin: [i32; 2],
    mouse_text_size: [f32; 2],
    screen: [i32; 2],
    pulse: u8,
    banners: &BuffIn,
    measure: &dyn Fn(&str) -> [f32; 2],
) -> BuffPlan {
    // `num` is the banner column width, `num2` the bottom margin, `num3` the banner that does not fit (-1: none); `num4` is 1.
    let num = 220i32;
    let num2 = 72i32;
    let mut num3 = -1i32;
    let [x0, y0] = origin;
    // The list of text boxes whose far corners set the clamp: the buff, the cursor text, then each banner name.
    let mut list: Vec<[f32; 2]> = vec![measure(buff), mouse_text_size];
    // `(int)((float)(screenHeight - Y - 24 - num2) * num4) / 20`, at least 1.
    let mut num5 = (((screen[1] - y0 - 24 - num2) as f32) as i32) / 20;
    if num5 < 1 {
        num5 = 1;
    }
    if banners.banner_mouse_over {
        for (idx, name) in banners.names.iter().enumerate() {
            let num6 = idx as i32 + 1;
            let v = measure(name.as_str());
            let mut num7 = x0;
            let mut num8 = y0 + v[1] as i32 + num6 * 20 + 10;
            let num10 = num6 / num5;
            for _ in 0..num10 {
                num7 += num;
                num8 -= num5 * 20;
            }
            if ((num7 - 24 - num) as f32) > screen[0] as f32 {
                num3 = num6;
                break;
            }
            // `new Vector2(num7, num8) + vector2 - p.ToVector2()`: relative to the origin before the clamp
            list.push([num7 as f32 + v[0] - x0 as f32, num8 as f32 + v[1] - y0 as f32]);
        }
    }
    let mut zero = [0.0f32, 0.0f32];
    for v in &list {
        if zero[0] < v[0] {
            zero[0] = v[0];
        }
        if zero[1] < v[1] {
            zero[1] = v[1];
        }
    }
    let (mut x, mut y) = (x0, y0);
    if x as f32 + zero[0] + 24.0 > screen[0] as f32 {
        x = (screen[0] as f32 - zero[0] - 24.0) as i32;
    }
    if y as f32 + zero[1] + 4.0 > screen[1] as f32 {
        y = (screen[1] as f32 - zero[1] - 4.0) as i32;
    }
    let black = [0u8, 0, 0, 255];
    let grey = [pulse, pulse, pulse, pulse];
    let base_y = y + mouse_text_size[1] as i32;
    let mut draws = Vec::new();
    for (k, (dx, dy)) in OFFSETS.iter().enumerate() {
        let color = if k < 4 { black } else { grey };
        draws.push(([x + dx, base_y + dy], buff.to_string(), color));
    }
    if banners.banner_mouse_over {
        let mut num13 = 0i32;
        for name in banners.names {
            num13 += 1;
            let mut flag = false;
            for (m, (dx, dy)) in OFFSETS.iter().enumerate() {
                let num16 = (num13 - 1) / num5;
                let num14 = x + num * num16;
                let num15 = y + mouse_text_size[1] as i32 + num13 * 20 + 10 - num5 * 20 * num16;
                let mut text: &str = name;
                if num3 == num13 {
                    text = banners.ellipsis;
                    flag = true;
                }
                let color = if m < 4 {
                    black
                } else {
                    // `num17 = (float)(int)mouseTextColor / 255f`: the banner's green at the pulse
                    let num17 = pulse as f32 / 255f32;
                    [(80f32 * num17) as u8, (255f32 * num17) as u8, (120f32 * num17) as u8, pulse]
                };
                draws.push(([num14 + dx, num15 + dy], text.to_string(), color));
            }
            if flag {
                break;
            }
        }
    }
    BuffPlan { pos: [x, y], draws }
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `MouseText_DrawBuffTooltip` with its draws: the plan of `plan_buff_tooltip` with the font's measure, drawn with `DrawString`
/// (`FontAssets.MouseText`, scale 1, no shadow). `x` and `y` are updated to the clamped position (the `ref` of vanilla).
#[allow(clippy::too_many_arguments)]
pub fn draw_buff_tooltip(
    batch: &mut UiBatch,
    fonts: &TextFonts,
    buff: &str,
    x: &mut i32,
    y: &mut i32,
    mouse_text_size: [f32; 2],
    env: &BoxEnv,
    pulse: u8,
    banners: &BuffIn,
) -> Result<(), MouseTextError> {
    let measure = |s: &str| textdraw::measure(fonts, FontId::MouseText, &units(s));
    let plan = plan_buff_tooltip(buff, [*x, *y], mouse_text_size, env.screen, pulse, banners, &measure);
    *x = plan.pos[0];
    *y = plan.pos[1];
    for (pos, text, color) in &plan.draws {
        textdraw::draw_string(batch, fonts, FontId::MouseText, &units(text), [pos[0] as f32, pos[1] as f32], *color, [0.0, 0.0], [1.0, 1.0])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic measure: 6 px a character, 16 px a line (the test fonts of `mouse_text::test_support`).
    fn measure(s: &str) -> [f32; 2] {
        let w = s.split('\n').map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 6.0;
        let h = s.split('\n').count() as f32 * 16.0;
        [w, h]
    }

    const SCREEN: [i32; 2] = [1280, 720];
    const ORIGIN: [i32; 2] = [314, 214];

    fn no_banners() -> BuffIn<'static> {
        BuffIn { banner_mouse_over: false, names: &[], ellipsis: "UI.Ellipsis" }
    }

    fn plan(buff: &str, origin: [i32; 2], mouse: &str, screen: [i32; 2], banners: &BuffIn) -> BuffPlan {
        plan_buff_tooltip(buff, origin, measure(mouse), screen, 255, banners, &measure)
    }

    /// The five passes of the buff string, as positions and colours.
    fn passes(p: &BuffPlan, buff: &str) -> Vec<([i32; 2], Rgba)> {
        p.draws.iter().filter(|d| d.1 == buff).map(|d| (d.0, d.2)).collect()
    }

    #[test]
    fn one_line_buff_in_the_middle_draws_its_outline_and_the_text() {
        // "Ironskin" 48 x 16; the cursor text "Item name" 54 x 16: no clamp
        let p = plan("Ironskin", ORIGIN, "Item name", SCREEN, &no_banners());
        assert_eq!(p.pos, [314, 214]);
        let black = [0, 0, 0, 255];
        let grey = [255, 255, 255, 255];
        assert_eq!(
            passes(&p, "Ironskin"),
            vec![([312, 230], black), ([316, 230], black), ([314, 228], black), ([314, 232], black), ([314, 230], grey)]
        );
    }

    #[test]
    fn two_line_buff_in_the_middle_is_measured_by_its_widest_line_and_its_height() {
        // "Well Fed" / "Mining": 48 x 32 is the box; the cursor text "Torch" 30 x 16: still no clamp
        let p = plan("Well Fed\nMining", ORIGIN, "Torch", SCREEN, &no_banners());
        assert_eq!(p.pos, [314, 214]);
        assert_eq!(passes(&p, "Well Fed\nMining")[4].0, [314, 230], "the text starts one cursor line below the origin");
    }

    #[test]
    fn one_line_buff_at_the_right_edge_moves_left_by_the_clamp() {
        // "Regeneration" 72 x 16 at x 1250 on a 1280 screen: 1250 + 72 + 24 > 1280, so x = 1280 - 72 - 24 = 1184
        let p = plan("Regeneration", [1250, 214], "Hi", SCREEN, &no_banners());
        assert_eq!(p.pos, [1184, 214]);
    }

    #[test]
    fn two_line_buff_at_the_bottom_edge_moves_up_by_the_clamp() {
        // "Campfire" / "Cozy": 48 x 32 at y 214 on a 240 screen: 214 + 32 + 4 > 240, so y = 240 - 32 - 4 = 204
        let p = plan("Campfire\nCozy", ORIGIN, "Tool", [1280, 240], &no_banners());
        assert_eq!(p.pos, [314, 204]);
        assert_eq!(passes(&p, "Campfire\nCozy")[4].0, [314, 220]);
    }

    #[test]
    fn the_five_buff_strings_clamp_to_the_right_edge_by_their_own_width() {
        // origin x 1250, screen 1280: the box is the widest of the buff and the cursor text (24 px here)
        let cases: [(&str, i32); 5] = [
            ("Ironskin", 1208),          // 48 px
            ("Regeneration", 1184),      // 72 px
            ("Well Fed\nMining", 1208),  // 48 px, two lines
            ("Campfire\nCozy", 1208),    // 48 px, two lines
            ("Summoning", 1202),         // 54 px
        ];
        for (buff, want_x) in cases {
            let p = plan(buff, [1250, 214], "Item", SCREEN, &no_banners());
            assert_eq!(p.pos[0], want_x, "{buff:?} clamps to the right edge");
            assert_eq!(p.pos[1], 214, "{buff:?} is not clamped vertically");
            assert_eq!(passes(&p, buff).len(), 5, "{buff:?} draws its five passes");
        }
    }

    #[test]
    fn banners_draw_their_names_below_the_buff_in_the_banner_green() {
        // two banners: "Zombie" and "Skeleton"; num5 = (720 - 214 - 24 - 72) / 20 = 20, so no column shift
        let names = ["Zombie".to_string(), "Skeleton".to_string()];
        let b = BuffIn { banner_mouse_over: true, names: &names, ellipsis: "UI.Ellipsis" };
        let p = plan("Ironskin", ORIGIN, "Item", SCREEN, &b);
        assert_eq!(p.pos, [314, 214]);
        let green = [80, 255, 120, 255];
        // the first name at y = 214 + 16 + 20 + 10 = 260 (the text), the second at 280
        assert_eq!(passes(&p, "Zombie")[4], ([314, 260], green));
        assert_eq!(passes(&p, "Skeleton")[4], ([314, 280], green));
        assert_eq!(passes(&p, "Zombie")[0].1, [0, 0, 0, 255], "the black outline of a name");
        assert_eq!(p.draws.len(), 5 + 5 + 5, "the buff's five passes and five per banner");
    }

    #[test]
    fn a_banner_name_that_does_not_fit_is_the_ellipsis_and_stops_the_list() {
        // screen height 340 gives num5 = (340 - 214 - 96) / 20 = 1: each banner index shifts a column of 220. The third name
        // would be at 314 + 3 * 220 = 974, and 974 - 244 > 300 (the screen width): it is the ellipsis, and the list stops there.
        let names = ["Banner1".to_string(), "Banner2".to_string(), "Banner3".to_string(), "Banner4".to_string()];
        let b = BuffIn { banner_mouse_over: true, names: &names, ellipsis: "UI.Ellipsis" };
        let p = plan("Ironskin", ORIGIN, "Item", [300, 340], &b);
        let texts: Vec<&str> = p.draws.iter().map(|d| d.1.as_str()).collect();
        assert!(texts.contains(&"UI.Ellipsis"), "the overflowing banner shows the ellipsis");
        assert!(!texts.contains(&"Banner3") && !texts.contains(&"Banner4"), "names past the ellipsis are not drawn");
        assert!(texts.contains(&"Banner1"));
    }

    #[test]
    fn without_a_banner_mouse_over_the_names_are_not_drawn() {
        let names = ["Zombie".to_string()];
        let b = BuffIn { banner_mouse_over: false, names: &names, ellipsis: "UI.Ellipsis" };
        let p = plan("Ironskin", ORIGIN, "Item", SCREEN, &b);
        assert_eq!(p.draws.len(), 5);
    }
}
