//! The boss bar framework (plan 70, 8g10a) and the per-boss bars of 8g10b1 (`big_progress_bar_bosses.rs`): `GameContent/UI/
//! BigProgressBar/`. It holds `BigProgressBarSystem` (165: the search for the nearest boss, the validation each frame, the
//! draw), `IBigProgressBar` (10), `BigProgressBarHelper` (135: the bare bones bar and the fancy bar with and without a shield,
//! and the health text), `BigProgressBarCache` (24), `BigProgressBarInfo` (10), `NeverValidProgressBar` (15),
//! `CommonBossBigProgressBar` (39), and the routing table [`bar_slot_for_net_id`] (`_bossBarsByNpcNetId`).
//!
//! The per-boss bars (8g10b1 and 8g10b2) are in `big_progress_bar_bosses.rs`; [`bar_slot_for_net_id`] routes every net id of
//! vanilla's `_bossBarsByNpcNetId` table.
//!
//! The client-kept state is small and listed in the status: [`BigProgressBarSystem`] (the current bar, its info, the
//! `ShowBossBarHealthText` flag), [`CommonBossBar`] (its cache and head index, which vanilla keeps on the bar object) and
//! [`BigProgressBarCache`]. The sim never reads them.
//!
//! Caller inputs (none is read from the game):
//! - the NPC rows ([`BossNpcInput`]): active, net id, type, life, life max, `ai[0]`, `localAI[2]`, alpha and the hitbox, and the
//!   centre (`Main.npc[i]`); the snapshot carries these, the caller builds the struct from it.
//! - the view ([`ScreenView`]): `Main.screenPosition`, the screen size and `Main.LocalPlayer.Center`.
//! - the texture sizes (`UI_BossBar`, `NpcHeadBoss[index]`) and the font measure (`MeasureString` of `FontAssets.ItemStack`).
//! - the head texture of the bar's `head_index` (the caller picks `NpcHeadBoss[index]`).
//!
//! The draw is a list of [`BarDraw`] records in the C# call order; [`draw_bar_records`] puts them on the batch.

use trs_render::ui::{UiBatch, UiError};

use crate::big_progress_bar_bosses::{
    BrainOfCthuluBar, DeerclopsBar, EaterOfWorldsBar, GolemHeadBar, LunarPillarBar, MartianSaucerBar, MoonLordBar, PirateShipBar,
    PillarKind, TwinsBar,
};
use crate::draw::{color_mul, Tex};
use crate::textdraw::{draw_border_string_four_way, FontId, TextFonts};

/// `BigProgressBarHelper.DrawFancyBar`: the bar's width (`p.X`).
pub const BAR_WIDTH: i32 = 456;
/// `p.Y`: the bar's height.
pub const BAR_HEIGHT: i32 = 22;
/// `p2`: the offset of the bar's fill inside the texture.
pub const FILL_OFFSET: [i32; 2] = [32, 24];
/// `verticalFrames` of `Images/UI/UI_BossBar`.
pub const VERTICAL_FRAMES: i32 = 6;
/// `new Vector2(4f, 20f)`: the icon's base offset.
pub const ICON_BASE: [f32; 2] = [4.0, 20.0];
/// The bar's border colour and text colours (`Color.White`, `Color.Black`).
pub const WHITE: [u8; 4] = [255, 255, 255, 255];
pub const BLACK: [u8; 4] = [0, 0, 0, 255];
/// `Color.LimeGreen`.
pub const LIME_GREEN: [u8; 4] = [50, 205, 50, 255];

/// `Images/UI/UI_BossBar` (the boss bar sheet, 516 x 348).
pub const BOSS_BAR_SHEET: &str = "Images/UI/UI_BossBar";
/// `TextureAssets.NpcHeadBoss[0..40]` (`Asset[40]` in vanilla): the boss head icons, by `head_index`.
pub const BOSS_HEAD_SHEETS: [&str; 40] = [
    "Images/NPC_Head_Boss_0", "Images/NPC_Head_Boss_1", "Images/NPC_Head_Boss_2", "Images/NPC_Head_Boss_3", "Images/NPC_Head_Boss_4", "Images/NPC_Head_Boss_5", "Images/NPC_Head_Boss_6", "Images/NPC_Head_Boss_7",
    "Images/NPC_Head_Boss_8", "Images/NPC_Head_Boss_9", "Images/NPC_Head_Boss_10", "Images/NPC_Head_Boss_11", "Images/NPC_Head_Boss_12", "Images/NPC_Head_Boss_13", "Images/NPC_Head_Boss_14", "Images/NPC_Head_Boss_15",
    "Images/NPC_Head_Boss_16", "Images/NPC_Head_Boss_17", "Images/NPC_Head_Boss_18", "Images/NPC_Head_Boss_19", "Images/NPC_Head_Boss_20", "Images/NPC_Head_Boss_21", "Images/NPC_Head_Boss_22", "Images/NPC_Head_Boss_23",
    "Images/NPC_Head_Boss_24", "Images/NPC_Head_Boss_25", "Images/NPC_Head_Boss_26", "Images/NPC_Head_Boss_27", "Images/NPC_Head_Boss_28", "Images/NPC_Head_Boss_29", "Images/NPC_Head_Boss_30", "Images/NPC_Head_Boss_31",
    "Images/NPC_Head_Boss_32", "Images/NPC_Head_Boss_33", "Images/NPC_Head_Boss_34", "Images/NPC_Head_Boss_35", "Images/NPC_Head_Boss_36", "Images/NPC_Head_Boss_37", "Images/NPC_Head_Boss_38", "Images/NPC_Head_Boss_39",
];

/// One NPC row as the caller reads it from the snapshot (`Main.npc[i]`). `ai` and `local_ai` are `ai[0..4]` and `localAI[0..4]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossNpcInput {
    pub active: bool,
    /// `netID` (the key of the per-boss bar table).
    pub net_id: i32,
    /// `type` (the key of `NPCID.Sets.BossHeadTextures` and of the head switch).
    pub npc_type: i32,
    pub life: i32,
    pub life_max: i32,
    pub ai: [f32; 4],
    pub local_ai: [f32; 4],
    pub alpha: i32,
    /// `Hitbox` as `[x, y, width, height]`.
    pub hitbox: [i32; 4],
    /// `Center`.
    pub center: [f32; 2],
    /// `GetMatchingSpawnParams()` of the NPC. Not in the snapshot: the caller reads it from the NPC.
    pub spawn: SpawnKey,
}

/// The view of one frame: `Main.screenPosition`, the screen size and the local player's centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenView {
    pub screen_position: [f32; 2],
    pub screen_width: i32,
    pub screen_height: i32,
    pub player_center: [f32; 2],
}

/// `NPC.GetMatchingSpawnParams()` (NPC.cs 18175): the scale, the player count and the difficulty of an NPC. Not in the snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnKey {
    /// `sizeScaleOverride` (`scale`).
    pub scale: f32,
    /// `playerCountForMultiplayerDifficultyOverride` (`statsAreScaledForThisManyPlayers`).
    pub players: i32,
    /// `difficultyOverride` (`difficulty`, a float in C#: 1 for the normal game, the host's value is compared bit for bit).
    pub difficulty: f32,
}

/// What the per-boss bars read from the world. Every field is a caller input (none is in the snapshot, and none is read from
/// the game here). Vanilla reads each one from the static it names.
pub struct BossWorld<'a> {
    /// `Main.expertMode` (the martian saucer's first piece counts only in expert mode).
    pub expert_mode: bool,
    /// `NPC.GetBrainOfCthuluCreepersCount()`.
    pub brain_creepers: i32,
    /// `NPC.GetEaterOfWorldsSegmentsCount()`.
    pub eow_segments: i32,
    /// `NPC.IsDeerclopsHostile()`.
    pub deerclops_hostile: bool,
    /// `NPC.ShieldStrengthTowerSolar`, `...Nebula`, `...Vortex`, `...Stardust` (C# `int`s) and `NPC.ShieldStrengthTowerMax`.
    pub shield_solar: i32,
    pub shield_nebula: i32,
    pub shield_vortex: i32,
    pub shield_stardust: i32,
    pub shield_tower_max: i32,
    /// `Main.LocalPlayer.ZoneTowerSolar`, `ZoneTowerNebula`, `ZoneTowerVortex` and `ZoneTowerStardust`.
    pub zone_solar: bool,
    pub zone_nebula: bool,
    pub zone_vortex: bool,
    pub zone_stardust: bool,
    /// `NPC.SetDefaults(type, spawnParams).lifeMax` of a reference dummy: the reference max of a type under a spawn key. The
    /// port has no `NPC.SetDefaults` yet, so the caller computes it.
    pub reference_life_max: &'a dyn Fn(i32, SpawnKey) -> i32,
}

/// `BigProgressBarInfo` (the struct; all three fields are as vanilla's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BigProgressBarInfo {
    pub npc_index_to_aim_at: i32,
    pub validated_at_least_once: bool,
    pub show_text: bool,
}

/// `BigProgressBarCache` (a struct: four floats, set by `SetLife` and `SetShield`). Client-kept, one per bar object.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BigProgressBarCache {
    pub life_current: f32,
    pub life_max: f32,
    pub shield_current: f32,
    pub shield_max: f32,
}

impl BigProgressBarCache {
    /// `SetLife(current, max)`.
    pub fn set_life(&mut self, current: f32, max: f32) {
        self.life_current = current;
        self.life_max = max;
    }

    /// `SetShield(current, max)`.
    pub fn set_shield(&mut self, current: f32, max: f32) {
        self.shield_current = current;
        self.shield_max = max;
    }
}

/// `BigProgressBarHelper.DrawFancyBar`: the life fraction, `lifeAmount / lifeMax` (float division, as C#).
pub fn life_fraction(current: f32, max: f32) -> f32 {
    current / max
}

/// The shield fraction (`shieldCurrent / shieldMax`, the same division). Same function as [`life_fraction`].
pub fn shield_fraction(current: f32, max: f32) -> f32 {
    current / max
}

/// The fill width in pixels: `(int)(456 * fraction)`, then rounded down to an even number (`num2 -= num2 % 2`).
pub fn fill_width(fraction: f32) -> i32 {
    let n = (BAR_WIDTH as f32 * fraction) as i32;
    n - n % 2
}

/// The x scale of a fill piece: `num2 / value3.Width`. C# divides two ints here, so the result is `width / 2` (the fill piece
/// is 2 px wide), truncated, and then converted to float.
pub fn fill_scale_x(width: i32) -> f32 {
    (width / 2) as f32
}

/// `NPC.GetBossHeadTextureIndex()` (NPC.cs 7591-7631): the content set, then the cases of types 4, 266, 262, 125, 126, 439
/// and 440. `-1` means no head (the bar does not track the NPC).
pub fn boss_head_texture_index(n: &BossNpcInput) -> i32 {
    use terraria_rs::content_sets::npc::BOSS_HEAD_TEXTURES;
    // A mod's own comes after vanilla's.
    if let Some(n) = terraria_rs::item::modded::boss_head(n.net_id) {
        return BOSS_HEAD_SHEETS.len() as i32 + n;
    }
    let mut result = BOSS_HEAD_TEXTURES.get(n.npc_type);
    match n.npc_type {
        4 => {
            if n.ai[0] >= 2.0 {
                result = 1;
            }
        }
        266 => {
            if n.ai[0] < 0.0 || n.local_ai[2] > 0.0 {
                result = -1;
            }
        }
        262 => {
            // `life <= lifeMax / 2`: an int division in C#.
            if n.life <= n.life_max / 2 {
                result = 12;
            }
        }
        125 => {
            if n.ai[0] >= 3.0 {
                result = 16;
            }
        }
        126 => {
            if n.ai[0] >= 3.0 {
                result = 21;
            }
        }
        439 => {
            if n.ai[0] == 5.0 && n.alpha == 255 {
                result = -1;
            }
        }
        440 => {
            if n.ai[0] != 5.0 || n.alpha == 255 {
                result = -1;
            }
        }
        _ => {}
    }
    result
}

/// The bar that a net id is tracked with (`_bossBarsByNpcNetId`, BigProgressBarSystem.cs 44-72). A net id not in the table gets
/// the common bar.
pub fn bar_slot_for_net_id(net_id: i32) -> BarSlot {
    match net_id {
        // `_neverValid`
        249 | 548 | 549 | 440 | 68 => BarSlot::NeverValid,
        125 | 126 => BarSlot::Twins,
        13 | 14 | 15 => BarSlot::EaterOfWorlds,
        266 => BarSlot::BrainOfCthulu,
        245 | 246 => BarSlot::GolemHead,
        668 => BarSlot::Deerclops,
        517 => BarSlot::LunarPillar(PillarKind::Solar),
        422 => BarSlot::LunarPillar(PillarKind::Vortex),
        507 => BarSlot::LunarPillar(PillarKind::Nebula),
        493 => BarSlot::LunarPillar(PillarKind::Stardust),
        491 | 492 => BarSlot::PirateShip,
        393 | 394 | 395 => BarSlot::MartianSaucer,
        396 | 397 | 398 => BarSlot::MoonLord,
        _ => BarSlot::Common,
    }
}

/// `IBigProgressBar`: validate the bar's NPC each frame (and collect its values), and draw it.
pub trait IBigProgressBar {
    /// `ValidateAndCollectNecessaryInfo(ref info)`. `world` holds the caller's world inputs (see [`BossWorld`]).
    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool;
    /// `Draw(ref info, spriteBatch)` as records. `input.head_index` and `input.icon_size` are the bar's head (set by the system).
    /// `measure` is the `ItemStack` font measure.
    fn draw_records(&self, info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw>;
    /// The `NpcHeadBoss` index of the bar's head (`_headIndex`, or the content set's value for the bar's type).
    fn head_index(&self) -> i32;
}

/// `NeverValidProgressBar`: never valid, never draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NeverValidProgressBar;

impl IBigProgressBar for NeverValidProgressBar {
    fn head_index(&self) -> i32 {
        -1
    }

    fn validate_and_collect_necessary_info(&mut self, _info: &mut BigProgressBarInfo, _npcs: &[BossNpcInput], _world: &BossWorld<'_>) -> bool {
        false
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, _input: &BarDrawInput, _measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        Vec::new()
    }
}

/// `CommonBossBigProgressBar` (the instance state: the cache and the head index, both vanilla's per-bar fields).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CommonBossBar {
    pub cache: BigProgressBarCache,
    /// `_headIndex`: the `NpcHeadBoss` index the caller draws (0 before the first valid frame, as vanilla's default).
    pub head_index: i32,
}

impl IBigProgressBar for CommonBossBar {
    fn head_index(&self) -> i32 {
        self.head_index
    }

    fn validate_and_collect_necessary_info(&mut self, info: &mut BigProgressBarInfo, npcs: &[BossNpcInput], _world: &BossWorld<'_>) -> bool {
        let idx = info.npc_index_to_aim_at;
        // `npcIndexToAimAt < 0 || > Main.maxNPCs`: an index past the array is refused here (vanilla would throw; named gap).
        if idx < 0 || idx as usize >= npcs.len() {
            return false;
        }
        let npc = &npcs[idx as usize];
        if !npc.active {
            return false;
        }
        let head = boss_head_texture_index(npc);
        if head == -1 {
            return false;
        }
        self.cache.set_life(npc.life as f32, npc.life_max as f32);
        self.head_index = head;
        true
    }

    fn draw_records(&self, _info: &BigProgressBarInfo, input: &BarDrawInput, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        // `value.Frame()` of the head texture: the whole texture is the icon frame.
        fancy_bar_records(input, self.cache.life_current, self.cache.life_max, None, measure)
    }
}

/// Where a sprite's texture comes from, as the draw's own list of textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarTex {
    /// `Images/UI/UI_BossBar`.
    BossBar,
    /// The boss head icon: `NpcHeadBoss[index]`, the index is the bar's head.
    Head(i32),
    /// `TextureAssets.MagicPixel` (the bare bones bar).
    MagicPixel,
}

/// One draw of the bar, in the C# call order.
#[derive(Clone, Debug, PartialEq)]
pub enum BarDraw {
    /// `SpriteBatch.Draw(texture, position, source, color, rotation 0, origin, scale)`.
    Sprite { tex: BarTex, src: [i32; 4], position: [f32; 2], color: [u8; 4], origin: [f32; 2], scale: [f32; 2] },
    /// `SpriteBatch.Draw(texture, destination, source, color)`.
    Rect { tex: BarTex, src: [i32; 4], dst: [i32; 4], color: [u8; 4] },
    /// `Utils.DrawBorderStringFourWay(font ItemStack, text, x, y, textColor, borderColor, origin)`, scale 1.
    Text { text: String, position: [f32; 2], color: [u8; 4], border: [u8; 4], origin: [f32; 2], scale: f32 },
}

/// The inputs of one draw of a bar (per frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarDrawInput {
    pub screen_width: i32,
    pub screen_height: i32,
    /// `BigProgressBarSystem.ShowText` (the health text on or off).
    pub show_text: bool,
    /// The bar's head: the `NpcHeadBoss` index (set by the system from the bar).
    pub head_index: i32,
    /// The `UI_BossBar` texture size.
    pub boss_bar_size: [u32; 2],
    /// The icon texture size (`value.Frame()` of the head: the whole texture).
    pub icon_size: [u32; 2],
}

/// `Main.ScreenSize.ToVector2() * new Vector2(0.5f, 1f) + new Vector2(0f, -50f)`, then `Utils.CenteredRectangle(center, size)`.
fn bar_rect(screen_width: i32, screen_height: i32, size: (f32, f32)) -> [i32; 4] {
    let cx = screen_width as f32 * 0.5 + 0.0;
    let cy = screen_height as f32 * 1.0 + (-50.0);
    [(cx - size.0 / 2.0) as i32, (cy - size.1 / 2.0) as i32, size.0 as i32, size.1 as i32]
}

/// `Rectangle.Inflate(h, v)`: each side moves by the amount (X -= h, width += 2h).
fn inflate(r: [i32; 4], h: i32, v: i32) -> [i32; 4] {
    [r[0] - h, r[1] - v, r[2] + 2 * h, r[3] + 2 * v]
}

/// `BigProgressBarHelper.DrawHealthText`: the current and the max as `(int)` text around a "/" at the centre of `area`.
fn health_text(out: &mut Vec<BarDraw>, area: [i32; 4], current: f32, max: f32, measure: &dyn Fn(&str) -> [f32; 2]) {
    let vx = (area[0] + area[2] / 2) as f32;
    let vy = (area[1] + area[3] / 2) as f32 + 1.0;
    let slash = "/";
    let m = measure(slash);
    out.push(BarDraw::Text { text: slash.to_string(), position: [vx, vy], color: WHITE, border: BLACK, origin: [m[0] * 0.5, m[1] * 0.5], scale: 1.0 });
    let text = (current as i32).to_string();
    let m = measure(&text);
    out.push(BarDraw::Text { text, position: [vx - 5.0, vy], color: WHITE, border: BLACK, origin: [m[0] * 1.0, m[1] * 0.5], scale: 1.0 });
    let text = (max as i32).to_string();
    let m = measure(&text);
    out.push(BarDraw::Text { text, position: [vx + 5.0, vy], color: WHITE, border: BLACK, origin: [m[0] * 0.0, m[1] * 0.5], scale: 1.0 });
}

/// `BigProgressBarHelper.DrawFancyBar(spriteBatch, lifeAmount, lifeMax, barIconTexture, barIconFrame)` (no shield, when
/// `shield` is `None`) and the shield overload (`Some((shieldCurrent, shieldMax))`). The icon frame is the whole icon texture.
pub fn fancy_bar_records(input: &BarDrawInput, life: f32, life_max: f32, shield: Option<(f32, f32)>, measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
    let bw = input.boss_bar_size[0] as i32;
    let bh = input.boss_bar_size[1] as i32;
    let row_h = bh / VERTICAL_FRAMES;
    // `value.Frame(1, 6, 0, fy)`: the whole row.
    let row = |fy: i32| -> [i32; 4] { [0, row_h * fy, bw, row_h] };
    // `value.Frame(1, 6, 0, fy)` with `X += 32`, `Y += 24`, `Width = 2`, `Height = 22`: one fill piece.
    let piece = |fy: i32| -> [i32; 4] { [FILL_OFFSET[0], row_h * fy + FILL_OFFSET[1], 2, BAR_HEIGHT] };
    let icon_w = input.icon_size[0] as f32;
    let icon_h = input.icon_size[1] as f32;
    let icon_frame = [0, 0, input.icon_size[0] as i32, input.icon_size[1] as i32];

    let fraction = life_fraction(life, life_max);
    let num2 = fill_width(fraction);
    let rect = bar_rect(input.screen_width, input.screen_height, (BAR_WIDTH as f32, BAR_HEIGHT as f32));
    let top_left = [rect[0] as f32, rect[1] as f32];
    let vector = [top_left[0] - FILL_OFFSET[0] as f32, top_left[1] - FILL_OFFSET[1] as f32];
    let mut out = Vec::new();
    let white = WHITE;
    let bg = color_mul(WHITE, 0.2);

    out.push(BarDraw::Sprite { tex: BarTex::BossBar, src: row(3), position: vector, color: bg, origin: [0.0; 2], scale: [1.0; 2] });
    out.push(BarDraw::Sprite { tex: BarTex::BossBar, src: piece(2), position: top_left, color: white, origin: [0.0; 2], scale: [fill_scale_x(num2), 1.0] });
    out.push(BarDraw::Sprite { tex: BarTex::BossBar, src: piece(1), position: [top_left[0] + (num2 - 2) as f32, top_left[1]], color: white, origin: [0.0; 2], scale: [1.0; 2] });

    match shield {
        None => {
            out.push(BarDraw::Sprite { tex: BarTex::BossBar, src: row(0), position: vector, color: white, origin: [0.0; 2], scale: [1.0; 2] });
            // `new Vector2(4f, 20f) + new Vector2(26f, 28f) / 2f`.
            let icon_pos = [vector[0] + ICON_BASE[0] + 13.0, vector[1] + ICON_BASE[1] + 14.0];
            out.push(BarDraw::Sprite { tex: BarTex::Head(input.head_index), src: icon_frame, position: icon_pos, color: white, origin: [icon_w / 2.0, icon_h / 2.0], scale: [1.0; 2] });
            if input.show_text {
                health_text(&mut out, rect, life, life_max, measure);
            }
        }
        Some((shield_current, shield_max)) => {
            let num4 = fill_width(shield_fraction(shield_current, shield_max));
            out.push(BarDraw::Sprite { tex: BarTex::BossBar, src: piece(5), position: top_left, color: white, origin: [0.0; 2], scale: [fill_scale_x(num4), 1.0] });
            out.push(BarDraw::Sprite { tex: BarTex::BossBar, src: piece(4), position: [top_left[0] + (num4 - 2) as f32, top_left[1]], color: white, origin: [0.0; 2], scale: [1.0; 2] });
            out.push(BarDraw::Sprite { tex: BarTex::BossBar, src: row(0), position: vector, color: white, origin: [0.0; 2], scale: [1.0; 2] });
            // `new Vector2(4f, 20f) + barIconFrame.Size() / 2f`.
            let icon_pos = [vector[0] + ICON_BASE[0] + icon_w / 2.0, vector[1] + ICON_BASE[1] + icon_h / 2.0];
            out.push(BarDraw::Sprite { tex: BarTex::Head(input.head_index), src: icon_frame, position: icon_pos, color: white, origin: [icon_w / 2.0, icon_h / 2.0], scale: [1.0; 2] });
            if input.show_text {
                if shield_current > 0.0 {
                    health_text(&mut out, rect, shield_current, shield_max, measure);
                } else {
                    health_text(&mut out, rect, life, life_max, measure);
                }
            }
        }
    }
    out
}

/// `BigProgressBarHelper.DrawBareBonesBar(spriteBatch, lifePercent)`: a 400 x 20 bar, the dark back at 0.6, the black frame
/// at 0.6 and the lime fill at 0.5 (the fill is the rectangle of the bar, scaled by `lifePercent` in width).
pub fn bare_bones_records(input: &BarDrawInput, life_percent: f32) -> Vec<BarDraw> {
    let rect = bar_rect(input.screen_width, input.screen_height, (400.0, 20.0));
    let dest = inflate(rect, 2, 2);
    let mut fill = rect;
    fill[2] = (rect[2] as f32 * life_percent) as i32;
    let one = [0, 0, 1, 1];
    vec![
        BarDraw::Rect { tex: BarTex::MagicPixel, src: one, dst: dest, color: color_mul(WHITE, 0.6) },
        BarDraw::Rect { tex: BarTex::MagicPixel, src: one, dst: rect, color: color_mul(BLACK, 0.6) },
        BarDraw::Rect { tex: BarTex::MagicPixel, src: one, dst: fill, color: color_mul(LIME_GREEN, 0.5) },
    ]
}

/// The slot a tracked bar sits in: the shared bars (`_bossBar`, `_neverValid`) and the per-boss bars (`big_progress_bar_bosses`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarSlot {
    Common,
    NeverValid,
    Twins,
    EaterOfWorlds,
    BrainOfCthulu,
    GolemHead,
    Deerclops,
    LunarPillar(PillarKind),
    PirateShip,
    MartianSaucer,
    MoonLord,
}

/// `BigProgressBarSystem` (its state: `_currentBar` as [`BarSlot`], `_info`, the bar objects, and the static `ShowText`).
#[derive(Clone, Debug, PartialEq)]
pub struct BigProgressBarSystem {
    pub current: Option<BarSlot>,
    pub info: BigProgressBarInfo,
    pub common: CommonBossBar,
    pub never_valid: NeverValidProgressBar,
    pub twins: TwinsBar,
    pub eater_of_worlds: EaterOfWorldsBar,
    pub brain_of_cthulu: BrainOfCthuluBar,
    pub golem_head: GolemHeadBar,
    pub deerclops: DeerclopsBar,
    pub solar_pillar: LunarPillarBar,
    pub vortex_pillar: LunarPillarBar,
    pub nebula_pillar: LunarPillarBar,
    pub stardust_pillar: LunarPillarBar,
    pub pirate_ship: PirateShipBar,
    pub martian_saucer: MartianSaucerBar,
    pub moon_lord: MoonLordBar,
    /// `BigProgressBarSystem.ShowText` (static in vanilla; default true). The preference load and save are the caller's.
    pub show_text: bool,
}

impl Default for BigProgressBarSystem {
    fn default() -> Self {
        BigProgressBarSystem {
            current: None,
            info: BigProgressBarInfo::default(),
            common: CommonBossBar::default(),
            never_valid: NeverValidProgressBar,
            twins: TwinsBar::default(),
            eater_of_worlds: EaterOfWorldsBar::default(),
            brain_of_cthulu: BrainOfCthuluBar::default(),
            golem_head: GolemHeadBar::default(),
            deerclops: DeerclopsBar::default(),
            solar_pillar: LunarPillarBar::new(PillarKind::Solar),
            vortex_pillar: LunarPillarBar::new(PillarKind::Vortex),
            nebula_pillar: LunarPillarBar::new(PillarKind::Nebula),
            stardust_pillar: LunarPillarBar::new(PillarKind::Stardust),
            pirate_ship: PirateShipBar::default(),
            martian_saucer: MartianSaucerBar::default(),
            moon_lord: MoonLordBar::default(),
            show_text: true,
        }
    }
}

/// `Vector2.Distance` as float: `(float)Math.Sqrt(dx*dx + dy*dy)`.
fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}

/// `Rectangle.Intersects` (XNA): the two rectangles overlap (touching edges do not count).
fn intersects(a: [i32; 4], b: [i32; 4]) -> bool {
    b[0] < a[0] + a[2] && a[0] < b[0] + b[2] && b[1] < a[1] + a[3] && a[1] < b[1] + b[3]
}

impl BigProgressBarSystem {
    /// `ToggleShowText()`.
    pub fn toggle_show_text(&mut self) {
        self.show_text = !self.show_text;
    }

    fn bar_mut(&mut self, slot: BarSlot) -> &mut dyn IBigProgressBar {
        match slot {
            BarSlot::Common => &mut self.common,
            BarSlot::NeverValid => &mut self.never_valid,
            BarSlot::Twins => &mut self.twins,
            BarSlot::EaterOfWorlds => &mut self.eater_of_worlds,
            BarSlot::BrainOfCthulu => &mut self.brain_of_cthulu,
            BarSlot::GolemHead => &mut self.golem_head,
            BarSlot::Deerclops => &mut self.deerclops,
            BarSlot::LunarPillar(PillarKind::Solar) => &mut self.solar_pillar,
            BarSlot::LunarPillar(PillarKind::Vortex) => &mut self.vortex_pillar,
            BarSlot::LunarPillar(PillarKind::Nebula) => &mut self.nebula_pillar,
            BarSlot::LunarPillar(PillarKind::Stardust) => &mut self.stardust_pillar,
            BarSlot::PirateShip => &mut self.pirate_ship,
            BarSlot::MartianSaucer => &mut self.martian_saucer,
            BarSlot::MoonLord => &mut self.moon_lord,
        }
    }

    fn bar_ref(&self, slot: BarSlot) -> &dyn IBigProgressBar {
        match slot {
            BarSlot::Common => &self.common,
            BarSlot::NeverValid => &self.never_valid,
            BarSlot::Twins => &self.twins,
            BarSlot::EaterOfWorlds => &self.eater_of_worlds,
            BarSlot::BrainOfCthulu => &self.brain_of_cthulu,
            BarSlot::GolemHead => &self.golem_head,
            BarSlot::Deerclops => &self.deerclops,
            BarSlot::LunarPillar(PillarKind::Solar) => &self.solar_pillar,
            BarSlot::LunarPillar(PillarKind::Vortex) => &self.vortex_pillar,
            BarSlot::LunarPillar(PillarKind::Nebula) => &self.nebula_pillar,
            BarSlot::LunarPillar(PillarKind::Stardust) => &self.stardust_pillar,
            BarSlot::PirateShip => &self.pirate_ship,
            BarSlot::MartianSaucer => &self.martian_saucer,
            BarSlot::MoonLord => &self.moon_lord,
        }
    }

    /// `Update()`: when no bar is tracked, look for one; then validate the tracked bar, and drop it if it is not valid.
    pub fn update(&mut self, view: &ScreenView, npcs: &[BossNpcInput], world: &BossWorld<'_>) {
        if self.current.is_none() {
            self.try_finding_npc_to_track(view, npcs, world);
        }
        if let Some(slot) = self.current {
            if !self.validate(slot, npcs, world) {
                self.current = None;
            }
        }
    }

    /// `ValidateAndCollectNecessaryInfo(ref _info)`: the info is written back even when the bar refuses, as C# `ref` does.
    fn validate(&mut self, slot: BarSlot, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool {
        let mut info = self.info;
        let ok = self.bar_mut(slot).validate_and_collect_necessary_info(&mut info, npcs, world);
        self.info = info;
        ok
    }

    /// `TryFindingNPCToTrack()`: the active NPCs whose hitbox meets the screen inflated by 5000 px a side are tried in index
    /// order, and the nearest one that tracks wins (`num > num2 && TryTracking(i)`).
    fn try_finding_npc_to_track(&mut self, view: &ScreenView, npcs: &[BossNpcInput], world: &BossWorld<'_>) {
        let area = [
            view.screen_position[0] as i32 - 5000,
            view.screen_position[1] as i32 - 5000,
            view.screen_width + 10000,
            view.screen_height + 10000,
        ];
        let mut num = f32::INFINITY;
        for (i, npc) in npcs.iter().enumerate() {
            if npc.active && intersects(npc.hitbox, area) {
                let num2 = distance(npc.center, view.player_center);
                if num > num2 && self.try_tracking(i, npcs, world) {
                    num = num2;
                }
            }
        }
    }

    /// `TryTracking(npcIndex)`: the bar of the NPC's net id (`_bossBarsByNpcNetId`, else the common bar) is validated with a
    /// fresh info; on success it becomes the current bar with `showText` set. A per-boss bar that is not built is not tracked.
    pub fn try_tracking(&mut self, npc_index: usize, npcs: &[BossNpcInput], world: &BossWorld<'_>) -> bool {
        if npc_index >= npcs.len() {
            return false;
        }
        let npc = &npcs[npc_index];
        if !npc.active {
            return false;
        }
        let slot = bar_slot_for_net_id(npc.net_id);
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: npc_index as i32, ..BigProgressBarInfo::default() };
        if !self.bar_mut(slot).validate_and_collect_necessary_info(&mut info, npcs, world) {
            return false;
        }
        self.current = Some(slot);
        info.show_text = true;
        self.info = info;
        true
    }

    /// `Draw(spriteBatch)` as records: nothing when no bar is tracked. The system's `show_text` replaces `input.show_text`, and
    /// the bar's head sets `head_index` and `icon_size` (`head_size` is the caller's `NpcHeadBoss[i]` size).
    pub fn draw_records(&self, input: &BarDrawInput, head_size: &dyn Fn(i32) -> [u32; 2], measure: &dyn Fn(&str) -> [f32; 2]) -> Vec<BarDraw> {
        let Some(slot) = self.current else {
            return Vec::new();
        };
        let bar = self.bar_ref(slot);
        let head = bar.head_index();
        let input = BarDrawInput { show_text: self.show_text, head_index: head, icon_size: head_size(head), ..*input };
        bar.draw_records(&self.info, &input, measure)
    }
}

/// The bar's textures: the boss bar sheet and the magic pixel. The heads are the caller's table, indexed by `head_index`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarTextures {
    /// `Images/UI/UI_BossBar`.
    pub boss_bar: Tex,
    /// `TextureAssets.MagicPixel`.
    pub magic_pixel: Tex,
}

/// A failed bar draw: the batch refused a call, or a head is not in the caller's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarDrawError {
    Ui(UiError),
    /// `NpcHeadBoss[index]` is not in the table the caller passed.
    NoHeadTexture(i32),
}

impl From<UiError> for BarDrawError {
    fn from(e: UiError) -> Self {
        BarDrawError::Ui(e)
    }
}

fn pick(tex: BarTex, textures: &BarTextures, heads: &[Tex]) -> Result<Tex, BarDrawError> {
    match tex {
        BarTex::BossBar => Ok(textures.boss_bar),
        BarTex::MagicPixel => Ok(textures.magic_pixel),
        BarTex::Head(i) => usize::try_from(i).ok().and_then(|i| heads.get(i)).copied().ok_or(BarDrawError::NoHeadTexture(i)),
    }
}

/// Puts the bar records on the batch, in order: sprites with their origin and scale, rectangles, and the health text in the
/// `ItemStack` font (`Utils.DrawBorderStringFourWay`).
pub fn draw_bar_records(batch: &mut UiBatch, fonts: &TextFonts, textures: &BarTextures, heads: &[Tex], records: &[BarDraw]) -> Result<(), BarDrawError> {
    for r in records {
        match r {
            BarDraw::Sprite { tex, src, position, color, origin, scale } => {
                let t = pick(*tex, textures, heads)?;
                batch.draw_at(t.id, t.size, Some(*src), *position, *color, 0.0, *origin, *scale, 0, 0.0)?;
            }
            BarDraw::Rect { tex, src, dst, color } => {
                let t = pick(*tex, textures, heads)?;
                batch.draw_rect(t.id, t.size, Some(*src), *dst, *color)?;
            }
            BarDraw::Text { text, position, color, border, origin, scale } => {
                let units: Vec<u16> = text.encode_utf16().collect();
                draw_border_string_four_way(batch, fonts, FontId::ItemStack, &units, position[0], position[1], *color, *border, *origin, *scale)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fixed font of the tests: 6 px a character.
    fn measure6(text: &str) -> [f32; 2] {
        [6.0 * text.chars().count() as f32, 10.0]
    }

    fn input(show_text: bool) -> BarDrawInput {
        BarDrawInput { screen_width: 1280, screen_height: 720, show_text, boss_bar_size: [512, 132], head_index: 0, icon_size: [40, 40] }
    }

    fn npc(net_id: i32, npc_type: i32, life: i32, life_max: i32, hitbox: [i32; 4], center: [f32; 2]) -> BossNpcInput {
        BossNpcInput {
            active: true,
            net_id,
            npc_type,
            life,
            life_max,
            ai: [0.0; 4],
            local_ai: [0.0; 4],
            alpha: 0,
            hitbox,
            center,
            spawn: SpawnKey { scale: 1.0, players: 1, difficulty: 1.0 },
        }
    }

    fn view() -> ScreenView {
        ScreenView { screen_position: [0.0, 0.0], screen_width: 1280, screen_height: 720, player_center: [640.0, 360.0] }
    }

    #[test]
    fn fractions_and_fill_widths_follow_the_integer_rules() {
        assert_eq!(life_fraction(50.0, 100.0), 0.5);
        assert_eq!(fill_width(0.5), 228);
        assert_eq!(fill_width(1.0 / 3.0), 152);
        assert_eq!(fill_width(0.6), 272, "273 rounds down to even");
        assert_eq!(fill_width(0.0013), 0);
        assert_eq!(fill_width(1.0), 456);
        assert_eq!(fill_scale_x(228), 114.0, "int division by the 2 px piece");
        assert_eq!(fill_scale_x(272), 136.0);
    }

    #[test]
    fn head_index_cases_follow_get_boss_head_texture_index() {
        let mut n = npc(4, 4, 100, 100, [0, 0, 1, 1], [0.0, 0.0]);
        assert_eq!(boss_head_texture_index(&n), 0, "type 4 default from the set");
        n.ai[0] = 2.0;
        assert_eq!(boss_head_texture_index(&n), 1);
        let mut b = npc(266, 266, 100, 100, [0, 0, 1, 1], [0.0, 0.0]);
        b.local_ai[2] = 1.0;
        assert_eq!(boss_head_texture_index(&b), -1);
        // 262: `life <= lifeMax / 2` with int division (101 / 2 = 50).
        let mut w = npc(262, 262, 50, 101, [0, 0, 1, 1], [0.0, 0.0]);
        assert_eq!(boss_head_texture_index(&w), 12);
        w.life = 51;
        assert_eq!(boss_head_texture_index(&w), 11);
        let mut p = npc(440, 440, 100, 100, [0, 0, 1, 1], [0.0, 0.0]);
        p.ai[0] = 5.0;
        p.alpha = 255;
        assert_eq!(boss_head_texture_index(&p), -1, "alpha 255 hides the head");
        p.alpha = 0;
        assert_eq!(boss_head_texture_index(&p), 24, "ai 5 and not hidden: the content set value (440 -> 24)");
        p.ai[0] = 0.0;
        assert_eq!(boss_head_texture_index(&p), -1, "any other ai hides the head");
    }

    #[test]
    fn never_valid_and_all_per_boss_ids_are_routed() {
        assert_eq!(bar_slot_for_net_id(249), BarSlot::NeverValid);
        assert_eq!(bar_slot_for_net_id(125), BarSlot::Twins);
        assert_eq!(bar_slot_for_net_id(126), BarSlot::Twins);
        assert_eq!(bar_slot_for_net_id(668), BarSlot::Deerclops);
        assert_eq!(bar_slot_for_net_id(517), BarSlot::LunarPillar(PillarKind::Solar));
        assert_eq!(bar_slot_for_net_id(422), BarSlot::LunarPillar(PillarKind::Vortex));
        assert_eq!(bar_slot_for_net_id(507), BarSlot::LunarPillar(PillarKind::Nebula));
        assert_eq!(bar_slot_for_net_id(493), BarSlot::LunarPillar(PillarKind::Stardust));
        assert_eq!(bar_slot_for_net_id(491), BarSlot::PirateShip);
        assert_eq!(bar_slot_for_net_id(492), BarSlot::PirateShip);
        assert_eq!(bar_slot_for_net_id(393), BarSlot::MartianSaucer);
        assert_eq!(bar_slot_for_net_id(395), BarSlot::MartianSaucer);
        assert_eq!(bar_slot_for_net_id(396), BarSlot::MoonLord);
        assert_eq!(bar_slot_for_net_id(398), BarSlot::MoonLord);
        assert_eq!(bar_slot_for_net_id(4), BarSlot::Common);
        // The table has 21 per-boss ids (C# `_bossBarsByNpcNetId` entries that are not the never-valid ones or 249).
        let per_boss = [125, 126, 13, 14, 15, 266, 245, 246, 517, 422, 507, 493, 398, 396, 397, 491, 492, 395, 393, 394, 668];
        assert_eq!(per_boss.iter().filter(|&&id| bar_slot_for_net_id(id) != BarSlot::Common).count(), 21);
    }

    /// The reference lifeMax of the tests: none (the common bar reads none).
    fn no_reference(_t: i32, _s: SpawnKey) -> i32 {
        0
    }

    fn base_world(reference: &dyn Fn(i32, SpawnKey) -> i32) -> BossWorld<'_> {
        BossWorld {
            expert_mode: false,
            brain_creepers: 0,
            eow_segments: 0,
            deerclops_hostile: false,
            shield_solar: 0,
            shield_nebula: 0,
            shield_vortex: 0,
            shield_stardust: 0,
            shield_tower_max: 0,
            zone_solar: false,
            zone_nebula: false,
            zone_vortex: false,
            zone_stardust: false,
            reference_life_max: reference,
        }
    }

    #[test]
    fn common_bar_validates_and_caches_life_for_the_index() {
        let npcs = vec![npc(4, 4, 40, 100, [0, 0, 1, 1], [0.0, 0.0])];
        let mut bar = CommonBossBar::default();
        let mut info = BigProgressBarInfo { npc_index_to_aim_at: 0, ..Default::default() };
        assert!(bar.validate_and_collect_necessary_info(&mut info, &npcs, &base_world(&no_reference)));
        assert_eq!(bar.cache.life_current, 40.0);
        assert_eq!(bar.cache.life_max, 100.0);
        assert_eq!(bar.head_index, 0);
        info.npc_index_to_aim_at = 3;
        assert!(!bar.validate_and_collect_necessary_info(&mut info, &npcs, &base_world(&no_reference)));
        assert_eq!(bar.cache.life_current, 40.0, "a refused frame keeps the cache");
    }

    #[test]
    fn fancy_bar_draws_five_records_and_the_health_text_when_shown() {
        let recs = fancy_bar_records(&input(true), 50.0, 100.0, None, &measure6);
        assert_eq!(recs.len(), 5 + 3);
        // The rectangle: centre (640, 670) minus the 228 x 11 half size: (412, 659); the bar draws from (380, 635).
        match &recs[0] {
            BarDraw::Sprite { tex, src, position, color, scale, .. } => {
                assert_eq!(*tex, BarTex::BossBar);
                assert_eq!(*src, [0, 66, 512, 22], "row 3 of six");
                assert_eq!(*position, [380.0, 635.0]);
                assert_eq!(*color, [51, 51, 51, 51], "White * 0.2");
                assert_eq!(*scale, [1.0, 1.0]);
            }
            other => panic!("{other:?}"),
        }
        match &recs[1] {
            BarDraw::Sprite { src, position, scale, .. } => {
                assert_eq!(*src, [32, 68, 2, 22], "row 2, offset 32/24");
                assert_eq!(*position, [412.0, 659.0]);
                assert_eq!(*scale, [114.0, 1.0]);
            }
            other => panic!("{other:?}"),
        }
        match &recs[2] {
            BarDraw::Sprite { src, position, .. } => {
                assert_eq!(*src, [32, 46, 2, 22], "row 1");
                assert_eq!(*position, [638.0, 659.0], "x + 228 - 2");
            }
            other => panic!("{other:?}"),
        }
        match &recs[4] {
            BarDraw::Sprite { tex, position, origin, .. } => {
                assert_eq!(*tex, BarTex::Head(0));
                assert_eq!(*position, [397.0, 669.0], "vector + (17, 34)");
                assert_eq!(*origin, [20.0, 20.0]);
            }
            other => panic!("{other:?}"),
        }
        let texts: Vec<String> = recs[5..]
            .iter()
            .map(|r| match r {
                BarDraw::Text { text, .. } => text.clone(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(texts, ["/", "50", "100"]);
    }

    #[test]
    fn fancy_bar_without_text_draws_five_and_the_shield_version_seven() {
        assert_eq!(fancy_bar_records(&input(false), 50.0, 100.0, None, &measure6).len(), 5);
        let recs = fancy_bar_records(&input(false), 50.0, 100.0, Some((25.0, 50.0)), &measure6);
        assert_eq!(recs.len(), 7);
        match &recs[3] {
            BarDraw::Sprite { src, scale, .. } => {
                assert_eq!(*src, [32, 134, 2, 22], "shield fill is row 5");
                assert_eq!(*scale, [114.0, 1.0]);
            }
            other => panic!("{other:?}"),
        }
        match &recs[6] {
            BarDraw::Sprite { position, .. } => assert_eq!(*position, [404.0, 675.0], "shield icon: (4, 20) + half of 40 px"),
            other => panic!("{other:?}"),
        }
        let with_text = fancy_bar_records(&input(true), 50.0, 100.0, Some((25.0, 50.0)), &measure6);
        assert_eq!(with_text.len(), 10);
        match &with_text[8] {
            BarDraw::Text { text, .. } => assert_eq!(text, "25", "shield text when the shield is up"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn bare_bones_bar_draws_three_rectangles() {
        let recs = bare_bones_records(&input(false), 0.5);
        assert_eq!(recs.len(), 3);
        // Rectangle (440, 660, 400, 20); the back is inflated by 2 a side.
        match &recs[0] {
            BarDraw::Rect { dst, .. } => assert_eq!(*dst, [438, 658, 404, 24]),
            other => panic!("{other:?}"),
        }
        match &recs[2] {
            BarDraw::Rect { dst, color, .. } => {
                assert_eq!(*dst, [440, 660, 200, 20]);
                assert_eq!(*color, [25, 102, 25, 127], "LimeGreen * 0.5");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn system_finds_the_nearest_tracked_boss_and_drops_it_when_it_dies() {
        let mut sys = BigProgressBarSystem::default();
        let mut npcs = vec![
            npc(4, 4, 100, 100, [100, 100, 50, 50], [125.0, 125.0]),
            npc(4, 4, 100, 100, [200, 200, 50, 50], [225.0, 225.0]),
            npc(4, 4, 100, 100, [300, 300, 50, 50], [325.0, 325.0]),
        ];
        npcs[2].active = false;
        sys.update(&view(), &npcs, &base_world(&no_reference));
        assert_eq!(sys.current, Some(BarSlot::Common));
        assert_eq!(sys.info.npc_index_to_aim_at, 1, "the nearest active boss");
        assert!(sys.info.show_text);
        npcs[1].active = false;
        sys.update(&view(), &npcs, &base_world(&no_reference));
        assert_eq!(sys.current, None, "the tracked boss is not valid any more: the bar is dropped");
        sys.update(&view(), &npcs, &base_world(&no_reference));
        assert_eq!(sys.info.npc_index_to_aim_at, 0, "the next frame finds the next boss");
        npcs[0].life = 40;
        sys.update(&view(), &npcs, &base_world(&no_reference));
        assert_eq!(sys.common.cache.life_current, 40.0, "the bar's cache follows the NPC");
    }

    #[test]
    fn npcs_outside_the_inflated_screen_and_pillars_outside_their_zone_are_not_tracked() {
        let mut sys = BigProgressBarSystem::default();
        let far = vec![npc(4, 4, 100, 100, [-6000, 0, 50, 50], [-5975.0, 25.0])];
        sys.update(&view(), &far, &base_world(&no_reference));
        assert_eq!(sys.current, None);
        let per_boss = vec![npc(517, 517, 100, 100, [100, 100, 50, 50], [125.0, 125.0])];
        sys.update(&view(), &per_boss, &base_world(&no_reference));
        assert_eq!(sys.current, None, "a solar pillar outside its combat zone is not tracked");
        assert!(sys.draw_records(&input(true), &|_h: i32| [40u32, 40u32], &measure6).is_empty());
    }

    #[test]
    fn system_routes_a_b1_bar_and_draws_its_head() {
        let reference = |t: i32, _s: SpawnKey| if t == 246 { 200 } else if t == 245 { 100 } else { 0 };
        let w = base_world(&reference);
        let mut sys = BigProgressBarSystem::default();
        let npcs = vec![npc(246, 246, 60, 200, [100, 100, 50, 50], [125.0, 125.0])];
        sys.update(&view(), &npcs, &w);
        assert_eq!(sys.current, Some(BarSlot::GolemHead));
        assert_eq!((sys.golem_head.cache.life_current, sys.golem_head.cache.life_max), (60.0, 300.0));
        let recs = sys.draw_records(&input(false), &|_h: i32| [40u32, 40u32], &measure6);
        assert_eq!(recs.len(), 5 + 3, "the system's show text is on by default");
        match &recs[4] {
            BarDraw::Sprite { tex, .. } => assert_eq!(*tex, BarTex::Head(5), "NpcHeadBoss[BossHeadTextures[246]]"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn system_tracks_a_pillar_in_its_zone_and_draws_the_shield_head() {
        let mut w = base_world(&no_reference);
        w.zone_solar = true;
        w.shield_solar = 25;
        w.shield_tower_max = 50;
        let mut sys = BigProgressBarSystem::default();
        let npcs = vec![npc(517, 517, 50, 100, [100, 100, 50, 50], [125.0, 125.0])];
        sys.update(&view(), &npcs, &w);
        assert_eq!(sys.current, Some(BarSlot::LunarPillar(PillarKind::Solar)));
        let recs = sys.draw_records(&input(false), &|_h: i32| [40u32, 40u32], &measure6);
        assert_eq!(recs.len(), 7 + 3, "the shield overload with the system's show text on (shield text: 10)");
        match &recs[6] {
            BarDraw::Sprite { tex, .. } => assert_eq!(*tex, BarTex::Head(27)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn system_draw_uses_its_own_show_text_flag() {
        let mut sys = BigProgressBarSystem::default();
        let npcs = vec![npc(4, 4, 100, 100, [100, 100, 50, 50], [125.0, 125.0])];
        sys.update(&view(), &npcs, &base_world(&no_reference));
        assert_eq!(sys.draw_records(&input(false), &|_h: i32| [40u32, 40u32], &measure6).len(), 5 + 3, "the system's flag is on by default");
        sys.toggle_show_text();
        assert_eq!(sys.draw_records(&input(true), &|_h: i32| [40u32, 40u32], &measure6).len(), 5);
    }
}
