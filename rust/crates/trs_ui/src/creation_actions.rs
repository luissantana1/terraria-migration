//! The character creation screen's buttons and actions (plan 70, 8g2g: `UICharacterCreation.cs` 1181-1545:
//! `MakeBackAndCreatebuttons`, `GoBack`, `FadedMouseOver`, `FadedMouseOut`, `Click_ColorPicker`, `Click_ClothStyles`,
//! `Click_HairStyles`, `Click_CharInfo`, `Click_CharClothStyle`, `TryChangingVoice`, `UpdateSelectedGender`, `Click_CopyHex`,
//! `Click_PasteHex`, `GetPlayerTemplateValues`, `Click_CopyPlayerTemplate`, `Click_PastePlayerTemplate`, `Click_VoicePlay`,
//! `Click_VoiceCycleBack`, `Click_VoiceCycleForward`), with the helpers they call: `UnselectAllCategories` and
//! `SelectColorPicker` (1799-1864), `GetHexColor` (1766-1783) and `Main.CycleVoiceStyle` (Main.cs 53480-53498).
//!
//! The clipboard is the caller's: the copies are [`CreationOut::CopyToClipboard`], the pastes read [`CreationCaller::clipboard`].
//! The pastes are writes the host must see ([`CreationOut::Appearance`]).
//!
//! The template text is Newtonsoft's indented JSON of the eleven values (`Formatting.Indented`, two spaces), then
//! `PlayerInput.PrettyPrintProfiles` (a no-op for this flat object). The line break is `"\n"` (`Environment.NewLine` of the
//! Linux host; the Windows build writes `"\r\n"`). The float is .NET's round-trip text with a decimal point added
//! (`JsonConvert.ToString(float)`); Rust's shortest text equals it for the slider's steps (tenths), not checked for exponents.
//!
//! The paste reads the JSON with a small reader here (no new dependency): objects, arrays, strings with escapes, numbers
//! (integers as `long`, the rest as `double`, as Newtonsoft's defaults), `true`, `false`, `null`; the text after the first value is
//! ignored (Newtonsoft does not check additional content by default). Newtonsoft's leniencies (comments, single quotes, unquoted
//! names) are not ported: such a text fails the parse here (vanilla may accept it). A failed cast (`(long)` of a non-integer,
//! `(double)` of an integer, `(string)` of a number, a null) aborts the rest of the paste as vanilla's `catch` does: the values set
//! before it stay set.

use crate::bestiary_info::FANCY_MOUSE_OVER;
use crate::character_creation::{category, listen, CharCreationScreen, CreationCaller, CreationOut, Rgba, WriteCause};
use crate::creation_cloth::VALID_CLOTH_STYLES;
use crate::creation_info::{hex_text, picker_color_mut, rgb_to_scaled_hsl, scaled_hsl_to_rgb};
use crate::creation_voice::VOICE_VARIANT_ORDER;
use crate::draw::{color_mul, Assets};
use crate::input::{MouseEvent, MouseKind};
use crate::style::StyleDimension as SD;
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Widget};

/// `_validVoiceStyles` (C# 74).
pub const VALID_VOICE_STYLES: [i32; 3] = [1, 2, 3];

/// The back and create buttons (`MakeBackAndCreatebuttons`).
#[derive(Clone, Copy, Debug)]
pub struct BackCreateNodes {
    pub back: NodeId,
    pub create: NodeId,
}

/// `MakeBackAndCreatebuttons` (C# 1181-1209): two large text panels (scale 0.7), half the width less 10, 50 high, 45 above the
/// bottom, with the faded hover.
pub(crate) fn make_back_and_create_buttons(tree: &mut ElementTree, assets: &Assets, back_text: &str, create_text: &str, outer: NodeId) -> BackCreateNodes {
    let mk = |tree: &mut ElementTree, text: &str, h_align: f32| {
        let b = crate::text::new_text_panel(tree, assets, text, 0.7, true);
        {
            let e = tree.get_mut(b);
            e.width = SD::new(-10.0, 0.5);
            e.height = SD::new(50.0, 0.0);
            e.v_align = 1.0;
            e.h_align = h_align;
            e.top = SD::new(-45.0, 0.0);
        }
        listen(tree, b, MouseKind::MouseOver);
        listen(tree, b, MouseKind::MouseOut);
        listen(tree, b, MouseKind::LeftDown);
        tree.append(outer, b);
        b
    };
    let back = mk(tree, back_text, 0.0);
    let create = mk(tree, create_text, 1.0);
    BackCreateNodes { back, create }
}

/// `Main.CycleVoiceStyle(plr, offset)`: the next voice in `PlayerVoiceID.VariantOrder` (an unknown voice counts as the first).
pub fn cycle_voice_style(voice: i32, offset: i32) -> i32 {
    let n = VOICE_VARIANT_ORDER.len() as i32;
    let i = VOICE_VARIANT_ORDER.iter().position(|&v| v == voice).unwrap_or(0) as i32;
    let mut num = (i + offset) % n;
    if num < 0 {
        num += n;
    }
    VOICE_VARIANT_ORDER[num as usize]
}

/// `GetHexColor(hexString, out hsl)` (C# 1766-1783): one leading `#` dropped; at most six UTF-16 units; `uint.TryParse` with
/// `NumberStyles.HexNumber` (leading and trailing white space allowed, hex digits only); the colour's scaled HSL.
pub fn get_hex_color(s: &str) -> Option<[f32; 3]> {
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.encode_utf16().count() > 6 {
        return None;
    }
    let is_white = |c: char| matches!(c, '\u{9}'..='\u{d}' | ' ');
    let t = s.trim_matches(is_white);
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()?;
    let (r, g, b) = ((v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF);
    Some(rgb_to_scaled_hsl([r as u8, g as u8, b as u8, 255]))
}

/// `JsonConvert.ToString(float)`: the round-trip text with a decimal point added when it has none.
fn json_float(v: f32) -> String {
    let s = format!("{v}");
    if s.contains('.') || s.contains('E') || s.contains('e') || s.contains("inf") || s.contains("NaN") {
        s
    } else {
        format!("{s}.0")
    }
}

// ---- the JSON reader (see the module note) ----

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// A boxed `long`.
    Int(i64),
    /// An integer beyond `long` (Newtonsoft's `BigInteger`: every cast here fails).
    Big,
    /// A boxed `double`.
    Float(f64),
    Str(String),
    Arr(Vec<Json>),
    /// The members in insertion order; a repeated name replaces the value in place (`dictionary[key] = value`).
    Obj(Vec<(String, Json)>),
}

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn value(&mut self) -> Option<Json> {
        self.ws();
        match self.peek()? {
            b'{' => {
                self.i += 1;
                let mut m: Vec<(String, Json)> = Vec::new();
                self.ws();
                if self.peek()? == b'}' {
                    self.i += 1;
                    return Some(Json::Obj(m));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    self.ws();
                    if self.peek()? != b':' {
                        return None;
                    }
                    self.i += 1;
                    let v = self.value()?;
                    match m.iter_mut().find(|(n, _)| *n == k) {
                        Some(e) => e.1 = v,
                        None => m.push((k, v)),
                    }
                    self.ws();
                    match self.peek()? {
                        b',' => self.i += 1,
                        b'}' => {
                            self.i += 1;
                            return Some(Json::Obj(m));
                        }
                        _ => return None,
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut a = Vec::new();
                self.ws();
                if self.peek()? == b']' {
                    self.i += 1;
                    return Some(Json::Arr(a));
                }
                loop {
                    a.push(self.value()?);
                    self.ws();
                    match self.peek()? {
                        b',' => self.i += 1,
                        b']' => {
                            self.i += 1;
                            return Some(Json::Arr(a));
                        }
                        _ => return None,
                    }
                }
            }
            b'"' => self.string().map(Json::Str),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'n' => self.word("null", Json::Null),
            _ => self.number(),
        }
    }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        if self.s[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            Some(v)
        } else {
            None
        }
    }
    fn number(&mut self) -> Option<Json> {
        let start = self.i;
        while self.i < self.s.len() && matches!(self.s[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
            self.i += 1;
        }
        let t = std::str::from_utf8(&self.s[start..self.i]).ok()?;
        if t.is_empty() {
            return None;
        }
        if t.contains(['.', 'e', 'E']) {
            return t.parse::<f64>().ok().map(Json::Float);
        }
        let digits = t.strip_prefix('-').unwrap_or(t);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(t.parse::<i64>().map(Json::Int).unwrap_or(Json::Big))
    }
    fn string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.i += 1;
        let mut units: Vec<u16> = Vec::new();
        loop {
            let c = self.peek()?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf16(&units).ok(),
                b'\\' => {
                    let e = self.peek()?;
                    self.i += 1;
                    let u = match e {
                        b'"' => '"' as u16,
                        b'\\' => '\\' as u16,
                        b'/' => '/' as u16,
                        b'b' => 8,
                        b'f' => 12,
                        b'n' => 10,
                        b'r' => 13,
                        b't' => 9,
                        b'u' => {
                            let h = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
                            self.i += 4;
                            u16::from_str_radix(h, 16).ok()?
                        }
                        _ => return None,
                    };
                    units.push(u);
                }
                _ => {
                    // One UTF-8 character.
                    let start = self.i - 1;
                    let len = match c {
                        0..=0x7F => 1,
                        0xC0..=0xDF => 2,
                        0xE0..=0xEF => 3,
                        _ => 4,
                    };
                    let ch = std::str::from_utf8(self.s.get(start..start + len)?).ok()?;
                    self.i = start + len;
                    units.extend(ch.encode_utf16());
                }
            }
        }
    }
}

/// `JsonConvert.DeserializeObject<Dictionary<string, object>>(text)`: the members of the first value, `None` when the text does
/// not parse or is not an object (`null` gives `Some(None)`-like: the caller returns, as vanilla's `dictionary == null`).
pub fn parse_json(text: &str) -> Option<Json> {
    let mut r = Reader { s: text.as_bytes(), i: 0 };
    r.value()
}

/// The cast failures of the paste (vanilla's `catch`).
struct CastError;

fn as_long(v: &Json) -> Result<i64, CastError> {
    match v {
        Json::Int(i) => Ok(*i),
        _ => Err(CastError),
    }
}

fn as_double(v: &Json) -> Result<f64, CastError> {
    match v {
        Json::Float(f) => Ok(*f),
        _ => Err(CastError),
    }
}

fn as_str(v: &Json) -> Result<&str, CastError> {
    match v {
        Json::Str(s) => Ok(s),
        _ => Err(CastError),
    }
}

impl CharCreationScreen {
    /// `GetPlayerTemplateValues` (C# 1356-1404).
    pub fn player_template_values(&self) -> String {
        let p = &self.player;
        let nl = "\n";
        let mut s = String::from("{");
        let fields: [(&str, String); 12] = [
            ("version", "1".into()),
            ("hairStyle", p.hair.to_string()),
            ("clothingStyle", p.skin_variant.to_string()),
            ("voiceStyle", p.voice_variant.to_string()),
            ("voicePitch", json_float(p.voice_pitch_offset)),
            ("hairColor", format!("\"{}\"", hex_text(p.hair_color))),
            ("eyeColor", format!("\"{}\"", hex_text(p.eye_color))),
            ("skinColor", format!("\"{}\"", hex_text(p.skin_color))),
            ("shirtColor", format!("\"{}\"", hex_text(p.shirt_color))),
            ("underShirtColor", format!("\"{}\"", hex_text(p.under_shirt_color))),
            ("pantsColor", format!("\"{}\"", hex_text(p.pants_color))),
            ("shoeColor", format!("\"{}\"", hex_text(p.shoe_color))),
        ];
        for (i, (k, v)) in fields.iter().enumerate() {
            s.push_str(nl);
            s.push_str(&format!("  \"{k}\": {v}"));
            if i + 1 < fields.len() {
                s.push(',');
            }
        }
        s.push_str(nl);
        s.push('}');
        s
    }

    /// `UnselectAllCategories` (C# 1799-1813): every category button unselected, the four menus detached.
    pub(crate) fn unselect_all_categories(&mut self) {
        let mut ids: Vec<NodeId> = self.categories.pickers.iter().flatten().copied().collect();
        ids.extend([self.categories.clothing, self.categories.hair_style, self.categories.char_info]);
        for id in ids {
            if let Widget::ColoredImageButton(c) = &mut self.ui.tree.get_mut(id).widget {
                c.selected = false;
            }
        }
        for c in [self.hsl.container, self.hair.container, self.cloth.container, self.info.container] {
            self.ui.tree.remove(c);
        }
    }

    fn set_selected(&mut self, id: NodeId, selected: bool) {
        if let Widget::ColoredImageButton(c) = &mut self.ui.tree.get_mut(id).widget {
            c.selected = selected;
        }
    }

    /// `Click_ClothStyles`, `Click_HairStyles`, `Click_CharInfo` (C# 1248-1273): the tick, the menu of the category attached.
    pub(crate) fn click_category(&mut self, which: usize) {
        self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
        self.unselect_all_categories();
        self.state.selected_picker = which;
        let (container, button) = match which {
            category::CLOTHING => (self.cloth.container, self.categories.clothing),
            category::HAIR_STYLE => (self.hair.container, self.categories.hair_style),
            _ => (self.info.container, self.categories.char_info),
        };
        self.ui.tree.append(self.middle, container);
        self.set_selected(button, true);
    }

    /// `SelectColorPicker(selection)` (C# 1815-1864): the three menu categories go to their clicks; a colour category attaches
    /// the HSL menu, selects its picker, and takes the colour's scaled HSL (`Vector3.One` for none) and hex text.
    pub(crate) fn select_color_picker(&mut self, selection: usize) {
        self.state.selected_picker = selection;
        if matches!(selection, category::CHAR_INFO | category::CLOTHING | category::HAIR_STYLE) {
            self.click_category(selection);
            return;
        }
        self.unselect_all_categories();
        self.ui.tree.append(self.middle, self.hsl.container);
        for i in 0..category::COUNT {
            if let Some(p) = self.categories.pickers[i] {
                self.set_selected(p, i == selection);
            }
        }
        let mut p = self.player.clone();
        let hsl = picker_color_mut(&mut p, selection).map(|c| rgb_to_scaled_hsl(*c)).unwrap_or([1.0; 3]);
        self.state.current_hsl = hsl;
        self.update_hex_text(scaled_hsl_to_rgb(hsl[0], hsl[1], hsl[2]));
    }

    /// `GoBack` (C# 1216-1228): the back sound, then the confirmation after a change (`menuMode = 40`) or the character select.
    pub(crate) fn go_back(&mut self) {
        self.ui.tree.sounds.push(11);
        self.out.push(if self.state.dirty { CreationOut::BackConfirm } else { CreationOut::Back });
    }

    /// `TryChangingVoice` (C# 1288-1298): no vanilla caller; kept for the table.
    pub fn try_changing_voice(&mut self) {
        if self.player.male() && self.player.voice_variant == 2 {
            self.player.voice_variant = 1;
        }
        if !self.player.male() && self.player.voice_variant == 1 {
            self.player.voice_variant = 2;
        }
    }

    /// `UpdateSelectedGender` (C# 1300-1324): after a gender change the male and female voices swap; the preview plays.
    pub(crate) fn update_selected_gender(&mut self) {
        let male = self.player.male();
        if self.state.old_male_for_voice == male {
            self.play_voice_preview();
            return;
        }
        match self.player.voice_variant {
            1 if self.state.old_male_for_voice => self.player.voice_variant = 2,
            2 if !self.state.old_male_for_voice => self.player.voice_variant = 1,
            _ => {}
        }
        self.state.old_male_for_voice = male;
        self.play_voice_preview();
    }

    /// `Click_CharClothStyle(evt, listeningElement)` (C# 1275-1286): with a male armour preview on, the preview is cleared
    /// instead; otherwise the cloth style (when a button sent it), the tick, the category image of the gender, the gender check.
    pub(crate) fn click_char_cloth_style(&mut self, cloth: Option<i32>) {
        let m = self.state.male_armor;
        if m.head != 0 || m.body != 0 || m.leg != 0 {
            self.equip_armor(crate::creation_cloth::ArmorPreview::None);
            return;
        }
        if let Some(c) = cloth {
            self.player.skin_variant = c;
        }
        self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
        let tex = self.assets.get(if self.player.male() { "Images/UI/CharCreation/ClothStyleMale" } else { "Images/UI/CharCreation/ClothStyleFemale" });
        if let Widget::ColoredImageButton(c) = &mut self.ui.tree.get_mut(self.categories.clothing).widget {
            c.texture = Some(tex);
        }
        self.update_selected_gender();
    }

    /// `Click_PasteHex` (C# 1332-1344).
    fn click_paste_hex(&mut self, clipboard: &str) {
        self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
        if let Some(hsl) = get_hex_color(clipboard) {
            let c = scaled_hsl_to_rgb(hsl[0], hsl[1], hsl[2]);
            self.apply_pending_color(c);
            self.state.current_hsl = hsl;
            self.update_hex_text(c);
            self.update_color_pickers();
            self.out.push(CreationOut::Appearance { cause: WriteCause::HexPasted, player: self.player.clone() });
        }
    }

    /// `Click_PastePlayerTemplate` (C# 1412-1511).
    pub(crate) fn click_paste_player_template(&mut self, clipboard: &str) {
        self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
        let before = self.player.clone();
        let _ = self.paste_template_inner(clipboard);
        if self.player != before {
            self.out.push(CreationOut::Appearance { cause: WriteCause::TemplatePasted, player: self.player.clone() });
        }
    }

    fn paste_template_inner(&mut self, value: &str) -> Result<(), CastError> {
        let Some(num) = value.find('{') else { return Ok(()) };
        let value = &value[num..];
        let Some(num2) = value.rfind('}') else { return Ok(()) };
        let value = &value[..num2 + 1];
        let members = match parse_json(value) {
            Some(Json::Obj(m)) => m,
            Some(Json::Null) => return Ok(()),
            _ => return Err(CastError),
        };
        let mut d: Vec<(String, Json)> = Vec::new();
        for (k, v) in members {
            let k = k.to_lowercase();
            match d.iter_mut().find(|(n, _)| *n == k) {
                Some(e) => e.1 = v,
                None => d.push((k, v)),
            }
        }
        let get = |k: &str| d.iter().find(|(n, _)| n == k).map(|(_, v)| v);
        if let Some(v) = get("version") {
            as_long(v)?;
        }
        if let Some(v) = get("hairstyle") {
            let n = as_long(v)? as i32;
            if self.hairstyles.contains(&n) {
                self.player.hair = n;
                self.state.last_selected_hairstyle = Some(n);
            }
        }
        if let Some(v) = get("clothingstyle") {
            let n = as_long(v)? as i32;
            if VALID_CLOTH_STYLES.contains(&n) {
                self.player.skin_variant = n;
            }
        }
        if let Some(v) = get("voicestyle") {
            let n = as_long(v)? as i32;
            if VALID_VOICE_STYLES.contains(&n) {
                self.player.voice_variant = n;
            }
        }
        if let Some(v) = get("voicepitch") {
            let f = as_double(v)? as f32;
            self.player.voice_pitch_offset = f;
            self.state.pitch_amount = f;
        }
        let colors: [(&str, fn(&mut crate::character_creation::PendingCharacter) -> &mut Rgba); 7] = [
            ("haircolor", |p| &mut p.hair_color),
            ("eyecolor", |p| &mut p.eye_color),
            ("skincolor", |p| &mut p.skin_color),
            ("shirtcolor", |p| &mut p.shirt_color),
            ("undershirtcolor", |p| &mut p.under_shirt_color),
            ("pantscolor", |p| &mut p.pants_color),
            ("shoecolor", |p| &mut p.shoe_color),
        ];
        for (k, f) in colors {
            if let Some(v) = get(k) {
                // `(string)value2` (a null is a null reference in `GetHexColor`).
                if let Some(hsl) = get_hex_color(as_str(v)?) {
                    *f(&mut self.player) = scaled_hsl_to_rgb(hsl[0], hsl[1], hsl[2]);
                }
            }
        }
        self.click_char_cloth_style(None);
        self.update_color_pickers();
        Ok(())
    }

    /// The handlers of 8g2g: the back button and the faded hover, the category and picker presses, the cloth styles, the hex
    /// and template copy and paste, the voice buttons.
    pub(crate) fn handle_actions(&mut self, ev: &MouseEvent, caller: &mut CreationCaller) -> bool {
        let (k, l) = (ev.kind, ev.listening);
        let bc = self.back_create;
        if l == bc.back || l == bc.create {
            match k {
                MouseKind::MouseOver => {
                    self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
                    crate::bestiary_screen::set_panel_colors(&mut self.ui.tree, ev.target, [73, 94, 171, 255], FANCY_MOUSE_OVER);
                }
                MouseKind::MouseOut => {
                    crate::bestiary_screen::set_panel_colors(&mut self.ui.tree, ev.target, color_mul([63, 82, 151, 255], 0.8), [0, 0, 0, 255]);
                }
                MouseKind::LeftDown if l == bc.back => self.go_back(),
                MouseKind::LeftDown => self.click_naming_and_creating(),
                _ => {}
            }
            return true;
        }
        if k != MouseKind::LeftDown {
            return false;
        }
        let cat = &self.categories;
        if cat.pickers.contains(&Some(l)) {
            // `Click_ColorPicker`: the target must be the picker itself.
            self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
            if let Some(i) = self.categories.pickers.iter().position(|&p| p == Some(ev.target)) {
                self.select_color_picker(i);
            }
            return true;
        }
        if l == cat.clothing {
            self.click_category(category::CLOTHING);
            return true;
        }
        if l == cat.hair_style {
            self.click_category(category::HAIR_STYLE);
            return true;
        }
        if l == cat.char_info {
            self.click_category(category::CHAR_INFO);
            return true;
        }
        if let Widget::ClothStyleButton(c) = &self.ui.tree.get(l).widget {
            let id = c.cloth_style_id;
            self.click_char_cloth_style(Some(id));
            return true;
        }
        if l == self.hsl.copy_hex {
            self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
            let t = match &self.ui.tree.get(self.hsl.hex_text).widget {
                Widget::Text(t) => t.text.clone(),
                _ => String::new(),
            };
            self.out.push(CreationOut::CopyToClipboard(t));
            return true;
        }
        if l == self.hsl.paste_hex {
            self.click_paste_hex(caller.clipboard);
            return true;
        }
        if l == self.cloth.copy_template {
            self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
            let t = self.player_template_values();
            self.out.push(CreationOut::CopyToClipboard(t));
            return true;
        }
        if l == self.cloth.paste_template {
            self.click_paste_player_template(caller.clipboard);
            return true;
        }
        if l == self.cloth.voice_play {
            self.play_voice_preview();
            return true;
        }
        if l == self.cloth.voice_previous || l == self.cloth.voice_next {
            let off = if l == self.cloth.voice_previous { -1 } else { 1 };
            self.player.voice_variant = cycle_voice_style(self.player.voice_variant, off);
            self.play_voice_preview();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use crate::character_creation::test_support::*;
    use crate::character_creation::*;
    use crate::creation_actions::*;
    use crate::input::MouseKind::*;

    #[test]
    fn the_categories_attach_their_menus() {
        let mut s = screen();
        assert!(s.is_attached(s.info.container));
        let c = s.categories.clothing;
        fire(&mut s, ev(LeftDown, c, c), "", &mut rng());
        assert!(s.is_attached(s.cloth.container) && !s.is_attached(s.info.container));
        assert_eq!(s.state.selected_picker, category::CLOTHING);
        let eye = s.categories.pickers[category::EYE].unwrap();
        fire(&mut s, ev(LeftDown, eye, eye), "", &mut rng());
        assert!(s.is_attached(s.hsl.container) && !s.is_attached(s.cloth.container));
        assert_eq!(s.state.current_hsl, crate::creation_info::rgb_to_scaled_hsl(s.player.eye_color));
        match &s.tree().get(s.hsl.hex_text).widget {
            Widget::Text(t) => {
                let h = crate::creation_info::rgb_to_scaled_hsl(s.player.eye_color);
                assert_eq!(t.text, crate::creation_info::hex_text(crate::creation_info::scaled_hsl_to_rgb(h[0], h[1], h[2])));
            }
            _ => panic!(),
        }
        let h = s.categories.hair_style;
        fire(&mut s, ev(LeftDown, h, h), "", &mut rng());
        assert!(s.is_attached(s.hair.container) && !s.is_attached(s.hsl.container));
        assert_eq!(s.ui.tree.sounds.iter().filter(|&&x| x == 12).count(), 3 + 1);
    }

    #[test]
    fn a_cloth_style_switch_swaps_the_voice_with_the_gender() {
        let mut s = screen();
        let female = s.cloth.buttons[9]; // style 4
        let out = fire(&mut s, ev(LeftDown, female, female), "", &mut rng());
        assert_eq!(s.player.skin_variant, 4);
        assert_eq!(s.player.voice_variant, 2);
        assert_eq!(out, vec![CreationOut::VoicePreview { voice_variant: 2, voice_pitch_offset: 0.0, male: false }]);
        // With an armour preview on, a cloth press only clears it.
        let silver = s.cloth.armor_buttons[2];
        fire(&mut s, ev(LeftDown, silver, silver), "", &mut rng());
        let male = s.cloth.buttons[0];
        fire(&mut s, ev(LeftDown, male, male), "", &mut rng());
        assert_eq!(s.player.skin_variant, 4);
        assert_eq!(s.state.male_armor, ArmorAssignments::default());
    }

    #[test]
    fn the_voice_buttons_cycle_and_preview() {
        assert_eq!(cycle_voice_style(1, -1), 3);
        assert_eq!(cycle_voice_style(3, 1), 1);
        assert_eq!(cycle_voice_style(0, 1), 2);
        let mut s = screen();
        let n = s.cloth.voice_next;
        let out = fire(&mut s, ev(LeftDown, n, n), "", &mut rng());
        assert_eq!(s.player.voice_variant, 2);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn the_hex_copy_and_paste() {
        let mut s = screen();
        s.select_color_picker(category::SHIRT);
        let c = s.hsl.copy_hex;
        let h = crate::creation_info::rgb_to_scaled_hsl(s.player.shirt_color);
        let shown = crate::creation_info::hex_text(crate::creation_info::scaled_hsl_to_rgb(h[0], h[1], h[2]));
        assert_eq!(fire(&mut s, ev(LeftDown, c, c), "", &mut rng()), vec![CreationOut::CopyToClipboard(shown)]);
        let p = s.hsl.paste_hex;
        // The length check is before the white-space trim: " 00ff00 " is eight units and fails; " 0ff00" parses.
        assert!(fire(&mut s, ev(LeftDown, p, p), " 00ff00 ", &mut rng()).is_empty());
        let out = fire(&mut s, ev(LeftDown, p, p), "00ff00", &mut rng());
        assert_eq!(s.player.shirt_color, crate::creation_info::scaled_hsl_to_rgb(1.0 / 3.0, 1.0, (0.5 - 0.15) / 0.85));
        assert!(matches!(&out[0], CreationOut::Appearance { cause: WriteCause::HexPasted, .. }));
        assert!(fire(&mut s, ev(LeftDown, p, p), "1234567", &mut rng()).is_empty(), "seven digits");
        assert!(get_hex_color("#").is_none() && get_hex_color("0x12").is_none());
        assert!(get_hex_color("#fff").is_some() && get_hex_color(" 0ff00").is_some());
    }

    #[test]
    fn the_template_text_round_trips_into_a_fresh_screen() {
        let mut a = screen();
        a.player.hair = 33;
        a.player.skin_variant = 5;
        a.player.voice_variant = 3;
        a.player.voice_pitch_offset = 0.3;
        a.player.hair_color = [12, 200, 99, 255];
        let text = a.player_template_values();
        assert!(text.starts_with("{\n  \"version\": 1,\n  \"hairStyle\": 33,\n  \"clothingStyle\": 5,\n  \"voiceStyle\": 3,\n  \"voicePitch\": 0.3,\n  \"hairColor\": \"#0CC863\","));
        assert!(text.ends_with("\"shoeColor\": \"#A0693C\"\n}"));
        let mut b = screen();
        let paste = b.cloth.paste_template;
        let out = fire(&mut b, ev(LeftDown, paste, paste), &format!("junk {text} junk"), &mut rng());
        assert_eq!((b.player.hair, b.player.skin_variant, b.player.voice_variant, b.player.voice_pitch_offset), (33, 5, 3, 0.3));
        assert_eq!(b.state.last_selected_hairstyle, Some(33));
        for (x, y) in [(a.player.hair_color, b.player.hair_color), (a.player.shoe_color, b.player.shoe_color)] {
            for i in 0..3 {
                assert!((x[i] as i32 - y[i] as i32).abs() <= 1);
            }
        }
        assert!(out.iter().any(|o| matches!(o, CreationOut::Appearance { cause: WriteCause::TemplatePasted, .. })));
        assert_eq!(b.player_template_values().lines().count(), 14);
        // The default player's text: the float gets its decimal point.
        assert!(screen().player_template_values().contains("\"voicePitch\": 0.0,"));
    }

    #[test]
    fn a_bad_cast_stops_the_paste_after_the_values_before_it() {
        let mut s = screen();
        // `voicePitch` as an integer: `(double)` of a boxed long throws; the hair and the style before it stay.
        s.click_paste_player_template("{\"HAIRSTYLE\": 7, \"clothingStyle\": 2, \"voicePitch\": 1, \"hairColor\": \"#000000\"}");
        assert_eq!((s.player.hair, s.player.skin_variant, s.player.voice_pitch_offset), (7, 2, 0.0));
        assert_eq!(s.player.hair_color, PendingCharacter::default().hair_color);
        // An unknown style and a style out of the list are ignored; a string version throws before anything.
        let mut t = screen();
        t.click_paste_player_template("{\"version\": \"1\", \"hairStyle\": 7}");
        assert_eq!(t.player.hair, 0);
        t.click_paste_player_template("{\"hairStyle\": 999, \"clothingStyle\": 10, \"voiceStyle\": 0}");
        assert_eq!((t.player.hair, t.player.skin_variant, t.player.voice_variant), (0, 0, 1));
        assert_eq!(parse_json("{\"a\": [1, 2.5, \"x\\u0041\", null, true]}"), Some(Json::Obj(vec![("a".into(), Json::Arr(vec![Json::Int(1), Json::Float(2.5), Json::Str("xA".into()), Json::Null, Json::Bool(true)]))])));
    }

    #[test]
    fn back_asks_for_confirmation_only_after_a_change() {
        let mut s = screen();
        let b = s.back_create.back;
        assert_eq!(fire(&mut s, ev(LeftDown, b, b), "", &mut rng()), vec![CreationOut::Back]);
        s.state.dirty = true;
        assert_eq!(fire(&mut s, ev(LeftDown, b, b), "", &mut rng()), vec![CreationOut::BackConfirm]);
        fire(&mut s, ev(MouseOver, b, b), "", &mut rng());
        match &s.tree().get(b).widget {
            Widget::TextPanel(t) => assert_eq!(t.panel.background_color, [73, 94, 171, 255]),
            _ => panic!(),
        }
        fire(&mut s, ev(MouseOut, b, b), "", &mut rng());
        match &s.tree().get(b).widget {
            Widget::TextPanel(t) => assert_eq!(t.panel.background_color, crate::draw::color_mul([63, 82, 151, 255], 0.8)),
            _ => panic!(),
        }
    }
}
