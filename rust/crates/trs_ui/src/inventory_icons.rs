//! Plan 71, 9c4d parts B-E: the inventory's small icons, drawn by `DrawInventory` (pristine `Main.cs` 41890-42041, 42312).
//!
//! - B. `DrawPageIcons` (Main.cs 43689-43750): the three equip page buttons (EquipPage 2, 1, 3 from the right), link points
//!   305-307, the capture button of page 3 (tinted red while capture mode is disabled), the page click (`EquipPageSelected`).
//! - C. `DrawEmoteBubblesButton` (43271-43324, link 309) and `DrawBestiaryIcon` (43325-43373, link 310), both on page 0.
//! - D. `DrawDefenseCounter` (43002-43075, link 1557), page 16.
//! - E. `DrawPVPIcons` (43556-43688, links 1550 and 1551 + i), page 16 (the team icons of 1551-1556 only when team select draws).
//!
//! Every click and sound is an output value, never performed (the caller applies them in the order given on each output
//! struct). The C# `Main` statics that the draws write and the next draws read are either client-kept state (the hover flags
//! and the PvP team cooldown, [`MenuButtonsState`], [`PvpIconsState`]) or inputs/outputs of the call. The `Main.inventoryScale`
//! global is set by these draws (0.6, 0.85, 0.755): each output says what the global is after the call, and the caller stores it.
//!
//! Textures (the real sheets are not in this checkout): `Images/Extra_58` (`TextureAssets.Extra[58]`, a 3 x 2 sheet),
//! `Images/Inventory_Back` (`InventoryBack`, the height only), `Images/UI/Emotes` and `Images/UI/Bestiary` (2 x 1 sheets),
//! `Images/UI/PVP_0` (2 x 7 sheet: 6 team rows and the highlight row 6), `Images/UI/PVP_1` (6 frames across), `Images/UI/PVP_2`
//! (the highlight), `Images/UI/DisplaySlots_0` to `_10` (the page buttons and their highlights). The tests use fixture sizes that
//! keep the frame arithmetic whole; every fixture size is named in [`add_inventory_icon_textures`] and must be checked against the
//! real assets once they are loaded.
//!
//! Text: the mouse text is an output ([`HoverText`]); the defense number is drawn with `ChatManager.DrawColorCodedStringWithShadow`
//! (`textdraw::draw_with_shadow`, spread 2), the same as vanilla. Its hover name (`hoverItemName`) is an output too.

use trs_render::ui::{Dst, UiBatch, UiError};

use crate::draw::{color_mul, Assets, Tex};
use crate::link_points::LinkPointOut;
use crate::popup_text::measure_mouse_text;
use crate::textdraw::{draw_with_shadow, FontId, TextInput};

const WHITE: [u8; 4] = [255, 255, 255, 255];
const TRANSPARENT: [u8; 4] = [0, 0, 0, 0];
/// `Main.OurFavoriteColor` (Main.cs 886).
const OUR_FAVORITE_COLOR: [u8; 4] = [255, 231, 69, 255];

/// `TextureAssets.Extra[58]` (Main.cs 43004).
pub const DEFENSE_TEXTURE: &str = "Images/Extra_58";
/// `TextureAssets.InventoryBack` (Main.cs 43004, 43297), read for its height and width.
pub const INVENTORY_BACK_TEXTURE: &str = "Images/Inventory_Back";
/// `TextureAssets.EmoteMenuButton` (`Images/UI/Emotes`, AssetInitializer.cs 612).
pub const EMOTE_BUTTON_TEXTURE: &str = "Images/UI/Emotes";
/// `TextureAssets.BestiaryMenuButton` (`Images/UI/Bestiary`, AssetInitializer.cs 613).
pub const BESTIARY_BUTTON_TEXTURE: &str = "Images/UI/Bestiary";
/// `TextureAssets.Pvp[0]`, `Pvp[1]`, `Pvp[2]` (AssetInitializer.cs 558).
pub const PVP_TEXTURES: [&str; 3] = ["Images/UI/PVP_0", "Images/UI/PVP_1", "Images/UI/PVP_2"];
/// `TextureAssets.EquipPage[0..=10]` (`Images/UI/DisplaySlots_N`, AssetInitializer.cs 562).
pub const EQUIP_PAGE_COUNT: usize = 11;

/// The real sizes of the textures above (`Content/Images/*.xnb` of the install, read by the E3 size tool; plan 71 probe pass
/// E3b). Each entry is the asset path and its (width, height).
pub const INVENTORY_ICON_TEXTURES: [(&str, u32, u32); 17] = [
    (DEFENSE_TEXTURE, 156, 96),
    (INVENTORY_BACK_TEXTURE, 52, 52),
    (EMOTE_BUTTON_TEXTURE, 64, 32),
    (BESTIARY_BUTTON_TEXTURE, 64, 30),
    ("Images/UI/PVP_0", 76, 266),
    ("Images/UI/PVP_1", 108, 18),
    ("Images/UI/PVP_2", 20, 20),
    ("Images/UI/DisplaySlots_0", 26, 26),
    ("Images/UI/DisplaySlots_1", 26, 26),
    ("Images/UI/DisplaySlots_2", 28, 26),
    ("Images/UI/DisplaySlots_3", 28, 26),
    ("Images/UI/DisplaySlots_4", 22, 24),
    ("Images/UI/DisplaySlots_5", 22, 24),
    ("Images/UI/DisplaySlots_6", 32, 30),
    ("Images/UI/DisplaySlots_7", 26, 28),
    ("Images/UI/DisplaySlots_8", 32, 32),
    ("Images/UI/DisplaySlots_9", 32, 32),
];

/// Adds the textures of [`INVENTORY_ICON_TEXTURES`], then `Images/UI/DisplaySlots_10` (the eleventh page sheet, 32 x 32).
pub fn add_inventory_icon_textures(assets: &mut Assets) {
    for (name, w, h) in INVENTORY_ICON_TEXTURES {
        assets.add(name, w, h);
    }
    assets.add("Images/UI/DisplaySlots_10", 32, 32);
}

/// A mouse text to show (`MouseText` or `MouseTextNoOverride`, Main.cs 20335-20364): the text and whether it is the no-override form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoverText {
    pub text: String,
    pub no_override: bool,
}

/// `Rectangle` of XNA: `Contains` has the right and bottom edges outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Rect {
    fn contains(&self, p: [i32; 2]) -> bool {
        p[0] >= self.x && p[0] < self.x + self.w && p[1] >= self.y && p[1] < self.y + self.h
    }
    /// `Rectangle.Center` (integer halves).
    fn center(&self) -> [i32; 2] {
        [self.x + self.w / 2, self.y + self.h / 2]
    }
}

/// `Texture2D.Frame(horizontalFrames, verticalFrames, frameX, frameY)` (Utils.cs 1389-1394): the frame size is the sheet size
/// divided by the frame count (integer division), and the origin of the frame is `size * frame`.
fn frame(size: [u32; 2], hf: i32, vf: i32, fx: i32, fy: i32) -> [i32; 4] {
    let w = size[0] as i32 / hf;
    let h = size[1] as i32 / vf;
    [w * fx, h * fy, w, h]
}

/// `Collision.CheckAABBvAABBCollision` (Collision.cs 186-193), with XNA's float rectangles.
fn aabb(p1: [f32; 2], d1: [f32; 2], p2: [f32; 2], d2: [f32; 2]) -> bool {
    if p1[0] < p2[0] + d2[0] && p1[1] < p2[1] + d2[1] && p1[0] + d1[0] > p2[0] {
        return p1[1] + d1[1] > p2[1];
    }
    false
}

/// `Main.DoStatefulTickSound(ref bool flag, bool state)` (Main.cs 3333-3344): true when the flag moves to true (sound 12).
fn stateful_tick(flag: &mut bool, state: bool) -> bool {
    if *flag != state {
        *flag = state;
        return state;
    }
    false
}

fn tex_size(t: Tex) -> [f32; 2] {
    [t.size[0] as f32, t.size[1] as f32]
}

/// One draw of a texture: `SpriteBatch.Draw(texture, position, source, color, 0, origin, scale, None, 0)`.
fn draw_tex(batch: &mut UiBatch, tex: Tex, src: Option<[i32; 4]>, pos: [f32; 2], color: [u8; 4], origin: [f32; 2], scale: [f32; 2]) -> Result<(), UiError> {
    batch.draw(tex.id, tex.size, src, Dst::Pos(pos), color, 0.0, origin, scale, 0, 0.0)
}

/// `Lerp` of XNA's `Color.Lerp`: the amount clamped to 0..1, each channel truncated.
fn lerp_color(a: [u8; 4], b: [u8; 4], amount: f32) -> [u8; 4] {
    let t = amount.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t) as i32;
    [ch(a[0], b[0]) as u8, ch(a[1], b[1]) as u8, ch(a[2], b[2]) as u8, ch(a[3], b[3]) as u8]
}

// ---------------------------------------------------------------------------------------------------------------------------
// B. DrawPageIcons (Main.cs 43689-43750).
// ---------------------------------------------------------------------------------------------------------------------------

/// The inputs of `DrawPageIcons(int yPos)` and the fields it reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageIconsInput {
    /// `yPos` (the parameter; `DrawInventory` passes `num20 - 32`, Main.cs 42041).
    pub y_pos: i32,
    /// `screenWidth` (Main.cs field).
    pub screen_width: i32,
    /// `Main.mouseX`, `Main.mouseY`.
    pub mouse: [i32; 2],
    /// `mouseItem.stack` and `mouseItem.dye` (the carried item).
    pub mouse_item_stack: i32,
    pub mouse_item_dye: i32,
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `mouseLeft` and `mouseLeftRelease`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `EquipPage` as it is when the draw starts (the draw reads it, and the click does not change it until the end).
    pub equip_page: i32,
    /// `EquipPageSelected` (Main.cs field, the page the player picked).
    pub equip_page_selected: i32,
    /// The EquipPage that `ItemSlot.SelectEquipPage(mouseItem)` leaves (-1 when the carried item picks none). That function is
    /// the slot part's (its reads are the carried item only), so the caller computes it and passes it here.
    pub mouse_item_equip_page: i32,
    /// `CaptureModeDisabled` (Main.cs 294).
    pub capture_mode_disabled: bool,
    /// `PlayerInput.UsingGamepad`.
    pub using_gamepad: bool,
}

/// The outputs of `DrawPageIcons`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageIconsOut {
    /// The return value `num`: the page button under the mouse (2, 1, 3), or -1 for none (Main.cs 43749, the caller's `num22`).
    pub hovered: i32,
    /// `player.mouseInterface = true` while a button is hovered (Main.cs 43726-43727).
    pub mouse_interface: bool,
    /// `EquipPageSelected` after the click (the caller stores it; unchanged when no click).
    pub equip_page_selected: i32,
    /// `EquipPage` after the draw: the carried item's page, or `EquipPageSelected` when that is -1 (Main.cs 43750-43753).
    pub equip_page: i32,
    /// `SoundEngine.PlaySound(10)` on a click that changes the page (or on the capture click outside gamepad mode).
    pub play_sound_10: bool,
    /// `CaptureManager.Instance.Active = true` and `blockMouse = true`: the capture button clicked with the mouse (not performed).
    pub open_capture: bool,
    /// `blockMouse = true` (Main.cs 43760 side of the capture button).
    pub block_mouse: bool,
    /// `CaptureInterface.QuickScreenshot()`: the capture button clicked with a gamepad (not performed).
    pub quick_screenshot: bool,
    /// `UILinkPointNavigator.SetPosition` for 305 (page 2), 306 (page 1), 307 (page 3), at `pos + Size * 0.75` (Main.cs 43704-43728).
    pub link_points: Vec<LinkPointOut>,
}

/// `Main.DrawPageIcons(yPos)` (Main.cs 43689-43755). Outputs the click's new `EquipPageSelected` and `EquipPage`, the sounds,
/// the capture actions, and the link points (not performed on the caller's state).
pub fn draw_page_icons(batch: &mut UiBatch, assets: &Assets, input: &PageIconsInput) -> Result<PageIconsOut, UiError> {
    let mut out = PageIconsOut { equip_page_selected: input.equip_page_selected, ..Default::default() };
    let mouse = [input.mouse[0] as f32, input.mouse[1] as f32];
    let page_tex = |n: usize| assets.get(&format!("Images/UI/DisplaySlots_{n}"));
    let mut num: i32 = -1;

    // Main.cs 43691-43706: page 2 (the icon is 3 when EquipPage is 2, else 2), highlight 6 in OurFavoriteColor.
    let mut vx = (input.screen_width - 162) as f32;
    let vy = input.y_pos as f32;
    vx += 82.0;
    let value = page_tex(if input.equip_page == 2 { 3 } else { 2 });
    let size = tex_size(value);
    if aabb([vx, vy], size, mouse, [1.0, 1.0]) && (input.mouse_item_stack < 1 || input.mouse_item_dye > 0) && !input.ignore_mouse_interface {
        num = 2;
    }
    if num == 2 {
        draw_tex(batch, page_tex(6), None, [vx, vy], OUR_FAVORITE_COLOR, [2.0, 2.0], [0.9, 0.9])?;
    }
    draw_tex(batch, value, None, [vx, vy], WHITE, [0.0, 0.0], [0.9, 0.9])?;
    out.link_points.push(LinkPointOut { id: 305, position: [vx + size[0] * 0.75, vy + size[1] * 0.75] });

    // Main.cs 43707-43717: page 1 (icon 5 when EquipPage is 1, else 4), highlight 7.
    vx -= 48.0;
    let value = page_tex(if input.equip_page == 1 { 5 } else { 4 });
    let size = tex_size(value);
    if aabb([vx, vy], size, mouse, [1.0, 1.0]) && input.mouse_item_stack < 1 && !input.ignore_mouse_interface {
        num = 1;
    }
    if num == 1 {
        draw_tex(batch, page_tex(7), None, [vx, vy], OUR_FAVORITE_COLOR, [2.0, 2.0], [0.9, 0.9])?;
    }
    draw_tex(batch, value, None, [vx, vy], WHITE, [0.0, 0.0], [0.9, 0.9])?;
    out.link_points.push(LinkPointOut { id: 306, position: [vx + size[0] * 0.75, vy + size[1] * 0.75] });

    // Main.cs 43718-43728: the capture button (icon 10 when EquipPage is 3, else 8), highlight 9 unless capture is disabled;
    // tinted red while capture mode is disabled.
    vx -= 48.0;
    let value = page_tex(if input.equip_page == 3 { 10 } else { 8 });
    let size = tex_size(value);
    if aabb([vx, vy], size, mouse, [1.0, 1.0]) && input.mouse_item_stack < 1 && !input.ignore_mouse_interface {
        num = 3;
    }
    if num == 3 && !input.capture_mode_disabled {
        draw_tex(batch, page_tex(9), None, [vx, vy], OUR_FAVORITE_COLOR, [0.0, 0.0], [0.9, 0.9])?;
    }
    let tint = if input.capture_mode_disabled { [255, 0, 0, 255] } else { WHITE };
    draw_tex(batch, value, None, [vx, vy], tint, [0.0, 0.0], [0.9, 0.9])?;
    out.link_points.push(LinkPointOut { id: 307, position: [vx + size[0] * 0.75, vy + size[1] * 0.75] });

    // Main.cs 43729-43750: the click. The page buttons toggle `EquipPageSelected`; the capture button acts (not performed here).
    if num != -1 {
        out.mouse_interface = true;
        if input.mouse_left && input.mouse_left_release {
            let mut flag = true;
            if num == 3 {
                if input.capture_mode_disabled {
                    flag = false;
                } else if input.using_gamepad {
                    out.quick_screenshot = true;
                } else {
                    out.open_capture = true;
                    out.block_mouse = true;
                }
            } else if input.equip_page_selected != num {
                out.equip_page_selected = num;
            } else {
                out.equip_page_selected = 0;
            }
            if flag {
                out.play_sound_10 = true;
            }
        }
    }
    // Main.cs 43751-43752: `SelectEquipPage(mouseItem)` (the caller's value), then `EquipPage == -1` takes EquipPageSelected.
    out.equip_page = if input.mouse_item_equip_page == -1 { out.equip_page_selected } else { input.mouse_item_equip_page };
    out.hovered = num;
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------------------
// C. DrawEmoteBubblesButton (Main.cs 43271-43324) and DrawBestiaryIcon (43325-43373).
// ---------------------------------------------------------------------------------------------------------------------------

/// The two menu buttons of page 0 (the emote bubbles button and the bestiary icon).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuButton {
    Emotes,
    Bestiary,
}

/// The window a click opens (`IngameFancyUI.OpenUIState`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuOpen {
    /// `new UIEmotesMenu()`.
    Emotes,
    /// `BestiaryUI` (and `BestiaryUI.OnOpenPage()`).
    Bestiary,
}

/// The client-kept hover flags of the two buttons (`emoteMouseOver`, `bestiaryMouseOver`, Main.cs fields).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuButtonsState {
    pub emote_mouse_over: bool,
    pub bestiary_mouse_over: bool,
}

/// The inputs of the two button draws (both take the pivot (0, 0) from `DrawInventory`, Main.cs 41900-41901; the pivot values are
/// overwritten by vanilla before use, so they are not an input).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuButtonInput {
    /// `ChestOrShopUIVisible` (Main.cs field): moves the button up and left (`+168`, `+5`) and shrinks the scale.
    pub chest_or_shop_ui_visible: bool,
    /// `editChest` (Main.cs field): moves the button down 24.
    pub edit_chest: bool,
    /// `Main.mouseX`, `Main.mouseY`.
    pub mouse: [i32; 2],
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `LocalPlayerHasPendingInventoryActions()`.
    pub local_player_has_pending_inventory_actions: bool,
    /// `mouseLeft` and `mouseLeftRelease`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `mouseText` (Main.cs field, an earlier mouse text this frame).
    pub mouse_text: bool,
}

/// The outputs of one menu button draw.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuButtonOut {
    /// `Main.inventoryScale` after the call: 0.85, or 0.755 while a chest or shop is open (Main.cs 43276-43278, 43330-43332).
    pub inventory_scale: f32,
    /// `player.mouseInterface = true` while hovered.
    pub mouse_interface: bool,
    /// `SoundEngine.PlaySound(12)` on the click (Main.cs 43290, 43344), played before the tick sound.
    pub click_sound: bool,
    /// `DoStatefulTickSound(ref flag, hovered)`: sound 12 when the hover starts (Main.cs 43299, 43353).
    pub tick_sound: bool,
    /// `MouseTextNoOverride("Open Emotes Window")` or `("Open Bestiary")` while hovered and no earlier mouse text (Main.cs 43307, 43361).
    pub hover_text: Option<HoverText>,
    /// The window a click opens (not performed).
    pub open: Option<MenuOpen>,
    /// On a click: `player.SetTalkNPC(-1)`, `npcChatCornerItem = 0`, `npcChatText = ""` (Main.cs 43286-43288, 43340-43342).
    pub clear_talk_npc: bool,
    /// On a click: `mouseLeftRelease = false` (Main.cs 43291, 43345). Later draws of the frame read it, so the caller applies it.
    pub consume_mouse_left_release: bool,
    /// `UILinkPointNavigator.SetPosition(309 or 310, centre)` (Main.cs 43318, 43374).
    pub link_points: Vec<LinkPointOut>,
}

/// `Main.DrawEmoteBubblesButton(0, 0)` (Main.cs 43271-43324): the button on page 0 at (534, 278) (plus the chest and edit offsets).
pub fn draw_emote_bubbles_button(batch: &mut UiBatch, assets: &Assets, state: &mut MenuButtonsState, input: &MenuButtonInput) -> Result<MenuButtonOut, UiError> {
    draw_menu_button(batch, assets, MenuButton::Emotes, &mut state.emote_mouse_over, input)
}

/// `Main.DrawBestiaryIcon(0, 0)` (Main.cs 43325-43373): the button on page 0 at (498, 278) (plus the chest and edit offsets).
pub fn draw_bestiary_icon(batch: &mut UiBatch, assets: &Assets, state: &mut MenuButtonsState, input: &MenuButtonInput) -> Result<MenuButtonOut, UiError> {
    draw_menu_button(batch, assets, MenuButton::Bestiary, &mut state.bestiary_mouse_over, input)
}

/// The shared body of the two buttons (their C# is the same, with the rectangle, the texture, the window and the link differing).
fn draw_menu_button(batch: &mut UiBatch, assets: &Assets, which: MenuButton, flag_state: &mut bool, input: &MenuButtonInput) -> Result<MenuButtonOut, UiError> {
    // Main.cs 43272-43283: the rectangle. `inventoryScale` is 0.85, or 0.755 with a chest or shop open; `num2` = 244 + 30 + 4 = 278;
    // the emote's x is 534 and the bestiary's 498 (vanilla overwrites the pivot formula), each +5 with a chest or shop.
    let mut scale = 0.85_f32;
    let mut x = match which {
        MenuButton::Emotes => 534,
        MenuButton::Bestiary => 498,
    };
    let mut y = 244 + 30 + 4;
    if input.chest_or_shop_ui_visible {
        y += 168;
        scale = 0.755;
        x += 5;
    }
    if input.edit_chest {
        y += 24;
    }
    let rect = Rect { x, y, w: 30, h: 30 };

    let mut flag = false;
    let mut out = MenuButtonOut {
        inventory_scale: scale,
        mouse_interface: false,
        click_sound: false,
        tick_sound: false,
        hover_text: None,
        open: None,
        clear_talk_npc: false,
        consume_mouse_left_release: false,
        link_points: Vec::new(),
    };
    if rect.contains(input.mouse) && !input.ignore_mouse_interface && !input.local_player_has_pending_inventory_actions {
        out.mouse_interface = true;
        flag = true;
        if input.mouse_left && input.mouse_left_release {
            out.clear_talk_npc = true;
            out.consume_mouse_left_release = true;
            out.click_sound = true;
            out.open = Some(match which {
                MenuButton::Emotes => MenuOpen::Emotes,
                MenuButton::Bestiary => MenuOpen::Bestiary,
            });
        }
    }
    out.tick_sound = stateful_tick(flag_state, flag);

    // Main.cs 43300-43309: the button frame (2 x 1, frame 1 while hovered), 2 pixels smaller in each direction, origin half of it.
    let tex = assets.get(match which {
        MenuButton::Emotes => EMOTE_BUTTON_TEXTURE,
        MenuButton::Bestiary => BESTIARY_BUTTON_TEXTURE,
    });
    let f = frame(tex.size, 2, 1, if flag { 1 } else { 0 }, 0);
    let src = [f[0], f[1], f[2] - 2, f[3] - 2];
    let centre = rect.center();
    let pos = [centre[0] as f32, centre[1] as f32];
    let origin = [src[2] as f32 / 2.0, src[3] as f32 / 2.0];
    draw_tex(batch, tex, Some(src), pos, WHITE, origin, [1.0, 1.0])?;
    out.link_points.push(LinkPointOut { id: if which == MenuButton::Emotes { 309 } else { 310 }, position: pos });

    if !input.mouse_text && flag {
        out.hover_text = Some(HoverText {
            text: match which {
                MenuButton::Emotes => "Open Emotes Window".to_string(),
                MenuButton::Bestiary => "Open Bestiary".to_string(),
            },
            no_override: true,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------------------
// D. DrawDefenseCounter (Main.cs 43002-43075).
// ---------------------------------------------------------------------------------------------------------------------------

/// `GameDifficultyLevel` (DataStructures/GameDifficultyLevel.cs 5-13): the difficulty is a float compared with these.
pub const DIFFICULTY_EXPERT: f32 = 2.0;
pub const DIFFICULTY_MASTER: f32 = 3.0;
pub const DIFFICULTY_LEGENDARY: f32 = 4.0;

/// The inputs of `DrawDefenseCounter(inventoryX, inventoryY)` and the fields it reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DefenseCounterInput {
    /// `inventoryX` and `inventoryY` (the parameters; `DrawInventory` passes `num41`, `num42`, Main.cs 42312).
    pub inventory_x: i32,
    pub inventory_y: i32,
    /// `Main.inventoryScale` at the call (0.85 from `DrawInventory`, Main.cs 41904).
    pub inventory_scale: f32,
    /// `player[myPlayer].statDefense`.
    pub defense: i32,
    /// `masterMode` and `expertMode` (Main.cs fields).
    pub master_mode: bool,
    pub expert_mode: bool,
    /// `Main.Difficulty` (a float: 0.5 Journey, 1 Classic, 2 Expert, 3 Master, 4 Legendary).
    pub difficulty: f32,
    /// `DiscoR`, `DiscoG`, `DiscoB` (Main.cs fields, the disco colour of Expert).
    pub disco: [u8; 3],
    /// `GlobalTimeWrappedHourly` (Main.cs 413).
    pub global_time_wrapped_hourly: f32,
    /// `legendaryModeColor` (Main.cs 984, `Color.LimeGreen` by default).
    pub legendary_mode_color: [u8; 4],
    /// `Main.mouseX`, `Main.mouseY`.
    pub mouse: [i32; 2],
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// The text input of the shadowed number: `mouseTextColor` (the pulse), `mouseX/Y`, `GlobalTimeWrappedHourly`.
    pub text_input: TextInput,
}

/// The outputs of `DrawDefenseCounter`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefenseCounterOut {
    /// `player.mouseInterface = true` while the counter is hovered (Main.cs 43060).
    pub mouse_interface: bool,
    /// `hoverItemName = text2` (Main.cs 43072-43074): the hover name the item layer shows (not a mouse text).
    pub hover_item_name: Option<String>,
    /// `UILinkPointNavigator.SetPosition(1557, vector + Size * scale / 4)` (Main.cs 43076).
    pub link_points: Vec<LinkPointOut>,
}

/// `Main.DrawDefenseCounter(inventoryX, inventoryY)` (Main.cs 43002-43076).
pub fn draw_defense_counter(batch: &mut UiBatch, assets: &Assets, input: &DefenseCounterInput) -> Result<DefenseCounterOut, UiError> {
    let mut out = DefenseCounterOut::default();
    let back = assets.get(INVENTORY_BACK_TEXTURE);
    let tex = assets.get(DEFENSE_TEXTURE);
    let s = input.inventory_scale;
    // Main.cs 43003: the centre, at the inventory's back height / 2.
    let vx = (input.inventory_x - 10 - 47 - 47 - 14) as f32;
    let vy = input.inventory_y as f32 + back.size[1] as f32 * 0.5;
    let defense = input.defense;
    let t = input.global_time_wrapped_hourly;
    let tau = std::f32::consts::PI * 2.0;

    // Main.cs 43006-43014: the defence reduction fraction (1.0 master, 0.75 expert, 0.5 classic).
    let num3: f64 = if input.master_mode {
        1.0
    } else if input.expert_mode {
        0.75
    } else {
        0.5
    };
    let num4 = (defense as f64 * num3).ceil() as i32;

    // Main.cs 43016-43035: the frame row (0 classic, 1 expert, 2 master and legendary) and the colour of the ring.
    let difficulty = input.difficulty;
    let mut num = 0;
    let mut color = TRANSPARENT;
    if difficulty >= DIFFICULTY_EXPERT {
        num = 1;
        color = [input.disco[0], input.disco[1], input.disco[2], 255];
    }
    if difficulty >= DIFFICULTY_MASTER {
        num = 2;
        let num5 = 6.0_f32;
        let sine = (((t % num5) / num5 * tau) as f64).sin() as f32;
        color = [255, ((sine * 0.5 + 0.5) * 120.0) as u8, 0, 255];
    }
    if difficulty >= DIFFICULTY_LEGENDARY {
        num = 2;
        let sine = (((t % 6.0) / 6.0 * tau) as f64).sin() as f32;
        let legendary = input.legendary_mode_color;
        let dimmed = color_mul(legendary, 0.8);
        color = lerp_color(legendary, dimmed, sine);
    }
    if num == 0 || defense == 0 {
        color = TRANSPARENT;
    }
    // Main.cs 43036: the pulse, `Remap(Clamp(sin, 0, 1), 0, 1, 0.4, 1)` over a period of 3.
    let num2 = 3.0_f32;
    let wave = (((t % num2) / num2 * tau) as f64).sin() as f32;
    let k = wave.clamp(0.0, 1.0);
    let remapped = 0.4 + (1.0 - 0.4) * k;
    color = color_mul(color, remapped);

    // Main.cs 43037-43043: the frame (3 x 2) of the row `num`, and the highlight frame of the row below it.
    let r1 = frame(tex.size, 3, 2, num, 0);
    let r2 = frame(tex.size, 3, 2, num, 1);
    let origin = [r1[2] as f32 / 2.0, r1[3] as f32 / 2.0];
    draw_tex(batch, tex, Some(r1), [vx, vy], WHITE, origin, [s, s])?;
    if color != TRANSPARENT {
        draw_tex(batch, tex, Some(r2), [vx, vy], color, origin, [s, s])?;
    }

    // Main.cs 43044-43047: the number, centred, drawn with the shadow (spread 2 by default).
    let text = defense.to_string();
    let fonts = assets.fonts();
    let m = measure_mouse_text(&fonts, &text);
    let tx = vx - m[0] * 0.5 * s;
    let ty = vy - m[1] * 0.5 * s + 2.0 * s;
    let units: Vec<u16> = text.encode_utf16().collect();
    // Plain text has no width limit and no tag: the call cannot be blocked, so the inner result is always Ok.
    let _ = draw_with_shadow(batch, &fonts, FontId::MouseText, &units, [tx, ty], WHITE, 0.0, [0.0, 0.0], [s, s], -1.0, 2.0, &input.text_input)?;

    // Main.cs 43048-43074: the hover, a centred rectangle of the frame's size.
    let hx = (vx - r1[2] as f32 / 2.0) as i32;
    let hy = (vy - r1[3] as f32 / 2.0) as i32;
    let hover = Rect { x: hx, y: hy, w: r1[2], h: r1[3] };
    if hover.contains(input.mouse) && !input.ignore_mouse_interface {
        out.mouse_interface = true;
        let mut text2 = format!("{} {}", text, "Defense");
        text2 = format!("{text2}\nReduces hit damage by {num4}");
        if difficulty >= DIFFICULTY_LEGENDARY {
            text2 = format!("{text2}\nLegendary");
        } else if difficulty >= DIFFICULTY_MASTER {
            text2 = format!("{text2}\nMaster");
        } else if difficulty >= DIFFICULTY_EXPERT {
            text2 = format!("{text2}\nExpert");
        }
        out.hover_item_name = Some(text2);
    }

    // Main.cs 43076: the link point at the frame's corner, Size * scale / 4 from the centre.
    out.link_points.push(LinkPointOut { id: 1557, position: [vx + r1[2] as f32 * s / 4.0, vy + r1[3] as f32 * s / 4.0] });
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------------------
// E. DrawPVPIcons (Main.cs 43556-43688).
// ---------------------------------------------------------------------------------------------------------------------------

/// `TeamCooldownLen` (Main.cs 1044): the cooldown after a PvP or team click.
pub const TEAM_COOLDOWN_LEN: i32 = 300;

/// The client-kept state of the PvP and team icons: `teamCooldown` (Main.cs 1042, starts 0) and `hidePVPAndTeamIcons`
/// (Main.cs 2441, set by `DrawInventory` from the page; starts false).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PvpIconsState {
    pub team_cooldown: i32,
    pub hide_pvp_and_team_icons: bool,
}

/// The inputs of `DrawPVPIcons()` and the fields it reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PvpIconsInput {
    /// `EquipPage` (Main.cs field).
    pub equip_page: i32,
    /// `screenWidth` (Main.cs field).
    pub screen_width: i32,
    /// `mH`: the map's push of the icons (vanilla's `DrawInterface_16`; 0 while the map is not drawn, plan 70 8f).
    pub mh: i32,
    /// `ShouldPVPDraw` (`netMode == 1`).
    pub should_pvp_draw: bool,
    /// `teamBasedSpawnsSeed` (Main.cs field).
    pub team_based_spawns_seed: bool,
    /// `player.hostile` and `player.team` (Player fields).
    pub hostile: bool,
    pub team: i32,
    /// `player.TeamChangeAllowed()` (Player.cs 4503: true).
    pub team_change_allowed: bool,
    /// `Main.netMode` (0 single player; a team change in a session is a caller's send, `SendData(157)`).
    pub net_mode: i32,
    /// `Main.inventoryScale` at the call; kept when the icons are hidden (vanilla returns before setting it).
    pub inventory_scale: f32,
    /// `Main.mouseX`, `Main.mouseY`.
    pub mouse: [i32; 2],
    /// `PlayerInput.IgnoreMouseInterface`, `PlayerInput.UsingGamepad`.
    pub ignore_mouse_interface: bool,
    pub using_gamepad: bool,
    /// `mouseLeft` and `mouseLeftRelease`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
}

/// The outputs of `DrawPVPIcons`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PvpIconsOut {
    /// `Main.inventoryScale` after the call: 0.6 when the icons are drawn, the input when hidden (Main.cs 43566, 43562).
    pub inventory_scale: f32,
    /// `player.mouseInterface = true` while the mouse is on an icon (Main.cs 43575, 43615).
    pub mouse_interface: bool,
    /// The hover text (`MouseTextHackZoom`), as shown for the PvP icon or a team icon while no cooldown is running (Main.cs 43580-43583, 43632-43636).
    pub hover_text: Option<HoverText>,
    /// The PvP click: `player.hostile = !player.hostile` and `NetMessage.SendData(30)` (not performed here).
    pub toggle_hostile: bool,
    /// The team click: `player.team = i`, then `SendData(157)` in a session or `Spawn(TeamSwap)` with team spawns (not performed).
    pub team_change: Option<i32>,
    /// The refused team click: `NewText(Lang.misc[84], ServerMessage)` (the text, not performed).
    pub team_change_refused: Option<String>,
    /// `SoundEngine.PlaySound(12)` on a click that starts the cooldown.
    pub click_sound: bool,
    /// `UILinkPointNavigator.SetPosition`: 1550 (the PvP icon, `pos + Size * 0.75`), then 1551 + i for each team icon (Main.cs 43609, 43685).
    pub link_points: Vec<LinkPointOut>,
}

/// Team names of `UI.TeamIcon{Name}_Active` and `_Inactive` (en-US): index 0 "None", then the five colours of `PlayerTeamID`.
const TEAM_TEXT: [(&str, &str); 6] = [
    ("On No Team", "Join No Team"),
    ("On Red Team", "Join Red Team"),
    ("On Green Team", "Join Green Team"),
    ("On Blue Team", "Join Blue Team"),
    ("On Yellow Team", "Join Yellow Team"),
    ("On Pink Team", "Join Pink Team"),
];

/// `Main.DrawPVPIcons()` (Main.cs 43556-43688).
pub fn draw_pvp_icons(batch: &mut UiBatch, assets: &Assets, state: &mut PvpIconsState, input: &PvpIconsInput) -> Result<PvpIconsOut, UiError> {
    let mut out = PvpIconsOut { inventory_scale: input.inventory_scale, ..Default::default() };
    // Main.cs 43558-43564: the hide flag clears off page 1; hidden icons draw nothing and keep `inventoryScale`.
    if input.equip_page != 1 {
        state.hide_pvp_and_team_icons = false;
    }
    if state.hide_pvp_and_team_icons {
        return Ok(out);
    }
    // Main.cs 43566-43570: the scale 0.6, the 31-pixel cell (52 * 0.6), the column x and the row y.
    let scale = 0.6_f32;
    out.inventory_scale = scale;
    let cell = (52.0 * scale) as i32;
    let mut num2 = 707 - cell * 4 + input.screen_width - 800;
    let mut num3 = 114 + input.mh + cell * 2 + cell / 2 - 12;
    if input.equip_page == 2 {
        num2 += cell + cell / 2;
    }
    let num4: f32 = if state.team_cooldown == 0 { 1.0 } else { 0.25 };
    let mouse = input.mouse;
    let pvp = assets.get(PVP_TEXTURES[0]);

    if input.should_pvp_draw {
        // Main.cs 43575-43597: the PvP icon's box (strict edges), the hover, and the click.
        let num5 = if input.hostile { 1 } else { 0 };
        let mut flag = false;
        if mouse[0] > num2 - 7 && mouse[0] < num2 + 25 && mouse[1] > num3 - 2 && mouse[1] < num3 + 37 && !input.ignore_mouse_interface {
            out.mouse_interface = true;
            if state.team_cooldown == 0 || input.using_gamepad {
                if state.team_cooldown == 0 {
                    let text = if input.hostile { "Disable Pvp" } else { "Enable Pvp" };
                    out.hover_text = Some(HoverText { text: text.to_string(), no_override: false });
                }
                flag = true;
            }
            if input.mouse_left && input.mouse_left_release && state.team_cooldown == 0 {
                state.team_cooldown = TEAM_COOLDOWN_LEN;
                out.click_sound = true;
                out.toggle_hostile = true;
            }
        }
        // Main.cs 43598-43607: the frame (2 x 7) at (team row, hostile column); the highlight row 6 over it when hovered.
        let base = frame(pvp.size, 2, 7, num5, input.team);
        let position = [(num2 - 10) as f32, num3 as f32];
        draw_tex(batch, pvp, Some(base), position, color_mul(WHITE, num4), [0.0, 0.0], [1.0, 1.0])?;
        if flag {
            let hl = frame(pvp.size, 2, 7, num5, 6);
            draw_tex(batch, pvp, Some(hl), position, WHITE, [0.0, 0.0], [1.0, 1.0])?;
        }
        // Main.cs 43608-43609: the link point at the frame's size times 0.75 from its corner.
        out.link_points.push(LinkPointOut { id: 1550, position: [position[0] + base[2] as f32 * 0.75, position[1] + base[3] as f32 * 0.75] });
    }

    // Main.cs 43610-43611: the team row starts 60 lower and 10 to the left.
    num3 += 60;
    num2 -= 10;
    let team_select = input.should_pvp_draw || input.team_based_spawns_seed;
    if !team_select {
        return Ok(out);
    }

    // Main.cs 43613-43686: six team icons, two columns of 20 px, with the frame of `Pvp[1].Frame(6)`. `r` is the hit box: its
    // width is the frame width for the first icon only, since vanilla sets `r.Width` after the hover test of each icon.
    let sheet = assets.get(PVP_TEXTURES[1]);
    let fw = sheet.size[0] as i32 / 6;
    let fh = sheet.size[1] as i32;
    let mut r_width = fw;
    let mut team = input.team;
    let highlight = assets.get(PVP_TEXTURES[2]);
    for i in 0..6 {
        let r_x = num2 + (i % 2) * 20;
        let r_y = num3 + (i / 2) * 20;
        let mut flag2 = false;
        let r = Rect { x: r_x, y: r_y, w: r_width, h: fh };
        if r.contains(mouse) && !input.ignore_mouse_interface {
            out.mouse_interface = true;
            if state.team_cooldown == 0 || input.using_gamepad {
                flag2 = true;
            }
            if flag2 && state.team_cooldown == 0 {
                let (active, inactive) = TEAM_TEXT[i as usize];
                let text = if team == i { active } else { inactive };
                out.hover_text = Some(HoverText { text: text.to_string(), no_override: false });
            }
            if input.mouse_left && input.mouse_left_release && team != i && state.team_cooldown == 0 {
                if !input.team_change_allowed {
                    out.team_change_refused = Some("You can't change teams inside your team's blocks!".to_string());
                } else {
                    state.team_cooldown = TEAM_COOLDOWN_LEN;
                    out.click_sound = true;
                    team = i;
                    out.team_change = Some(i);
                }
            }
        }
        r_width = fw - 2;
        let rr = Rect { x: r_x, y: r_y, w: r_width, h: fh };
        if flag2 {
            draw_tex(batch, highlight, None, [r_x as f32 - 2.0, r_y as f32 - 2.0], WHITE, [0.0, 0.0], [1.0, 1.0])?;
        }
        let src = [fw * i, 0, fw - 2, fh];
        draw_tex(batch, sheet, Some(src), [r_x as f32, r_y as f32], color_mul(WHITE, num4), [0.0, 0.0], [1.0, 1.0])?;
        // Main.cs 43685: the link point 1551 + i at the hit box's size times 0.75 (with the width set above).
        out.link_points.push(LinkPointOut { id: 1550 + i + 1, position: [rr.x as f32 + rr.w as f32 * 0.75, rr.y as f32 + rr.h as f32 * 0.75] });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textdraw::{FontEntry, TextFonts};
    use std::collections::HashMap;
    use std::rc::Rc;
    use trs_render::ui::UiCall;
    use trs_render::{Blend, SpriteSampler};

    fn fonts(glyph: Tex) -> Rc<TextFonts> {
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                FontEntry { font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' }, pages: Vec::new() }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    fn setup() -> (UiBatch, Assets) {
        let mut assets = Assets::new();
        let glyph = assets.add("Images/UI/Glyphs_0", 700, 84);
        add_inventory_icon_textures(&mut assets);
        assets.set_fonts(fonts(glyph));
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        (batch, assets)
    }

    /// The texture calls of one texture id, in order: (src, dst position, colour, origin, scale).
    #[allow(clippy::type_complexity)]
    fn tex_calls(batch: &UiBatch, id: trs_render::TextureId) -> Vec<(Option<[i32; 4]>, [f32; 2], [u8; 4], [f32; 2], [f32; 2])> {
        batch
            .calls()
            .iter()
            .filter_map(|c| match c {
                UiCall::Texture { texture, src, dst: Dst::Pos(p), color, origin, scale, .. } if *texture == id => Some((*src, *p, *color, *origin, *scale)),
                _ => None,
            })
            .collect()
    }

    fn id_of(assets: &Assets, name: &str) -> trs_render::TextureId {
        assets.get(name).id
    }

    fn approx(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    fn page_input(mouse: [i32; 2]) -> PageIconsInput {
        PageIconsInput {
            y_pos: 100,
            screen_width: 1152,
            mouse,
            mouse_item_stack: 0,
            mouse_item_dye: 0,
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
            equip_page: 0,
            equip_page_selected: 0,
            mouse_item_equip_page: -1,
            capture_mode_disabled: false,
            using_gamepad: false,
        }
    }

    /// Hand derivation (Main.cs 43691-43728, screen 1152, yPos 100): x starts at 1152 - 162 + 82 = 1072 and steps 48 left; the
    /// link points are `pos + Size * 0.75` with the real sheets (DisplaySlots_2, _4, _8): (1093.0, 119.5), (1040.5, 118.0), (1000.0, 124.0): the real sheets are DisplaySlots_2 or _3 (28 x 26), _4 or _5 (22 x 24) and _8 (32 x 32), at 0.75 of the size.
    #[test]
    fn page_icon_link_points_are_vanilla_at_three_scales() {
        let (mut batch, assets) = setup();
        let out = draw_page_icons(&mut batch, &assets, &page_input([0, 0])).unwrap();
        let ids: Vec<i32> = out.link_points.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![305, 306, 307]);
        assert!(approx(out.link_points[0].position, [1093.0, 119.5]));
        assert!(approx(out.link_points[1].position, [1040.5, 118.0]));
        assert!(approx(out.link_points[2].position, [1000.0, 124.0]));
        assert!(approx(out.link_points[0].stored(1.5), [1639.5, 179.25]));
        assert!(approx(out.link_points[0].stored(2.0), [2186.0, 239.0]));
        assert_eq!(out.hovered, -1);
        assert!(!out.mouse_interface);
    }

    /// Idle draw: three icons, no highlight. Page 2 uses sheet 2, page 1 sheet 4, page 3 sheet 8 (EquipPage 0); each at 0.9.
    #[test]
    fn idle_page_icons_draw_their_sheets() {
        let (mut batch, assets) = setup();
        draw_page_icons(&mut batch, &assets, &page_input([0, 0])).unwrap();
        assert_eq!(batch.calls().len(), 3);
        let sheet = |n: usize| id_of(&assets, &format!("Images/UI/DisplaySlots_{n}"));
        let calls: Vec<trs_render::TextureId> = batch
            .calls()
            .iter()
            .filter_map(|c| match c {
                UiCall::Texture { texture, .. } => Some(*texture),
                _ => None,
            })
            .collect();
        assert_eq!(calls, vec![sheet(2), sheet(4), sheet(8)]);
        assert_eq!(tex_calls(&batch, sheet(2))[0].4, [0.9, 0.9]);
    }

    /// Hover over page 2 (its box at 1072..1102, 100..130): the highlight 6 (origin 2, 2, OurFavoriteColor) is drawn first, the
    /// interface flag is set, the hovered page is 2. The page icon for page 2 is sheet 2 when EquipPage is not 2.
    #[test]
    fn hover_page_two_highlights_it() {
        let (mut batch, assets) = setup();
        let out = draw_page_icons(&mut batch, &assets, &page_input([1080, 110])).unwrap();
        assert_eq!(out.hovered, 2);
        assert!(out.mouse_interface);
        assert_eq!(batch.calls().len(), 4);
        let hl = tex_calls(&batch, id_of(&assets, "Images/UI/DisplaySlots_6"));
        assert_eq!(hl.len(), 1);
        assert_eq!(hl[0].2, OUR_FAVORITE_COLOR);
        assert_eq!(hl[0].3, [2.0, 2.0]);
        assert_eq!(out.equip_page_selected, 0);
    }

    /// A click on page 1 selects it (`EquipPageSelected` = 1) and plays sound 10; a second click on it clears it to 0.
    #[test]
    fn click_toggles_the_page_and_plays_sound_ten() {
        let (mut batch, assets) = setup();
        let mut i = page_input([1030, 110]);
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = draw_page_icons(&mut batch, &assets, &i).unwrap();
        assert_eq!(out.hovered, 1);
        assert_eq!(out.equip_page_selected, 1);
        assert!(out.play_sound_10);
        i.equip_page_selected = 1;
        let out = draw_page_icons(&mut batch, &assets, &i).unwrap();
        assert_eq!(out.equip_page_selected, 0);
        assert_eq!(out.equip_page, 0);
    }

    /// The capture button (page 3, box 976..1006): a mouse click opens the capture and blocks the mouse; a gamepad click takes a
    /// quick screenshot; with capture disabled the click does nothing and the icon is tinted red, with no highlight.
    #[test]
    fn capture_button_actions_and_tint() {
        let (mut batch, assets) = setup();
        let mut i = page_input([985, 110]);
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = draw_page_icons(&mut batch, &assets, &i).unwrap();
        assert!(out.open_capture && out.block_mouse && !out.quick_screenshot && out.play_sound_10);
        assert_eq!(out.equip_page_selected, 0);

        i.using_gamepad = true;
        let out = draw_page_icons(&mut batch, &assets, &i).unwrap();
        assert!(out.quick_screenshot && !out.open_capture);

        i.using_gamepad = false;
        i.capture_mode_disabled = true;
        let mut batch2 = UiBatch::new();
        batch2.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let out = draw_page_icons(&mut batch2, &assets, &i).unwrap();
        assert!(!out.open_capture && !out.quick_screenshot && !out.play_sound_10);
        // Only the icon is drawn (no highlight 9), tinted red.
        let icon = tex_calls(&batch2, id_of(&assets, "Images/UI/DisplaySlots_8"));
        assert_eq!(icon[0].2, [255, 0, 0, 255]);
        assert!(tex_calls(&batch2, id_of(&assets, "Images/UI/DisplaySlots_9")).is_empty());
    }

    /// A carried item blocks the page 2 and page 1 hover unless the stack is empty (page 2 also accepts a dye); with
    /// `mouseItemEquipPage` 2 the page becomes 2, with -1 it follows `EquipPageSelected`.
    #[test]
    fn carried_item_rules_and_the_equip_page_fallback() {
        let (mut batch, assets) = setup();
        let mut i = page_input([1080, 110]);
        i.mouse_item_stack = 1;
        let out = draw_page_icons(&mut batch, &assets, &i).unwrap();
        assert_eq!(out.hovered, -1);
        i.mouse_item_dye = 2;
        let out = draw_page_icons(&mut batch, &assets, &i).unwrap();
        assert_eq!(out.hovered, 2);

        let mut j = page_input([0, 0]);
        j.equip_page_selected = 1;
        j.mouse_item_equip_page = 2;
        assert_eq!(draw_page_icons(&mut batch, &assets, &j).unwrap().equip_page, 2);
        j.mouse_item_equip_page = -1;
        assert_eq!(draw_page_icons(&mut batch, &assets, &j).unwrap().equip_page, 1);
    }

    fn menu_input(mouse: [i32; 2]) -> MenuButtonInput {
        MenuButtonInput {
            chest_or_shop_ui_visible: false,
            edit_chest: false,
            mouse,
            ignore_mouse_interface: false,
            local_player_has_pending_inventory_actions: false,
            mouse_left: false,
            mouse_left_release: false,
            mouse_text: false,
        }
    }

    /// Hand derivation (Main.cs 43276-43283, 43330-43337): no chest: the emote at (534, 278, 30, 30) with centre (549, 293);
    /// the bestiary at (498, 278) with centre (513, 293). With a chest: +168 down, +5 right, scale 0.755; with the edit: +24 more.
    #[test]
    fn menu_button_centres_and_link_points() {
        let (mut batch, assets) = setup();
        let mut st = MenuButtonsState::default();
        let e = draw_emote_bubbles_button(&mut batch, &assets, &mut st, &menu_input([0, 0])).unwrap();
        assert_eq!(e.link_points, vec![LinkPointOut { id: 309, position: [549.0, 293.0] }]);
        assert_eq!(e.inventory_scale, 0.85);
        let b = draw_bestiary_icon(&mut batch, &assets, &mut st, &menu_input([0, 0])).unwrap();
        assert_eq!(b.link_points, vec![LinkPointOut { id: 310, position: [513.0, 293.0] }]);

        let mut c = menu_input([0, 0]);
        c.chest_or_shop_ui_visible = true;
        let e = draw_emote_bubbles_button(&mut batch, &assets, &mut st, &c).unwrap();
        assert_eq!(e.link_points[0].position, [554.0, 461.0]);
        assert_eq!(e.inventory_scale, 0.755);
        c.edit_chest = true;
        let b = draw_bestiary_icon(&mut batch, &assets, &mut st, &c).unwrap();
        assert_eq!(b.link_points[0].position, [518.0, 485.0]);
    }

    /// Idle draws: frame 0 of the 2 x 1 sheet (64 x 32 real, frame 32 x 32), 2 px smaller (src 0, 0, 30, 30), origin 15, white, scale 1.
    #[test]
    fn idle_menu_button_draws_frame_zero() {
        let (mut batch, assets) = setup();
        let mut st = MenuButtonsState::default();
        draw_emote_bubbles_button(&mut batch, &assets, &mut st, &menu_input([0, 0])).unwrap();
        let calls = tex_calls(&batch, id_of(&assets, EMOTE_BUTTON_TEXTURE));
        assert_eq!(calls, vec![(Some([0, 0, 30, 30]), [549.0, 293.0], WHITE, [15.0, 15.0], [1.0, 1.0])]);
    }

    /// Hover on the emote button: frame 1 (src 30, 0, 28, 28), the no-override text, the tick sound and the interface flag; the
    /// click opens the emotes window, clears the NPC chat, consumes the release and plays sound 12 (before the tick).
    #[test]
    fn emote_hover_and_click() {
        let (mut batch, assets) = setup();
        let mut st = MenuButtonsState::default();
        let out = draw_emote_bubbles_button(&mut batch, &assets, &mut st, &menu_input([550, 300])).unwrap();
        assert!(out.mouse_interface && out.tick_sound && !out.click_sound);
        assert_eq!(out.hover_text, Some(HoverText { text: "Open Emotes Window".to_string(), no_override: true }));
        assert!(st.emote_mouse_over);
        assert_eq!(tex_calls(&batch, id_of(&assets, EMOTE_BUTTON_TEXTURE))[0].0, Some([32, 0, 30, 30]));

        let mut c = menu_input([550, 300]);
        c.mouse_left = true;
        c.mouse_left_release = true;
        c.mouse_text = true;
        let out = draw_emote_bubbles_button(&mut batch, &assets, &mut st, &c).unwrap();
        assert_eq!(out.open, Some(MenuOpen::Emotes));
        assert!(out.clear_talk_npc && out.consume_mouse_left_release && out.click_sound);
        assert!(!out.tick_sound, "already hovered: no new tick");
        assert_eq!(out.hover_text, None, "an earlier mouse text suppresses the hover text");
    }

    /// A pending inventory action blocks the hover; the bestiary button's click opens the bestiary.
    #[test]
    fn pending_actions_block_and_bestiary_opens() {
        let (mut batch, assets) = setup();
        let mut st = MenuButtonsState::default();
        let mut i = menu_input([505, 290]);
        i.local_player_has_pending_inventory_actions = true;
        let out = draw_bestiary_icon(&mut batch, &assets, &mut st, &i).unwrap();
        assert!(!out.mouse_interface && out.hover_text.is_none());
        i.local_player_has_pending_inventory_actions = false;
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = draw_bestiary_icon(&mut batch, &assets, &mut st, &i).unwrap();
        assert_eq!(out.open, Some(MenuOpen::Bestiary));
        assert_eq!(out.hover_text, Some(HoverText { text: "Open Bestiary".to_string(), no_override: true }));
    }

    fn defense_input(defense: i32, difficulty: f32, t: f32) -> DefenseCounterInput {
        DefenseCounterInput {
            inventory_x: 1000,
            inventory_y: 100,
            inventory_scale: 0.85,
            defense,
            master_mode: difficulty >= DIFFICULTY_MASTER,
            expert_mode: difficulty >= DIFFICULTY_EXPERT,
            difficulty,
            disco: [10, 20, 30],
            global_time_wrapped_hourly: t,
            legendary_mode_color: [50, 205, 50, 255],
            mouse: [0, 0],
            ignore_mouse_interface: false,
            text_input: TextInput { pulse: 0, mouse: [0.0, 0.0], glyph_time: 0.0 },
        }
    }

    /// Hand derivation (Main.cs 43003-43004): centre x = 1000 - 10 - 47 - 47 - 14 = 882, y = 100 + 52 / 2 = 126. The link point is
    /// the frame corner `pos + (52, 48) * 0.85 / 4` (the real Extra_58 sheet 156 x 96, frame 52 x 48), that is (893.05, 136.2) at scale 0.85.
    #[test]
    fn defense_link_point_and_centre() {
        let (mut batch, assets) = setup();
        let out = draw_defense_counter(&mut batch, &assets, &defense_input(20, 1.0, 0.0)).unwrap();
        assert_eq!(out.link_points[0].id, 1557);
        assert!(approx(out.link_points[0].position, [893.05, 136.2]));
        assert!(approx(out.link_points[0].stored(1.5), [1339.575, 204.3]));
    }

    /// Classic, defence 20: the first frame only (row 0, colour transparent, no ring), src (0, 0, 52, 48), origin (26, 24), scale 0.85.
    #[test]
    fn classic_draws_the_base_frame_only() {
        let (mut batch, assets) = setup();
        draw_defense_counter(&mut batch, &assets, &defense_input(20, 1.0, 0.0)).unwrap();
        let calls = tex_calls(&batch, id_of(&assets, DEFENSE_TEXTURE));
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0], (Some([0, 0, 52, 48]), [882.0, 126.0], WHITE, [26.0, 24.0], [0.85, 0.85]));
    }

    /// Expert, defence 20 at time 0: the row 1 frame, the disco ring (10, 20, 30, 255) times the pulse 0.4 (the sine is 0, so
    /// the remap gives 0.4): (4, 8, 12, 102). The text is "20" and the reduction is ceil(20 * 0.75) = 15.
    #[test]
    fn expert_ring_colour_and_hover_text() {
        let (mut batch, assets) = setup();
        let mut i = defense_input(20, 2.0, 0.0);
        i.mouse = [880, 125];
        let out = draw_defense_counter(&mut batch, &assets, &i).unwrap();
        let calls = tex_calls(&batch, id_of(&assets, DEFENSE_TEXTURE));
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, Some([52, 0, 52, 48]));
        assert_eq!(calls[1].0, Some([52, 48, 52, 48]));
        assert_eq!(calls[1].2, [4, 8, 12, 102]);
        assert!(out.mouse_interface);
        assert_eq!(out.hover_item_name.as_deref(), Some("20 Defense\nReduces hit damage by 15\nExpert"));
    }

    /// Master at time 0: row 2, the ring (255, 60, 0) times 0.4 = (102, 24, 0, 102); the reduction is the whole defence (20).
    #[test]
    fn master_ring_colour_and_text() {
        let (mut batch, assets) = setup();
        let mut i = defense_input(20, 3.0, 0.0);
        i.mouse = [880, 125];
        let out = draw_defense_counter(&mut batch, &assets, &i).unwrap();
        let calls = tex_calls(&batch, id_of(&assets, DEFENSE_TEXTURE));
        assert_eq!(calls[0].0, Some([104, 0, 52, 48]));
        assert_eq!(calls[1].2, [102, 24, 0, 102]);
        assert_eq!(out.hover_item_name.as_deref(), Some("20 Defense\nReduces hit damage by 20\nMaster"));
    }

    /// Legendary at time 0: the colour is the legendary colour itself (the lerp amount is 0), times 0.4: (20, 82, 20, 102). The
    /// hover ends with "Legendary".
    #[test]
    fn legendary_colour_and_text() {
        let (mut batch, assets) = setup();
        let mut i = defense_input(20, 4.0, 0.0);
        i.mouse = [880, 125];
        let out = draw_defense_counter(&mut batch, &assets, &i).unwrap();
        let calls = tex_calls(&batch, id_of(&assets, DEFENSE_TEXTURE));
        assert_eq!(calls[1].2, [20, 82, 20, 102]);
        assert!(out.hover_item_name.as_deref().unwrap().ends_with("\nLegendary"));
    }

    /// Zero defence: the ring is transparent at any difficulty (one texture draw), and the ignored mouse hides the hover.
    #[test]
    fn zero_defence_has_no_ring_and_ignored_mouse_no_hover() {
        let (mut batch, assets) = setup();
        let mut i = defense_input(0, 2.0, 0.0);
        i.mouse = [880, 125];
        i.ignore_mouse_interface = true;
        let out = draw_defense_counter(&mut batch, &assets, &i).unwrap();
        assert_eq!(tex_calls(&batch, id_of(&assets, DEFENSE_TEXTURE)).len(), 1);
        assert!(!out.mouse_interface);
        assert_eq!(out.hover_item_name, None);
    }

    fn pvp_input(should_pvp: bool) -> PvpIconsInput {
        PvpIconsInput {
            equip_page: 0,
            screen_width: 1152,
            mh: 0,
            should_pvp_draw: should_pvp,
            team_based_spawns_seed: false,
            hostile: false,
            team: 0,
            team_change_allowed: true,
            net_mode: 1,
            inventory_scale: 0.85,
            mouse: [0, 0],
            ignore_mouse_interface: false,
            using_gamepad: false,
            mouse_left: false,
            mouse_left_release: false,
        }
    }

    /// Nothing is drawn with no PvP and no team spawns, and the scale is unchanged.
    #[test]
    fn pvp_icons_are_absent_outside_a_session() {
        let (mut batch, assets) = setup();
        let mut st = PvpIconsState::default();
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &pvp_input(false)).unwrap();
        assert!(batch.calls().is_empty());
        assert!(out.link_points.is_empty());
        // Vanilla sets the scale before the team-select check, so it is 0.6 even with nothing drawn.
        assert_eq!(out.inventory_scale, 0.6);
    }

    /// Hand derivation (Main.cs 43566-43609, screen 1152, mH 0): cell 31, num2 = 707 - 124 + 1152 - 800 = 935, num3 = 114 + 62 + 15
    /// - 12 = 179. The PvP icon is drawn at (925, 179); its link is (925 + 38 * 0.75, 179 + 38 * 0.75) = (953.5, 207.5) (frame
    /// 38 x 38 of the real 76 x 266 sheet). Scale 0.6.
    #[test]
    fn pvp_icon_position_and_link() {
        let (mut batch, assets) = setup();
        let mut st = PvpIconsState::default();
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &pvp_input(true)).unwrap();
        assert_eq!(out.inventory_scale, 0.6);
        assert_eq!(out.link_points[0].id, 1550);
        assert!(approx(out.link_points[0].position, [953.5, 207.5]));
        let calls = tex_calls(&batch, id_of(&assets, PVP_TEXTURES[0]));
        assert_eq!(calls, vec![(Some([0, 0, 38, 38]), [925.0, 179.0], WHITE, [0.0, 0.0], [1.0, 1.0])]);
    }

    /// The team icons: six points 1551-1556 in two columns, at (925 + 20 * (i % 2), 239 + 20 * (i / 2)); the link is the frame
    /// width minus 2 (12) times 0.75 from the corner: (934, 249.5) for the first. The team icons draw with the team select on.
    #[test]
    fn team_icon_links_use_the_narrowed_width() {
        let (mut batch, assets) = setup();
        let mut st = PvpIconsState::default();
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &pvp_input(true)).unwrap();
        let ids: Vec<i32> = out.link_points.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![1550, 1551, 1552, 1553, 1554, 1555, 1556]);
        assert!(approx(out.link_points[1].position, [937.0, 252.5]));
        assert!(approx(out.link_points[2].position, [957.0, 252.5]));
        assert!(approx(out.link_points[3].position, [937.0, 272.5]));
    }

    /// Team spawns without PvP: only the team row draws (no PvP icon, no point 1550).
    #[test]
    fn team_row_only_with_team_spawns() {
        let (mut batch, assets) = setup();
        let mut st = PvpIconsState::default();
        let mut i = pvp_input(false);
        i.team_based_spawns_seed = true;
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &i).unwrap();
        assert_eq!(out.link_points.len(), 6);
        assert_eq!(out.link_points[0].id, 1551);
    }

    /// The PvP click starts the cooldown, plays sound 12 and asks to toggle the hostile flag. The next call shows no hover text,
    /// the icon is drawn at a quarter alpha (white times 0.25 = 63), and a second click does nothing.
    #[test]
    fn pvp_click_starts_the_cooldown() {
        let (mut batch, assets) = setup();
        let mut st = PvpIconsState::default();
        let mut i = pvp_input(true);
        i.mouse = [940, 190];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &i).unwrap();
        assert!(out.toggle_hostile && out.click_sound);
        assert_eq!(out.hover_text, Some(HoverText { text: "Enable Pvp".to_string(), no_override: false }));
        assert_eq!(st.team_cooldown, TEAM_COOLDOWN_LEN);

        let mut batch2 = UiBatch::new();
        batch2.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let out = draw_pvp_icons(&mut batch2, &assets, &mut st, &i).unwrap();
        assert!(!out.toggle_hostile && !out.click_sound);
        assert_eq!(out.hover_text, None);
        assert!(out.mouse_interface);
        assert_eq!(tex_calls(&batch2, id_of(&assets, PVP_TEXTURES[0]))[0].2, [63, 63, 63, 63]);
    }

    /// A team click: refused when the team change is not allowed (the chat text), otherwise the team and the cooldown change.
    /// The mouse at (950, 245) is on icon 1 (Red: column 1, row 0, box 945..957 by 239..253).
    #[test]
    fn team_click_is_refused_or_taken() {
        let (mut batch, assets) = setup();
        let mut st = PvpIconsState::default();
        let mut i = pvp_input(false);
        i.team_based_spawns_seed = true;
        i.mouse = [950, 245];
        i.mouse_left = true;
        i.mouse_left_release = true;
        i.team_change_allowed = false;
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &i).unwrap();
        assert_eq!(out.team_change, None);
        assert_eq!(out.team_change_refused.as_deref(), Some("You can't change teams inside your team's blocks!"));
        assert_eq!(st.team_cooldown, 0);

        i.team_change_allowed = true;
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &i).unwrap();
        assert_eq!(out.team_change, Some(1));
        assert!(out.click_sound);
        assert_eq!(st.team_cooldown, TEAM_COOLDOWN_LEN);
        // The hover text is read before the click in the same draw (vanilla order), so the click frame still shows it.
        assert_eq!(out.hover_text, Some(HoverText { text: "Join Red Team".to_string(), no_override: false }));
        // The next frame, with the cooldown running, shows none.
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &i).unwrap();
        assert_eq!(out.hover_text, None);
        assert_eq!(out.team_change, None);
    }

    /// The hover quirk: the first team icon's hit box is 18 wide (the real frame of the 108 x 18 sheet), the later ones 16 (vanilla
    /// sets `r.Width = Width - 2` after each test). Icon 1 is at x 945..961 with width 16, so x = 961 is outside (no hover) and
    /// x = 960 is inside; x = 938 hovers icon 0.
    #[test]
    fn team_hit_box_width_quirk() {
        let (mut batch, assets) = setup();
        let mut st = PvpIconsState::default();
        let mut i = pvp_input(false);
        i.team_based_spawns_seed = true;
        i.mouse = [961, 245];
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &i).unwrap();
        assert!(!out.mouse_interface);
        i.mouse = [960, 245];
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &i).unwrap();
        assert!(out.mouse_interface);
        i.mouse = [938, 245];
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &i).unwrap();
        assert!(out.mouse_interface);
    }

    /// Hidden icons (page 1 hides them when the page changes): on page 0 the flag clears and the icons draw; with the flag set on
    /// page 1 nothing draws and the scale is kept.
    #[test]
    fn hidden_icons_clear_off_the_page() {
        let (mut batch, assets) = setup();
        let mut st = PvpIconsState { team_cooldown: 0, hide_pvp_and_team_icons: true };
        let mut i = pvp_input(true);
        i.equip_page = 1;
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &i).unwrap();
        assert!(batch.calls().is_empty());
        assert_eq!(out.inventory_scale, 0.85);
        i.equip_page = 0;
        let out = draw_pvp_icons(&mut batch, &assets, &mut st, &i).unwrap();
        assert!(!st.hide_pvp_and_team_icons);
        assert_eq!(out.inventory_scale, 0.6);
    }

    /// Ignored; plan 71 probe pass E3b. Writes the group 1 link points (defense 1557, emote 309, bestiary 310, page icons
    /// 305-307, PvP 1550-1556) at the scales 1.0, 1.5 and 2.0, in the canonical id order of `LinkPointScaleProbe2.cs`
    /// (`unset` when the draw does not set the point). Run with `TRS_LINKPOINT_DUMP2=<file> cargo test --release --lib -p trs_ui
    /// -- --ignored write_group1_linkpoint_dump`, then compare with the `[lp2] scale=` lines of the vanilla probe.
    #[test]
    #[ignore]
    fn write_group1_linkpoint_dump() {
        let Ok(path) = std::env::var("TRS_LINKPOINT_DUMP2") else { return };
        let (mut batch, assets) = setup();
        let mut menu = MenuButtonsState::default();
        let mut pvp = PvpIconsState::default();
        let mut links: Vec<LinkPointOut> = Vec::new();
        links.extend(draw_defense_counter(&mut batch, &assets, &defense_input(20, 0.0, 0.0)).unwrap().link_points);
        links.extend(draw_emote_bubbles_button(&mut batch, &assets, &mut menu, &menu_input([0, 0])).unwrap().link_points);
        links.extend(draw_bestiary_icon(&mut batch, &assets, &mut menu, &menu_input([0, 0])).unwrap().link_points);
        links.extend(draw_page_icons(&mut batch, &assets, &page_input([0, 0])).unwrap().link_points);
        links.extend(draw_pvp_icons(&mut batch, &assets, &mut pvp, &pvp_input(true)).unwrap().link_points);
        let canonical = [1557, 309, 310, 305, 306, 307, 1550, 1551, 1552, 1553, 1554, 1555, 1556];
        let mut text = String::new();
        for s in [1.0f32, 1.5, 2.0] {
            for id in canonical {
                match links.iter().find(|p| p.id == id) {
                    Some(p) => {
                        let q = p.stored(s);
                        text.push_str(&format!("[lp2] scale={} id={} pos={},{}\n", s, id, q[0], q[1]));
                    }
                    None => text.push_str(&format!("[lp2] scale={} id={} pos=unset\n", s, id)),
                }
            }
        }
        std::fs::write(path, text).unwrap();
    }
}
