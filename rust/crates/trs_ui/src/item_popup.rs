//! The static `PopupText` item texts (plan 72, 10a.7 item 2): `server/Terraria/PopupText.cs`, the 20 slots of `PopupText.popupText`
//! that `Main` draws with `PopupText.DrawItemTextPopups` in `DoDraw` (not a layer). This is NOT the `UIPopupTextManager` of
//! [`crate::popup_text`] (that one is the UI's own advanced popups).
//!
//! The host's `NewText` returns early under `netMode == 2` (no fonts), so the host only records the arguments of each call
//! (`csharp/common/PortDiag/PopupFeed.cs`, down-frame kind 0x86). The client replays them here: [`ItemPopupManager::new_text_advanced`],
//! [`ItemPopupManager::new_text_npc`] and [`ItemPopupManager::new_text_item`] are the three vanilla overloads, with the measure of
//! `FontAssets.MouseText` as a caller input. [`ItemPopupManager::update_item_text`] is `UpdateItemText`, and
//! [`ItemPopupManager::draw`] is `DrawItemTextPopups`, which returns the `DrawString` (and glow sprite) calls in call order.
//!
//! Client-kept values (vanilla reads them from `Main`): `Main.bottomWorld` (`bottom_world`), `Main.DiscoR/G/B` (`disco`),
//! `Main.mouseTextColor` (`mouse_text_alpha`), `Main.masterColor` (`master_color`), `Main.GlobalTimeWrappedHourly`,
//! `Main.screenPosition` and `Main.screenHeight` (the draw frame), `Main.player[myPlayer].gravDir` (`grav_dir_negative`),
//! `Main.showItemText` (`show_item_text`), and the target scale (`Main.UIScale / RenderZoom`).
//!
//! Not ported here, named: the `EmitFancyFlashDust` dust (client-only visual, `Main.rand` draws, so it cannot touch the sim; it
//! is not drawn), the sonar flag (`AssignAsSonarText`: the host does not feed it), and the `texture2D` branch (dead in vanilla).

use trs_present::dust::Vec2;
use trs_present::npc_draw::hsl_to_rgb;

use crate::draw::color_mul;
use crate::popup_text::{hit_rect, intersects, lerp_u8};
use crate::slot::rgb_to_hsl;

/// `PopupText.maxItemText`.
pub const MAX_ITEM_TEXT: usize = 20;
/// `PopupText.activeTime`.
pub const ACTIVE_TIME: i32 = 60;
/// `Item` type ids of the coins (copper, silver, gold, platinum).
const COIN_TYPES: std::ops::RangeInclusive<i32> = 71..=74;
/// The vanilla coin cap (`AddToCoinValue`).
const COIN_CAP: i64 = 9_999_999_999;
/// `Main.bottomWorld` default for tests; the caller passes the live value.
pub const BOTTOM_WORLD_TEST: f64 = 1e9;

/// `PopupTextContext` (server enum, the integer is the wire value).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Context {
    #[default]
    RegularItemPickup = 0,
    ItemPickupToVoidContainer = 1,
    SonarAlert = 2,
    ItemReforge = 3,
    ItemCraft = 4,
    Advanced = 5,
    ItemReforgeBest = 6,
}

impl Context {
    /// The enum from its wire value; `None` for an unknown value.
    pub fn from_i32(v: i32) -> Option<Context> {
        Some(match v {
            0 => Context::RegularItemPickup,
            1 => Context::ItemPickupToVoidContainer,
            2 => Context::SonarAlert,
            3 => Context::ItemReforge,
            4 => Context::ItemCraft,
            5 => Context::Advanced,
            6 => Context::ItemReforgeBest,
            _ => return None,
        })
    }
}

/// `PopupEffectStyle`, in vanilla's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EffectStyle {
    #[default]
    None = 0,
    Metal = 1,
    Potion = 2,
    MagicWeapon = 3,
    RangedWeapon = 4,
    MeleeWeapon = 5,
    SummonWeapon = 6,
}

impl EffectStyle {
    /// The enum from its wire value; `None` for an unknown value.
    pub fn from_u8(v: u8) -> Option<EffectStyle> {
        Some(match v {
            0 => EffectStyle::None,
            1 => EffectStyle::Metal,
            2 => EffectStyle::Potion,
            3 => EffectStyle::MagicWeapon,
            4 => EffectStyle::RangedWeapon,
            5 => EffectStyle::MeleeWeapon,
            6 => EffectStyle::SummonWeapon,
            _ => return None,
        })
    }
}

/// One slot, `PopupText`. `Default` is `new PopupText()`: scale 1, `alphaDir` 1, the rest zero.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemPopup {
    pub position: Vec2,
    pub velocity: Vec2,
    pub alpha: f32,
    pub alpha_dir: i32,
    pub name: String,
    pub display_text: String,
    pub stack: i64,
    pub scale: f32,
    pub rotation: f32,
    pub color: [u8; 4],
    pub active: bool,
    pub life_time: i32,
    pub frames_since_spawn: i32,
    pub no_stack: bool,
    pub coin_text: bool,
    pub coin_value: i64,
    pub expert: bool,
    pub master: bool,
    pub npc_net_id: i32,
    pub free_advanced: bool,
    pub effect_style: EffectStyle,
    pub effect_intensity: i32,
    pub context: Context,
    pub char_offsets: Vec<[f32; 2]>,
    pub char_colors: Vec<[u8; 4]>,
}

impl Default for ItemPopup {
    fn default() -> Self {
        ItemPopup {
            position: Vec2::ZERO,
            velocity: Vec2::ZERO,
            alpha: 0.0,
            alpha_dir: 1,
            name: String::new(),
            display_text: String::new(),
            stack: 0,
            scale: 1.0,
            rotation: 0.0,
            color: [0, 0, 0, 0],
            active: false,
            life_time: 0,
            frames_since_spawn: 0,
            no_stack: false,
            coin_text: false,
            coin_value: 0,
            expert: false,
            master: false,
            npc_net_id: 0,
            free_advanced: false,
            effect_style: EffectStyle::None,
            effect_intensity: 0,
            context: Context::RegularItemPickup,
            char_offsets: Vec::new(),
            char_colors: Vec::new(),
        }
    }
}

/// The item fields of an item `NewText` call, as the host recorded them (see `PopupFeed.cs`). `name` is `Item.Name` (None when
/// vanilla would return early); `affix_name` is `AffixName()`; `color` is `Item.GetPopupRarityColor(effect.Rarity)` and the
/// effect fields are `CraftingEffects.GetEffectDetails`.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemArgs {
    pub item_type: i32,
    pub rare: i32,
    pub expert: bool,
    pub width: i32,
    pub height: i32,
    pub name: Option<String>,
    pub affix_name: String,
    pub color: [u8; 4],
    pub effect_style: EffectStyle,
    pub effect_intensity: i32,
}

/// The per-frame caller values of [`ItemPopupManager::update_item_text`] and [`ItemPopupManager::draw`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupFrame {
    /// `Main.bottomWorld`.
    pub bottom_world: f64,
    /// `Main.showItemText`.
    pub show_item_text: bool,
    /// `UIScale / RenderZoom.X` (`PopupText.TargetScale`).
    pub target_scale: f32,
    /// `Main.DiscoR`, `DiscoG`, `DiscoB`.
    pub disco: [u8; 3],
    /// `Main.mouseTextColor` (the alpha of the expert and master colours).
    pub mouse_text_alpha: u8,
    /// `Main.masterColor` (0 to 1).
    pub master_color: f32,
    /// `Main.GlobalTimeWrappedHourly`.
    pub global_time_hourly: f32,
    /// `Main.screenPosition` (world pixels, the draw origin).
    pub screen_position: [f32; 2],
    /// `Main.screenHeight`.
    pub screen_height: f32,
    /// `Main.player[Main.myPlayer].gravDir == -1`.
    pub grav_dir_negative: bool,
    /// The size of `TextureAssets.Extra[98]` (the glow's origin is half of it; the stretch divides by its width).
    pub glow_size: [f32; 2],
}

/// One `DrawString` call of `DrawItemTextPopups`, in call order. `char_offsets` and `char_colors` are the per-character arrays
/// (`null` in vanilla is an empty list here).
#[derive(Clone, Debug, PartialEq)]
pub struct ItemTextDraw {
    pub text: String,
    pub position: [f32; 2],
    pub color: [u8; 4],
    pub rotation: f32,
    pub origin: [f32; 2],
    pub scale: f32,
    pub char_offsets: Vec<[f32; 2]>,
    pub char_colors: Vec<[u8; 4]>,
}

/// One glow sprite of the metal and weapon effects (`TextureAssets.Extra[98]`): the position, colour, rotation, origin and
/// scale of `SpriteBatch.Draw`, in call order.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemSpriteDraw {
    pub position: [f32; 2],
    pub color: [u8; 4],
    pub rotation: f32,
    pub origin: [f32; 2],
    pub scale: [f32; 2],
}

/// The draw calls of one popup in one frame: the glow sprites (drawn before the text in vanilla) and the text passes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemPopupDraw {
    pub sprites: Vec<ItemSpriteDraw>,
    pub texts: Vec<ItemTextDraw>,
}

/// `Utils.GetLerpValue(from, to, t, clamped: true)` for `from < to`.
fn lerp_value(from: f32, to: f32, t: f32) -> f32 {
    if t < from {
        0.0
    } else if t > to {
        1.0
    } else {
        (t - from) / (to - from)
    }
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)` (clamped): `MathHelper.Lerp(toMin, toMax, GetLerpValue(...))`.
pub fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = lerp_value(from_min, from_max, value);
    to_min + (to_max - to_min) * t
}

/// `Utils.EaseOutCirc` (double).
pub fn ease_out_circ(x: f64) -> f64 {
    (1.0 - (x - 1.0).powi(2)).sqrt()
}

/// `Utils.EaseInCirc` (double).
pub fn ease_in_circ(x: f64) -> f64 {
    1.0 - (1.0 - x * x).sqrt()
}

/// `Color * float` (XNA): each channel times the factor, truncated (the shared `draw::color_mul`).
fn mul(c: [u8; 4], f: f32) -> [u8; 4] {
    color_mul(c, f)
}

/// `Color.Lerp(a, b, amount)` (clamped, truncated per channel: `lerp_u8`).
fn lerp(a: [u8; 4], b: [u8; 4], amount: f32) -> [u8; 4] {
    lerp_u8(a, b, amount)
}

/// The coin text of `PopupText.ValueToName` (no lower-casing): platinum, gold, silver and copper, each with its count, trailing
/// space removed. `words` are the four `Language.GetTextValue("Currency.*")` strings.
pub fn value_to_name(coin_value: i64, words: [&str; 4]) -> String {
    let mut rest = coin_value;
    let (mut plat, mut gold, mut silver, mut copper) = (0i64, 0i64, 0i64, 0i64);
    while rest > 0 {
        if rest >= 1_000_000 {
            rest -= 1_000_000;
            plat += 1;
        } else if rest >= 10_000 {
            rest -= 10_000;
            gold += 1;
        } else if rest >= 100 {
            rest -= 100;
            silver += 1;
        } else if rest >= 1 {
            rest -= 1;
            copper += 1;
        }
    }
    let mut text = String::new();
    for (count, word) in [(plat, words[0]), (gold, words[1]), (silver, words[2]), (copper, words[3])] {
        if count > 0 {
            text.push_str(&format!("{count} {word} "));
        }
    }
    if text.len() > 1 {
        text.pop();
    }
    text
}

/// The 20 slots of `PopupText.popupText` (client-kept), with `numActive` (the count `UpdateItemText` leaves).
#[derive(Clone, Debug, PartialEq)]
pub struct ItemPopupManager {
    pub slots: Vec<ItemPopup>,
    pub num_active: i32,
    /// The `EmitFancyFlashDust` requests of the tick (plan 72, 10a.7 follow-up item 3e): a popup with an effect at its frame 8.
    /// The caller takes them (`take_flash`) and emits the dust on the client's dust pool (`trs_client::popup_flash`).
    pub flash: Vec<FlashDust>,
}

/// One `EmitFancyFlashDust(somePopup)` request: the popup's position and its text hitbox (`GetTextHitbox`, in world pixels
/// at the popup's scale), its scale, the effect intensity, whether it is a potion (no dust count), and its colour.
#[derive(Clone, Debug, PartialEq)]
pub struct FlashDust {
    pub position: [f32; 2],
    pub text_hitbox: [f32; 2],
    pub scale: f32,
    pub effect_intensity: i32,
    pub potion: bool,
    pub color: [u8; 4],
}

impl Default for ItemPopupManager {
    fn default() -> Self {
        ItemPopupManager { slots: (0..MAX_ITEM_TEXT).map(|_| ItemPopup::default()).collect(), num_active: 0, flash: Vec::new() }
    }
}

/// `PopupText.ResetText`: the fade-in at scale 0, and the flags and effect cleared. The name, position, velocity, stack, life and
/// colour are left as they were (vanilla does not reset them).
fn reset_text(p: &mut ItemPopup) {
    p.no_stack = false;
    p.coin_text = false;
    p.coin_value = 0;
    p.npc_net_id = 0;
    p.expert = false;
    p.master = false;
    p.free_advanced = false;
    p.scale = 0.0;
    p.rotation = 0.0;
    p.alpha = 1.0;
    p.alpha_dir = -1;
    p.frames_since_spawn = 0;
    p.effect_style = EffectStyle::None;
    p.effect_intensity = 0;
}

/// `PrepareDisplayText`: the name with the stack in brackets when it is above 1, and the per-character arrays when there is an effect.
fn prepare_display_text(p: &mut ItemPopup) {
    p.display_text = p.name.clone();
    if p.stack > 1 {
        p.display_text = format!("{} ({})", p.display_text, p.stack);
    }
    if p.effect_style != EffectStyle::None {
        let len = p.display_text.encode_utf16().count();
        p.char_offsets.resize(len, [0.0, 0.0]);
        p.char_colors.resize(len, [0, 0, 0, 0]);
    }
}

/// `AddToCoinValue`: the sum, kept in 0 to the cap.
fn add_to_coin_value(p: &mut ItemPopup, added: i64) {
    let v = p.coin_value + added;
    p.coin_value = v.clamp(0, COIN_CAP);
}

/// The coin value an item stack adds (`newItem.type` 71 to 74).
fn coin_value_of(item_type: i32, stack: i64) -> i64 {
    match item_type {
        71 => stack,
        72 => 100 * stack,
        73 => 10_000 * stack,
        74 => 1_000_000 * stack,
        _ => 0,
    }
}

/// The colour and minimum life a coin total asks for (the ladder in both item paths of `NewText`).
fn coin_tier(coin_value: i64) -> Option<(i32, [u8; 4])> {
    if coin_value >= 1_000_000 {
        Some((300, [220, 220, 198, 255]))
    } else if coin_value >= 10_000 {
        Some((240, [224, 201, 92, 255]))
    } else if coin_value >= 100 {
        Some((180, [181, 192, 193, 255]))
    } else if coin_value >= 1 {
        Some((120, [246, 138, 96, 255]))
    } else {
        None
    }
}

impl ItemPopupManager {
    /// `FindNextItemTextSlot`: the first inactive slot; when all 20 are active, the highest popup above `bottom_world`.
    fn find_next_slot(&self, bottom_world: f64) -> Option<usize> {
        if let Some(i) = self.slots.iter().position(|p| !p.active) {
            return Some(i);
        }
        let mut num = None;
        let mut num2 = bottom_world;
        for (j, p) in self.slots.iter().enumerate() {
            if num2 > f64::from(p.position.y) {
                num = Some(j);
                num2 = f64::from(p.position.y);
            }
        }
        num
    }

    /// `ClearAll`: fresh slots and a count of 0.
    pub fn clear_all(&mut self) {
        *self = ItemPopupManager::default();
    }

    /// `NewText(AdvancedPopupRequest, position)`: a centred popup with the request's text, velocity, colour and duration.
    /// Returns the slot, or `None` (vanilla's -1).
    pub fn new_text_advanced(&mut self, text: &str, velocity: [f32; 2], color: [u8; 4], duration: i32, position: [f32; 2], f: &PopupFrame, measure: &dyn Fn(&str) -> [f32; 2]) -> Option<usize> {
        if !f.show_item_text {
            return None;
        }
        let num = self.find_next_slot(f.bottom_world)?;
        let vector = measure(text);
        let p = &mut self.slots[num];
        reset_text(p);
        p.active = true;
        p.position = Vec2::new(position[0] - vector[0] / 2.0, position[1] - vector[1] / 2.0);
        p.name = text.to_string();
        p.stack = 1;
        p.velocity = Vec2::new(velocity[0], velocity[1]);
        p.life_time = duration;
        p.context = Context::Advanced;
        p.free_advanced = true;
        p.color = color;
        prepare_display_text(p);
        Some(num)
    }

    /// `NewText(PopupTextContext, npcNetID, position, stay5TimesLonger)`: the NPC's name, rising at -7. `name` is
    /// `NPC.TypeName` (`Lang.GetNPCNameValue`, the host sent it). Returns the slot, or `None`.
    pub fn new_text_npc(&mut self, context: Context, npc_net_id: i32, name: &str, position: [f32; 2], stay5: bool, f: &PopupFrame, measure: &dyn Fn(&str) -> [f32; 2]) -> Option<usize> {
        if !f.show_item_text || npc_net_id == 0 {
            return None;
        }
        let num = self.find_next_slot(f.bottom_world)?;
        let vector = measure(name);
        let p = &mut self.slots[num];
        reset_text(p);
        p.active = true;
        p.position = Vec2::new(position[0] - vector[0] / 2.0, position[1] - vector[1] / 2.0);
        p.name = name.to_string();
        p.stack = 1;
        // Vanilla sets only the Y of the velocity; the X stays as the slot had it.
        p.velocity.y = -7.0;
        p.life_time = 60;
        p.context = context;
        if stay5 {
            p.life_time *= 5;
        }
        p.npc_net_id = npc_net_id;
        p.color = if context == Context::SonarAlert { lerp([255, 255, 255, 255], [220, 20, 60, 255], 0.5) } else { [255, 255, 255, 255] };
        prepare_display_text(p);
        Some(num)
    }

    /// `NewText(PopupTextContext, Item, position, stack, noStack, longText)`. Merges into a live popup of the same item (or of
    /// the coin family) unless `no_stack`, otherwise takes a new slot. Returns the slot, or `None`.
    pub fn new_text_item(&mut self, context: Context, item: &ItemArgs, position: [f32; 2], stack: i32, no_stack: bool, long_text: bool, f: &PopupFrame, measure: &dyn Fn(&str) -> [f32; 2]) -> Option<usize> {
        if !f.show_item_text {
            return None;
        }
        let name = item.name.as_deref()?;
        let _ = name;
        let flag = COIN_TYPES.contains(&item.item_type);
        let affix = item.affix_name.as_str();
        for i in 0..MAX_ITEM_TEXT {
            let p = &self.slots[i];
            let not_actually_an_item = if p.npc_net_id == 0 { p.free_advanced } else { true };
            if !p.active || not_actually_an_item || (p.name != affix && (!flag || !p.coin_text)) || p.no_stack || no_stack {
                continue;
            }
            // The merge: the stacked total is measured for the length (the vanilla line before it measures the plain name too; no effect).
            let mut text = format!("{} ({})", item.name.as_deref().unwrap_or(""), p.stack + i64::from(stack));
            let mut vector = measure(&text);
            let p = &mut self.slots[i];
            if p.life_time < 0 {
                p.scale = 1.0;
            }
            if p.life_time < 60 {
                p.life_time = 60;
            }
            if flag && p.coin_text {
                add_to_coin_value(p, coin_value_of(item.item_type, i64::from(stack)));
                text = value_to_name(p.coin_value, COIN_WORDS);
                vector = measure(&text);
                p.name = text.clone();
                if let Some((min_life, colour)) = coin_tier(p.coin_value) {
                    if p.life_time < min_life {
                        p.life_time = min_life;
                    }
                    p.color = colour;
                }
            }
            p.stack += i64::from(stack);
            p.scale = 0.0;
            p.rotation = 0.0;
            p.position.x = position[0] + item.width as f32 * 0.5 - vector[0] * 0.5;
            p.position.y = position[1] + item.height as f32 * 0.25 - vector[1] * 0.5;
            p.velocity.y = -7.0;
            p.context = context;
            p.npc_net_id = 0;
            p.effect_style = EffectStyle::None;
            if p.coin_text {
                p.stack = 1;
            }
            prepare_effects(context, item, p);
            if p.effect_style != EffectStyle::None {
                p.frames_since_spawn = 0;
            }
            prepare_display_text(p);
            return Some(i);
        }
        let num = self.find_next_slot(f.bottom_world)?;
        let text3 = if stack > 1 { format!("{affix} ({stack})") } else { affix.to_string() };
        let vector2 = measure(&text3);
        let p = &mut self.slots[num];
        reset_text(p);
        p.active = true;
        p.position.x = position[0] - vector2[0] * 0.5;
        p.position.y = position[1] - vector2[1] * 0.5;
        p.name = affix.to_string();
        p.stack = i64::from(stack);
        p.velocity.y = -7.0;
        p.life_time = 60;
        p.context = context;
        if long_text {
            p.life_time *= 5;
        }
        p.coin_value = 0;
        p.coin_text = flag;
        if p.coin_text {
            add_to_coin_value(p, coin_value_of(item.item_type, p.stack));
            p.name = value_to_name(p.coin_value, COIN_WORDS);
            p.stack = 1;
            if let Some((min_life, colour)) = coin_tier(p.coin_value) {
                if p.life_time < min_life {
                    p.life_time = min_life;
                }
                p.color = colour;
            }
        }
        prepare_effects(context, item, p);
        prepare_display_text(p);
        let _ = name;
        Some(num)
    }

    /// `UpdateItemText`: every active popup updates (slot order), then the count of active popups is stored.
    pub fn update_item_text(&mut self, f: &PopupFrame, measure: &dyn Fn(&str) -> [f32; 2]) {
        let mut num = 0;
        for i in 0..MAX_ITEM_TEXT {
            if self.slots[i].active {
                num += 1;
                self.update(i, f, measure);
            }
        }
        self.num_active = num;
    }

    /// `PopupText.Update(whoAmI)`: the fade (alpha between 0.7 and 1), the colour of the expert and master popups, the overlap
    /// push (the lower popup pushes the higher one, both lives grow), the gravity and drag of the velocity, the life and the
    /// scale out. The fire dust of the effect at frame 8 is queued (`take_flash`).
    fn update(&mut self, who: usize, f: &PopupFrame, measure: &dyn Fn(&str) -> [f32; 2]) {
        if !self.slots[who].active {
            return;
        }
        let target = f.target_scale;
        {
            let p = &mut self.slots[who];
            p.frames_since_spawn += 1;
            p.alpha += p.alpha_dir as f32 * 0.01;
            if f64::from(p.alpha) <= 0.7 {
                p.alpha = 0.7;
                p.alpha_dir = 1;
            }
            if p.alpha >= 1.0 {
                p.alpha = 1.0;
                p.alpha_dir = -1;
            }
            if p.expert {
                p.color = [f.disco[0], f.disco[1], f.disco[2], f.mouse_text_alpha];
            } else if p.master {
                p.color = [255, (f.master_color * 200.0) as u8, 0, f.mouse_text_alpha];
            }
        }
        // `if (AnyEffect && framesSinceSpawn == 8) EmitFancyFlashDust(this)`: before the overlap loop and the motion, as vanilla.
        {
            let th = self.text_hitbox(who, measure);
            let p = &self.slots[who];
            if p.effect_style != EffectStyle::None && p.frames_since_spawn == 8 {
                self.flash.push(FlashDust {
                    position: [p.position.x, p.position.y],
                    text_hitbox: [th.x, th.y],
                    scale: p.scale,
                    effect_intensity: p.effect_intensity,
                    potion: p.effect_style == EffectStyle::Potion,
                    color: p.color,
                });
            }
        }
        let mut flag = false;
        let th = self.text_hitbox(who, measure);
        let rect = hit_rect(self.slots[who].position, th);
        let num = self.num_active.min(3);
        for i in 0..MAX_ITEM_TEXT {
            if !self.slots[i].active || i == who {
                continue;
            }
            let other_hit = self.text_hitbox(i, measure);
            let other_pos = self.slots[i].position;
            let other_rect = hit_rect(other_pos, other_hit);
            let me_pos = self.slots[who].position;
            if intersects(rect, other_rect) && (me_pos.y < other_pos.y || (me_pos.y == other_pos.y && who < i)) {
                flag = true;
                let life = ACTIVE_TIME + 15 * num;
                self.slots[i].life_time = life;
                self.slots[who].life_time = life;
            }
        }
        let p = &mut self.slots[who];
        if !flag {
            p.velocity.y *= 0.86;
            if p.scale == target {
                p.velocity.y *= 0.4;
            }
        } else if p.velocity.y > -6.0 {
            p.velocity.y -= 0.2;
        } else {
            p.velocity.y *= 0.86;
        }
        p.velocity.x *= 0.93;
        p.position = Vec2::new(p.position.x + p.velocity.x, p.position.y + p.velocity.y);
        p.life_time -= 1;
        if p.life_time <= 0 {
            p.scale -= 0.03 * target;
            if f64::from(p.scale) < 0.1 * f64::from(target) {
                p.active = false;
            }
            p.life_time = 0;
        } else {
            if p.scale < target {
                p.scale += 0.1 * target;
            }
            if p.scale > target {
                p.scale = target;
            }
        }
    }

    /// `GetTextHitbox`: the measured text times the scale, the height at 0.8 of it.
    fn text_hitbox(&self, i: usize, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec2 {
        let p = &self.slots[i];
        let m = measure(&p.display_text);
        Vec2::new(m[0] * p.scale, m[1] * p.scale * 0.8)
    }

    /// The flash requests of the ticks since the last take, in the order they were made.
    pub fn take_flash(&mut self) -> Vec<FlashDust> {
        std::mem::take(&mut self.flash)
    }

    /// `DrawItemTextPopups(scaleTarget)` for the active slots, in slot order: the glow sprites of the metal and weapon effects,
    /// then the five text passes (four shadow offsets in black, then the coloured text). Returns the calls; the caller draws them.
    pub fn draw(&mut self, f: &PopupFrame, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<ItemPopupDraw> {
        let mut out = Vec::new();
        for i in 0..MAX_ITEM_TEXT {
            if !self.slots[i].active {
                continue;
            }
            out.push(self.draw_one(i, f, measure));
        }
        out
    }

    fn draw_one(&mut self, i: usize, f: &PopupFrame, measure: &dyn Fn(&str) -> [f32; 2]) -> ItemPopupDraw {
        let mut draw = ItemPopupDraw::default();
        let p = &mut self.slots[i];
        let text = p.display_text.clone();
        let vector = measure(&text);
        let vector2 = [vector[0] * 0.5, vector[1] * 0.5];
        let mut num = f.target_scale;
        let num2 = p.scale / num;
        let num3 = (255.0 - 255.0 * num2) as i32;
        let num5_base = f32::from(p.color[3]);
        let num22 = num3 as f32 / 255.0;
        let mut num5 = num5_base * num2 * p.alpha;
        let mut color = [0u8, 0, 0, 255];
        let mut num6 = 1.0f32;
        match p.context {
            Context::ItemPickupToVoidContainer => {
                color = mul([127, 20, 255, 255], 0.4);
                num6 = 0.8;
            }
            Context::SonarAlert => {
                color = mul([0, 0, 255, 255], 0.4);
                if p.npc_net_id != 0 {
                    color = mul([255, 0, 0, 255], 0.4);
                }
                num6 = 1.0;
            }
            Context::ItemReforgeBest => {
                color = mul(hsl_to_rgb(f.global_time_hourly * 0.6 % 1.0, 1.0, 0.6), 0.6);
                num *= 0.5;
                num6 = 0.8;
            }
            _ => {}
        }
        let num7 = 40.0f32;
        let num8 = remap(p.frames_since_spawn as f32, 0.0, num7, 0.0, 1.0);
        let num9 = ease_out_circ(f64::from(num8)) as f32;
        let metal_block = matches!(p.effect_style, EffectStyle::Metal | EffectStyle::MagicWeapon | EffectStyle::RangedWeapon | EffectStyle::MeleeWeapon | EffectStyle::SummonWeapon);
        if metal_block {
            // The glow of the item's effect (`TextureAssets.Extra[98]`): only the metal style's sprites and per-character colours
            // are formed here; the other weapon styles' glow is the same sprite set and is recorded too.
            let vector3 = [0.0f32, -4.0];
            let vector4 = [p.position.x - f.screen_position[0] + vector2[0], p.position.y - f.screen_position[1] + vector2[1]];
            let num10 = p.scale;
            num6 = (0.6 + (1.0 - 0.6) * f64::from(num8)) as f32;
            let hsl = rgb_to_hsl(p.color);
            let value = hsl_to_rgb(hsl[0], hsl[1], 1.0 - num8);
            let value = [value[0], value[1], value[2], 0];
            let amount = ease_in_circ(f64::from((num8 * 1.25).clamp(0.0, 1.0))) as f32;
            color = lerp(value, [0, 0, 0, 255], amount);
            let num11 = remap(num8, 0.0, 0.1, 0.0, 1.0) * remap(num8, 0.1, 1.0, 1.0, 0.0);
            let num12 = remap(num8, 0.0, 0.2, 0.0, 1.0) * remap(num8, 0.2, 0.8, 1.0, 0.0);
            // The texture size of Extra[98] is not in the port's asset table here: the glow's `origin` and the stretch are
            // recorded with the width as `vector.X / texture width`, so the caller fills the width (see `GLOW_WIDTH`).
            let origin = [f.glow_size[0] / 2.0, f.glow_size[1] / 2.0];
            let vector6 = [1.0 * num10, (vector[0] / f.glow_size[0]) * num10];
            if num11 > 0.0 {
                let vector7 = [remap(num9, 0.0, 1.0, -20.0, 20.0) + vector3[0], vector3[1]];
                let vector7 = [vector7[0] * num10, vector7[1] * num10];
                let mut x = -60.0f32;
                while x <= 40.0 {
                    draw.sprites.push(ItemSpriteDraw {
                        position: [vector4[0] + vector7[0] + x * num10, vector4[1] + vector7[1]],
                        color: mul(p.color, num11),
                        rotation: std::f32::consts::FRAC_PI_2,
                        origin,
                        scale: vector6,
                    });
                    x += 40.0;
                }
                let mut x = -20.0f32;
                while x <= 20.0 {
                    draw.sprites.push(ItemSpriteDraw {
                        position: [vector4[0] + vector7[0] + x * num10, vector4[1] + vector7[1]],
                        color: mul([255, 255, 255, 0], 0.5 * num12),
                        rotation: std::f32::consts::FRAC_PI_2,
                        origin,
                        scale: [vector6[0] * 0.5, vector6[1] * 0.5],
                    });
                    x += 20.0;
                }
            }
            let _ = num6;
            let len = text.encode_utf16().count().max(1);
            let num15 = 1.0 / len as f32;
            p.char_colors.resize(len, [0, 0, 0, 0]);
            for j in 0..len {
                let amount2 = remap(num9, num15 * j as f32, num15 * (j + 1) as f32, 0.0, 1.0);
                p.char_colors[j] = lerp([255, 255, 255, 255], p.color, amount2);
            }
        }
        if matches!(p.effect_style, EffectStyle::MagicWeapon | EffectStyle::Potion) {
            let len = text.encode_utf16().count().max(1);
            p.char_offsets.resize(len, [0.0, 0.0]);
            for k in 0..len {
                if p.effect_style == EffectStyle::MagicWeapon {
                    let v3x = -((std::f32::consts::TAU * ((k * 31) as f32 / 12.0)).sin()) * 144.0;
                    p.char_offsets[k] = lerp_vec([v3x, 0.0], [0.0, 0.0], num9);
                } else {
                    let v5y = (std::f32::consts::TAU * (k as f32 / 12.0)).sin() * 20.0;
                    p.char_offsets[k] = lerp_vec([0.0, v5y], [0.0, 0.0], num9);
                }
            }
        }
        if p.effect_style == EffectStyle::RangedWeapon {
            let len = text.encode_utf16().count().max(1);
            let num17 = 1.0 / len as f32;
            let num18 = (num9 * 3.0).clamp(0.0, 1.0);
            let num19 = (num9 * 1.5).clamp(0.0, 1.0);
            p.char_offsets.resize(len, [0.0, 0.0]);
            p.char_colors.resize(len, [0, 0, 0, 0]);
            for l in 0..len {
                let num20 = remap(num9, num17 * l as f32, num17 * (l + 1) as f32, 0.0, 1.0);
                p.char_colors[l] = lerp([0, 0, 0, 1], p.color, num20);
                let v4 = [60.0 * num20 - 120.0 * num18, ((std::f32::consts::TAU * ((l * 31) as f32 / 12.0)).sin() * 0.5 + 0.5) * -204.0 * (1.0 - num19)];
                p.char_offsets[l] = lerp_vec(v4, [0.0, 0.0], num9);
            }
            color = [0, 0, 0, 0];
        }
        let offsets_on = matches!(p.effect_style, EffectStyle::MagicWeapon | EffectStyle::Potion | EffectStyle::RangedWeapon);
        let colors_on = metal_block;
        for n in 0..5 {
            let mut color2 = color;
            let mut num23 = 0.0f32;
            let mut num24 = 0.0f32;
            match n {
                0 => num23 -= num * 2.0,
                1 => num23 += num * 2.0,
                2 => num24 -= num * 2.0,
                3 => num24 += num * 2.0,
                _ => color2 = mul(p.color, num2 * p.alpha * num6),
            }
            if n < 4 {
                num5 = f32::from(p.color[3]) * num2 * p.alpha;
                color2 = [0, 0, 0, num5 as i32 as u8];
            }
            let shadowed = color != [0, 0, 0, 255] && n < 4;
            if shadowed {
                num23 *= 1.3 + 1.3 * num22;
                num24 *= 1.3 + 1.3 * num22;
            }
            let mut num25 = p.position.y - f.screen_position[1] + num24;
            if f.grav_dir_negative {
                num25 = f.screen_height - num25;
            }
            let pos = [p.position.x - f.screen_position[0] + num23 + vector2[0], num25 + vector2[1]];
            let base_offsets = if offsets_on { p.char_offsets.clone() } else { Vec::new() };
            let chars_colors = if n == 4 && colors_on { p.char_colors.clone() } else { Vec::new() };
            if shadowed {
                let mut color3 = color;
                color3[3] = (60.0 + (127.0 - 60.0) * (num5 / 255.0).clamp(0.0, 1.0)) as u8;
                draw.texts.push(ItemTextDraw { text: text.clone(), position: pos, color: lerp(color2, color3, 0.5), rotation: p.rotation, origin: vector2, scale: p.scale, char_offsets: base_offsets.clone(), char_colors: Vec::new() });
                draw.texts.push(ItemTextDraw { text: text.clone(), position: pos, color: color3, rotation: p.rotation, origin: vector2, scale: p.scale, char_offsets: base_offsets, char_colors: Vec::new() });
            } else {
                draw.texts.push(ItemTextDraw { text: text.clone(), position: pos, color: color2, rotation: p.rotation, origin: vector2, scale: p.scale, char_offsets: base_offsets, char_colors: chars_colors });
            }
        }
        draw
    }
}

/// `new Vector2(...)` lerp to zero by `amount` (`Vector2.Lerp`).
fn lerp_vec(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// The currency words the coin text uses (the client's `Language.GetTextValue` strings; the caller passes them).
pub const COIN_WORDS: [&str; 4] = ["Platinum", "Gold", "Silver", "Copper"];

/// `prepare_effects` (`PrepareEffects`): the master flag for rarity -13, the expert flag, the rarity colour unless a coin, and the
/// effect of a craft.
fn prepare_effects(context: Context, item: &ItemArgs, p: &mut ItemPopup) {
    if item.rare == -13 {
        p.master = true;
    }
    p.expert = item.expert;
    if !p.coin_text {
        p.color = item.color;
    }
    if context == Context::ItemCraft {
        p.effect_intensity = item.effect_intensity;
        p.effect_style = item.effect_style;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six pixels a character, ten high: the hand-computed measure of these tests.
    fn measure(s: &str) -> [f32; 2] {
        [s.chars().count() as f32 * 6.0, 10.0]
    }

    fn frame() -> PopupFrame {
        PopupFrame {
            bottom_world: BOTTOM_WORLD_TEST,
            show_item_text: true,
            target_scale: 1.0,
            disco: [0, 0, 0],
            mouse_text_alpha: 255,
            master_color: 0.0,
            global_time_hourly: 0.0,
            screen_position: [0.0, 0.0],
            screen_height: 1080.0,
            grav_dir_negative: false,
            glow_size: [10.0, 4.0],
        }
    }

    fn item(item_type: i32, name: &str, width: i32, height: i32) -> ItemArgs {
        ItemArgs {
            item_type,
            rare: 0,
            expert: false,
            width,
            height,
            name: Some(name.to_string()),
            affix_name: name.to_string(),
            color: [255, 255, 255, 255],
            effect_style: EffectStyle::None,
            effect_intensity: 0,
        }
    }

    const WORDS: [&str; 4] = ["Platinum", "Gold", "Silver", "Copper"];

    #[test]
    fn coin_names_follow_value_to_name_without_lower_casing() {
        assert_eq!(value_to_name(1_234_567, WORDS), "1 Platinum 23 Gold 45 Silver 67 Copper");
        assert_eq!(value_to_name(110, WORDS), "1 Silver 10 Copper");
        assert_eq!(value_to_name(0, WORDS), "");
    }

    #[test]
    fn the_context_and_effect_values_come_from_the_wire_numbers() {
        assert_eq!(Context::from_i32(5), Some(Context::Advanced));
        assert_eq!(Context::from_i32(6), Some(Context::ItemReforgeBest));
        assert_eq!(Context::from_i32(7), None);
        assert_eq!(EffectStyle::from_u8(3), Some(EffectStyle::MagicWeapon));
        assert_eq!(EffectStyle::from_u8(9), None);
    }

    #[test]
    fn an_advanced_request_is_centred_on_the_position_and_closed_by_the_gate() {
        let mut m = ItemPopupManager::default();
        let mut f = frame();
        f.show_item_text = false;
        assert_eq!(m.new_text_advanced("Hi", [1.0, -2.0], [9, 8, 7, 255], 90, [100.0, 200.0], &f, &measure), None);
        f.show_item_text = true;
        // "Hi" is 12 x 10: the position is (100 - 6, 200 - 5).
        assert_eq!(m.new_text_advanced("Hi", [1.0, -2.0], [9, 8, 7, 255], 90, [100.0, 200.0], &f, &measure), Some(0));
        let p = &m.slots[0];
        assert_eq!(p.position, Vec2::new(94.0, 195.0));
        assert_eq!((p.life_time, p.stack, p.context, p.free_advanced), (90, 1, Context::Advanced, true));
        assert_eq!(p.display_text, "Hi");
        assert_eq!(p.scale, 0.0);
        assert_eq!(p.alpha_dir, -1);
    }

    #[test]
    fn an_npc_text_rises_at_minus_seven_and_stays_five_times_longer_when_asked() {
        let mut m = ItemPopupManager::default();
        let f = frame();
        assert_eq!(m.new_text_npc(Context::RegularItemPickup, 0, "", [50.0, 50.0], false, &f, &measure), None);
        // "Eye" is 18 x 10: (50 - 9, 50 - 5). Stay five times longer: 60 x 5.
        assert_eq!(m.new_text_npc(Context::RegularItemPickup, 13, "Eye", [50.0, 50.0], true, &f, &measure), Some(0));
        let p = &m.slots[0];
        assert_eq!(p.position, Vec2::new(41.0, 45.0));
        assert_eq!(p.velocity.y, -7.0);
        assert_eq!(p.life_time, 300);
        assert_eq!(p.color, [255, 255, 255, 255]);
        assert_eq!(p.npc_net_id, 13);
    }

    #[test]
    fn a_sonar_npc_text_is_lerped_halfway_to_crimson() {
        let mut m = ItemPopupManager::default();
        m.new_text_npc(Context::SonarAlert, 13, "Eye", [0.0, 0.0], false, &frame(), &measure);
        // Color.Lerp(White, Crimson(220, 20, 60), 0.5): (237, 137, 157).
        assert_eq!(m.slots[0].color, [237, 137, 157, 255]);
    }

    #[test]
    fn an_item_merges_into_its_live_popup_and_adds_the_stacks() {
        let mut m = ItemPopupManager::default();
        let f = frame();
        let gel = item(23, "Gel", 10, 10);
        // A new slot: "Gel (5)" is 42 x 10, at (0 - 21, 0 - 5).
        assert_eq!(m.new_text_item(Context::RegularItemPickup, &gel, [0.0, 0.0], 5, false, false, &f, &measure), Some(0));
        assert_eq!(m.slots[0].position, Vec2::new(-21.0, -5.0));
        assert_eq!(m.slots[0].stack, 5);
        // The merge: 5 + 2 = 7; the position uses the item's width and height (x: 5 - 21, y: 2.5 - 5).
        assert_eq!(m.new_text_item(Context::RegularItemPickup, &gel, [0.0, 0.0], 2, false, false, &f, &measure), Some(0));
        let p = &m.slots[0];
        assert_eq!(p.stack, 7);
        assert_eq!(p.display_text, "Gel (7)");
        assert_eq!(p.position, Vec2::new(-16.0, -2.5));
        assert_eq!(p.velocity.y, -7.0);
        assert_eq!(p.life_time, 60);
        // noStack takes a second slot.
        assert_eq!(m.new_text_item(Context::RegularItemPickup, &gel, [0.0, 0.0], 1, true, false, &f, &measure), Some(1));
    }

    #[test]
    fn coins_add_up_in_one_popup_and_the_tier_sets_the_life_and_colour() {
        let mut m = ItemPopupManager::default();
        let f = frame();
        let copper = item(71, "Copper Coin", 10, 10);
        assert_eq!(m.new_text_item(Context::RegularItemPickup, &copper, [0.0, 0.0], 50, false, false, &f, &measure), Some(0));
        {
            let p = &m.slots[0];
            assert!(p.coin_text);
            assert_eq!(p.coin_value, 50);
            assert_eq!(p.name, "50 Copper");
            // 50 copper is the 1-copper tier: at least 120 frames, copper colour.
            assert_eq!(p.life_time, 120);
            assert_eq!(p.color, [246, 138, 96, 255]);
        }
        // 60 more copper: 110 is 1 silver and 10 copper, the 100-tier (180 frames, silver colour).
        assert_eq!(m.new_text_item(Context::RegularItemPickup, &copper, [0.0, 0.0], 60, false, false, &f, &measure), Some(0));
        let p = &m.slots[0];
        assert_eq!(p.coin_value, 110);
        assert_eq!(p.name, "1 Silver 10 Copper");
        assert_eq!(p.stack, 1);
        assert_eq!(p.life_time, 180);
        assert_eq!(p.color, [181, 192, 193, 255]);
    }

    #[test]
    fn a_craft_effect_is_set_only_for_the_craft_context() {
        let mut m = ItemPopupManager::default();
        let f = frame();
        let mut sword = item(4, "Sword", 10, 10);
        sword.effect_style = EffectStyle::Metal;
        sword.effect_intensity = 2;
        m.new_text_item(Context::RegularItemPickup, &sword, [0.0, 0.0], 1, false, false, &f, &measure);
        assert_eq!(m.slots[0].effect_style, EffectStyle::None);
        m.new_text_item(Context::ItemCraft, &sword, [0.0, 0.0], 1, true, false, &f, &measure);
        assert_eq!(m.slots[1].effect_style, EffectStyle::Metal);
        assert_eq!(m.slots[1].effect_intensity, 2);
        assert_eq!(m.slots[1].char_offsets.len(), "Sword".len() + 0);
    }

    #[test]
    fn the_fade_and_the_scale_follow_the_vanilla_steps() {
        let mut m = ItemPopupManager::default();
        let f = frame();
        m.new_text_advanced("Hi", [0.0, 0.0], [255, 255, 255, 255], 60, [0.0, 0.0], &f, &measure);
        m.update_item_text(&f, &measure);
        // The fade: 1.0 - 0.01 = 0.99. The scale grows by 0.1 a frame (0 to 0.1).
        assert!((m.slots[0].alpha - 0.99).abs() < 1e-6);
        assert!((m.slots[0].scale - 0.1).abs() < 1e-6);
        assert_eq!(m.num_active, 1);
        for _ in 0..9 {
            m.update_item_text(&f, &measure);
        }
        assert!((m.slots[0].scale - 1.0).abs() < 1e-5);
        assert_eq!(m.slots[0].frames_since_spawn, 10);
    }

    #[test]
    fn a_popup_fades_out_and_frees_its_slot_when_its_life_runs_out() {
        let mut m = ItemPopupManager::default();
        let f = frame();
        m.new_text_advanced("Hi", [0.0, 0.0], [255, 255, 255, 255], 1, [0.0, 0.0], &f, &measure);
        m.slots[0].scale = 1.0;
        m.update_item_text(&f, &measure);
        // Life 1 -> 0: scale -= 0.03; still active (0.97 is above 0.1).
        assert!(m.slots[0].active);
        assert!((m.slots[0].scale - 0.97).abs() < 1e-6);
        assert_eq!(m.slots[0].life_time, 0);
        m.slots[0].scale = 0.11;
        m.update_item_text(&f, &measure);
        // 0.11 - 0.03 = 0.08, below 0.1: the slot is free.
        assert!(!m.slots[0].active);
        // UpdateItemText counts the popups as they were before the loop, so this frame still counts 1.
        assert_eq!(m.num_active, 1);
        m.update_item_text(&f, &measure);
        assert_eq!(m.num_active, 0);
    }

    #[test]
    fn an_overlapping_popup_pushes_the_higher_one_and_both_lives_grow() {
        let mut m = ItemPopupManager::default();
        let f = frame();
        m.new_text_advanced("Hi", [0.0, 0.0], [255, 255, 255, 255], 100, [0.0, 0.0], &f, &measure);
        // Lower on the screen (larger Y), overlapping: the first one is the higher (smaller Y) and gets the push.
        m.new_text_advanced("Hi", [0.0, 0.0], [255, 255, 255, 255], 100, [0.0, 4.0], &f, &measure);
        m.slots[0].scale = 1.0;
        m.slots[1].scale = 1.0;
        m.update_item_text(&f, &measure);
        // num_active was 0 when the loop started; the push uses the count as it was (0 -> lives at 60 + 0).
        assert_eq!(m.slots[0].life_time, ACTIVE_TIME - 1);
        m.num_active = 2;
        m.update_item_text(&f, &measure);
        // Life set to 60 + 15 * 2 = 90 on both, then one frame's decrement.
        assert_eq!(m.slots[0].life_time, 89);
        assert_eq!(m.slots[1].life_time, 89);
    }

    #[test]
    fn a_plain_popup_draws_four_black_offsets_and_the_colour_text() {
        let mut m = ItemPopupManager::default();
        let f = frame();
        m.new_text_advanced("Hi", [0.0, 0.0], [255, 255, 255, 255], 60, [100.0, 100.0], &f, &measure);
        m.slots[0].scale = 1.0;
        m.slots[0].alpha = 1.0;
        let draws = m.draw(&f, &measure);
        // The default colour is black, so no outline: five calls. The offsets are -2 and +2 (x), -2 and +2 (y) and none.
        let texts = &draws[0].texts;
        assert_eq!(texts.len(), 5);
        assert_eq!(texts[0].color, [0, 0, 0, 255]);
        // The advanced overload centres the popup: its position is (100 - 6, 100 - 5) = (94, 95); the origin is (6, 5).
        assert_eq!(texts[0].position, [98.0, 100.0]);
        assert_eq!(texts[1].position, [102.0, 100.0]);
        assert_eq!(texts[2].position, [100.0, 98.0]);
        assert_eq!(texts[3].position, [100.0, 102.0]);
        assert_eq!(texts[4].color, [255, 255, 255, 255]);
        assert_eq!(texts[4].position, [100.0, 100.0]);
        assert_eq!(texts[4].origin, [6.0, 5.0]);
    }

    #[test]
    fn the_void_container_popup_draws_the_outline_shadows_first() {
        let mut m = ItemPopupManager::default();
        let f = frame();
        // "Sword" is 30 x 10: the new slot is at (100 - 15, 100 - 5).
        m.new_text_item(Context::ItemPickupToVoidContainer, &item(4, "Sword", 10, 10), [100.0, 100.0], 1, false, false, &f, &measure);
        assert_eq!(m.slots[0].position, Vec2::new(85.0, 95.0));
        m.slots[0].scale = 1.0;
        m.slots[0].alpha = 1.0;
        let draws = m.draw(&f, &measure);
        let texts = &draws[0].texts;
        // Colour (127, 20, 255) * 0.4 = (50, 8, 102). Four offsets with two calls each, then the colour text: 9 calls.
        assert_eq!(texts.len(), 9);
        // The first shadow: offset -2 * 1.3 = -2.6 on X; origin (15, 5). Black blended with (50, 8, 102, 127) at 0.5.
        assert!((texts[0].position[0] - 97.4).abs() < 1e-4);
        assert_eq!(texts[0].position[1], 100.0);
        assert_eq!(texts[0].origin, [15.0, 5.0]);
        assert_eq!(texts[0].color, [25, 4, 51, 191]);
        assert_eq!(texts[1].color, [50, 8, 102, 127]);
        // The colour text: the popup colour times 1 * 1 * 0.8 (the void context): 204 on every channel.
        assert_eq!(texts[8].color, [204, 204, 204, 204]);
        assert_eq!(texts[8].position, [100.0, 100.0]);
    }
}
