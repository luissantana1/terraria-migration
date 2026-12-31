//! The native world adapter (plan 69, 7b part 1): one object that implements `DustWorld` and `GoreWorld` over the client's
//! own world. The client holds a `trs_world::World` (the tile grid as loaded from the `.wld`) and the light map of
//! `trs_world::light::Engine` (plan 68). Collision is the `terraria_rs` box wrappers, which read the native tile grid
//! that [`load_collision_grid`] fills from the same `World`; `trs_world` has no collision of its own yet.
//!
//! Presentation calls (`SoundEngine.PlaySound`, the water ripple) are recorded in [`NativeWorld::presentation`] for the
//! audio and ripple steps; nothing plays here. `AddLight` calls are recorded in [`NativeWorld::light_calls`]; the caller
//! forwards them to the engine (`Engine::add_light`) before the next light frame.
//!
//! Entities come from the snapshot rows ([`snapshot_views`]). The snapshot carries no wet or dead flag for players, so
//! those read as their defaults until the snapshot carries them.

use std::cell::Cell;
use std::ptr;

use terraria_rs::sim::snapshot::EntitySnap;
use crate::tile_feed::FrameRegion;
use terraria_rs::tile_grid::{self, TileRecord, RECORD_SIZE};
use trs_present::dust::{Color, DustWorld, NpcView, PlayerView, ProjectileView, TileFlags, Vec2};
use trs_present::gore::GoreWorld;
use trs_world::light::LightView;
use trs_world::tables::{main, tile_sets, VANILLA_TILE_COUNT};
use trs_world::tile::Tile;
use trs_world::World;

/// The platform frame width `WorldGen.PlatformProperTopFrame` uses (the value the gore check passes too).
const PLATFORM_FRAME_WIDTH: i32 = 18;

/// A call the presentation side makes to the platform: recorded, not played.
#[derive(Clone, Debug, PartialEq)]
pub enum Presentation {
    /// `SoundEngine.PlaySound(sound, x, y, style)`.
    Sound { sound: i32, x: i32, y: i32, style: i32 },
    /// `WaterDistortion.QueueRipple(position)`.
    Ripple { position: Vec2 },
}

/// A light call recorded for the engine: `AddLight(i, j, r, g, b)` or `AddLight(i, j, torchID, amount)`.
#[derive(Clone, Debug, PartialEq)]
pub enum LightCall {
    Rgb(i32, i32, [f32; 3]),
    Torch(i32, i32, i32, f32),
}

/// The client's world as dust and gore read it.
pub struct NativeWorld<'a> {
    pub world: &'a World,
    /// The presented light map (`Engine::view()`); `Lighting.GetColor` reads it.
    pub light: LightView,
    /// `Main.player`, `Main.npc` and `Main.projectile`, by slot.
    pub players: Vec<PlayerView>,
    pub npcs: Vec<NpcView>,
    pub projectiles: Vec<ProjectileView>,
    pub my_player: usize,
    /// `TextureAssets.Gore[kind]` sizes by gore type, `None` where not loaded.
    pub gore_sizes: Vec<Option<(i32, i32)>>,
    /// `Main.WindForVisuals`.
    pub wind_for_visuals: f32,
    /// `Main.timeForVisualEffects`.
    pub time_for_visual_effects: f64,
    /// Light calls since the caller last drained them, in call order.
    pub light_calls: Vec<LightCall>,
    /// Sound and ripple calls since the caller last drained them, in call order.
    pub presentation: Vec<Presentation>,
    /// Collision calls the native grid refused (vanilla has no such case; a non-zero count is a bug to look at).
    pub grid_errors: Cell<u32>,
}

impl<'a> NativeWorld<'a> {
    /// An adapter over `world` and `light`, with no entities, no gore textures and no wind.
    pub fn new(world: &'a World, light: LightView) -> Self {
        Self {
            world,
            light,
            players: Vec::new(),
            npcs: Vec::new(),
            projectiles: Vec::new(),
            my_player: 0,
            gore_sizes: Vec::new(),
            wind_for_visuals: 0.0,
            time_for_visual_effects: 0.0,
            light_calls: Vec::new(),
            presentation: Vec::new(),
            grid_errors: Cell::new(0),
        }
    }
}

/// The tile flags `Collision` reads, from a tile: `active()`, `inActive()`, `Main.tileSolid` and `Main.tileSolidTop` by
/// type, `halfBrick()`, the slope, the liquid, and the honey and lava checks.
pub fn tile_flags(t: &Tile) -> TileFlags {
    let ty = t.tile_type as u32;
    TileFlags {
        active: t.active(),
        in_active: t.in_active(),
        solid: main::TILE_SOLID.get(ty) != 0,
        solid_top: main::TILE_SOLID_TOP.get(ty) != 0,
        half_brick: t.half_brick(),
        slope: t.slope(),
        liquid: t.liquid,
        honey: t.honey(),
        lava: t.lava(),
    }
}

/// `Lighting.GetColor(x, y)` as a colour: the engine's light (0..1 per channel) as bytes, alpha 255.
fn light_to_color(l: [f32; 3]) -> Color {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    Color::new(byte(l[0]), byte(l[1]), byte(l[2]), 255)
}

/// Makes the native collision grid for `world`, with all its tiles.
pub fn load_collision_grid(world: &World) -> Result<(), i32> {
    start_collision_grid(world)?;
    let all = FrameRegion { x0: 0, y0: 0, x1: world.width as i32, y1: world.height as i32, reset: true };
    update_collision_grid(world, &[all]);
    Ok(())
}

/// Takes over the tiles of `regions`: what the host sent since the last time (`TileFeed::take_frame_regions`).
pub fn update_collision_grid(world: &World, regions: &[FrameRegion]) {
    for r in regions {
        tile_grid::write_tiles(r.x0, r.y0, r.x1, r.y1, |x, y| {
            let t = world.tile(x, y);
            TileRecord {
                tile_type: t.tile_type,
                wall: t.wall,
                liquid: t.liquid,
                s_header: t.s_header,
                b_header: t.b_header,
                b_header2: t.b_header2,
                b_header3: t.b_header3,
                frame_x: t.frame_x,
                frame_y: t.frame_y,
                present: 1,
                reserved: 0,
            }
        });
    }
}

/// An empty grid of the world's size with its rule tables (`Main.tileSolid`, `tileSolidTop`,
/// `tileNoAttach`, `TileID.Sets.Platforms`, the closed doors). Call once per world load, before any collision.
pub fn start_collision_grid(world: &World) -> Result<(), i32> {
    let (w, h) = (world.width as i32, world.height as i32);
    let mut ptr: *mut TileRecord = ptr::null_mut();
    check(tile_grid::trs_tile_grid_allocate(w, h, RECORD_SIZE, &mut ptr))?;
    let table = |set: &trs_world::idset::IdSet| -> Vec<u8> { (0..VANILLA_TILE_COUNT).map(|i| (set.get(i) != 0) as u8).collect() };
    let solid = table(&main::TILE_SOLID);
    let solid_top = table(&main::TILE_SOLID_TOP);
    let no_attach = table(&main::TILE_NO_ATTACH);
    let platforms = table(&tile_sets::PLATFORMS);
    let doors = table(&tile_sets::for_advanced_collision::CLOSED_DOORS);
    check(tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), solid_top.as_ptr(), solid.len() as i32))?;
    check(tile_grid::trs_tile_grid_set_platform_rules(platforms.as_ptr(), platforms.len() as i32, PLATFORM_FRAME_WIDTH))?;
    check(tile_grid::trs_tile_grid_set_no_attach_rules(no_attach.as_ptr(), no_attach.len() as i32))?;
    check(tile_grid::trs_tile_grid_set_closed_door_rules(doors.as_ptr(), doors.len() as i32))?;
    Ok(())
}

fn check(code: i32) -> Result<(), i32> {
    if code == 0 { Ok(()) } else { Err(code) }
}

/// The snapshot's entity rows as vanilla's arrays, by slot. A player's centre is its hitbox centre; the old position is
/// the previous tick's position. Fields the snapshot does not carry read as defaults (see the module doc).
pub fn snapshot_views(rows: &[EntitySnap]) -> (Vec<PlayerView>, Vec<NpcView>, Vec<ProjectileView>) {
    use terraria_rs::sim::snapshot::{SNAP_NPC, SNAP_PLAYER, SNAP_PROJECTILE};
    let slots = |kind: u8| rows.iter().filter(|r| r.kind == kind).map(|r| r.index.max(0) as usize + 1).max().unwrap_or(0);
    let mut players = vec![PlayerView::default(); slots(SNAP_PLAYER)];
    let mut npcs = vec![NpcView::default(); slots(SNAP_NPC)];
    let mut projectiles = vec![ProjectileView::default(); slots(SNAP_PROJECTILE)];
    for r in rows {
        let position = Vec2::new(r.x, r.y);
        let old = Vec2::new(r.prev_x, r.prev_y);
        let i = r.index.max(0) as usize;
        match r.kind {
            SNAP_PLAYER => {
                players[i] = PlayerView {
                    position,
                    old_position: old,
                    velocity: Vec2::new(r.velocity_x, r.velocity_y),
                    center: Vec2::new(r.x + r.width as f32 / 2.0, r.y + r.height as f32 / 2.0),
                    wet: false,
                    active: true,
                    dead: false,
                    width: r.width,
                    height: r.height,
                };
            }
            SNAP_NPC => npcs[i] = NpcView { position, old_position_1: old, old_position: old },
            SNAP_PROJECTILE => projectiles[i] = ProjectileView { active: true, position, old_position: old },
            _ => {}
        }
    }
    (players, npcs, projectiles)
}

impl DustWorld for NativeWorld<'_> {
    fn max_tiles_x(&self) -> i32 {
        self.world.width as i32
    }

    fn max_tiles_y(&self) -> i32 {
        self.world.height as i32
    }

    fn tile(&self, x: i32, y: i32) -> Option<TileFlags> {
        self.world.in_bounds(x, y).then(|| tile_flags(self.world.tile(x, y)))
    }

    fn light_color(&self, x: i32, y: i32) -> Color {
        light_to_color(self.light.light(x, y))
    }

    fn my_player(&self) -> usize {
        self.my_player
    }

    fn player(&self, i: usize) -> PlayerView {
        self.players.get(i).copied().unwrap_or_default()
    }

    fn projectile(&self, i: usize) -> ProjectileView {
        self.projectiles.get(i).copied().unwrap_or_default()
    }

    fn npc(&self, i: usize) -> NpcView {
        self.npcs.get(i).copied().unwrap_or_default()
    }

    fn add_light(&mut self, i: i32, j: i32, r: f32, g: f32, b: f32) {
        self.light_calls.push(LightCall::Rgb(i, j, [r, g, b]));
    }

    fn add_light_torch(&mut self, i: i32, j: i32, torch_id: i32, amount: f32) {
        self.light_calls.push(LightCall::Torch(i, j, torch_id, amount));
    }
}

impl GoreWorld for NativeWorld<'_> {
    fn gore_texture_size(&self, kind: i32) -> Option<(i32, i32)> {
        usize::try_from(kind).ok().and_then(|k| self.gore_sizes.get(k).copied().flatten())
    }

    fn wind_for_visuals(&self) -> f32 {
        self.wind_for_visuals
    }

    fn world_surface(&self) -> f64 {
        self.world.world_surface
    }

    fn tile_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32, fall_through: bool, fall2: bool, grav_dir: i32) -> Vec2 {
        let (max_x, max_y) = (self.max_tiles_x(), self.max_tiles_y());
        match tile_grid::tile_collision_box(position.x, position.y, velocity.x, velocity.y, width, height, fall_through, fall2, grav_dir, max_x, max_y) {
            Ok((vx, vy)) => Vec2::new(vx, vy),
            Err(_) => {
                self.grid_errors.set(self.grid_errors.get() + 1);
                velocity
            }
        }
    }

    fn slope_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32, gravity: f32, fall: bool) -> (Vec2, Vec2) {
        let (max_x, max_y) = (self.max_tiles_x(), self.max_tiles_y());
        match tile_grid::slope_collision_box(position.x, position.y, velocity.x, velocity.y, width, height, gravity, fall, max_x, max_y) {
            Ok([px, py, vx, vy]) => (Vec2::new(px, py), Vec2::new(vx, vy)),
            Err(_) => {
                self.grid_errors.set(self.grid_errors.get() + 1);
                (position, velocity)
            }
        }
    }

    fn play_sound(&mut self, sound: i32, x: i32, y: i32, style: i32) {
        self.presentation.push(Presentation::Sound { sound, x, y, style });
    }

    fn queue_ripple(&mut self, position: Vec2) {
        self.presentation.push(Presentation::Ripple { position });
    }

    fn time_for_visual_effects(&self) -> f64 {
        self.time_for_visual_effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_world::light::engine::Rect;

    /// A `w` x `h` world of air, with a dirt floor (tile type 0, solid) on row `floor_row`.
    fn world_with_floor(w: usize, h: usize, floor_row: i32) -> World {
        let mut world = World::new(w, h);
        for x in 0..w as i32 {
            let t = world.tile_mut(x, floor_row);
            t.tile_type = 0;
            t.set_active(true);
        }
        world
    }

    fn light_map(w: i32, h: i32, c: [f32; 3]) -> LightView {
        LightView { area: Rect { x: 0, y: 0, w, h }, colors: vec![c; (w * h) as usize] }
    }

    #[test]
    fn tile_flags_follow_the_tables_and_the_tile() {
        let mut world = world_with_floor(8, 8, 5);
        world.tile_mut(1, 1).set_half_brick(true);
        let na = NativeWorld::new(&world, light_map(8, 8, [0.0; 3]));
        let floor = na.tile(3, 5).unwrap();
        assert!(floor.active && floor.solid && !floor.half_brick);
        let air = na.tile(0, 0).unwrap();
        assert!(!air.active, "an air tile is not active");
        assert!(na.tile(1, 1).unwrap().half_brick);
        assert_eq!(na.tile(-1, 0), None, "outside the world is None");
        assert_eq!(na.tile(8, 0), None);
    }

    #[test]
    fn light_colour_is_the_engine_map_as_bytes() {
        let world = World::new(4, 4);
        let na = NativeWorld::new(&world, light_map(4, 4, [0.5, 1.0, 0.0]));
        assert_eq!(na.light_color(2, 2), Color::new(127, 255, 0, 255));
        assert_eq!(na.light_color(9, 9), Color::new(0, 0, 0, 255), "outside the processed area: zero light");
    }

    #[test]
    fn light_and_presentation_calls_are_recorded_in_order() {
        let world = World::new(4, 4);
        let mut na = NativeWorld::new(&world, light_map(4, 4, [0.0; 3]));
        na.add_light(1, 2, 0.1, 0.2, 0.3);
        na.add_light_torch(3, 3, 5, 0.5);
        na.play_sound(42, 10, 20, 1);
        na.queue_ripple(Vec2::new(4.0, 5.0));
        assert_eq!(na.light_calls, vec![LightCall::Rgb(1, 2, [0.1, 0.2, 0.3]), LightCall::Torch(3, 3, 5, 0.5)]);
        assert_eq!(
            na.presentation,
            vec![Presentation::Sound { sound: 42, x: 10, y: 20, style: 1 }, Presentation::Ripple { position: Vec2::new(4.0, 5.0) }]
        );
    }

    #[test]
    fn gore_sizes_wind_and_time_come_from_the_adapter_fields() {
        let world = World::new(4, 4);
        let mut na = NativeWorld::new(&world, light_map(4, 4, [0.0; 3]));
        na.gore_sizes = vec![Some((16, 16)), None];
        na.wind_for_visuals = 0.25;
        na.time_for_visual_effects = 12.5;
        assert_eq!(na.gore_texture_size(0), Some((16, 16)));
        assert_eq!(na.gore_texture_size(1), None);
        assert_eq!(na.gore_texture_size(7), None);
        assert_eq!(na.gore_texture_size(-1), None);
        assert_eq!(na.wind_for_visuals(), 0.25);
        assert_eq!(na.time_for_visual_effects(), 12.5);
    }

    #[test]
    fn collision_on_the_loaded_grid_stops_a_box_on_the_floor() {
        // Floor row 30: its top edge is y = 480 px. An 8x8 box with its bottom on the edge (y = 472) and a 16 px fall
        // loses its downward speed, as the terraria_rs box test does for a resting box. (The scan stops 40 rows above the
        // bottom, `max_tiles_y - 40`, so the floor must sit above that in a 100-row world.)
        let world = world_with_floor(100, 100, 30);
        load_collision_grid(&world).expect("grid");
        let na = NativeWorld::new(&world, light_map(4, 4, [0.0; 3]));
        let v = na.tile_collision(Vec2::new(160.0, 472.0), Vec2::new(0.0, 16.0), 8, 8, false, false, 1);
        assert_eq!(v, Vec2::new(0.0, 0.0));
        // The floor dug away under it, as the feed tells it: it falls. Tests share the one grid, so this stays in this test.
        let dug = world_with_floor(100, 100, 40);
        update_collision_grid(&dug, &[FrameRegion { x0: 0, y0: 20, x1: 32, y1: 36, reset: false }]);
        assert_eq!(na.tile_collision(Vec2::new(160.0, 472.0), Vec2::new(0.0, 16.0), 8, 8, false, false, 1), Vec2::new(0.0, 16.0));
        assert_eq!(na.tile_collision(Vec2::new(800.0, 472.0), Vec2::new(0.0, 16.0), 8, 8, false, false, 1), Vec2::new(0.0, 0.0));
        // A box in the air keeps its velocity.
        let free = na.tile_collision(Vec2::new(160.0, 200.0), Vec2::new(0.0, 16.0), 8, 8, false, false, 1);
        assert_eq!(free, Vec2::new(0.0, 16.0));
        assert_eq!(na.grid_errors.get(), 0);
    }

    #[test]
    fn snapshot_rows_map_to_slots() {
        let rows = vec![
            EntitySnap { kind: terraria_rs::sim::snapshot::SNAP_PLAYER, index: 1, x: 100.0, y: 200.0, prev_x: 90.0, prev_y: 200.0, width: 20, height: 42, ..Default::default() },
            EntitySnap { kind: terraria_rs::sim::snapshot::SNAP_NPC, index: 3, type_: 1, x: 40.0, y: 50.0, prev_x: 40.0, prev_y: 49.0, ..Default::default() },
        ];
        let (players, npcs, projectiles) = snapshot_views(&rows);
        assert_eq!(players.len(), 2);
        assert_eq!(players[1].position, Vec2::new(100.0, 200.0));
        assert_eq!(players[1].old_position, Vec2::new(90.0, 200.0));
        assert_eq!(players[1].center, Vec2::new(110.0, 221.0));
        assert_eq!(players[0], PlayerView::default(), "an empty slot reads as vanilla's null-free default");
        assert_eq!(npcs.len(), 4);
        assert_eq!(npcs[3].old_position_1, Vec2::new(40.0, 49.0));
        assert!(projectiles.is_empty());
    }
}
