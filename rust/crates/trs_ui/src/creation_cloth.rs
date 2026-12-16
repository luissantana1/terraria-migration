//! The character creation screen's cloth styles menu and armour preview (plan 70, 8g2d: `UICharacterCreation.cs` 311-615,
//! `MakeClothStylesMenu` and the `EquipArmor*` handlers), with the preview preparations they feed (`PreparePreview_Main`,
//! `PreparePreview_ClothStyle`, `TryAutoAssigningHair`, `UpdatePreviewItems`, C# 616-649).
//!
//! `MakeClothStylesMenu` also builds the template buttons (copy, paste, randomize: their clicks are 8g2g and 8g2h), the voice
//! buttons and the pitch slider (their handlers are 8g2e and 8g2g); they are built here because vanilla builds them here.
//!
//! The armour is a preview only: `UpdatePreviewItems` sets `armor[0..3]` of the pending player for the preview draws, and the
//! create clears it (`SetupPlayerStatsAndInventoryBasedOnDifficulty`). The port keeps the armour out of [`PendingCharacter`]:
//! the body records carry it ([`CreationBody::armor`]).
//!
//! Gaps: `EquipArmorGold` and `EquipArmorFuneral` have no button in vanilla (kept as table rows, never reached); the
//! `Accessory1Item` of the swimming set is never equipped (vanilla's `UpdatePreviewItems` sets slots 0-2 only).

use crate::character_creation::{element, listen, ArmorAssignments, CharCreationScreen, CreationBody, PendingCharacter, Rgba, VARIANT_MALE};
use crate::draw::{color_mul, Assets};
use crate::input::{MouseEvent, MouseKind};
use crate::sliders::{self, BlipColor, OUR_FAVORITE_COLOR};
use crate::style::StyleDimension as SD;
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Widget};

/// `_validClothStyles` (C# 58): the cloth styles in the menu's order.
pub const VALID_CLOTH_STYLES: [i32; 10] = [0, 2, 1, 3, 8, 9, 7, 5, 6, 4];

/// `_defaultHairstylesForClothStyle` (C# 60-72).
pub fn default_hair_for_cloth_style(cloth: i32) -> Option<i32> {
    match cloth {
        0 => Some(0),
        2 => Some(1),
        1 => Some(12),
        3 => Some(2),
        8 => Some(28),
        9 => Some(68),
        7 => Some(18),
        5 => Some(22),
        6 => Some(81),
        4 => Some(5),
        _ => None,
    }
}

/// The armour previews (`EquipArmor*`, C# 531-615).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorPreview {
    None,
    Gold,
    Silver,
    Funeral,
    Hallowed,
    Formal,
    Swimming,
}

const fn set(head: i32, body: i32, leg: i32, accessory1: i32) -> ArmorAssignments {
    ArmorAssignments { head, body, leg, accessory1 }
}

/// The male and female assignments of a preview.
pub fn armor_sets(p: ArmorPreview) -> (ArmorAssignments, ArmorAssignments) {
    match p {
        ArmorPreview::None => (ArmorAssignments::default(), ArmorAssignments::default()),
        ArmorPreview::Gold => (set(92, 83, 79, 0), set(92, 83, 79, 0)),
        ArmorPreview::Silver => (set(91, 82, 78, 0), set(91, 82, 78, 0)),
        ArmorPreview::Funeral => (set(4704, 4705, 4706, 0), set(4704, 4705, 4706, 0)),
        ArmorPreview::Hallowed => (set(5660, 551, 552, 0), set(5660, 551, 552, 0)),
        ArmorPreview::Formal => (set(239, 240, 241, 0), set(3478, 3479, 0, 0)),
        ArmorPreview::Swimming => (set(237, 3785, 5649, 0), set(237, 5646, 5647, 208)),
    }
}

/// XNA's `Color.Lerp(a, b, amount)`: the amount clamped to 0..1, each channel `(int)MathHelper.Lerp(a, b, amount)`.
pub fn color_lerp(a: Rgba, b: Rgba, amount: f32) -> Rgba {
    let t = amount.clamp(0.0, 1.0);
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as i32 as u8;
    }
    out
}

/// The separators' colour: `Color.Lerp(Color.White, new Color(63, 65, 151, 255), 0.85f) * 0.9f`.
pub fn separator_color() -> Rgba {
    color_mul(color_lerp([255; 4], [63, 65, 151, 255], 0.85), 0.9)
}

/// `Utils.Frame(tex, horizontalFrames, verticalFrames, frameX, frameY)`.
pub fn tex_frame(size: [u32; 2], h: i32, v: i32, x: i32, y: i32) -> [i32; 4] {
    let w = size[0] as i32 / h;
    let hh = size[1] as i32 / v;
    [w * x, hh * y, w, hh]
}

/// The elements of `MakeClothStylesMenu`.
#[derive(Clone, Debug)]
pub struct ClothNodes {
    pub container: NodeId,
    /// The ten cloth style buttons, in `_validClothStyles` order.
    pub buttons: Vec<NodeId>,
    /// `_previewArmorButton` (none, hallowed, silver, formal, swimming).
    pub armor_buttons: [NodeId; 5],
    pub copy_template: NodeId,
    pub paste_template: NodeId,
    pub randomize_player: NodeId,
    pub voice_previous: NodeId,
    pub voice_next: NodeId,
    pub voice_play: NodeId,
    pub voice_icon: NodeId,
    pub voice_number: NodeId,
    pub pitch_slider: NodeId,
}

/// The armour preview of each `_previewArmorButton`.
pub const ARMOR_BUTTONS: [ArmorPreview; 5] = [ArmorPreview::None, ArmorPreview::Hallowed, ArmorPreview::Silver, ArmorPreview::Formal, ArmorPreview::Swimming];

fn small_button(tree: &mut ElementTree, assets: &Assets, texture: &str, h_align: f32, parent: NodeId) -> NodeId {
    let b = widgets::new_colored_image_button(tree, assets, texture, true);
    {
        let e = tree.get_mut(b);
        e.v_align = 0.5;
        e.h_align = h_align;
    }
    listen(tree, b, MouseKind::LeftDown);
    tree.append(parent, b);
    b
}

/// `GetVoicePitchColorAt(x)` (C# 708-714).
pub fn voice_pitch_color_at(x: f32) -> Rgba {
    let from = (x * 4.0 + 0.5) % 1.0;
    let num = remap(from, 0.0, 0.5, 0.0, 1.0) * remap(from, 0.5, 1.0, 1.0, 0.0);
    let amount = num * num * num * num * num;
    color_lerp([90, 90, 120, 255], [255; 4], amount)
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)` (clamped): `MathHelper.Lerp(toMin, toMax, GetLerpValue(...))`.
pub fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = sliders::get_lerp_value(from_min, from_max, value, true);
    to_min + (to_max - to_min) * t
}

/// `MakeClothStylesMenu` (C# 305-529). The container is not attached (the clothing category attaches it).
pub(crate) fn make_cloth_styles_menu(tree: &mut ElementTree, assets: &Assets, player: &PendingCharacter, middle: NodeId) -> ClothNodes {
    let container = element(tree, SD::new(0.0, 1.0), SD::new(0.0, 1.0));
    tree.get_mut(container).h_align = 0.5;
    tree.get_mut(container).v_align = 0.5;
    tree.append(middle, container);
    tree.set_padding(container, 0.0);
    let mut buttons = Vec::new();
    for (i, &style) in VALID_CLOTH_STYLES.iter().enumerate() {
        let num2 = if i < VALID_CLOTH_STYLES.len() / 2 { 19 - 8 } else { 19 + 10 };
        let b = crate::creation_buttons::new_cloth_style_button(tree, assets, style, &format!("cloth:{style}"), crate::character_creation::new_body());
        tree.get_mut(b).left = SD::new(i as f32 * 46.0 + num2 as f32, 0.0);
        tree.get_mut(b).top = SD::new(0.0, 0.0);
        listen(tree, b, MouseKind::LeftDown);
        tree.append(container, b);
        buttons.push(b);
    }
    let num3 = 15.0f32;
    let num4 = 60.0f32;
    // The armour previews: 170 by 50, at the bottom, half the width plus 26.
    let armor = element(tree, SD::new(170.0, 0.0), SD::new(50.0, 0.0));
    {
        let e = tree.get_mut(armor);
        e.h_align = 0.0;
        e.left = SD::new(num4 - 34.0, 0.5);
        e.v_align = 1.0;
        e.top = SD::new(-num3 - 7.0, 0.0);
    }
    tree.append(container, armor);
    let none = small_button(tree, assets, "Images/Item_271", 0.0, armor);
    if let Widget::ColoredImageButton(c) = &mut tree.get_mut(none).widget {
        c.color = player.hair_color;
    }
    let hallowed = small_button(tree, assets, "Images/Item_5660", 0.5, armor);
    let silver = small_button(tree, assets, "Images/Item_91", 0.25, armor);
    let formal = small_button(tree, assets, "Images/Item_239", 0.75, armor);
    let swimming = small_button(tree, assets, "Images/Item_237", 1.0, armor);
    // The template buttons: 100 by 50, at the bottom, half the width plus 60.
    let template = element(tree, SD::new(100.0, 0.0), SD::new(50.0, 0.0));
    {
        let e = tree.get_mut(template);
        e.h_align = 0.0;
        e.left = SD::new(num4, 0.5);
        e.v_align = 1.0;
        e.top = SD::new(-num3 + 38.0 - 9.0, 0.0);
    }
    tree.append(container, template);
    let copy_template = small_button(tree, assets, "Images/UI/CharCreation/Copy", 0.0, template);
    let paste_template = small_button(tree, assets, "Images/UI/CharCreation/Paste", 0.5, template);
    let randomize_player = small_button(tree, assets, "Images/UI/CharCreation/Randomize", 1.0, template);
    // The voice buttons: 90 by 50, right-aligned at minus half the width minus 60.
    let voice = element(tree, SD::new(90.0, 0.0), SD::new(50.0, 0.0));
    {
        let e = tree.get_mut(voice);
        e.h_align = 1.0;
        e.left = SD::new(-num4, -0.5);
        e.v_align = 1.0;
        e.top = SD::new(-num3, 0.0);
    }
    tree.append(container, voice);
    let sep = widgets::new_horizontal_separator(tree, assets, true);
    {
        let e = tree.get_mut(sep);
        e.width = SD::new(-38.0, 1.0);
        e.h_align = 0.5;
        e.v_align = 1.0;
        e.top = SD::new(-52.0 - num3, 0.0);
        e.left = SD::new(-3.0, 0.0);
    }
    if let Widget::HSeparator(s) = &mut tree.get_mut(sep).widget {
        s.color = separator_color();
    }
    tree.append(container, sep);
    let pack = assets.get("Images/UI/TexturePackButtons");
    let outline = assets.get("Images/UI/TexturePackButtonsOutline");
    let mut voice_arrow = |tree: &mut ElementTree, fx: i32, h_align: f32| {
        let b = widgets::new_image_button(tree, assets, "Images/UI/TexturePackButtons", Some(tex_frame(pack.size, 2, 2, fx, 1)));
        {
            let e = tree.get_mut(b);
            e.v_align = 0.5;
            e.h_align = h_align;
            e.left = SD::new(0.0, 0.0);
        }
        if let Widget::ImageButton(ib) = &mut tree.get_mut(b).widget {
            ib.border_color = OUR_FAVORITE_COLOR;
            ib.set_visibility(1.0, 1.0);
        }
        widgets::image_button_set_hover_image(tree, assets, b, "Images/UI/TexturePackButtonsOutline", Some(tex_frame(outline.size, 2, 2, fx, 1)));
        listen(tree, b, MouseKind::LeftDown);
        tree.append(voice, b);
        b
    };
    let voice_previous = voice_arrow(tree, 0, 0.0);
    let voice_next = voice_arrow(tree, 1, 1.0);
    // `new UIColoredImageButton(null)`: the category panel, no texture, 52 by 52.
    let voice_play = widgets::new_colored_image_button(tree, assets, "Images/UI/CharCreation/CategoryPanel", false);
    if let Widget::ColoredImageButton(c) = &mut tree.get_mut(voice_play).widget {
        c.texture = None;
    }
    {
        let e = tree.get_mut(voice_play);
        e.v_align = 0.5;
        e.h_align = 0.5;
        e.left = SD::new(0.0, 0.0);
        e.width = SD::new(52.0, 0.0);
        e.height = SD::new(52.0, 0.0);
    }
    let voice_icon = widgets::new_image(tree, assets, "Images/UI/CharCreation/Voice");
    {
        let e = tree.get_mut(voice_icon);
        e.v_align = 0.5;
        e.h_align = 0.5;
        e.ignores_mouse = true;
    }
    if let Widget::Image(img) = &mut tree.get_mut(voice_icon).widget {
        img.color = OUR_FAVORITE_COLOR;
    }
    tree.append(voice_play, voice_icon);
    let voice_number = crate::text::new_ui_text(tree, assets, "", 0.85, false);
    {
        let e = tree.get_mut(voice_number);
        e.v_align = 1.0;
        e.h_align = 1.0;
        e.top = SD::new(-6.0, 0.0);
        e.left = SD::new(-12.0, 0.0);
    }
    if let Widget::Text(t) = &mut tree.get_mut(voice_number).widget {
        t.text_origin_x = 0.5;
        t.text_origin_y = 1.0;
        t.shadow_color = color_mul([0, 0, 0, 255], 0.3);
    }
    tree.append(voice_play, voice_number);
    listen(tree, voice_play, MouseKind::LeftDown);
    tree.append(voice, voice_play);
    // The pitch slider: 187 wide, 10 above the bottom, 55 right; the colour bar is `GetVoicePitchColorAt`.
    let blip = BlipColor(std::rc::Rc::new(voice_pitch_color_at));
    let pitch_slider = sliders::new_colored_slider(tree, assets, 0.0, true, Some(blip), [0, 0, 0, 0]);
    {
        let e = tree.get_mut(pitch_slider);
        e.v_align = 1.0;
        e.h_align = 0.5;
        e.width = SD::new(187.0, 0.0);
        e.top = SD::new(-10.0, 0.0);
        e.left = SD::new(55.0, 0.0);
    }
    listen(tree, pitch_slider, MouseKind::LeftDown);
    tree.append(voice, pitch_slider);
    tree.remove(container);
    ClothNodes {
        container,
        buttons,
        armor_buttons: [none, hallowed, silver, formal, swimming],
        copy_template,
        paste_template,
        randomize_player,
        voice_previous,
        voice_next,
        voice_play,
        voice_icon,
        voice_number,
        pitch_slider,
    }
}

impl CharCreationScreen {
    /// `EquipArmor*` (C# 531-615): the tick and the assignments.
    pub(crate) fn equip_armor(&mut self, p: ArmorPreview) {
        self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
        let (m, f) = armor_sets(p);
        self.state.male_armor = m;
        self.state.female_armor = f;
    }

    /// The armour buttons' presses.
    pub(crate) fn handle_armor(&mut self, ev: &MouseEvent) -> bool {
        if ev.kind != MouseKind::LeftDown {
            return false;
        }
        let Some(i) = self.cloth.armor_buttons.iter().position(|&b| b == ev.listening) else { return false };
        self.equip_armor(ARMOR_BUTTONS[i]);
        true
    }

    /// `TryAutoAssigningHair` (C# 628-634): without a picked hair style, the cloth style's default hair.
    pub(crate) fn try_auto_assigning_hair(&mut self) {
        if self.state.last_selected_hairstyle.is_none() {
            if let Some(v) = default_hair_for_cloth_style(self.player.skin_variant) {
                self.player.hair = v;
            }
        }
    }

    /// `UpdatePreviewItems` (C# 636-645): the head, body and leg items of the gender's assignments.
    pub(crate) fn preview_armor(&self, male: bool) -> [i32; 3] {
        let a = if male { self.state.male_armor } else { self.state.female_armor };
        [a.head, a.body, a.leg]
    }

    /// `PreparePreview_Main` (C# 616-621): direction 1, the hair auto-assigned (kept on the player, as vanilla).
    pub(crate) fn prepare_preview_main(&mut self) {
        self.state.direction = 1;
        self.try_auto_assigning_hair();
    }

    /// The cloth buttons' selection (`_realSkinVariant == ClothStyleId`) before the draw.
    pub(crate) fn prepare_cloth_buttons(&mut self) {
        let skin = self.player.skin_variant;
        for &b in &self.cloth.buttons {
            if let Widget::ClothStyleButton(c) = &mut self.ui.tree.get_mut(b).widget {
                c.selected = c.cloth_style_id == skin;
            }
        }
    }

    /// The bodies of the cloth buttons (`UIClothStyleButton.Draw`): the player in the button's cloth style, as
    /// `PreparePreview_ClothStyle` (C# 622-627) leaves it: the direction of the style's gender, the hair auto-assigned for the
    /// style (then restored), the armour of the style's gender. Only while the menu is attached.
    pub(crate) fn cloth_bodies(&self) -> Vec<CreationBody> {
        let tree = &self.ui.tree;
        if tree.get(self.cloth.container).parent.is_none() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for &b in &self.cloth.buttons {
            let Widget::ClothStyleButton(c) = &tree.get(b).widget else { continue };
            let style = c.cloth_style_id;
            let male = VARIANT_MALE[style as usize];
            let mut hair = self.player.hair;
            if self.state.last_selected_hairstyle.is_none() {
                if let Some(v) = default_hair_for_cloth_style(style) {
                    hair = v;
                }
            }
            let d = tree.dimensions(c.preview);
            let Widget::CharacterPreview(p) = &tree.get(c.preview).widget else { continue };
            out.push(CreationBody {
                id: p.id.clone(),
                position: p.body_position(d),
                scale: p.character_scale,
                animated: p.animated,
                direction: if male { 1 } else { -1 },
                hair,
                skin_variant: style,
                armor: self.preview_armor(male),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use crate::character_creation::test_support::*;
    use crate::character_creation::*;
    use crate::creation_cloth::*;
    use crate::draw::DrawInput;

    #[test]
    fn the_cloth_menu_layout_follows_make_cloth_styles_menu() {
        let mut s = screen();
        s.ui.tree.append(s.middle, s.cloth.container);
        s.ui.tree.recalculate(s.root);
        let t = s.tree();
        let c = t.dimensions(s.cloth.container);
        let lefts: Vec<f32> = s.cloth.buttons.iter().map(|&b| t.dimensions(b).x - c.x).collect();
        assert_eq!(lefts, vec![11.0, 57.0, 103.0, 149.0, 195.0, 259.0, 305.0, 351.0, 397.0, 443.0]);
        // The armour group: 26 + half of 500, 22 above the bottom of the 157 high middle.
        let armor = t.get(s.cloth.armor_buttons[0]).parent.unwrap();
        let a = t.dimensions(armor);
        assert_eq!((a.x - c.x, a.y - c.y), (276.0, 157.0 - 50.0 - 22.0));
        let tpl = t.dimensions(t.get(s.cloth.copy_template).parent.unwrap());
        assert_eq!((tpl.x - c.x, tpl.y - c.y), (310.0, 157.0 - 50.0 + 14.0));
        // The voice group: right-aligned, minus 60 and minus half: x = 500 - 90 - 60 - 250 = 100.
        let v = t.dimensions(t.get(s.cloth.voice_play).parent.unwrap());
        assert_eq!((v.x - c.x, v.y - c.y), (100.0, 157.0 - 50.0 - 15.0));
        let vp = t.dimensions(s.cloth.voice_play);
        // 52 high is clamped to the 50 of the group (`MaxHeight` is `Fill`).
        assert_eq!((vp.width, vp.height), (52.0, 50.0));
        assert_eq!(separator_color(), [81, 83, 149, 229]);
    }

    #[test]
    fn the_armour_buttons_set_the_preview_and_the_bodies_carry_it() {
        let mut s = screen();
        let formal = s.cloth.armor_buttons[3];
        fire(&mut s, ev(crate::input::MouseKind::LeftDown, formal, formal), "", &mut rng());
        assert_eq!(s.state.male_armor, ArmorAssignments { head: 239, body: 240, leg: 241, accessory1: 0 });
        assert_eq!(s.state.female_armor.head, 3478);
        assert_eq!(s.preview_armor(true), [239, 240, 241]);
        assert_eq!(s.preview_armor(false), [3478, 3479, 0]);
        s.open(&frame());
        s.ui.tree.append(s.middle, s.cloth.container);
        s.ui.tree.recalculate(s.root);
        let mut batch = crate::character_list_item::test_support::open_batch();
        let out = s.draw(&DrawInput::default(), &mut batch).expect("draw");
        assert_eq!(out.bodies.len(), 11);
        assert_eq!(out.bodies[0].armor, [239, 240, 241], "the default player is male");
        let female = out.bodies.iter().find(|b| b.id == "cloth:4").unwrap();
        assert_eq!((female.direction, female.armor, female.hair), (-1, [3478, 3479, 0], 5));
        let none = s.cloth.armor_buttons[0];
        fire(&mut s, ev(crate::input::MouseKind::LeftDown, none, none), "", &mut rng());
        assert_eq!(s.preview_armor(true), [0, 0, 0]);
        let (_, sw) = armor_sets(ArmorPreview::Swimming);
        assert_eq!(sw.accessory1, 208);
    }

    #[test]
    fn the_hair_follows_the_cloth_style_until_one_is_picked() {
        let mut s = screen();
        s.player.skin_variant = 9;
        s.prepare_preview_main();
        assert_eq!(s.player.hair, 68);
        s.state.last_selected_hairstyle = Some(3);
        s.player.hair = 3;
        s.player.skin_variant = 6;
        s.prepare_preview_main();
        assert_eq!(s.player.hair, 3);
    }

    #[test]
    fn the_voice_pitch_colours_peak_at_the_quarter_marks() {
        assert_eq!(voice_pitch_color_at(0.0), [255, 255, 255, 255]);
        assert_eq!(voice_pitch_color_at(0.125), [90, 90, 120, 255]);
        assert_eq!(tex_frame([64, 64], 2, 2, 1, 1), [32, 32, 32, 32]);
    }
}
