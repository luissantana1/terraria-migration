//! Plan 72, 10a.5 (part 2): the HUD layers the client draws, starting with layer 25 (Resource Bars: the classic set, the breath
//! bubbles and the buff row). The inputs come from [`crate::hud_inputs`] (the snapshot and the frame's values); the text comes
//! from `trs_lang` (the labels of the bars, [`HudLabels`]); the client-kept values are [`HudState`] (`Main.buffAlpha`, the cursor
//! pulse, the button edges), which the user approved as UI-only client values (decision 22 of plan 70).

use trs_lang::manager::LanguageManager;
use trs_ui::inworld::{entity_health_bars, BarWorld, HealthBarReads, NpcBar};
use trs_world::light::Engine;
use trs_world::light::engine::GLOBAL_BRIGHTNESS;
use terraria_rs::content_sets::npc::IS_TOWN_SLIME;
use terraria_rs::sim::snapshot::{EntitySnap, SNAP_NPC};
use trs_present::npc_draw_boss::MouseTextPulse;
use trs_render::ui::{UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};
use trs_ui::cursor::{cursor_layer, CursorColor, CursorEnv, CursorOut, GamepadCursor};
use trs_ui::draw::Assets;
use trs_ui::invasion_bar::{invasion_progress, InvasionBarState, InvasionInput, InvasionStrings};
use crate::host_link::{HostBossFeed, HostSpawnKey};
use trs_ui::layer_draws::draw_layer_records;
use trs_ui::slot::SlotFrame;
use trs_ui::textdraw::FontId;
use trs_lang::data::Localization;
use trs_ui::inworld::{bars_layer_runs, builder_toggles, hotbar_layer, info_accessories, BarLabels, BuilderLabels, BuilderOut, BuilderUi, HotbarOut, HotbarState, InfoOut, InfoUi, ResourceSet};
use trs_ui::slot::SlotDrawError;
use trs_ui::layer_driver::ui_matrix;
use trs_ui::resource_bars_layer::resource_bars_layer;
use trs_ui::textdraw::{TextFonts, TextInput};

use terraria_rs::sim::snapshot::Snapshot;

use crate::hud_inputs::{bar_player, bars_ui, buff_flags, local_player, HotbarFrame, HudScreen};
use crate::info_inputs::{builder_gates, builder_status, info_player, info_world};
use crate::info_text::{info_other, InfoKept, InfoTexts};

/// `Main.mouseColor` at start-up (Main.cs 68135). The other value it takes, `selColor` (Main.cs 51439), is set only by a colour
/// picker; the client does not have one yet, so the default stands.
pub const DEFAULT_MOUSE_COLOR: [u8; 4] = [255, 50, 95, 255];

/// `Main.MouseBorderColor` at start-up (Main.cs 276: `Color(64, 64, 64, 64)`). The options screen sets another (10a.12).
pub const DEFAULT_MOUSE_BORDER: [u8; 4] = [64, 64, 64, 64];

/// The bars' strings from `trs_lang` (`LegacyInterface.0` "Life:", `LegacyInterface.2` "Mana", and the short units of
/// `Lang.LocalizedDuration`: `Misc.ShortDays`, `ShortHours`, `ShortMinutes`, `ShortSeconds`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudLabels {
    pub life: String,
    pub mana: String,
    pub days: String,
    pub hours: String,
    pub minutes: String,
    pub seconds: String,
}

/// The keys of [`HudLabels`], in field order.
pub const LABEL_KEYS: [&str; 6] = ["LegacyInterface.0", "LegacyInterface.2", "Misc.ShortDays", "Misc.ShortHours", "Misc.ShortMinutes", "Misc.ShortSeconds"];

impl HudLabels {
    /// Reads the six strings from the English tables. A missing key is an error (vanilla has every one of them).
    pub fn from_manager(m: &LanguageManager) -> Result<Self, String> {
        let get = |k: &str| m.get_text_value(k).map_err(|e| format!("{k}: {e:?}"));
        Ok(HudLabels {
            life: get(LABEL_KEYS[0])?,
            mana: get(LABEL_KEYS[1])?,
            days: get(LABEL_KEYS[2])?,
            hours: get(LABEL_KEYS[3])?,
            minutes: get(LABEL_KEYS[4])?,
            seconds: get(LABEL_KEYS[5])?,
        })
    }

    pub fn bar_labels(&self) -> BarLabels<'_> {
        BarLabels { life: &self.life, mana: &self.mana, days: &self.days, hours: &self.hours, minutes: &self.minutes, seconds: &self.seconds }
    }
}

/// The most ticks one frame steps the cursor colours by.
const MAX_STEPS: u64 = 600;

/// The client-kept values of the HUD layers. `buff_alpha` is `Main.buffAlpha` (zero until the first draw), `cursor` is the cursor
/// pulse (`Main.CursorColor`, one step per sim tick). `prev_left`/`prev_right` give the release edges.
pub struct HudState {
    pub buff_alpha: [f32; 44],
    pub cursor: CursorColor,
    /// `Main.mouseTextColor` (the pulse of the hotbar's text and the tooltips), stepped once per sim tick as the cursor is.
    pub mouse_text: MouseTextPulse,
    /// `Main.hotbarScale[10]` (client-kept, decision 24 of plan 70).
    pub hotbar: HotbarState,
    /// `accCritterGuideCounter`/`Number` and `accThirdEyeCounter`/`Number` (client-kept, advanced only when their line is drawn).
    pub info_kept: InfoKept,
    /// `invasionProgressDisplayLeft`, `alpha` and the report counter seen (the invasion bar's own state, as `trs_ui` defines it).
    pub invasion: InvasionBarState,
    /// `BigProgressBarSystem` (plan 72, 10a.7 item 3): the tracked boss bar, its info and the static `ShowText`.
    pub boss_bars: trs_ui::big_progress_bar::BigProgressBarSystem,
    /// `Main.destroyerHB` (plan 70 decision 17): the Destroyer's bar smoothing, moved 1/50 a frame towards its head.
    pub destroyer_hb: [f32; 2],
    last_tick: Option<u64>,
    prev_left: bool,
    prev_right: bool,
    /// The bars' draws that ran (for the exit line).
    pub bars_drawn: u64,
    /// The buff slot under the mouse this frame (`DrawBuffIcon`'s `num`), set by the resource bars layer (plan 72 round 4 item 4).
    pub buff_hover: Option<usize>,
    /// The one that was clicked with the right button in this frame (`TryRemovingBuff`); and the pointer is on one, so the click is not for the world.
    pub buff_remove: Option<usize>,
    pub on_buff: bool,
    /// `CommonResourceBarMethods.DrawLifeMouseOver` and `DrawManaMouseOver`: the numbers of the bar under the mouse.
    pub bar_text: Option<String>,
    /// `SmartCursorIsUsed` and `Player.hasRainbowCursor`, for the pointer's picture.
    pub smart_cursor: bool,
    pub rainbow_cursor: bool,
    /// The cursor of a controller, which the keyboard alone has in the world too (plan 86).
    pub gamepad_cursor: trs_ui::cursor::GamepadCursor,
    /// `Main.cursorOverride`, when the slot under the mouse asks for another pointer (`slot_clicks::cursor`).
    pub cursor_override: Option<i32>,
}

impl Default for HudState {
    fn default() -> Self {
        Self::new()
    }
}

impl HudState {
    pub fn new() -> Self {
        HudState { cursor_override: None, bar_text: None, buff_alpha: [0.0; 44], cursor: CursorColor::default(), mouse_text: MouseTextPulse::default(), hotbar: HotbarState::default(), info_kept: Default::default(), invasion: InvasionBarState::default(), boss_bars: Default::default(), destroyer_hb: [0.0; 2], last_tick: None, prev_left: false, prev_right: false, bars_drawn: 0, buff_hover: None, buff_remove: None, on_buff: false, smart_cursor: false, rainbow_cursor: false, gamepad_cursor: Default::default() }
    }

    /// One frame's tick: the cursor pulse steps once per new sim tick when linked (`sim_tick` is the latest tick), and once per
    /// frame when there is no link (`None`).
    pub fn tick(&mut self, sim_tick: Option<u64>) {
        let steps = match sim_tick {
            Some(t) => match self.last_tick.replace(t) {
                // Every tick since the last frame (step 11c); a new world's count can jump, so bounded.
                Some(last) => t.saturating_sub(last).min(MAX_STEPS),
                None => 1,
            },
            None => 1,
        };
        for _ in 0..steps {
            self.cursor.update(crate::look_settings::now().cursor);
            self.mouse_text.update();
        }
    }

    /// The buttons of this frame with `mouseLeftRelease` and `mouseRightRelease`: (left, right, left release, right release). Vanilla sets a
    /// release at the end of a frame to "the button is up" (Main.cs 53220-53235), so a new press is `left && left_release` on its first frame.
    /// (Until plan 72 10b-11 this was the let-go edge, and no such click ever fired.)
    pub fn buttons(&mut self, left: bool, right: bool) -> (bool, bool, bool, bool) {
        let out = (left, right, !self.prev_left, !self.prev_right);
        self.prev_left = left;
        self.prev_right = right;
        out
    }
}

/// `PlayerResourceSetsManager`'s keys (`PlayerResourcesSet` in config.json): "Default" is the classic set, "New" and "NewWithText" the
/// fancy classic one (vanilla's default is "New": the gold-framed hearts and star), the three "HorizontalBars" keys the bars with text
/// style 0, 1 and 2. An unknown key keeps the classic set (`BindTo`'s `SetActiveFromPreferences` ignores it).
pub fn resource_set_of(key: &str) -> ResourceSet {
    match key {
        "New" => ResourceSet::FancyClassic { with_text: false },
        "NewWithText" => ResourceSet::FancyClassic { with_text: true },
        "HorizontalBars" => ResourceSet::HorizontalBars { text_style: 0 },
        "HorizontalBarsWithText" => ResourceSet::HorizontalBars { text_style: 1 },
        "HorizontalBarsWithFullText" => ResourceSet::HorizontalBars { text_style: 2 },
        _ => ResourceSet::Classic,
    }
}

/// Layer 25 "Resource Bars" (`DrawInterface_25_ResourceBars`): the local player's bars, the breath and the buffs. Returns whether
/// the layer drew (false when there is no snapshot or no local player, or the player is spectating). The set is the classic one,
/// the default until the settings (10a.12) pick another.
pub fn draw_resource_bars(
    set: ResourceSet,
    state: &mut HudState,
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    labels: &BarLabels,
    snap: &Snapshot,
    screen: &HudScreen,
) -> Result<bool, UiError> {
    let Some((p, row)) = local_player(&snap.players, &snap.entities) else { return Ok(false) };
    if !bars_layer_runs(p.spectating) {
        return Ok(false);
    }
    let bp = bar_player(&p, &row);
    let flags = |t: i32| buff_flags(t);
    let ui = bars_ui(screen, &snap.world, &flags);
    // The buff text handlers (`BuffTextHandlers`) read owned projectile counts the snapshot does not carry (plan 70, 8c2a part 2):
    // no handler text yet.
    let no_handler = |_: i32| None;
    let out = resource_bars_layer(batch, assets, fonts, set, &bp, &ui, labels, &mut state.buff_alpha, &no_handler)?;
    state.buff_hover = out.buffs.and_then(|b| usize::try_from(b.hover_slot).ok());
    (state.buff_remove, state.on_buff) = out.buffs.map_or((None, false), |b| (b.remove_request, b.mouse_interface));
    state.bar_text = match out.hover {
        h if h.mana => Some(format!("{}/{}", bp.mana, bp.mana_max2)),
        h if h.life => Some(format!("{}/{}", bp.life, bp.life_max2)),
        _ => None,
    };
    state.bars_drawn += 1;
    Ok(true)
}

/// `DrawCursor`'s inputs for the frame (Main.cs 49096-49240). The hover code's `cursorOverride` is -1 (no hover code is ported yet,
/// plan 70 8e1); the smart cursor bit is the client's setting (off, owed to 10a.12 and the input layer); the rainbow cursor is
/// not in the snapshot (a known gap, 8e1a); the menu, the sun and moon grab and the camera tracking are client states off here.
pub fn cursor_env(state: &HudState, screen: &HudScreen, p: Option<&terraria_rs::sim::snapshot::PlayerSnap>, snap: &Snapshot) -> CursorEnv {
    let (dead, ghost, spectating) = match p {
        Some(p) => (p.dead != 0, p.ghost != 0, p.spectating),
        None => (false, false, -1),
    };
    CursorEnv {
        mouse: screen.mouse,
        cursor_override: state.cursor_override.unwrap_or(-1),
        smart: state.smart_cursor,
        housing: None,
        border: crate::look_settings::now().cursor_border,
        time_hourly: snap.world.global_time_wrapped_hourly,
        rainbow: state.rainbow_cursor,
        game_menu: false,
        grabbing_sun_moon: false,
        camera_tracking: false,
        dead,
        ghost,
        spectating,
        mouse_interface: false,
        gamepad: state.gamepad_cursor,
    }
}

/// Layer "Cursor" (`Main.DrawCursor`, the normal cursor path). The batch is opened here (LinearClamp under the UI matrix, as
/// vanilla's layer does). Returns whether the layer had a local player to draw for.
pub fn draw_cursor_layer(state: &HudState, batch: &mut UiBatch, assets: &Assets, screen: &HudScreen, snap: &Snapshot) -> Result<Option<CursorOut>, UiError> {
    let Some((p, _row)) = local_player(&snap.players, &snap.entities) else { return Ok(None) };
    let env = cursor_env(state, screen, Some(&p), snap);
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(screen.ui_scale)))?;
    let out = cursor_layer(batch, assets, &env, &state.cursor)?;
    batch.end()?;
    Ok(Some(out))
}

/// The title menu's pointer (`DrawMenu`: `DrawCursor(DrawThickCursor())`), at the menu's UI scale 1.
pub fn draw_menu_cursor(state: &HudState, batch: &mut UiBatch, assets: &Assets, screen: &HudScreen, grabbing_sun_moon: bool) -> Result<CursorOut, UiError> {
    let env = CursorEnv { game_menu: true, grabbing_sun_moon, ..cursor_env(&HudState::new(), screen, None, &Snapshot::default()) };
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(1.0)))?;
    let out = cursor_layer(batch, assets, &env, &state.cursor)?;
    batch.end()?;
    Ok(out)
}

/// Layer 30 "Hotbar" (`DrawInterface_30_Hotbar` = `Main.GUIHotbarDrawInner`): the selected name, the ten slots and the selected
/// overlay. The hover and click outputs are returned, not applied: the click (`changeItem`) waits for the senders (10a.6) and
/// `mouseInterface` for the input feedback (10a.11). The frame comes from [`crate::hud_inputs::hotbar_frame`].
pub fn draw_hotbar_layer(state: &mut HudState, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, frame: &HotbarFrame, screen: &HudScreen) -> Result<HotbarOut, SlotDrawError> {
    let input = frame.input();
    let text = TextInput { pulse: frame.frame.mouse_text_colour, mouse: [screen.mouse[0] as f32, screen.mouse[1] as f32], glyph_time: frame.glyph_time };
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(screen.ui_scale)))?;
    let out = hotbar_layer(batch, assets, fonts, &text, &frame.frame, &mut state.hotbar, &input)?;
    batch.end()?;
    Ok(out)
}

/// Where the info lines go: beside the map, or below the open inventory.
pub struct InfoPlace {
    pub inventory: bool,
    pub map_style: i32,
    /// `Main.mH`.
    pub mh: i32,
    pub equip_page: i32,
    /// `GetAmountOfExtraAccessorySlotsToShow`.
    pub extra_slots: i32,
}

/// Layer 28 "Info Accessories Bar" (`DrawInterface_28_InfoAccs` = `Main.DrawInfoAccs`): the info lines of the player's accessories.
/// `tiles` is the world's size (`Main.maxTilesX`, `maxTilesY`). The hover, the toggle click and the link points are returned in the
/// `InfoOut` and not applied (tooltips 8e1, the toggle click 10a.6, the link points 9, the input feedback 10a.11). `place` says where the
/// lines go.
pub fn draw_info_layer(state: &mut HudState, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, texts: &InfoTexts, snap: &Snapshot, screen: &HudScreen, tiles: [i32; 2], npc_name: &dyn Fn(i32) -> String, banners: Option<&crate::host_link::HostBanners>, place: &InfoPlace) -> Result<Option<InfoOut>, UiError> {
    let Some((p, row)) = local_player(&snap.players, &snap.entities) else { return Ok(None) };
    let ip = info_player(&p, &row);
    let w = info_world(&snap.world, tiles[0], tiles[1]);
    let ui = InfoUi {
        screen_width: screen.width,
        screen_height: screen.height,
        player_inventory: place.inventory,
        npc_chat_open: !snap.ui.chat().npc_chat_text().bytes.is_empty(),
        mouse_text_color: state.mouse_text.color,
        map_style: place.map_style,
        map_enabled: true,
        mouse: [screen.mouse[0] as i32, screen.mouse[1] as i32],
        ignore_mouse_interface: false,
        mouse_left: screen.mouse_left,
        mouse_left_release: screen.mouse_left_release,
        russian: false,
        // `ShouldDrawInfoIconsHorizontally`; `_cannotDrawAccessoriesHorizontally` is set with the equipment (Main.cs 42035).
        horizontal_icons: !(screen.height < 950 && place.extra_slots >= 2) && !(place.map_style == 1 && screen.height < 820) && !(place.map_style != 1 && screen.width < 855),
        mh: place.mh,
        equip_page: place.equip_page,
        npcs_icons_per_column: 100,
        npcs_icons_total: 0,
        mouse_text_taken: false,
    };
    let kept = std::cell::RefCell::new(std::mem::take(&mut state.info_kept));
    let other = |n: usize| info_other(texts, snap, &p, &row, &mut kept.borrow_mut(), n, npc_name, banners);
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(screen.ui_scale)))?;
    let out = info_accessories(batch, assets, fonts, &ip, &w, &ui, &texts.labels, &other);
    batch.end()?;
    state.info_kept = kept.into_inner();
    Ok(Some(out?))
}

/// Layer 31 "Builder Accessories Bar" (`DrawInterface_31_BuilderAccToggles` = `Main.DrawBuilderAccToggles(10, 77)`). Vanilla draws it only
/// with the inventory open (`playerInventory`, Main.cs 48434-48440); the client's inventory is not wired until 10a.6, so the
/// inventory is closed here and nothing is drawn. The open path's inputs (the toggle labels from `trs_lang`, the ruler line and grid
/// bits) are not passed yet: they belong to the inventory's wiring.
pub fn draw_builder_layer(batch: &mut UiBatch, assets: &Assets, snap: &Snapshot, screen: &HudScreen, inventory_open: bool, rulers: [bool; 2], labels: &BuilderLabels) -> Result<Option<BuilderOut>, UiError> {
    let Some((p, _row)) = local_player(&snap.players, &snap.entities) else { return Ok(None) };
    let status = builder_status(&p);
    let gates = builder_gates(&p);
    let ui = BuilderUi {
        player_inventory: inventory_open,
        mouse: [screen.mouse[0] as i32, screen.mouse[1] as i32],
        ignore_mouse_interface: false,
        mouse_left: screen.mouse_left,
        mouse_left_release: screen.mouse_left_release,
    };
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(screen.ui_scale)))?;
    let out = builder_toggles(batch, assets, [10.0, 77.0], &status, rulers[0], rulers[1], &gates, p.sign, &ui, labels);
    batch.end()?;
    Ok(Some(out?))
}

/// The invasion bar's strings (`Lang.inter[83..88]`, `DungeonDefenders2.InvasionProgressTitle`, `Game.WaveMessage`,
/// `Game.InvasionPoints`, `Game.WaveCleared`) from the loaded tables.
pub fn invasion_strings(loc: &Localization) -> Result<InvasionStrings, String> {
    let inter = &loc.legacy_values("inter").ok_or("no legacy interface table")?;
    let i = |k: usize| inter.get(k).cloned().ok_or_else(|| format!("LegacyInterface.{k} missing"));
    let key = |k: &str| loc.manager.get_text_value(k).map_err(|e| format!("{k}: {e:?}"));
    Ok(InvasionStrings {
        inter83: i(83)?,
        inter84: i(84)?,
        inter85: i(85)?,
        inter86: i(86)?,
        inter87: i(87)?,
        inter88: i(88)?,
        dd2_title: key("DungeonDefenders2.InvasionProgressTitle")?,
        wave_message: key("Game.WaveMessage")?,
        invasion_points: key("Game.InvasionPoints")?,
        wave_cleared: key("Game.WaveCleared")?,
    })
}

/// A slot frame for the layers that draw no slot (the invasion bar and the banners; `draw_layer_records` reads it for slots only).
pub fn no_slot_frame() -> SlotFrame {
    SlotFrame {
        selected_item: 0,
        hotbar: 0,
        has_override: false,
        inventory_back: [0; 4],
        mouse_text_colour: 0,
        ess_scale: 1.0,
        g_fade: 0,
        disco: [0; 3],
        new_and_shiny_override: false,
        lit: None,
        do_glowing_mouse_item_draw: false,
        owned_notification_projectiles: false,
        potion_delay: 0,
        potion_delay_time: 0,
        mana_potion_delay: 0,
        item_ticks: 0,
    }
}

/// Layer 37-ish "Invasion Progress Bars" (`DrawInvasionProgress` from the v59 invasion block). `mode` is `Main.invasionProgressMode`,
/// a client setting (10a.12): the caller passes 0 until the settings are read (the saved value is the real default).
pub fn draw_invasion_layer(state: &mut HudState, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, strings: &InvasionStrings, snap: &Snapshot, screen: &HudScreen, mode: i32) -> Result<(), String> {
    let v = &snap.ui.invasion;
    let input = InvasionInput {
        progress: v.progress,
        progress_max: v.progress_max,
        icon: v.icon,
        wave: v.wave,
        mode,
        near_invasion: v.near_invasion,
        report_counter: v.report_counter,
        game_paused: false,
        screen_width: screen.width,
        screen_height: screen.height,
    };
    let tex_size = |name: &str| {
        let s = assets.get(name).size;
        [s[0] as u32, s[1] as u32]
    };
    let measure = |s: &str| {
        let units: Vec<u16> = s.encode_utf16().collect();
        trs_ui::textdraw::measure(fonts, FontId::MouseText, &units)
    };
    let records = invasion_progress(&mut state.invasion, &input, strings, &tex_size, &measure);
    if records.is_empty() {
        return Ok(());
    }
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(screen.ui_scale))).map_err(|e| format!("{e:?}"))?;
    let drawn = draw_layer_records(batch, assets, fonts, &no_slot_frame(), &TextInput::default(), &records);
    batch.end().map_err(|e| format!("{e:?}"))?;
    drawn.map_err(|e| format!("{e:?}"))
}

/// Plan 72, 10a.7 item 3 (`BigBossProgressBar.Draw`, layer 15 after the invasion bar, when `HealthBarDrawSettings != 0`). The
/// NPC rows are the snapshot's by slot; the spawn keys, the reference maxima and the boss-world facts come from the boss feed
/// (`None` when the host sent no feed: no bar). The system is the port in `trs_ui`; its selection is a function of this tick's
/// inputs, so it runs each frame here (vanilla runs `Update` once per tick).
pub fn draw_boss_bars_layer(state: &mut HudState, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, snap: &Snapshot, feed: Option<&HostBossFeed>, screen: &HudScreen, settings: u8) -> Result<(), String> {
    use trs_ui::big_progress_bar::{draw_bar_records, BarDrawInput, BarTextures, BossNpcInput, BossWorld, ScreenView, SpawnKey, BOSS_BAR_SHEET, BOSS_HEAD_SHEETS};
    let Some(feed) = feed else { return Ok(()) };
    if settings == 0 {
        return Ok(());
    }
    let blank = BossNpcInput {
        active: false,
        net_id: 0,
        npc_type: 0,
        life: 0,
        life_max: 0,
        ai: [0.0; 4],
        local_ai: [0.0; 4],
        alpha: 0,
        hitbox: [0; 4],
        center: [0.0; 2],
        spawn: SpawnKey { scale: 1.0, players: 1, difficulty: 1.0 },
    };
    let mut npcs = vec![blank; feed.slots.len()];
    for e in snap.entities.iter().filter(|e| e.kind == SNAP_NPC) {
        let Some(slot) = usize::try_from(e.index).ok().and_then(|i| feed.slots.get(i).map(|s| (i, *s))) else { continue };
        let (i, slot) = slot;
        if !slot.active {
            continue;
        }
        let (w, h) = (e.width, e.height);
        npcs[i] = BossNpcInput {
            active: true,
            net_id: slot.net_id,
            npc_type: e.type_,
            life: e.life,
            life_max: e.life_max,
            ai: e.ai,
            local_ai: e.local_ai,
            alpha: e.alpha,
            hitbox: [e.x as i32, e.y as i32, w, h],
            center: [e.x + (w / 2) as f32, e.y + (h / 2) as f32],
            spawn: SpawnKey { scale: slot.spawn.scale, players: slot.spawn.players, difficulty: slot.spawn.difficulty },
        };
    }
    let zoom = screen.zoom;
    let tl = screen.camera; // the view's top left (`Effects::screen`)
    let view = ScreenView {
        screen_position: tl,
        screen_width: screen.width,
        screen_height: screen.height,
        player_center: match local_player(&snap.players, &snap.entities) {
            Some((_, r)) => [r.x + (r.width / 2) as f32, r.y + (r.height / 2) as f32],
            None => [0.0, 0.0],
        },
    };
    let (expert, _master) = crate::info_inputs::difficulty_flags(&snap.world);
    let good_world = snap.world.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_GET_GOOD_WORLD != 0;
    let moonlord = snap.world.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_DOWNED_MOONLORD != 0;
    let shield = |v: u16| i32::from(v);
    let reference = |t: i32, spawn: SpawnKey| feed.reference_life_max(t, host_spawn_key(spawn)).unwrap_or(0);
    let world = BossWorld {
        expert_mode: expert,
        brain_creepers: if good_world { 40 } else { 20 },
        eow_segments: if expert { 70 } else { 65 },
        deerclops_hostile: feed.deerclops_hostile,
        shield_solar: shield(snap.world.shield_strength_tower_solar),
        shield_nebula: shield(snap.world.shield_strength_tower_nebula),
        shield_vortex: shield(snap.world.shield_strength_tower_vortex),
        shield_stardust: shield(snap.world.shield_strength_tower_stardust),
        shield_tower_max: trs_present::npc_draw_boss::PillarShields::max_for(moonlord),
        zone_solar: feed.zone_solar,
        zone_nebula: feed.zone_nebula,
        zone_vortex: feed.zone_vortex,
        zone_stardust: feed.zone_stardust,
        reference_life_max: &reference,
    };
    state.boss_bars.update(&view, &npcs, &world);
    let heads: Vec<trs_ui::draw::Tex> = {
        use terraria_rs::item::modded::{all, FIRST_HEAD};
        let own = all().1.npcs.clone();
        BOSS_HEAD_SHEETS.iter().map(|n| assets.get(n)).chain((0..).zip(&own).map(|(n, m)| assets.get(&if m.boss && !m.head.is_empty() { format!("Images/NPC_Head_Boss_{}", FIRST_HEAD + n) } else { BOSS_HEAD_SHEETS[0].to_string() }))).collect()
    };
    let boss_bar = assets.get(BOSS_BAR_SHEET);
    state.boss_bars.show_text = crate::look_settings::now().boss_text;
    let input = BarDrawInput { screen_width: screen.width, screen_height: screen.height, show_text: state.boss_bars.show_text, head_index: 0, boss_bar_size: boss_bar.size, icon_size: [0, 0] };
    let head_size = |i: i32| usize::try_from(i).ok().and_then(|i| heads.get(i)).map_or([0, 0], |t| t.size);
    let measure = |s: &str| {
        let units: Vec<u16> = s.encode_utf16().collect();
        trs_ui::textdraw::measure(fonts, FontId::ItemStack, &units)
    };
    let records = state.boss_bars.draw_records(&input, &head_size, &measure);
    if records.is_empty() {
        return Ok(());
    }
    let textures = BarTextures { boss_bar, magic_pixel: assets.get("Images/MagicPixel") };
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(screen.ui_scale))).map_err(|e| format!("{e:?}"))?;
    let drawn = draw_bar_records(batch, fonts, &textures, &heads, &records);
    batch.end().map_err(|e| format!("{e:?}"))?;
    drawn.map_err(|e| format!("{e:?}"))
}

/// The host's spawn key as the bar system's (the same three values, bit for bit).
fn host_spawn_key(k: trs_ui::big_progress_bar::SpawnKey) -> HostSpawnKey {
    HostSpawnKey { scale: k.scale, players: k.players, difficulty: k.difficulty }
}

/// `HealthBarReads` over the client's light engine (`Lighting.Brightness`, `Lighting.GetColor`) and the native tile grid
/// (`Collision.CanHit(a, 1, 1, b, 1, 1)`, through `terraria_rs::npc::can_hit_points`, which reads the grid [`load_collision_grid`]
/// fills). With no light engine (`TRS_LIGHTING=0`) the world is fully lit: brightness 1 and white.
pub struct ClientBarReads<'a> {
    pub light: Option<&'a Engine>,
}

impl HealthBarReads for ClientBarReads<'_> {
    fn brightness(&self, x: i32, y: i32) -> f32 {
        match self.light {
            Some(e) => {
                let c = e.light(x, y);
                GLOBAL_BRIGHTNESS * (c[0] + c[1] + c[2]) / 3.0
            }
            None => 1.0,
        }
    }

    fn lighting(&self, tile: [i32; 2]) -> [u8; 4] {
        match self.light {
            Some(e) => {
                let c = e.light(tile[0], tile[1]);
                let k = GLOBAL_BRIGHTNESS * 255.0;
                let ch = |v: f32| ((v * k) as i32).clamp(0, 255) as u8;
                [ch(c[0]), ch(c[1]), ch(c[2]), 255]
            }
            None => [255; 4],
        }
    }

    fn can_hit(&self, a: [f32; 2], b: [f32; 2]) -> bool {
        terraria_rs::npc::can_hit_points(a[0], a[1], 1, 1, b[0], b[1], 1, 1).unwrap_or(false)
    }
}

/// One NPC row of the snapshot as the health bars read it (the v40 fields; `townNPC` is not in the snapshot: a named gap).
pub fn npc_bar_of(e: &EntitySnap) -> NpcBar {
    NpcBar {
        active: true,
        type_: e.type_,
        life: e.life,
        life_max: e.life_max,
        position: [e.x, e.y],
        width: e.width,
        height: e.height,
        gfx_off_y: e.gfx_offset_y,
        ai0: e.ai[0],
        scale: e.scale,
        show_life: e.show_life != 0,
        name_over: e.name_over,
        net_offset: e.net_offset,
        real_life: e.real_life,
        shimmer_transparency: e.shimmer_transparency,
        homeless: e.homeless != 0,
        show_indicator: e.show_indicator != 0,
        town_npc: false,
        town_slime: IS_TOWN_SLIME.get(e.type_) != 0,
    }
}

/// Layer 14 "Entity Health Bars" (`DrawInterface_14_EntityHealthBars`, keyboard path). The setting is `Main.HealthBarDrawSettings`,
/// 1 (above) until the settings (10a.12) read the saved value; expert mode is the snapshot's event bit. `grav_dir` is the local
/// player's `gravDir`. The gamepad lock-on plate and the player bars are named hooks in `trs_ui` (not drawn here).
pub fn draw_health_bars_layer(state: &mut HudState, batch: &mut UiBatch, assets: &Assets, snap: &Snapshot, screen: &HudScreen, grav_dir: f32, light: Option<&Engine>) -> Result<(), UiError> {
    let Some((p, row)) = local_player(&snap.players, &snap.entities) else { return Ok(()) };
    let (expert, _master) = crate::info_inputs::difficulty_flags(&snap.world);
    let mut npcs: Vec<NpcBar> = snap.entities.iter().filter(|e| e.kind == SNAP_NPC).map(npc_bar_of).collect();
    let (s, matrix) = crate::world_marks::world_screen(screen, grav_dir);
    let pv = trs_ui::inworld::PlayerView {
        position: [row.x, row.y],
        width: row.width,
        height: row.height,
        velocity: [row.velocity_x, row.velocity_y],
        shadow_pos2: [0.0; 2],
        ruler_line: false,
        ruler_grid: false,
        builder_ruler: 0,
        builder_grid: 0,
        spectating: p.spectating,
        dead: p.dead != 0,
    };
    let world = BarWorld { settings: 1, expert_mode: expert, time_hourly: snap.world.global_time_wrapped_hourly as f32 };
    let reads = ClientBarReads { light };
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(matrix))?;
    let dhb = entity_health_bars(batch, assets, &s, &pv, &mut npcs, &reads, world, state.destroyer_hb);
    batch.end()?;
    state.destroyer_hb = dhb?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud_inputs::NO_TIME_DISPLAY;

    #[test]
    fn label_keys_are_the_legacy_and_misc_names() {
        assert_eq!(LABEL_KEYS[0], "LegacyInterface.0");
        assert_eq!(LABEL_KEYS[1], "LegacyInterface.2");
        assert!(LABEL_KEYS[2..].iter().all(|k| k.starts_with("Misc.Short")));
    }

    #[test]
    fn the_cursor_pulse_steps_once_per_new_tick() {
        let mut s = HudState::new();
        s.tick(Some(5));
        let a = s.cursor.alpha;
        s.tick(Some(5));
        assert_eq!(s.cursor.alpha, a, "the same tick does not step");
        s.tick(Some(6));
        assert_ne!(s.cursor.alpha, a, "a new tick steps");
        let mut each = HudState::new();
        for t in 5..=9 {
            each.tick(Some(t));
        }
        s.tick(Some(9));
        assert_eq!(s.cursor.alpha, each.cursor.alpha, "a frame with several ticks steps each");
        let mut u = HudState::new();
        u.tick(None);
        u.tick(None);
        assert!(u.cursor.alpha > 0.6, "without a link each frame steps");
    }

    #[test]
    fn a_press_is_a_click_on_its_first_frame_only() {
        let mut s = HudState::new();
        assert_eq!(s.buttons(false, false), (false, false, true, true), "up: both releases are set");
        assert_eq!(s.buttons(true, false), (true, false, true, true), "the left press: a click");
        assert_eq!(s.buttons(true, false), (true, false, false, true), "held: no second click");
        assert_eq!(s.buttons(false, true), (false, true, false, true), "let go, and the right press is a click");
        assert_eq!(s.buttons(false, true), (false, true, true, false));
    }

    #[test]
    fn cursor_env_takes_the_local_player_and_the_world_timer() {
        let screen = HudScreen { width: 800, height: 600, camera: [0.0; 2], zoom: 1.0, ui_scale: 1.0, mouse: [40, 50], mouse_left: false, mouse_left_release: false, mouse_right: false, mouse_right_release: false, cursor_scale: 1.0 };
        let mut snap = Snapshot::default();
        snap.world.global_time_wrapped_hourly = 12.5;
        let mut p = terraria_rs::sim::snapshot::PlayerSnap::default();
        p.dead = 1;
        p.spectating = 2;
        let e = cursor_env(&HudState::new(), &screen, Some(&p), &snap);
        assert_eq!(e.mouse, [40, 50]);
        assert_eq!(e.cursor_override, -1);
        assert_eq!(e.border, DEFAULT_MOUSE_BORDER);
        assert!(e.dead && !e.ghost && e.spectating == 2);
        assert_eq!(e.time_hourly, 12.5);
        let none = cursor_env(&HudState::new(), &screen, None, &snap);
        assert!(!none.dead && none.spectating == -1);
    }

    #[test]
    fn the_no_time_table_is_sorted_and_unique() {
        assert!(NO_TIME_DISPLAY.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(NO_TIME_DISPLAY.len(), 124);
    }
}

#[cfg(test)]
mod bar_reads_tests {
    use super::*;

    /// With no light engine the world is fully lit (`TRS_LIGHTING=0`): brightness 1 and white at every tile.
    #[test]
    fn no_engine_is_fully_lit() {
        let r = ClientBarReads { light: None };
        assert_eq!(r.brightness(3, 4), 1.0);
        assert_eq!(r.lighting([3, 4]), [255, 255, 255, 255]);
    }

    /// A fresh engine has no presented light: brightness 0 and black (opaque) at every tile.
    #[test]
    fn fresh_engine_is_dark() {
        let e = Engine::new(1, 2, 3);
        let r = ClientBarReads { light: Some(&e) };
        assert_eq!(r.brightness(0, 0), 0.0);
        assert_eq!(r.lighting([0, 0]), [0, 0, 0, 255]);
    }
}

/// `Main.meleeBuff` (the buffs 71 and 73-79 of `Main.cs` 9107-9115): their hover has rarity -10.
pub fn melee_buff(t: i32) -> bool {
    t == 71 || (73..=79).contains(&t)
}

/// The hover of a buff icon (`DrawInterface_Resources_Buffs`, Main.cs 44098-44140): the name, the tooltip (`GetBuffTooltip`) and the
/// rarity. `expert` is `Main.expertMode`. `mana` is (`manaSickReduction`, `manaHeat`) from the hover facts frame (0x92), for the
/// percent suffixes of mana sickness (94) and mana burn (396).
pub fn buff_hover_text(loc: &trs_lang::data::Localization, buff_type: i32, expert: bool, mana: (f32, f32)) -> Option<(String, String, i32)> {
    if buff_type <= 0 {
        return None;
    }
    let name = loc.lang.buff_name(&loc.manager, buff_type).ok()?;
    let key = match (buff_type, expert) {
        (26, true) => Some("BuffDescription.WellFed_Expert"),
        (206, true) => Some("BuffDescription.WellFed2_Expert"),
        (207, true) => Some("BuffDescription.WellFed3_Expert"),
        _ => None,
    };
    let mut tip = match key {
        Some(k) => loc.manager.get_text_value(k).unwrap_or_default(),
        None => loc.lang.buff_description(&loc.manager, buff_type).ok()?,
    };
    // `Main.GetBuffTooltip` (Main.cs 44395-44411): the percent suffixes of mana sickness and mana burn.
    match buff_type {
        94 => tip = format!("{tip}{}%", (mana.0 * 100.0) as i32 + 1),
        396 => tip = format!("{tip}{}%", ((mana.1 * 100.0).ceil() as i32) - 100),
        _ => {}
    }
    Some((name, tip, if melee_buff(buff_type) { -10 } else { 0 }))
}

#[cfg(test)]
mod buff_hover_tests {
    use super::*;

    #[test]
    fn the_melee_buffs_are_the_vanilla_ids() {
        for t in [71, 73, 74, 75, 76, 77, 78, 79] {
            assert!(melee_buff(t), "{t}");
        }
        for t in [70, 72, 80, 26] {
            assert!(!melee_buff(t), "{t}");
        }
    }

    /// Real English (skipped without the install): the mana sickness and mana burn suffixes (Main.cs 44401 and 44407).
    #[test]
    fn the_mana_suffixes_come_from_the_hover_facts() {
        let Some(dir) = trs_assets::root::data_dir().map(|d| d.join("lang").join("en-US")) else { return };
        let Ok(loc) = trs_lang::data::load_english(&dir) else { return };
        let (_, a, _) = buff_hover_text(&loc, 94, false, (0.24, 1.0)).unwrap();
        assert!(a.ends_with("25%"), "{a}");
        let (_, b, _) = buff_hover_text(&loc, 396, false, (0.0, 1.25)).unwrap();
        assert!(b.ends_with("25%"), "{b}");
    }

    /// Real English (skipped without the install): buff 26 is Well Fed, whose expert tooltip is the `WellFed_Expert` text.
    #[test]
    fn well_fed_reads_the_expert_text_only_in_expert() {
        let Some(dir) = trs_assets::root::data_dir().map(|d| d.join("lang").join("en-US")) else { return };
        let Ok(loc) = trs_lang::data::load_english(&dir) else { return };
        let (name, plain, rare) = buff_hover_text(&loc, 26, false, (0.0, 1.0)).unwrap();
        let (_, expert, _) = buff_hover_text(&loc, 26, true, (0.0, 1.0)).unwrap();
        assert_eq!(name, "Well Fed");
        assert_eq!(rare, 0);
        assert_ne!(plain, expert);
        assert_eq!(expert, loc.manager.get_text_value("BuffDescription.WellFed_Expert").unwrap());
        assert!(buff_hover_text(&loc, 0, false, (0.0, 1.0)).is_none());
    }
}
