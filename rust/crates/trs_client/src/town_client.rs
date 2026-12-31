//! Plan 72, 10b-12c and 10b-13 (user decision 2026-12-23, no snapshot bump): the host's town feed (down-frame kind 0x95,
//! `csharp/common/PortDiag/TownFeed.cs`), what draws from it (layer 7's house banners, `Main.DrawNPCHousesInUI` on equipment page 1, the
//! NPC on the cursor of `DrawInterface_38_MouseCarriedObject`), and the client action up-frame (kind 0x93, `ClientActions.cs`).

use terraria_rs::player::{PlayerLocalCommand, PLAYER_LOCAL_CMD_HOUSE_ASSIGN, PLAYER_LOCAL_CMD_HOUSE_EVICT};
use trs_render::ui::{Dst, UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};
use trs_ui::dresser_window::{DresserEvent, DresserOut};
use trs_ui::draw::Assets;
use trs_ui::house_banners::{house_banners, BannerEvent, BannerInput, BannerNpc, TileProbe};
use trs_ui::layer_draws::LayerDraw;
use trs_ui::layer_driver::ui_matrix;

use crate::hud_inputs::HudScreen;

/// The feed's kind byte.
pub const TOWN_KIND: u8 = 0x95;
/// The client action frame's kind byte and its fixed size (the profile frame's).
pub const ACTION_KIND: u8 = 0x93;
pub const ACTION_BYTES: usize = crate::profile_actions::PROFILE_BYTES;

/// One NPC of the feed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TownNpc {
    pub slot: usize,
    pub homeless: bool,
    pub town: bool,
    pub type_: i32,
    pub home: [i32; 2],
    pub housing_category: i32,
    /// `TownNPCProfiles.GetHeadIndexSafe`.
    pub head: i32,
    /// `NPC.FullName`.
    pub name: String,
}

/// The town feed of one tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostTownFeed {
    /// `Player.TryOpeningFullscreenMap` ran this tick.
    pub open_map: bool,
    /// Counts the accepted assignments (modulo 256).
    pub accepted: u8,
    /// `Main.MapPylonTile`, `resetMapFull`, `mapFullscreenPos`, `mapFullscreenScale`, for the open.
    pub pylon_tile: [i16; 2],
    pub reset_map: bool,
    pub map_pos: [f32; 2],
    pub map_scale: f32,
    pub npcs: Vec<TownNpc>,
    /// The town room manager's rooms: NPC type, x, y.
    pub rooms: Vec<[i32; 3]>,
}

/// The settings that change how the game plays, and whether it stands still (client action 6). Read by `Host::settings`.
pub fn settings_action(s: &trs_ui::menu::MenuSettings, paused: bool) -> Vec<u8> {
    use trs_ui::menu::DoorOpeningPreference as Door;
    let on = [
        paused,
        s.auto_pause,
        s.hover_control_hold,
        s.auto_reuse_all_items,
        s.reversed_up_down_armor_set_bonuses,
        s.smart_cursor_toggle_mode,
        s.highlight_new_items,
        s.disable_quick_trash,
        s.disable_left_shift_trash_can,
        s.placement_preview,
        s.show_item_text,
        s.map_enabled,
        s.child_safety_disabled,
    ];
    let bits = on.iter().enumerate().fold(0u16, |b, (i, v)| b | u16::from(*v) << i);
    let door = match s.door_opening_preference {
        Door::Disabled => 0,
        Door::EnabledForGamepadOnly => 1,
        Door::EnabledForEverything => 2,
    };
    let mut b = vec![ACTION_KIND, 6];
    b.extend(bits.to_le_bytes());
    b.extend([door, s.invasion_progress_mode as u8]);
    b.resize(ACTION_BYTES, 0);
    b
}

/// Decodes a town feed payload. Refuses a wrong kind or version, and a short or over-long payload.
pub fn decode_town_feed(b: &[u8]) -> Result<HostTownFeed, String> {
    let mut at = 0usize;
    let mut take = |n: usize| -> Result<&[u8], String> {
        let s = b.get(at..at + n).ok_or_else(|| format!("town feed cut short at byte {at}"))?;
        at += n;
        Ok(s)
    };
    let u16_of = |s: &[u8]| u16::from_le_bytes([s[0], s[1]]);
    let i32_of = |s: &[u8]| i32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    let h = take(4)?;
    if h[0] != TOWN_KIND || h[1] != 1 {
        return Err(format!("town feed kind {:#x} version {}, want {TOWN_KIND:#x} version 1", h[0], h[1]));
    }
    let mut f = HostTownFeed { open_map: h[2] & 1 != 0, reset_map: h[2] & 2 != 0, accepted: h[3], ..Default::default() };
    f.pylon_tile = [u16_of(take(2)?) as i16, u16_of(take(2)?) as i16];
    f.map_pos = [f32::from_bits(i32_of(take(4)?) as u32), f32::from_bits(i32_of(take(4)?) as u32)];
    f.map_scale = f32::from_bits(i32_of(take(4)?) as u32);
    for _ in 0..u16_of(take(2)?) {
        let s = take(2)?;
        let (slot, flags) = (usize::from(s[0]), s[1]);
        let mut v = [0i32; 5];
        for x in &mut v {
            *x = i32_of(take(4)?);
        }
        let n = usize::from(u16_of(take(2)?));
        let name = String::from_utf8_lossy(take(n)?).into_owned();
        f.npcs.push(TownNpc { slot, homeless: flags & 1 != 0, town: flags & 2 != 0, type_: v[0], home: [v[1], v[2]], housing_category: v[3], head: v[4], name });
    }
    for _ in 0..u16_of(take(2)?) {
        f.rooms.push([i32_of(take(4)?), i32_of(take(4)?), i32_of(take(4)?)]);
    }
    if at != b.len() {
        return Err(format!("town feed is {} bytes, {at} read", b.len()));
    }
    Ok(f)
}

/// The chat send (action 1): the typed text, cut at the frame's size on a character boundary.
pub fn chat_action(text: &str) -> Vec<u8> {
    let mut n = text.len().min(ACTION_BYTES - 4);
    while !text.is_char_boundary(n) {
        n -= 1;
    }
    let mut b = vec![ACTION_KIND, 1];
    b.extend_from_slice(&(n as u16).to_le_bytes());
    b.extend_from_slice(&text.as_bytes()[..n]);
    b.resize(ACTION_BYTES, 0);
    b
}

/// The clothes window's writes to the player this frame (action 2); `None` when nothing changes. `now` are the six colours the host has or was sent.
pub fn clothes_action(out: &DresserOut, now: &[[u8; 4]; 6], pitch: f32) -> Option<Vec<u8>> {
    let mut b = vec![0u8; ACTION_BYTES];
    (b[0], b[1]) = (ACTION_KIND, 2);
    for e in &out.events {
        match e {
            DresserEvent::SetClothesColor { index, color } if now.get(usize::from(*index)).is_some_and(|c| c[..3] != color[..3]) => {
                b[2] |= 1;
                b[3] = *index;
                b[4..7].copy_from_slice(&color[..3]);
            }
            DresserEvent::CycleClothingStyle => b[2] |= 2,
            DresserEvent::CycleVoiceStyle { .. } => b[2] |= 4,
            DresserEvent::SetVoicePitch(p) if *p != pitch => {
                b[2] |= 8;
                b[8..12].copy_from_slice(&p.to_le_bytes());
            }
            _ => {}
        }
    }
    (b[2] != 0).then_some(b)
}

/// `NPCHeadID.Sets.HeadListOrder`.
const HEAD_LIST_ORDER: [i32; 81] = [
    0, 1, 72, 2, 63, 4, 59, 3, 64, 6, 74, 20, 69, 5, 73, 22, 55, 14, 60, 17, 65, 25, 61, 26, 56, 18, 78, 15, 77, 24, 79, 7, 57, 8, 62, 9, 75, 23, 70, 10,
    71, 12, 76, 19, 66, 13, 68, 16, 58, 11, 67, 21, 80, 45, 54, 39, 40, 41, 42, 43, 44, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 46, 49, 51, 48, 53,
    52, 47, 50,
];
/// `NPCHeadID.Sets.CannotBeDrawnInHousingUI`.
const NOT_IN_HOUSING_UI: [i32; 2] = [21, 80];

/// The client-kept state: `Main.mouseNPCIndex` and `mouseNPCType` (`None` is type -1; index -1 with type 0 is the housing query), and the last
/// accepted-assignment count.
#[derive(Default)]
pub struct TownClient {
    pub carried: Option<(i32, i32)>,
    accepted: Option<u8>,
    /// The head was picked up this frame (vanilla clears `mouseLeftRelease`, which the cursor layer reads later in the frame).
    picked: bool,
}

/// What a draw asks of the caller.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TownOut {
    pub hover: Option<String>,
    pub mouse_interface: bool,
    pub sounds: Vec<i32>,
    pub records: Vec<PlayerLocalCommand>,
}

fn record(kind: u16, ints: [i32; 3]) -> PlayerLocalCommand {
    PlayerLocalCommand { kind, reserved: 0, ints }
}

/// One icon of the housing page: the head, the NPC slot (-1 for the query) and its position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadIcon {
    pub head: i32,
    pub slot: i32,
    pub at: [i32; 2],
}

/// The icons of `Main.DrawNPCHousesInUI` (42887-43000) in draw order: one NPC per type and per head, `HeadListOrder`, columns to the left
/// when the next icon passes `screenHeight - 80`.
pub fn housing_icons(npcs: &[TownNpc], top: i32, screen: [i32; 2], scale: f32) -> Vec<HeadIcon> {
    let mut holders = [-1i32; 81];
    let mut types: Vec<i32> = Vec::new();
    for n in npcs {
        if types.contains(&n.type_) || n.head <= 0 || NOT_IN_HOUSING_UI.contains(&n.head) {
            continue;
        }
        if let Some(h) = holders.get_mut(n.head as usize).filter(|h| **h == -1) {
            *h = n.slot as i32;
            types.push(n.type_);
        }
    }
    let (mut dx, mut dy) = (0, 0);
    let mut out: Vec<HeadIcon> = Vec::new();
    for head in HEAD_LIST_ORDER {
        let slot = holders[head as usize];
        if head != 0 && slot == -1 {
            continue;
        }
        let row = (top as f32 + (out.len() as i32 * 56) as f32 * scale) as i32;
        let mut y = row + dy;
        if y > screen[1] - 80 {
            dx -= 48;
            dy -= y - top;
            y = row + dy;
        }
        out.push(HeadIcon { head, slot, at: [screen[0] - 92 + dx, y] });
    }
    out
}

impl TownClient {
    /// A new host tick: an accepted assignment drops the carried NPC with sound 12 (`TryMovingNPC`).
    pub fn tick(&mut self, feed: &HostTownFeed) -> Vec<i32> {
        let moved = self.accepted.is_some_and(|a| a != feed.accepted);
        self.accepted = Some(feed.accepted);
        if moved && self.carried.is_some_and(|c| c.0 >= 0) {
            self.carried = None;
            return vec![12];
        }
        Vec::new()
    }

    /// `DrawNPCHousesInUI(inventoryTop)`. `mouse_item_air`: `mouseItem.type == 0`. `lit`: the one with the highlight of the keyboard alone, yellow as a slot.
    pub fn draw_page(&mut self, batch: &mut UiBatch, assets: &Assets, feed: &HostTownFeed, s: &HudScreen, top: i32, back_colour: [u8; 4], query: &str, mouse_item_air: bool, lit: Option<usize>) -> Result<TownOut, UiError> {
        const SCALE: f32 = 0.85;
        let mut out = TownOut::default();
        let m = [s.mouse[0] as i32, s.mouse[1] as i32];
        let x0 = s.width - 92;
        out.mouse_interface = m[0] > x0 && m[0] < (x0 as f32 + 56.0 * SCALE) as i32 && m[1] > top && m[1] < (top as f32 + 448.0 * SCALE) as i32;
        // The hit box is `InventoryBack`'s size.
        let cell = assets.get("Images/Inventory_Back").size.map(|v| v as f32 * SCALE);
        let back = assets.get("Images/Inventory_Back11");
        for (n, i) in housing_icons(&feed.npcs, top, [s.width, s.height], SCALE).into_iter().enumerate() {
            let [x, y] = i.at;
            let npc = feed.npcs.iter().find(|n| n.slot as i32 == i.slot);
            if m[0] >= x && m[0] as f32 <= x as f32 + cell[0] && m[1] >= y && m[1] as f32 <= y as f32 + cell[1] {
                out.mouse_interface = true;
                if mouse_item_air {
                    out.hover = Some(npc.map_or_else(|| query.to_string(), |n| n.name.clone()));
                    if s.mouse_left && s.mouse_left_release && !self.picked {
                        out.sounds.push(12);
                        self.carried = Some(npc.map_or((-1, 0), |n| (i.slot, n.type_)));
                        self.picked = true;
                    }
                }
            }
            let at = [x as f32, y as f32];
            let (back, back_colour) = if lit == Some(n) { (assets.get("Images/Inventory_Back14"), [255; 4]) } else { (back, back_colour) };
            batch.draw(back.id, back.size, None, Dst::Pos(at), back_colour, 0.0, [0.0; 2], [SCALE; 2], 0, 0.0)?;
            let head = assets.get(&format!("Images/NPC_Head_{}", i.head));
            let [w, h] = head.size.map(|v| v as f32);
            let big = w.max(h);
            let scale = if big > 36.0 { 36.0 / big } else { 1.0 };
            batch.draw(head.id, head.size, None, Dst::Pos([at[0] + 26.0 * SCALE, at[1] + 26.0 * SCALE]), [255; 4], 0.0, [w / 2.0, h / 2.0], [scale; 2], 0, 0.0)?;
        }
        Ok(out)
    }

    /// The NPC part of `DrawInterface_38_MouseCarriedObject`. `mouse_world` is the pointer in world pixels.
    pub fn draw_carried(&mut self, batch: &mut UiBatch, assets: &Assets, feed: &HostTownFeed, s: &HudScreen, inventory_open: bool, mouse_item_air: bool, mouse_world: [f32; 2]) -> Result<TownOut, UiError> {
        let mut out = TownOut::default();
        let picked = std::mem::take(&mut self.picked);
        // A closed inventory or a carried item ends it (`DrawInterface_24_InterfaceLogic2`, 46121).
        if !inventory_open || !mouse_item_air {
            self.carried = None;
        }
        let Some((slot, type_)) = self.carried else { return Ok(out) };
        let npc = feed.npcs.iter().find(|n| slot >= 0 && n.slot as i32 == slot && n.type_ == type_);
        if slot >= 0 && npc.is_none() {
            self.carried = Some((-1, 0));
        }
        let head = assets.get(&format!("Images/NPC_Head_{}", npc.map_or(0, |n| n.head)));
        let k = s.cursor_scale;
        let at = [0, 1].map(|a| s.mouse[a] as f32 + 26.0 * k - head.size[a] as f32 * 0.5 * k);
        batch.draw(head.id, head.size, None, Dst::Pos(at), [255; 4], 0.0, [0.0; 2], [k; 2], 0, 0.0)?;
        out.mouse_interface = true;
        if s.mouse_right && s.mouse_right_release {
            out.sounds.push(12);
            self.carried = None;
        }
        if s.mouse_left && s.mouse_left_release && !picked {
            // The click after a right click of the same frame still reads the NPC in vanilla (type -1: neither branch acts).
            if self.carried.is_some() {
                let tile = mouse_world.map(|v| (v / 16.0) as i32);
                out.records.push(record(PLAYER_LOCAL_CMD_HOUSE_ASSIGN, [tile[0], tile[1], npc.map_or(-1, |n| n.slot as i32)]));
            }
        }
        Ok(out)
    }
}

/// Layer 7 (`DrawNPCHousesInWorld`): the banners in the world batch, their hover text and the right-click eviction. `reserved` is
/// `Game.ReservedForNPC` with its `{0}`.
#[allow(clippy::too_many_arguments)]
pub fn draw_banners(
    batch: &mut UiBatch,
    assets: &Assets,
    feed: &HostTownFeed,
    s: &HudScreen,
    grav_dir: f32,
    equip_page: i32,
    reserved: &str,
    tile: &dyn Fn(i32, i32) -> TileProbe,
    light: &dyn Fn(i32, i32) -> [u8; 4],
) -> Result<TownOut, UiError> {
    let mut out = TownOut::default();
    if equip_page != 1 {
        return Ok(out);
    }
    let banner_size = assets.get("Images/UI/House_Banner").size.map(|v| v as i32);
    if banner_size == [0, 0] {
        return Ok(out);
    }
    let rows = 1 + feed.npcs.iter().map(|n| n.slot).max().unwrap_or(0);
    let none = BannerNpc { active: false, town_npc: false, homeless: true, home_tile_x: 0, home_tile_y: 0, npc_type: 0, housing_category: 0, head_index: 0, head_size: [0, 0] };
    let mut npcs = vec![none; rows];
    for n in &feed.npcs {
        npcs[n.slot] = BannerNpc {
            active: true,
            town_npc: n.town,
            homeless: n.homeless,
            home_tile_x: n.home[0],
            home_tile_y: n.home[1],
            npc_type: n.type_,
            housing_category: n.housing_category,
            head_index: n.head,
            head_size: assets.get(&format!("Images/NPC_Head_{}", n.head)).size.map(|v| v as i32),
        };
    }
    let zoom = s.zoom.max(0.01);
    let occupants = |x: i32, y: i32| feed.rooms.iter().filter(|r| r[1] == x && r[2] == y).map(|r| r[0]).collect::<Vec<i32>>();
    let o = house_banners(&BannerInput {
        equip_page,
        npcs_icons_display: false,
        using_gamepad: false,
        screen_position: s.camera,
        screen_height: (s.height as f32 / zoom) as i32,
        grav_dir,
        // The game-scale layer reads the mouse under the world zoom (`PlayerInput.SetZoom_MouseInWorld`).
        mouse: [(s.mouse[0] as f32 / zoom) as i32, (s.mouse[1] as f32 / zoom) as i32],
        mouse_right: s.mouse_right,
        mouse_right_release: s.mouse_right_release,
        housing_cursor: None,
        banner_size,
        npcs: &npcs,
        occupants: &occupants,
        tile,
        light,
    });
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(zoom)))?;
    let drawn = o.draws.iter().try_for_each(|d| match d {
        LayerDraw::Sprite { tex, src, pos, color, rotation, origin, scale, effects } => {
            let t = assets.get(tex);
            batch.draw(t.id, t.size, *src, Dst::Pos(*pos), *color, *rotation, *origin, *scale, *effects, 0.0)
        }
        _ => Ok(()),
    });
    batch.end()?;
    drawn?;
    for e in o.events {
        match e {
            BannerEvent::MouseText { npc_index, reserved: r, .. } => {
                let name = feed.npcs.iter().find(|n| n.slot == npc_index).map_or("", |n| &n.name);
                out.hover = Some(if r { reserved.replace("{0}", name) } else { name.to_string() });
            }
            BannerEvent::KickOut { npc_index } => out.records.push(record(PLAYER_LOCAL_CMD_HOUSE_EVICT, [npc_index as i32, 0, 0])),
            BannerEvent::PlaySound(n) => out.sounds.push(n),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npc(slot: usize, type_: i32, head: i32) -> TownNpc {
        TownNpc { slot, type_, head, town: true, name: format!("N{slot}"), ..Default::default() }
    }

    #[test]
    fn the_feed_reads_back() {
        let mut b = vec![TOWN_KIND, 1, 3, 9, 0xFF, 0xFF, 5, 0];
        for v in [1.5f32, 2.5, 4.0] {
            b.extend(v.to_le_bytes());
        }
        b.extend([1, 0, 7, 3]);
        for v in [17i32, 100, 200, 1, 2] {
            b.extend(v.to_le_bytes());
        }
        b.extend([2, 0, b'A', b'b', 1, 0]);
        for v in [17i32, 100, 201] {
            b.extend(v.to_le_bytes());
        }
        let f = decode_town_feed(&b).unwrap();
        assert_eq!((f.open_map, f.reset_map, f.accepted, f.pylon_tile, f.map_pos, f.map_scale), (true, true, 9, [-1, 5], [1.5, 2.5], 4.0));
        assert_eq!(f.npcs, vec![TownNpc { slot: 7, homeless: true, town: true, type_: 17, home: [100, 200], housing_category: 1, head: 2, name: "Ab".into() }]);
        assert_eq!(f.rooms, vec![[17, 100, 201]]);
        assert!(decode_town_feed(&b[..b.len() - 1]).is_err());
        b.push(0);
        assert!(decode_town_feed(&b).is_err());
    }

    #[test]
    fn the_icons_follow_the_head_order_and_wrap() {
        let npcs = [npc(4, 18, 3), npc(2, 17, 2), npc(9, 17, 5), npc(1, 22, 1), npc(3, 400, 21)];
        let i = housing_icons(&npcs, 174, [800, 600], 0.85);
        assert_eq!(i.iter().map(|i| (i.head, i.slot)).collect::<Vec<_>>(), vec![(0, -1), (1, 1), (2, 2), (3, 4)], "one per type; head 21 is never drawn");
        assert_eq!(i.iter().map(|i| i.at).collect::<Vec<_>>(), vec![[708, 174], [708, 221], [708, 269], [708, 316]]);
        let i = housing_icons(&npcs, 174, [800, 340], 0.85);
        assert_eq!(i.iter().map(|i| i.at).collect::<Vec<_>>(), vec![[708, 174], [708, 221], [660, 174], [660, 221]]);
    }

    #[test]
    fn an_accepted_assignment_drops_the_npc() {
        let mut t = TownClient { carried: Some((3, 17)), ..Default::default() };
        let f = |accepted| HostTownFeed { accepted, ..Default::default() };
        assert!(t.tick(&f(5)).is_empty(), "the first count is the start value");
        assert!(t.carried.is_some());
        assert_eq!(t.tick(&f(6)), vec![12]);
        assert_eq!(t.carried, None);
    }

    #[test]
    fn the_chat_frame_cuts_on_a_character() {
        let b = chat_action(&"é".repeat(600));
        assert_eq!((b.len(), u16::from_le_bytes([b[2], b[3]])), (ACTION_BYTES, 1020));
        assert_eq!(&chat_action("/roll")[..9], b"\x93\x01\x05\x00/roll");
    }

    #[test]
    fn only_a_changed_colour_is_sent() {
        let now = [[1, 2, 3, 255]; 6];
        let ev = |color| DresserOut { events: vec![DresserEvent::SetClothesColor { index: 2, color }], ..Default::default() };
        assert_eq!(clothes_action(&ev([1, 2, 3, 255]), &now, 0.0), None);
        assert_eq!(clothes_action(&ev([9, 2, 3, 255]), &now, 0.0).unwrap()[..7], [ACTION_KIND, 2, 1, 2, 9, 2, 3]);
    }
}
