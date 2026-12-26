//! The shared tail of `Main.DrawMenu`, part 1 (plan 70, 8g1i1): `Main.cs` 52169-52751. It runs after the mode chain and the
//! hand-off to `MenuUI` (52153-52168), and it covers:
//! - the reset when the mode changed this frame (52169-52190: tips clear, `blockMouse`, `menuSkip`, the item count, the item
//!   scales). The gamepad branch of that reset is not ported (decision 127).
//! - the selection clear (52192-52194) and the HSL colour picker (`flag`, 52204-52384; the picker's RGB `+`/`-` block at
//!   52385-52578 is an `else if (flag)` that repeats the `if (flag)` condition and never runs, so it is not ported).
//! - the volume sliders (`flag2`, 52579-52678) and the background scroll slider (`flag3`, 52679-52751).
//!
//! Part 2 (the item rows, the click pass, the scales, the preview) is `menu_tail_b.rs` (8g1i2). The cut moved from the 8a
//! line 52700 to 52752 (the end of the `flag3` block, so the block is in one part).
//!
//! Every write is an out event (`PlaySound`, `SetMusicVolume`, `SetSoundVolume`, `SetAmbientVolume`, `SetBgScroll`,
//! `SetCaveParallax`, `GameTipsClear`); the picked colour is `selColor` (client-kept, [`MenuState::sel_color`]).
//!
//! Client-kept state (UI-only, listed in the 8g1i status): [`TailState`] (`blockMouse`, `menuItemScale`, the picker's bars and
//! grab, `focusColor`, `colorDelay`, and `IngameOptions`' `rightHover` and `rightLock`).
//!
//! Caller inputs: [`TailInput`] (the mouse, `mouseTextColor`, the texture sizes of the bars, the three volumes, `bgScroll`).
//! The font measure is the frame's `measure` argument (`FontAssets.DeathText.MeasureString`).

use trs_present::npc_draw::hsl_to_rgb;

use crate::hair_window_picker::{BAR, BLIP, HIGHLIGHT, HUE, SLIDER};
use crate::link_points::ShortcutsOut;
use crate::menu::{mode, BorderTextPut, FrameCtx, MenuDraw, MenuEvent, Rgba, SpritePut, TextPut, MAX_MENU_ITEMS};
use crate::npc_chat_portrait::OUR_FAVORITE;
use crate::slot::rgb_to_hsl;
use crate::textdraw::FontId;

pub const WHITE: Rgba = [255, 255, 255, 255];
pub const BLACK: Rgba = [0, 0, 0, 255];
/// `num54` of the picker: the last blip index (`num58 <= 167`, 168 blips in the picker's bars).
const PICKER_BLIPS: i32 = 167;
/// `GameTipsClear` sound and item sound (`SoundEngine.PlaySound(12)`).
const FOCUS_SOUND: i32 = 12;

/// The mouse as the tail reads it (`Main.mouseX`, `mouseY`, `mouseLeft`, `mouseLeftRelease`, `mouseRight`, `mouseRightRelease`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TailMouse {
    pub x: i32,
    pub y: i32,
    pub left: bool,
    pub left_release: bool,
    pub right: bool,
    pub right_release: bool,
}

/// The sizes of the bar textures (`Width()` and `Height()`): `TextureAssets.Hue`, `ColorBar` and `ColorSlider`. The caller
/// reads them from the assets; the fixtures use the recorded sizes (`ColorBar` 178 x 16, `ColorSlider` 11 x 25).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TailTextures {
    pub hue: [i32; 2],
    pub color_bar: [i32; 2],
    pub color_slider: [i32; 2],
}

/// The caller inputs of the tail (decision 128: host-to-UI values).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TailInput {
    pub mouse: TailMouse,
    /// `Main.mouseTextColor` (the hover fade of a row's text, a byte).
    pub mouse_text_color: u8,
    pub textures: TailTextures,
    /// `musicVolume`, `soundVolume`, `ambientVolume` (0 to 1).
    pub music_volume: f32,
    pub sound_volume: f32,
    pub ambient_volume: f32,
    /// `bgScroll` (0 to 100).
    pub bg_scroll: i32,
    /// `Main.GlobalTimeWrappedHourly` (the menu's orbit of point 2000, Main.cs 52938-52941; plan 71, 9c6c).
    pub global_time_hourly: f32,
}

/// The picker's bars and grab (`hBar`, `sBar`, `lBar`, `aBar`, `grabColorSlider`, `focusColor`, `colorDelay`). The bars are
/// -1 until the picker is hidden (`!flag`) and then re-read from `selColor`.
#[derive(Clone, Debug, PartialEq)]
pub struct PickerBars {
    pub grab: i32,
    pub focus: i32,
    pub colour_delay: i32,
    pub h: f32,
    pub s: f32,
    pub l: f32,
    pub a: f32,
}

impl Default for PickerBars {
    fn default() -> Self {
        Self { grab: 0, focus: 0, colour_delay: 0, h: 0.0, s: 0.0, l: 0.0, a: 0.0 }
    }
}

/// The tail's client-kept state (UI-only). The `IngameOptions` statics (`rightHover`, `rightLock`) are kept here too.
#[derive(Clone, Debug, PartialEq)]
pub struct TailState {
    /// `Main.menuItemScale` (16 items, reset to 0.8 on a mode change).
    pub item_scale: [f32; MAX_MENU_ITEMS],
    /// `Main.blockMouse`: the mouse does not start a drag until it is released.
    pub block_mouse: bool,
    pub picker: PickerBars,
    /// `IngameOptions.rightHover` and `rightLock` (the volume and background sliders' hover and lock; -1 for none).
    pub right_hover: i32,
    pub right_lock: i32,
}

impl Default for TailState {
    fn default() -> Self {
        Self { item_scale: [0.8; MAX_MENU_ITEMS], block_mouse: false, picker: PickerBars::default(), right_hover: -1, right_lock: -1 }
    }
}

/// `Main.hslToRgb(h, s, l)` (alpha 255), the picker's colour.
fn hsl(h: f32, s: f32, l: f32) -> Rgba {
    hsl_to_rgb(h, s, l)
}

/// The grey of the menu's tint: `Main.cs` 49364 `byte b = (255 + tileColor.R * 2) / 3` and `color = (b, b, b, 255)`.
pub fn menu_grey(tile_color_r: u8) -> u8 {
    ((255 + tile_color_r as i32 * 2) / 3) as u8
}

/// The lit text colour of the volume and background labels: `(byte)((255 + color.R) / 2)` on all three channels.
fn lit_grey(grey: u8) -> u8 {
    ((255 + grey as i32) / 2) as u8
}

/// The hover box of a bar (`mouseX > x - 4 && mouseX < x + w + 4 && mouseY > y - 4 && mouseY < y + h + 4`).
fn boxed(m: &TailMouse, x: i32, y: i32, w: i32, h: i32) -> bool {
    m.x > x - 4 && m.x < x + w + 4 && m.y > y - 4 && m.y < y + h + 4
}

/// The XNA `Color * float` (each channel truncated, the alpha too; decision 98).
/// `new Vector2(num53, num52) + TextureAssets.ColorBar.Value.Size() / 2f` (the picker's bar centre, Main.cs 52261-52373).
fn bar_centre(x: i32, y: i32, bar: [i32; 2]) -> [f32; 2] {
    [x as f32 + bar[0] as f32 / 2.0, y as f32 + bar[1] as f32 / 2.0]
}

/// `IngameOptions.valuePosition - TextureAssets.ColorBar.Value.Size() * new Vector2(0.5f, 0f)` (Main.cs 52635, 52647, 52659,
/// 52735): the value bar's left x at `pos`, the same y.
fn value_bar_centre(pos: [f32; 2], bar: [i32; 2]) -> [f32; 2] {
    [pos[0] - bar[0] as f32 * 0.5, pos[1]]
}

fn scale_color(c: Rgba, f: f32) -> Rgba {
    [(c[0] as f32 * f) as u8, (c[1] as f32 * f) as u8, (c[2] as f32 * f) as u8, (c[3] as f32 * f) as u8]
}

/// `Main.cs` 52169-52190 and 52192-52194: the mode-change reset, then the mouse and selection clear. Returns `flag7`
/// (`mouseLeft && !PlayerInput.UsingGamepad`, which is `mouse.left` here).
fn reset_and_select(ctx: &mut FrameCtx, previous_mode: i32) {
    if ctx.state.menu_mode != previous_mode {
        let m = ctx.state.menu_mode;
        if m == mode::CONNECT || ctx.net_mode == 1 || m == mode::CONNECTING {
            ctx.events.push(MenuEvent::GameTipsClear);
        }
        ctx.state.tail.block_mouse = true;
        ctx.state.menu_skip = 0;
        ctx.items.count = 0;
        for s in ctx.state.tail.item_scale.iter_mut() {
            *s = 0.8;
        }
    }
    if !ctx.input.tail.mouse.left {
        ctx.state.tail.block_mouse = true;
    }
    ctx.state.selected_menu = -1;
    ctx.state.selected_menu2 = -1;
    ctx.state.focus_menu = -1;
}

/// `Main.cs` 52204-52384: the HSL colour picker (`flag`). Bars: hue (row 1), saturation (2), luminosity (3) and, in mode 252,
/// the alpha (4). Draws are records; the drags set the bars and `selColor`.
fn colour_picker(ctx: &mut FrameCtx, out: &mut Vec<MenuDraw>) {
    let t = ctx.input.tail.clone();
    let m = t.mouse;
    let flag7 = m.left;
    let screen_w = ctx.input.screen_width;
    let menu_mode = ctx.state.menu_mode;
    let num9 = ctx.layout.aux_y2;
    let hue = t.textures.hue;
    let (hw, hh) = (hue[0], hue[1]);
    let slider = t.textures.color_slider;
    let (sw, sh) = (slider[0], slider[1]);
    let num53 = screen_w / 2 - hw / 2;
    let num54 = PICKER_BLIPS;
    let sel = ctx.state.sel_color;

    // Main.cs 52214-52219: the picker reads `selColor` (the bars start from it when they are -1).
    let hsl_now = rgb_to_hsl(sel);
    let mut n55 = hsl_now[0];
    let mut n56 = hsl_now[1];
    let mut lum = hsl_now[2];
    {
        let p = &mut ctx.state.tail.picker;
        if p.h == -1.0 || p.s == -1.0 || p.l == -1.0 || p.a == -1.0 {
            p.h = n55;
            p.s = n56;
            p.l = lum;
            p.a = sel[3] as f32 / 255.0;
        } else {
            n55 = p.h;
            n56 = p.s;
            lum = p.l;
        }
    }
    if !m.left {
        ctx.state.tail.picker.grab = 0;
        ctx.state.tail.block_mouse = false;
    }
    let num51 = ctx.state.tail.picker.focus;
    ctx.state.tail.picker.focus = 0;
    let block = ctx.state.tail.block_mouse;
    let mut row = num9;
    let fav = OUR_FAVORITE;

    // Hue row.
    out.push(MenuDraw::Sprite(SpritePut::at(HUE, [num53 as f32, row as f32], WHITE)));
    let hover = boxed(&m, num53, row, hw, hh);
    if (hover && ctx.state.tail.picker.grab == 0) || ctx.state.tail.picker.grab == 1 {
        out.push(MenuDraw::Sprite(SpritePut::at(HIGHLIGHT, [num53 as f32, row as f32], fav)));
    }
    let p = ctx.state.tail.picker.clone();
    let x = num53 as f32 + (hw - 2) as f32 * p.h - (sw / 2) as f32;
    out.push(MenuDraw::Sprite(SpritePut::at(SLIDER, [x, (row - sh / 2 + hh / 2) as f32], WHITE)));
    if (hover && p.grab == 0) || p.grab == 1 {
        ctx.state.tail.picker.focus = 1;
        ctx.shortcuts.push(ShortcutsOut::OptionsButtonSpecialFeature(5));
        if flag7 && !block {
            ctx.state.tail.picker.grab = 1;
            n55 = ((m.x - num53) as f32 / hw as f32).clamp(0.0, 1.0);
            ctx.state.tail.picker.h = n55;
        }
    }
    ctx.menu_item_positions.push(bar_centre(num53, row, t.textures.color_bar));

    // Saturation row.
    row += 26;
    out.push(MenuDraw::Sprite(SpritePut::at(BAR, [num53 as f32, row as f32], WHITE)));
    for k in 0..=num54 {
        let sat = k as f32 / num54 as f32;
        let c = hsl(n55, sat, lum);
        out.push(MenuDraw::Sprite(SpritePut::at(BLIP, [(num53 + k + 5) as f32, (row + 4) as f32], c)));
    }
    let hover = boxed(&m, num53, row, hw, hh);
    let p = ctx.state.tail.picker.clone();
    if (hover && p.grab == 0) || p.grab == 2 {
        out.push(MenuDraw::Sprite(SpritePut::at(HIGHLIGHT, [num53 as f32, row as f32], fav)));
    }
    let x = num53 as f32 + (hw - 2) as f32 * p.s - (sw / 2) as f32;
    out.push(MenuDraw::Sprite(SpritePut::at(SLIDER, [x, (row - sh / 2 + hh / 2) as f32], WHITE)));
    if (hover && p.grab == 0) || p.grab == 2 {
        ctx.state.tail.picker.focus = 2;
        ctx.shortcuts.push(ShortcutsOut::OptionsButtonSpecialFeature(6));
        if flag7 && !block {
            ctx.state.tail.picker.grab = 2;
            n56 = ((m.x - num53) as f32 / hw as f32).clamp(0.0, 1.0);
            ctx.state.tail.picker.s = n56;
        }
    }
    ctx.menu_item_positions.push(bar_centre(num53, row, t.textures.color_bar));

    // Luminosity row (its floor is 0.15, or 0 in mode 252).
    row += 26;
    out.push(MenuDraw::Sprite(SpritePut::at(BAR, [num53 as f32, row as f32], WHITE)));
    let num59: f32 = if menu_mode == mode::MOUSE_BORDER_COLOUR { 0.0 } else { 0.15 };
    for k in 0..=num54 {
        let l2 = k as f32 / num54 as f32;
        let c = hsl(n55, n56, l2);
        out.push(MenuDraw::Sprite(SpritePut::at(BLIP, [(num53 + k + 5) as f32, (row + 4) as f32], c)));
    }
    let hover = boxed(&m, num53, row, hw, hh);
    let p = ctx.state.tail.picker.clone();
    if (hover && p.grab == 0) || p.grab == 3 {
        out.push(MenuDraw::Sprite(SpritePut::at(HIGHLIGHT, [num53 as f32, row as f32], fav)));
    }
    let x = num53 as f32 + (hw - 2) as f32 * ((p.l - num59) / (1.0 - num59)) - (sw / 2) as f32;
    out.push(MenuDraw::Sprite(SpritePut::at(SLIDER, [x, (row - sh / 2 + hh / 2) as f32], WHITE)));
    if (hover && p.grab == 0) || p.grab == 3 {
        ctx.state.tail.picker.focus = 3;
        ctx.shortcuts.push(ShortcutsOut::OptionsButtonSpecialFeature(7));
        if flag7 && !block {
            ctx.state.tail.picker.grab = 3;
            let v = ((m.x - num53) as f32 / hw as f32).clamp(0.0, 1.0);
            lum = v * (1.0 - num59) + num59;
            ctx.state.tail.picker.l = lum;
        }
    }
    ctx.menu_item_positions.push(bar_centre(num53, row, t.textures.color_bar));

    // Alpha row (mode 252 only).
    let mut flag8 = false;
    if menu_mode == mode::MOUSE_BORDER_COLOUR {
        row += 26;
        flag8 = true;
        out.push(MenuDraw::Sprite(SpritePut::at(BAR, [num53 as f32, row as f32], WHITE)));
        let color6 = hsl(n55, n56, lum);
        for k in 0..=num54 {
            let f = k as f32 / num54 as f32;
            let c = scale_color(color6, f);
            out.push(MenuDraw::Sprite(SpritePut::at(BLIP, [(num53 + k + 5) as f32, (row + 4) as f32], c)));
        }
        let hover = boxed(&m, num53, row, hw, hh);
        let p = ctx.state.tail.picker.clone();
        if (hover && p.grab == 0) || p.grab == 4 {
            out.push(MenuDraw::Sprite(SpritePut::at(HIGHLIGHT, [num53 as f32, row as f32], fav)));
        }
        let x = num53 as f32 + (hw - 2) as f32 * p.a - (sw / 2) as f32;
        out.push(MenuDraw::Sprite(SpritePut::at(SLIDER, [x, (row - sh / 2 + hh / 2) as f32], WHITE)));
        if (hover && p.grab == 0) || p.grab == 4 {
            ctx.state.tail.picker.focus = 4;
            ctx.shortcuts.push(ShortcutsOut::OptionsButtonSpecialFeature(8));
            if m.left && !block {
                ctx.state.tail.picker.grab = 4;
                ctx.state.tail.picker.a = ((m.x - num53) as f32 / hw as f32).clamp(0.0, 1.0);
            }
        }
        ctx.menu_item_positions.push(bar_centre(num53, row, t.textures.color_bar));
    }
    if num51 != ctx.state.tail.picker.focus {
        ctx.events.push(MenuEvent::PlaySound(FOCUS_SOUND));
    }
    let p = ctx.state.tail.picker.clone();
    let mut new_sel = hsl(p.h, p.s, p.l);
    if flag8 {
        new_sel[3] = (p.a * 255.0) as u8;
    }
    ctx.state.sel_color = new_sel;
}

/// `IngameOptions.DrawValueBar(sb, scale, perc, lockState)` (IngameOptions.cs 1564-1607) with `valuePosition` as `pos`.
/// Returns the value the mouse sets (`(mouseX - rect.X) / rect.Width`, or 0 or 1 off the bar) and `inBar`.
pub fn value_bar(input: &TailInput, out: &mut Vec<MenuDraw>, pos: [f32; 2], scale: f32, perc: f32, lock_state: i32) -> (f32, bool) {
    let m = input.mouse;
    let bar = input.textures.color_bar;
    let (bw, bh) = (bar[0], bar[1]);
    let vec_x = (bw as f32 * scale) as i32;
    let vec_y = (bh as f32 * scale) as i32;
    let vp_x = pos[0] - vec_x as f32;
    // `new Rectangle((int)valuePosition.X, (int)valuePosition.Y - (int)vector.Y / 2, (int)vector.X, (int)vector.Y)`.
    let rect_x = vp_x as i32;
    let rect_y = pos[1] as i32 - vec_y / 2;
    let dest = [rect_x, rect_y, vec_x, vec_y];
    out.push(MenuDraw::Sprite(SpritePut { dest_size: Some([vec_x, vec_y]), ..SpritePut::at(BAR, [rect_x as f32, rect_y as f32], WHITE) }));
    let num2 = rect_x as f32 + 5.0 * scale;
    let num3 = rect_y as f32 + 4.0 * scale;
    for k in 0..167 {
        let percent = k as f32 / 167.0;
        let c = (255.0 * percent) as u8;
        out.push(MenuDraw::Sprite(SpritePut { scale, ..SpritePut::at(BLIP, [num2 + k as f32 * scale, num3], [c, c, c, 255]) }));
    }
    // Rectangle.Inflate((int)(-5f * scale), 0): the hit box is 5 px in from each side.
    let dx = (-5.0 * scale) as i32;
    let hit = [rect_x - dx, rect_y, vec_x + 2 * dx, vec_y];
    let mut flag = hit[0] <= m.x && m.x < hit[0] + hit[2] && hit[1] <= m.y && m.y < hit[1] + hit[3];
    if lock_state == 2 {
        flag = false;
    }
    if flag || lock_state == 1 {
        out.push(MenuDraw::Sprite(SpritePut { dest_size: Some([vec_x, vec_y]), ..SpritePut::at(HIGHLIGHT, [dest[0] as f32, dest[1] as f32], OUR_FAVORITE) }));
    }
    let slider = input.textures.color_slider;
    out.push(MenuDraw::Sprite(SpritePut {
        scale,
        origin: [0.5 * slider[0] as f32, 0.5 * slider[1] as f32],
        ..SpritePut::at(SLIDER, [num2 + 167.0 * scale * perc, num3 + 4.0 * scale], WHITE)
    }));
    if m.x >= hit[0] && m.x <= hit[0] + hit[2] {
        return ((m.x - hit[0]) as f32 / hit[2] as f32, flag);
    }
    let value = if hit[0] >= m.x { 0.0 } else { 1.0 };
    (value, false)
}

/// The volume sliders (`flag2`, 52579-52678): three labels with their values and three bars. Music is lock 3, sound 2,
/// ambient 4. The drag sets the volume (out events). Returns nothing; the events and draws go to `ctx` and `out`.
fn volume_sliders(ctx: &mut FrameCtx, out: &mut Vec<MenuDraw>) {
    let t = ctx.input.tail.clone();
    let m = t.mouse;
    let flag7 = m.left;
    let sw = ctx.input.screen_width;
    let x = (sw / 2 - 40 + 37) as f32;
    let num82 = 320;
    let lit = lit_grey(menu_grey(ctx.input.tile_color_r));
    let lit_colour: Rgba = [lit, lit, lit, 255];

    // The labels (the value texts are the volumes rounded to a whole percent, before the drags).
    let t98 = ctx.menu(98);
    let t99 = ctx.menu(99);
    let t119 = ctx.menu(119);
    let music = format!("{}%", (t.music_volume * 100.0).round_ties_even() as i64);
    let sound = format!("{}%", (t.sound_volume * 100.0).round_ties_even() as i64);
    let ambient = format!("{}%", (t.ambient_volume * 100.0).round_ties_even() as i64);
    let base_x = 370 + sw / 2 - 400 + 37;
    let placed = [
        (t98, base_x, num82 + 30),
        (t99, base_x, num82),
        (t119, base_x, num82 + 60),
        (music, base_x + 90, num82),
        (sound, base_x + 90, num82 + 30),
        (ambient, base_x + 90, num82 + 60),
    ];
    for (text, px, py) in placed {
        out.push(MenuDraw::BorderText(BorderTextPut {
            font: FontId::DeathText,
            text,
            pos: [px as f32, py as f32],
            text_color: lit_colour,
            border_color: BLACK,
            origin: [0.0; 2],
            scale: 0.5,
        }));
    }

    let old_hover = ctx.state.tail.right_hover;
    ctx.state.tail.right_hover = -1;
    if !m.left {
        ctx.state.tail.right_lock = -1;
    }
    // Music: lock 3.
    ctx.menu_item_positions.push(value_bar_centre([x, (num82 - 18 + 30) as f32], t.textures.color_bar));
    let (v, in_bar) = value_bar(&t, out, [x, (num82 - 18 + 30) as f32], 1.0, t.music_volume, 0);
    if in_bar || ctx.state.tail.right_lock == 3 {
        ctx.shortcuts.push(ShortcutsOut::OptionsButtonSpecialFeature(2));
        ctx.state.tail.right_hover = 3;
        if flag7 && ctx.state.tail.right_lock == 3 {
            ctx.events.push(MenuEvent::SetMusicVolume(v));
        }
    }
    // Sound: lock 2.
    ctx.menu_item_positions.push(value_bar_centre([x, (num82 - 18 + 60) as f32], t.textures.color_bar));
    let (v, in_bar) = value_bar(&t, out, [x, (num82 - 18 + 60) as f32], 1.0, t.sound_volume, 0);
    if in_bar || ctx.state.tail.right_lock == 2 {
        ctx.shortcuts.push(ShortcutsOut::OptionsButtonSpecialFeature(3));
        ctx.state.tail.right_hover = 2;
        if flag7 && ctx.state.tail.right_lock == 2 {
            ctx.events.push(MenuEvent::SetSoundVolume(v));
        }
    }
    // Ambient: lock 4.
    ctx.menu_item_positions.push(value_bar_centre([x, (num82 - 18 + 90) as f32], t.textures.color_bar));
    let (v, in_bar) = value_bar(&t, out, [x, (num82 - 18 + 90) as f32], 1.0, t.ambient_volume, 0);
    if in_bar || ctx.state.tail.right_lock == 4 {
        ctx.shortcuts.push(ShortcutsOut::OptionsButtonSpecialFeature(4));
        ctx.state.tail.right_hover = 4;
        if flag7 && ctx.state.tail.right_lock == 4 {
            ctx.events.push(MenuEvent::SetAmbientVolume(v));
        }
    }
    if ctx.state.tail.right_hover != -1 {
        ctx.state.tail.right_lock = ctx.state.tail.right_hover;
    }
    if ctx.state.tail.right_hover != old_hover {
        ctx.events.push(MenuEvent::PlaySound(FOCUS_SOUND));
    }
}

/// The background scroll slider (`flag3`, 52679-52751): the label `"<Lang.menu[52]>: <bgScroll>"` drawn 4 times in 4 passes of
/// 5 shadow copies (vanilla's loop repeats the same draw), then the bar. The drag writes `bgScroll` and `caveParallax`.
fn background_slider(ctx: &mut FrameCtx, out: &mut Vec<MenuDraw>) {
    let t = ctx.input.tail.clone();
    let m = t.mouse;
    let flag7 = m.left;
    let sw = ctx.input.screen_width;
    let lit = lit_grey(menu_grey(ctx.input.tile_color_r));
    let lit_colour: Rgba = [lit, lit, lit, 255];
    let num91 = 400;
    let num94 = 370 + sw / 2 - 400;
    let head = ctx.menu(52);
    let text7 = format!("{}: {}", head, t.bg_scroll);
    for _pass in 0..4 {
        for n in 0..5 {
            let (ox, oy) = match n {
                0 => (-2, 0),
                1 => (2, 0),
                2 => (0, -2),
                3 => (0, 2),
                _ => (0, 0),
            };
            let colour = if n == 4 { lit_colour } else { BLACK };
            out.push(MenuDraw::Text(TextPut {
                font: FontId::DeathText,
                text: text7.clone(),
                pos: [(num94 + ox) as f32, (num91 + oy) as f32],
                color: colour,
                origin: [0.0; 2],
                scale: 0.5,
            }));
        }
    }
    ctx.state.tail.right_hover = -1;
    if !m.left {
        ctx.state.tail.right_lock = -1;
    }
    let bg_pos = [(sw / 2 - 40) as f32, (num91 + 12) as f32];
    ctx.menu_item_positions.push(value_bar_centre(bg_pos, t.textures.color_bar));
    let (num100, in_bar) = value_bar(&t, out, bg_pos, 1.0, t.bg_scroll as f32 / 100.0, 0);
    if in_bar || ctx.state.tail.right_lock == 2 {
        ctx.shortcuts.push(ShortcutsOut::OptionsButtonSpecialFeature(1));
        ctx.state.tail.right_hover = 2;
        if flag7 && ctx.state.tail.right_lock == 2 {
            let bg = (num100 * 100.0) as i32;
            ctx.events.push(MenuEvent::SetBgScroll(bg));
            ctx.events.push(MenuEvent::SetCaveParallax(1.0 - bg as f32 / 500.0));
        }
    }
    if ctx.state.tail.right_hover != -1 {
        ctx.state.tail.right_lock = ctx.state.tail.right_hover;
    }
}

/// Part 1 of the shared tail (8g1i1, `Main.cs` 52169-52751). `previous_mode` is `num6` (the mode at the frame's start).
pub(crate) fn run_tail_a(ctx: &mut FrameCtx, previous_mode: i32) {
    reset_and_select(ctx, previous_mode);
    let mut out: Vec<MenuDraw> = Vec::new();
    let flag = ctx.layout.show_colour_picker;
    if !flag {
        let p = &mut ctx.state.tail.picker;
        p.grab = 0;
        p.h = -1.0;
        p.s = -1.0;
        p.l = -1.0;
        p.a = -1.0;
    } else {
        colour_picker(ctx, &mut out);
    }
    if ctx.layout.flag2 {
        volume_sliders(ctx, &mut out);
    }
    if ctx.layout.flag3 {
        background_slider(ctx, &mut out);
    }
    ctx.draws.extend(out);
}
