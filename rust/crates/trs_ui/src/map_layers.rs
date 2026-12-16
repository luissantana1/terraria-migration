//! The pings and the small map layers (plan 70, 8f1b): `Map/PingMapLayer.cs` (1-62) with `Main.TriggerPing` (57800-57811),
//! `Map/MapIconOverlay.cs` (1-24), `Map/IMapLayer.cs`, `Map/SpawnMapLayer.cs`, `Map/TeamBasedSpawnMapLayer.cs`,
//! `Map/BossBagMapLayer.cs` and `Map/DigtoiseMapLayer.cs`. Every layer draws through `MapOverlayDrawContext` (8f1a) and sets the
//! hover text (`ref string text`) as an out value; the mouse text is drawn by the caller (8e1b).
//!
//! Pings are LOCAL only (a named gap: the relay to the other players is step 13). `trigger_ping` adds the ping to the client's list
//! and reports the send as an out event (`Some(position)` when `netMode == 1`), never performed here. No command kind, input bit,
//! snapshot field, CALL op or ABI change.
//!
//! Client-kept UI state (not in the snapshot): `PingState`, the ping list (`SlotVector<Ping>(100)` in vanilla). A ping keeps its
//! position and the time it was added (`DateTime.Now` in vanilla: here the caller's `now` in seconds, a clock input). Its slot is
//! the lowest free index (as the sky's `SlotVector` port); the draw order of the pings is this slot order, and the vanilla
//! enumeration order is an open point (as in `sky_ambient.rs`).
//!
//! Caller inputs (managed or snapshot values, read by the caller): the spawn tiles (`Main.spawnTileX`, `spawnTileY`), the local
//! player's bed spawn (`SpawnX`, `SpawnY`), `Main.teamBasedSpawnsSeed`, the team's extra spawn point
//! (`ExtraSpawnPointManager.TryGetExtraSpawnPointForTeam`), the boss-bag world items (active, `ItemID.Sets.BossBag`, with the
//! item's centre, name and map icon when ready), and the local player's projectile of the Digtoise types 1098 and 1123 (the first
//! match in slot order, `projectile.Bottom` and `spriteDirection`). The localized hover texts are caller inputs too.
//!
//! Gap: `BossBagMapLayer` calls `Main.instance.LoadItem(type)` before each request. That load is the caller's (this layer only
//! reads the icon the caller gives).

use trs_render::ui::{UiBatch, UiError};

use crate::draw::Assets;
use crate::map_overlay::{MapOverlayDrawContext, SpriteFrame};
use crate::map_pylons::{draw_pylon_layer, PylonOut, PylonsIn};
use crate::style::Alignment;

/// `TextureAssets.MapPing` (`Images\UI\MapPing`, Initializers/AssetInitializer.cs 945): a 1 by 5 sheet of ping frames.
pub const MAP_PING: &str = "Images/UI/MapPing";
/// `TextureAssets.SpawnPoint` (`Images\UI\SpawnPoint`, 943).
pub const SPAWN_POINT: &str = "Images/UI/SpawnPoint";
/// `TextureAssets.SpawnBed` (`Images\UI\SpawnBed`, 944).
pub const SPAWN_BED: &str = "Images/UI/SpawnBed";
/// `TextureAssets.Extra[282]` (`Images\Extra_282`): the team spawn, a 6 by 1 sheet by team.
pub const TEAM_SPAWN: &str = "Images/Extra_282";
/// `TextureAssets.Extra[305]` (`Images\Extra_305`): the Digtoise marker, a 2 by 1 sheet by facing.
pub const DIGTOISE: &str = "Images/Extra_305";

/// `PingMapLayer.PING_DURATION_IN_SECONDS` (15.0).
pub const PING_DURATION_SECONDS: f64 = 15.0;
/// `PingMapLayer.PING_FRAME_RATE` (10.0): the frame changes every 0.1 s.
pub const PING_FRAME_RATE: f64 = 10.0;
/// `new SlotVector<Ping>(100)`: the capacity. A full list drops the new ping (`Add` checks `Count != Capacity`).
pub const PING_CAPACITY: usize = 100;
/// `Main.netMode` of a client (`netMode == 1`): the ping is sent to the server.
pub const NET_MODE_CLIENT: i32 = 1;

/// One ping (`PingMapLayer.Ping`): the world position and the time it was added, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ping {
    pub position: [f32; 2],
    pub time: f64,
}

/// The client-kept ping list (`PingMapLayer._pings`): slots of `PING_CAPACITY`, the lowest free slot is used first.
#[derive(Clone, Debug, PartialEq)]
pub struct PingState {
    slots: Vec<Option<Ping>>,
}

impl Default for PingState {
    fn default() -> Self {
        PingState { slots: vec![None; PING_CAPACITY] }
    }
}

impl PingState {
    pub fn new() -> Self {
        PingState::default()
    }

    /// `Count`: the pings held.
    pub fn count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    /// `PingMapLayer.Add(position)`: adds the ping when the list is not full (`Count != Capacity`). Returns whether it was added.
    pub fn add(&mut self, position: [f32; 2], now: f64) -> bool {
        match self.slots.iter().position(|s| s.is_none()) {
            Some(i) => {
                self.slots[i] = Some(Ping { position, time: now });
                true
            }
            None => false,
        }
    }

    /// `PingMapLayer.Clear()`.
    pub fn clear(&mut self) {
        for s in self.slots.iter_mut() {
            *s = None;
        }
    }
}

/// `Main.TriggerPing(position)` (Main.cs 57800-57811) for a client (`dedServ` false): the ping is added to the local list, and
/// the send to the server is the out event `Some(position)` when `net_mode` is the client's (1). Returns the send, if any.
pub fn trigger_ping(state: &mut PingState, position: [f32; 2], now: f64, net_mode: i32) -> Option<[f32; 2]> {
    state.add(position, now);
    if net_mode == NET_MODE_CLIENT {
        Some(position)
    } else {
        None
    }
}

/// `PingMapLayer.Draw` (PingMapLayer.cs 26-47): each ping is drawn at its map position with the frame of its age
/// (`(int)(age * 10) % 5`), centred, and removed after it has been drawn once its age is over 15 s.
pub fn draw_ping_layer(batch: &mut UiBatch, assets: &Assets, ctx: &MapOverlayDrawContext, state: &mut PingState, now: f64) -> Result<(), UiError> {
    let tex = assets.get(MAP_PING);
    for slot in state.slots.iter_mut() {
        let Some(ping) = *slot else { continue };
        let total = now - ping.time;
        let num = (total * PING_FRAME_RATE) as i32;
        let row = (num % 5) as u8 as i32;
        ctx.draw(batch, tex, ping.position, SpriteFrame::at(1, 5, 0, row), Alignment::CENTER)?;
        if total > PING_DURATION_SECONDS {
            *slot = None;
        }
    }
    Ok(())
}

/// `SpawnMapLayer` inputs: the world spawn tile, the local player's bed spawn, the team seed flag, and the hover texts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnIn<'a> {
    /// `Main.spawnTileX`, `Main.spawnTileY`.
    pub spawn_tile: [i32; 2],
    /// `localPlayer.SpawnX`, `localPlayer.SpawnY` (`SpawnX` of -1 means no bed).
    pub player_spawn: [i32; 2],
    /// `Main.teamBasedSpawnsSeed`: the world spawn point is not drawn when set.
    pub team_based_spawns_seed: bool,
    /// `Language.GetTextValue("UI.SpawnPoint")` and `("UI.SpawnBed")`.
    pub spawn_point_text: &'a str,
    pub spawn_bed_text: &'a str,
}

/// `SpawnMapLayer.Draw` (SpawnMapLayer.cs 102-115): the world spawn point (unless team spawns) and the bed, bottom aligned.
pub fn draw_spawn_layer(batch: &mut UiBatch, assets: &Assets, ctx: &MapOverlayDrawContext, input: &SpawnIn, text: &mut Option<String>) -> Result<(), UiError> {
    // position = (SpawnX + 0.5, SpawnY); position2 = (spawnTileX + 0.5, spawnTileY).
    let bed = [input.player_spawn[0] as f32 + 0.5, input.player_spawn[1] as f32];
    let point = [input.spawn_tile[0] as f32 + 0.5, input.spawn_tile[1] as f32];
    if !input.team_based_spawns_seed && ctx.draw(batch, assets.get(SPAWN_POINT), point, SpriteFrame::new(1, 1), Alignment::BOTTOM)?.is_mouse_over {
        *text = Some(input.spawn_point_text.to_string());
    }
    if input.player_spawn[0] != -1 && ctx.draw(batch, assets.get(SPAWN_BED), bed, SpriteFrame::new(1, 1), Alignment::BOTTOM)?.is_mouse_over {
        *text = Some(input.spawn_bed_text.to_string());
    }
    Ok(())
}

/// `TeamBasedSpawnMapLayer` inputs: the seed flag, the local team, the team's extra spawn point (`None` when there is none), and
/// the hover text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TeamSpawnIn<'a> {
    pub team_based_spawns_seed: bool,
    /// `localPlayer.team`.
    pub team: i32,
    /// `ExtraSpawnPointManager.TryGetExtraSpawnPointForTeam(team, out point)`: the point, or `None` (no draw).
    pub spawn_point: Option<[i32; 2]>,
    /// `Language.GetTextValue("UI.TeamSpawnPoint")`.
    pub text: &'a str,
}

/// `TeamBasedSpawnMapLayer.Draw` (23-38): the team's spawn point, the frame of the team (column `team`), bottom aligned.
pub fn draw_team_spawn_layer(batch: &mut UiBatch, assets: &Assets, ctx: &MapOverlayDrawContext, input: &TeamSpawnIn, text: &mut Option<String>) -> Result<(), UiError> {
    if !input.team_based_spawns_seed {
        return Ok(());
    }
    if let Some(p) = input.spawn_point {
        let pos = [p[0] as f32, p[1] as f32];
        let frame = SpriteFrame::at(6, 1, input.team as u8 as i32, 0);
        if ctx.draw(batch, assets.get(TEAM_SPAWN), pos, frame, Alignment::BOTTOM)?.is_mouse_over {
            *text = Some(input.text.to_string());
        }
    }
    Ok(())
}

/// One boss-bag world item the caller passes (active, a boss bag: in slot order).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossBagItem<'a> {
    /// `worldItem.Center` (world pixels).
    pub center: [f32; 2],
    /// `worldItem.Name` (the hover text).
    pub name: &'a str,
    /// The item's map icon, when `ItemMapIconRenderer.RequestAndTryGet` has it (the asset name); `None` draws nothing.
    pub icon: Option<&'a str>,
}

/// `BossBagMapLayer.Draw` (BossBagMapLayer.cs 148-162): each boss-bag item with its icon drawn at its tile centre, centred.
pub fn draw_boss_bag_layer(batch: &mut UiBatch, assets: &Assets, ctx: &MapOverlayDrawContext, items: &[BossBagItem], text: &mut Option<String>) -> Result<(), UiError> {
    for item in items {
        let Some(icon) = item.icon else { continue };
        // ToTileCoordinates: (int)X >> 4, (int)Y >> 4; then + (0.5, 0.5).
        let tx = (item.center[0] as i32) >> 4;
        let ty = (item.center[1] as i32) >> 4;
        let pos = [tx as f32 + 0.5, ty as f32 + 0.5];
        if ctx.draw(batch, assets.get(icon), pos, SpriteFrame::new(1, 1), Alignment::CENTER)?.is_mouse_over {
            *text = Some(item.name.to_string());
        }
    }
    Ok(())
}

/// The local player's Digtoise projectile (the first match in slot order, caller's scan).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DigtoiseProjectile {
    /// `projectile.Bottom` (world pixels).
    pub bottom: [f32; 2],
    /// `projectile.spriteDirection`.
    pub sprite_direction: i32,
}

/// `DigtoiseMapLayer` inputs: the projectile (`None` when there is none) and the hover text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DigtoiseIn<'a> {
    pub projectile: Option<DigtoiseProjectile>,
    /// `Language.GetTextValue("UI.Digtoise")`.
    pub text: &'a str,
}

/// `DigtoiseMapLayer.Draw` (DigtoiseMapLayer.cs 174-191): the marker at the projectile's bottom (in tiles, plus 0.5 on x), the
/// frame column 1 when facing left (`spriteDirection <= 0`), bottom aligned.
pub fn draw_digtoise_layer(batch: &mut UiBatch, assets: &Assets, ctx: &MapOverlayDrawContext, input: &DigtoiseIn, text: &mut Option<String>) -> Result<(), UiError> {
    let Some(p) = input.projectile else { return Ok(()) };
    let pos = [p.bottom[0] / 16.0 + 0.5, p.bottom[1] / 16.0];
    let column = if p.sprite_direction <= 0 { 1 } else { 0 };
    if ctx.draw(batch, assets.get(DIGTOISE), pos, SpriteFrame::at(2, 1, column, 0), Alignment::BOTTOM)?.is_mouse_over {
        *text = Some(input.text.to_string());
    }
    Ok(())
}

/// One layer of the overlay, with its per-frame inputs (`IMapLayer`).
pub enum MapLayer<'a> {
    Ping(&'a mut PingState),
    Spawn(SpawnIn<'a>),
    TeamSpawn(TeamSpawnIn<'a>),
    BossBag(&'a [BossBagItem<'a>]),
    Digtoise(DigtoiseIn<'a>),
    /// The teleport pylons (`TeleportPylonsMapLayer`, 8f2f, `map_pylons.rs`); its out values are in `MapIconOverlay::pylons`.
    Pylons(PylonsIn<'a>),
}

/// `MapIconOverlay` (MapIconOverlay.cs 68-85): the layers in order, over one context. The clip, the scales, the alpha
/// (`alpha / 255`), the mouse and the screen are the caller's view values. The hover text is `text`.
/// `pylons` holds the out values of the pylon layer of the last `draw` (reset at each draw).
pub struct MapIconOverlay<'a> {
    pub layers: Vec<MapLayer<'a>>,
    pub pylons: PylonOut,
}

impl<'a> MapIconOverlay<'a> {
    pub fn new() -> Self {
        MapIconOverlay { layers: Vec::new(), pylons: PylonOut::default() }
    }

    /// `AddLayer(layer)`: appended in order.
    pub fn add_layer(mut self, layer: MapLayer<'a>) -> Self {
        self.layers.push(layer);
        self
    }

    /// `Draw(mapPosition, mapOffset, clippingRect, mapScale, drawScale, alpha, ref text)`: the context, then each layer.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        batch: &mut UiBatch,
        assets: &Assets,
        map_position: [f32; 2],
        map_offset: [f32; 2],
        clipping_rect: Option<[i32; 4]>,
        map_scale: f32,
        draw_scale: f32,
        alpha: i32,
        mouse_screen: [f32; 2],
        screen: [i32; 2],
        now: f64,
        text: &mut Option<String>,
    ) -> Result<(), UiError> {
        let ctx = MapOverlayDrawContext {
            map_position,
            map_offset,
            clipping_rect,
            map_scale,
            draw_scale,
            opacity: alpha as f32 / 255.0,
            mouse_screen,
            screen,
        };
        self.pylons = PylonOut::default();
        for layer in self.layers.iter_mut() {
            match layer {
                MapLayer::Ping(state) => draw_ping_layer(batch, assets, &ctx, state, now)?,
                MapLayer::Spawn(input) => draw_spawn_layer(batch, assets, &ctx, input, text)?,
                MapLayer::TeamSpawn(input) => draw_team_spawn_layer(batch, assets, &ctx, input, text)?,
                MapLayer::BossBag(items) => draw_boss_bag_layer(batch, assets, &ctx, items, text)?,
                MapLayer::Digtoise(input) => draw_digtoise_layer(batch, assets, &ctx, input, text)?,
                MapLayer::Pylons(input) => draw_pylon_layer(batch, assets, &ctx, input, text, &mut self.pylons)?,
            }
        }
        Ok(())
    }
}

impl Default for MapIconOverlay<'_> {
    fn default() -> Self {
        MapIconOverlay { layers: Vec::new(), pylons: PylonOut::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add(MAP_PING, 20, 50);
        a.add(SPAWN_POINT, 20, 20);
        a.add(SPAWN_BED, 20, 20);
        a.add(TEAM_SPAWN, 60, 10);
        a.add(DIGTOISE, 40, 20);
        a.add("Images/Item/Boss_Bag", 20, 20);
        a.add("Images/Item/Boss_Bag_2", 30, 30);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    /// A context at scale 1, the map at the origin, opaque, and the mouse far away.
    fn ctx() -> MapOverlayDrawContext {
        MapOverlayDrawContext {
            map_position: [0.0, 0.0],
            map_offset: [0.0, 0.0],
            clipping_rect: None,
            map_scale: 1.0,
            draw_scale: 1.0,
            opacity: 1.0,
            mouse_screen: [-500.0, -500.0],
            screen: [800, 600],
        }
    }

    #[test]
    fn pings_draw_their_age_frame_and_expire_after_fifteen_seconds() {
        let a = assets();
        let mut b = begun();
        let mut st = PingState::new();
        assert!(st.add([100.0, 100.0], 0.0));
        assert!(st.add([200.0, 200.0], 2.0));
        // At 2.35 s: the first ping is 2.35 s old (frame (int)23.5 % 5 = 3), the second 0.35 s (frame 3).
        draw_ping_layer(&mut b, &a, &ctx(), &mut st, 2.35).unwrap();
        let s = b.sprites();
        assert_eq!(s.len(), 2);
        // The frame is row 3 of the 20 by 50 sheet: y 30, height 10 - 2 padding.
        assert_eq!(s[0].src, [0.0, 30.0, 20.0, 8.0]);
        assert_eq!(s[0].dst[0], 100.0);
        assert_eq!(st.count(), 2);
        // At 15.5 s the first ping (15.5 s old) is still drawn once, then removed; the second (13.5 s) stays.
        let mut b = begun();
        draw_ping_layer(&mut b, &a, &ctx(), &mut st, 15.5).unwrap();
        assert_eq!(b.sprites().len(), 2);
        assert_eq!(st.count(), 1, "the first ping expired after its draw");
        // At 17.5 s the second ping (15.5 s old) is drawn and removed.
        let mut b2 = begun();
        draw_ping_layer(&mut b2, &a, &ctx(), &mut st, 17.5).unwrap();
        assert_eq!(b2.sprites().len(), 1);
        assert_eq!(st.count(), 0);
    }

    #[test]
    fn a_full_list_drops_the_new_ping_and_reuses_the_lowest_free_slot() {
        let mut st = PingState::new();
        for i in 0..PING_CAPACITY {
            assert!(st.add([i as f32, 0.0], 0.0));
        }
        assert!(!st.add([0.0, 0.0], 0.0), "the 101st ping is dropped");
        assert_eq!(st.count(), PING_CAPACITY);
        st.slots[3] = None;
        assert!(st.add([9.0, 9.0], 1.0));
        assert_eq!(st.slots[3].unwrap().position, [9.0, 9.0], "the lowest free slot is taken");
    }

    #[test]
    fn trigger_ping_adds_locally_and_sends_only_as_a_client() {
        let mut st = PingState::new();
        assert_eq!(trigger_ping(&mut st, [5.0, 6.0], 1.0, NET_MODE_CLIENT), Some([5.0, 6.0]));
        assert_eq!(trigger_ping(&mut st, [7.0, 8.0], 1.0, 0), None, "a single player has nothing to send");
        assert_eq!(st.count(), 2);
    }

    #[test]
    fn spawn_point_and_bed_draw_and_set_the_hover_text() {
        let a = assets();
        let mut b = begun();
        let input = SpawnIn {
            spawn_tile: [10, 20],
            player_spawn: [5, 15],
            team_based_spawns_seed: false,
            spawn_point_text: "Spawn point",
            spawn_bed_text: "Bed",
        };
        let mut text = None;
        draw_spawn_layer(&mut b, &a, &ctx(), &input, &mut text).unwrap();
        // Two sprites: the point at (10.5, 20) bottom aligned (origin (10, 20)), then the bed at (5.5, 15).
        assert_eq!(b.sprites().len(), 2);
        assert_eq!(b.sprites()[0].dst[0], 10.5);
        assert_eq!(b.sprites()[0].origin, [10.0, 20.0]);
        assert_eq!(b.sprites()[1].dst[1], 15.0);
        assert_eq!(text, None, "the mouse is far away");
        // The mouse over the bed sets its text: the bed's rectangle is x 5.5-10 .. 5.5+10, y -5 .. 15.
        let mut over = ctx();
        over.mouse_screen = [5.0, 10.0];
        let mut b2 = begun();
        draw_spawn_layer(&mut b2, &a, &over, &input, &mut text).unwrap();
        assert_eq!(text.as_deref(), Some("Bed"));
    }

    #[test]
    fn no_bed_and_team_seed_skip_their_draws() {
        let a = assets();
        let mut b = begun();
        let input = SpawnIn {
            spawn_tile: [10, 20],
            player_spawn: [-1, 0],
            team_based_spawns_seed: true,
            spawn_point_text: "Spawn point",
            spawn_bed_text: "Bed",
        };
        let mut text = None;
        draw_spawn_layer(&mut b, &a, &ctx(), &input, &mut text).unwrap();
        assert!(b.sprites().is_empty(), "team seeds skip the point, and SpawnX -1 skips the bed");
    }

    #[test]
    fn team_spawn_uses_the_team_column_and_needs_the_seed() {
        let a = assets();
        let mut b = begun();
        let mut text = None;
        let on = TeamSpawnIn { team_based_spawns_seed: true, team: 2, spawn_point: Some([30, 40]), text: "Team" };
        draw_team_spawn_layer(&mut b, &a, &ctx(), &on, &mut text).unwrap();
        // 60 by 10 sheet of 6 columns: cell 10 wide, padding 2 off the width; column 2 starts at x 20.
        assert_eq!(b.sprites().len(), 1);
        assert_eq!(b.sprites()[0].src, [20.0, 0.0, 8.0, 10.0]);
        assert_eq!(b.sprites()[0].dst[0], 30.0);
        let off = TeamSpawnIn { team_based_spawns_seed: false, ..on };
        draw_team_spawn_layer(&mut b, &a, &ctx(), &off, &mut text).unwrap();
        assert_eq!(b.sprites().len(), 1, "no team spawn without the seed");
    }

    #[test]
    fn boss_bag_icon_sits_at_the_tile_centre_and_needs_a_ready_icon() {
        let a = assets();
        let mut b = begun();
        let mut text = None;
        // Centre (100, 50): tile (100 >> 4, 50 >> 4) = (6, 3); the icon at (6.5, 3.5).
        let items = [
            BossBagItem { center: [100.0, 50.0], name: "Bag", icon: Some("Images/Item/Boss_Bag") },
            BossBagItem { center: [16.0, 16.0], name: "Not ready", icon: None },
        ];
        draw_boss_bag_layer(&mut b, &a, &ctx(), &items, &mut text).unwrap();
        assert_eq!(b.sprites().len(), 1);
        assert_eq!(b.sprites()[0].dst[0], 6.5);
        assert_eq!(b.sprites()[0].dst[1], 3.5);
        assert_eq!(b.sprites()[0].origin, [10.0, 10.0]);
    }

    #[test]
    fn digtoise_marker_faces_by_direction() {
        let a = assets();
        let mut text = None;
        // Bottom (160, 320) is tile (10, 20), plus 0.5 on x. Facing right (direction 1): column 0; left (-1): column 1.
        let right = DigtoiseIn { projectile: Some(DigtoiseProjectile { bottom: [160.0, 320.0], sprite_direction: 1 }), text: "Digtoise" };
        let mut b = begun();
        draw_digtoise_layer(&mut b, &a, &ctx(), &right, &mut text).unwrap();
        assert_eq!(b.sprites()[0].src, [0.0, 0.0, 18.0, 20.0]);
        assert_eq!(b.sprites()[0].dst[0], 10.5);
        assert_eq!(b.sprites()[0].dst[1], 20.0);
        let left = DigtoiseIn { projectile: Some(DigtoiseProjectile { bottom: [160.0, 320.0], sprite_direction: -1 }), text: "Digtoise" };
        let mut b2 = begun();
        draw_digtoise_layer(&mut b2, &a, &ctx(), &left, &mut text).unwrap();
        assert_eq!(b2.sprites()[0].src, [20.0, 0.0, 18.0, 20.0]);
        let none = DigtoiseIn { projectile: None, text: "Digtoise" };
        let mut b3 = begun();
        draw_digtoise_layer(&mut b3, &a, &ctx(), &none, &mut text).unwrap();
        assert!(b3.sprites().is_empty());
    }

    #[test]
    fn overlay_runs_the_layers_in_order_with_the_alpha_opacity() {
        let a = assets();
        let mut st = PingState::new();
        st.add([10.0, 10.0], 0.0);
        let spawn = SpawnIn { spawn_tile: [10, 20], player_spawn: [-1, 0], team_based_spawns_seed: false, spawn_point_text: "Spawn point", spawn_bed_text: "Bed" };
        let mut overlay = MapIconOverlay::new().add_layer(MapLayer::Ping(&mut st)).add_layer(MapLayer::Spawn(spawn));
        let mut b = begun();
        let mut text = None;
        overlay.draw(&mut b, &a, [0.0, 0.0], [0.0, 0.0], None, 1.0, 1.0, 0, [-500.0, -500.0], [800, 600], 0.1, &mut text).unwrap();
        assert!(b.sprites().is_empty(), "alpha 0 draws nothing in any layer");
        overlay.draw(&mut b, &a, [0.0, 0.0], [0.0, 0.0], None, 1.0, 1.0, 255, [-500.0, -500.0], [800, 600], 0.1, &mut text).unwrap();
        // The ping (first) then the spawn point (second).
        assert_eq!(b.sprites().len(), 2);
        assert_eq!(b.sprites()[0].dst[0], 10.0);
        assert_eq!(b.sprites()[1].dst[0], 10.5);
    }

    #[test]
    fn empty_ping_list_draws_nothing() {
        // The ping list is the only client-kept value of 8f1b: an empty list draws nothing.
        let a = assets();
        let mut b = begun();
        let mut st = PingState::default();
        draw_ping_layer(&mut b, &a, &ctx(), &mut st, 1.0).unwrap();
        assert!(b.sprites().is_empty());
        assert_eq!(st.count(), 0);
    }
}
