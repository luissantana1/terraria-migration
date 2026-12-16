//! The generic group option button (plan 70, 8g7e): `GameContent/UI/Elements/GroupOptionButton.cs` (290). One button of a group
//! of options: a spliced grey panel tinted by its colour, a highlight rim when it is the current option, a hover border, an
//! optional icon, and a title text. The bestiary filter and sort buttons (8g5b) and the emote menu's group buttons use it.
//!
//! Pattern B for the draw: [`GroupOptionButton::draw`] returns a record ([`GroupOptionDraw`]): the rectangles and colours the
//! vanilla `DrawSelf` sends (the spliced panels, the rim, the border, the icon), plus the hover sound flag. The title text is
//! recorded as caller text and position (its font layout is the text port's).
//!
//! Client-kept state (UI only, see the status): `sounded_hover` (vanilla's `_soundedHover`), `hovered`. The option value and the
//! current option are the caller's (`SetCurrentOption`).
//!
//! Out events (never performed here): sound 12 on the first hovered draw (`DrawSelf`) and on `LeftMouseDown`. The click itself is
//! the host's (vanilla's `OnLeftClick` handler on the element).
//!
//! Gaps: the panel textures are the texture port's (their names are recorded); the title text is recorded, not laid out. The
//! `SetColorsBasedOnSelectionState` colours are used through [`selection_style`], which the bestiary filter grid also uses.

use crate::bestiary_options::{lerp_color, scale_color, Rgba};
use crate::style::{CalculatedStyle, Rect};

/// `Images/UI/CharCreation/PanelGrayscale`: the base panel (`_BasePanelTexture`).
pub const BASE_PANEL: &str = "Images/UI/CharCreation/PanelGrayscale";
/// `Images/UI/CharCreation/CategoryPanelHighlight`: the rim of the current option.
pub const SELECTED_BORDER: &str = "Images/UI/CharCreation/CategoryPanelHighlight";
/// `Images/UI/CharCreation/CategoryPanelBorder`: the hover border.
pub const HOVERED_BORDER: &str = "Images/UI/CharCreation/CategoryPanelBorder";
/// The slice depth of the three spliced panels (`DrawSplicedPanel(..., 10, 10, 10, 10, ...)`).
pub const SLICE: i32 = 10;
/// The default size (`Width.Set(44f)`, `Height.Set(34f)`).
pub const DEFAULT_SIZE: [f32; 2] = [44.0, 34.0];
/// `Colors.InventoryDefaultColor` (`new Color(63, 65, 151, 255)`).
pub const INVENTORY_DEFAULT: Rgba = [63, 65, 151, 255];
/// `_whiteLerp = 0.7f`.
pub const WHITE_LERP: f32 = 0.7;
/// `InnerHighlightRim = 7` (the default).
pub const INNER_HIGHLIGHT_RIM: i32 = 7;
/// `SoundEngine.PlaySound(12)`: the UI hover and press sound.
pub const SOUND_UI_HOVER: u32 = 12;

/// The colours of the selection state (`SetColorsBasedOnSelectionState`): the picked and unpicked colour and opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionColors {
    pub picked: Rgba,
    pub unpicked: Rgba,
    pub opacity_picked: f32,
    pub opacity_unpicked: f32,
}

/// The colour and opacity of a button for its selection state. Vanilla's `_UseOverrideColors` branch.
pub fn selection_style(selected: bool, c: &SelectionColors) -> (Rgba, f32) {
    if selected {
        (c.picked, c.opacity_picked)
    } else {
        (c.unpicked, c.opacity_unpicked)
    }
}

/// `GroupOptionButton.Icon` and its draw state: the texture path, the scale, the offset, the frame and the colour.
#[derive(Clone, Debug, PartialEq)]
pub struct IconSpec {
    pub texture: String,
    pub scale: f32,
    pub offset: [f32; 2],
    pub frame: Option<Rect>,
    pub color: Rgba,
}

/// The title text (`UIText` with the given text size, alignment and width reduction). The text itself is the caller's.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleSpec {
    pub text: String,
    pub text_size: f32,
    pub color: Rgba,
    pub h_align: f32,
    pub v_align: f32,
    pub width_reduction: f32,
}

/// One drawn spliced panel: the texture, its rectangle (the `(int)` casts) and its colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Splice {
    pub texture: &'static str,
    pub rect: Rect,
    pub slice: i32,
    pub color: Rgba,
}

/// The draw record of one button (`DrawSelf`).
#[derive(Clone, Debug, PartialEq)]
pub struct GroupOptionDraw {
    /// `Color.Lerp(Black, color, FadeFromBlack) * opacity` on [`BASE_PANEL`].
    pub panel: Splice,
    /// The rim of the current option (drawn when selected and `ShowHighlightWhenSelected`): inset by [`INNER_HIGHLIGHT_RIM`].
    pub highlight: Option<Splice>,
    /// The hover border in the border colour.
    pub hover_border: Option<Splice>,
    /// The icon: its position is the rectangle's top-left plus 1 pixel and the offset; the colour is lerped while not hovered
    /// and not selected.
    pub icon: Option<IconDraw>,
    /// True when this draw plays the hover sound (the first hovered draw, vanilla's `_soundedHover` flag).
    pub hover_sound: bool,
}

/// The icon's draw: the texture, its position, source frame, scale and colour.
#[derive(Clone, Debug, PartialEq)]
pub struct IconDraw {
    pub texture: String,
    pub pos: [f32; 2],
    pub frame: Option<Rect>,
    pub scale: f32,
    pub color: Rgba,
}

/// `GroupOptionButton<T>`. `T` is the option type (the bestiary uses `int` filter and sort ids, the emote menu uses none).
#[derive(Clone, Debug, PartialEq)]
pub struct GroupOptionButton<T: PartialEq + Clone> {
    pub option: T,
    pub current: T,
    pub description: Option<String>,
    pub title: Option<TitleSpec>,
    pub icon: Option<IconSpec>,
    pub color: Rgba,
    pub opacity: f32,
    pub fade_from_black: f32,
    pub inner_highlight_rim: i32,
    pub show_highlight_when_selected: bool,
    pub border_color: Rgba,
    pub overrides: Option<SelectionColors>,
    /// Client-kept: the hover state (`MouseOver`, `MouseOut`).
    pub hovered: bool,
    /// Client-kept: vanilla's `_soundedHover`, so the hover sound plays once per hover.
    pub sounded_hover: bool,
}

impl<T: PartialEq + Clone> GroupOptionButton<T> {
    /// The constructor: the option is both the current and its own value; the colour is `InventoryDefaultColor` at opacity 0.7;
    /// the title is `UIText(title, textSize)`. The caller gives the title text (localized by the caller) and the description.
    pub fn new(option: T, title: Option<TitleSpec>, description: Option<String>, icon: Option<IconSpec>) -> Self {
        GroupOptionButton {
            current: option.clone(),
            option,
            description,
            title,
            icon,
            color: INVENTORY_DEFAULT,
            opacity: 0.7,
            fade_from_black: 1.0,
            inner_highlight_rim: INNER_HIGHLIGHT_RIM,
            show_highlight_when_selected: true,
            border_color: [255, 255, 255, 255],
            overrides: None,
            hovered: false,
            sounded_hover: false,
        }
    }

    /// `IsSelected`: the current option equals this button's option.
    pub fn is_selected(&self) -> bool {
        self.current == self.option
    }

    /// `SetCurrentOption`.
    pub fn set_current(&mut self, option: T) {
        self.current = option;
    }

    /// `SetColor(color, opacity)`.
    pub fn set_color(&mut self, color: Rgba, opacity: f32) {
        self.color = color;
        self.opacity = opacity;
    }

    /// `SetColorsBasedOnSelectionState`.
    pub fn set_colors_by_selection(&mut self, colors: SelectionColors) {
        self.overrides = Some(colors);
    }

    /// `SetBorderColor`.
    pub fn set_border_color(&mut self, color: Rgba) {
        self.border_color = color;
    }

    /// `MouseOver`: the hover flag on. The sound is played by the next draw (see [`GroupOptionDraw::hover_sound`]).
    pub fn mouse_over(&mut self) {
        self.hovered = true;
    }

    /// `MouseOut`.
    pub fn mouse_out(&mut self) {
        self.hovered = false;
    }

    /// `LeftMouseDown`: the press sound, out event.
    pub fn left_mouse_down(&self) -> u32 {
        SOUND_UI_HOVER
    }

    /// The colour and opacity used by `DrawSelf` for the current state (the override colours when set).
    pub fn style(&self) -> (Rgba, f32) {
        match &self.overrides {
            Some(c) => selection_style(self.is_selected(), c),
            None => (self.color, self.opacity),
        }
    }

    /// `DrawSelf` on the element's rectangle. Updates the client-kept hover sound flag (vanilla's order: the sound check first,
    /// then the draws). The rectangle is the element's `GetDimensions()` (the `(int)` casts of the panels).
    pub fn draw(&mut self, dims: CalculatedStyle) -> GroupOptionDraw {
        let hover_sound = if self.hovered {
            let first = !self.sounded_hover;
            self.sounded_hover = true;
            first
        } else {
            self.sounded_hover = false;
            false
        };
        let (color, num) = self.style();
        let selected = self.is_selected();
        let outer = dims.to_rectangle();
        let panel_color = scale_color(lerp_color([0, 0, 0, 255], color, self.fade_from_black), num);
        let panel = Splice { texture: BASE_PANEL, rect: outer, slice: SLICE, color: panel_color };
        let highlight = if selected && self.show_highlight_when_selected {
            let rim = self.inner_highlight_rim;
            Some(Splice {
                texture: SELECTED_BORDER,
                rect: Rect { x: outer.x + rim, y: outer.y + rim, width: outer.width - rim * 2, height: outer.height - rim * 2 },
                slice: SLICE,
                color: scale_color(lerp_color(color, [255, 255, 255, 255], WHITE_LERP), num),
            })
        } else {
            None
        };
        let hover_border = if self.hovered {
            Some(Splice { texture: HOVERED_BORDER, rect: outer, slice: SLICE, color: self.border_color })
        } else {
            None
        };
        let icon = self.icon.as_ref().map(|ic| {
            let mut c2 = ic.color;
            if !self.hovered && !selected {
                c2 = scale_color(lerp_color(color, c2, WHITE_LERP), num);
            }
            IconDraw {
                texture: ic.texture.clone(),
                pos: [dims.x + 1.0 + ic.offset[0], dims.y + 1.0 + ic.offset[1]],
                frame: ic.frame,
                scale: ic.scale,
                color: c2,
            }
        });
        GroupOptionDraw { panel, highlight, hover_border, icon, hover_sound }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(option: i32) -> GroupOptionButton<i32> {
        GroupOptionButton::new(option, None, None, None)
    }

    #[test]
    fn a_new_button_is_selected_and_colours_are_the_inventory_defaults() {
        let b = button(3);
        assert!(b.is_selected());
        assert_eq!(b.style(), (INVENTORY_DEFAULT, 0.7));
    }

    #[test]
    fn selection_colours_pick_by_state() {
        let c = SelectionColors { picked: [152, 175, 235, 255], unpicked: INVENTORY_DEFAULT, opacity_picked: 1.0, opacity_unpicked: 0.7 };
        let mut b = button(1);
        b.set_colors_by_selection(c);
        assert_eq!(b.style(), ([152, 175, 235, 255], 1.0));
        b.set_current(2);
        assert_eq!(b.style(), (INVENTORY_DEFAULT, 0.7));
        assert_eq!(selection_style(false, &c), (INVENTORY_DEFAULT, 0.7));
    }

    #[test]
    fn the_panel_is_tinted_by_fade_and_opacity_with_truncation() {
        // Color.Lerp(Black, (63,65,151,255), 0.5) = (31,32,75,255); the unselected opacity 0.7 truncates each channel.
        let mut b = button(1);
        b.fade_from_black = 0.5;
        b.set_current(2);
        let d = b.draw(CalculatedStyle::new(10.0, 20.0, 44.0, 34.0));
        assert_eq!(d.panel.color, [21, 22, 52, 178]);
        assert_eq!(d.panel.rect, Rect { x: 10, y: 20, width: 44, height: 34 });
        assert_eq!(d.panel.slice, 10);
        assert!(d.highlight.is_none());
        assert!(d.hover_border.is_none());
    }

    #[test]
    fn the_rim_is_inset_by_the_highlight_width_when_selected() {
        let mut b = button(1);
        let d = b.draw(CalculatedStyle::new(0.0, 0.0, 44.0, 34.0));
        let rim = d.highlight.expect("selected button has a rim");
        assert_eq!(rim.rect, Rect { x: 7, y: 7, width: 30, height: 20 });
        b.show_highlight_when_selected = false;
        assert!(b.draw(CalculatedStyle::new(0.0, 0.0, 44.0, 34.0)).highlight.is_none());
    }

    #[test]
    fn hover_sound_plays_once_per_hover_and_the_border_follows_the_hover() {
        let mut b = button(1);
        b.set_border_color([255, 231, 69, 255]);
        b.mouse_over();
        let first = b.draw(CalculatedStyle::new(0.0, 0.0, 44.0, 34.0));
        let second = b.draw(CalculatedStyle::new(0.0, 0.0, 44.0, 34.0));
        assert!(first.hover_sound);
        assert!(!second.hover_sound);
        assert_eq!(first.hover_border.as_ref().map(|s| s.color), Some([255, 231, 69, 255]));
        b.mouse_out();
        let third = b.draw(CalculatedStyle::new(0.0, 0.0, 44.0, 34.0));
        assert!(!third.hover_sound && third.hover_border.is_none());
        b.mouse_over();
        assert!(b.draw(CalculatedStyle::new(0.0, 0.0, 44.0, 34.0)).hover_sound);
        assert_eq!(b.left_mouse_down(), 12);
    }

    #[test]
    fn the_icon_lerps_its_colour_only_while_idle_and_unselected() {
        let icon = IconSpec { texture: "Images/x".into(), scale: 1.0, offset: [2.0, 3.0], frame: None, color: [255, 255, 255, 255] };
        let mut b = GroupOptionButton::new(1, None, None, Some(icon));
        b.set_current(2);
        let idle = b.draw(CalculatedStyle::new(5.0, 6.0, 44.0, 34.0)).icon.unwrap();
        assert_eq!(idle.pos, [8.0, 10.0]);
        assert_eq!(idle.color, scale_color(lerp_color(INVENTORY_DEFAULT, [255, 255, 255, 255], 0.7), 0.7));
        b.mouse_over();
        let hovered = b.draw(CalculatedStyle::new(5.0, 6.0, 44.0, 34.0)).icon.unwrap();
        assert_eq!(hovered.color, [255, 255, 255, 255]);
    }
}
