//! The particles placed tiles give off while they are drawn: `TileDrawing.DrawTiles_EmitParticles` with `EmitAlchemyHerbParticles`
//! and `EmitLivingTreeLeaf`, `EmitLiquidDrops`, and `EmitTreeLeaves` with `WorldGen.GetTreeLeaf`.
//!
//! Vanilla runs them inside the tile draw, once per update. Its tile targets are redrawn on every fourth frame
//! (`Main.RenderToTargets`, `renderCount == 3`), so a plain tile emits every fourth tick; the tiles its special passes draw (grass in
//! the wind, plants, hanging tiles) roll one in four every tick. Here the walk runs once per effect tick, over vanilla's off-screen range.
//! Vanilla's `_rand` and `Main.rand` are both the effects' presentation stream.
//!
//! Not ported: the local player's luck in the rolls of tile 718 (the snapshot does not carry it; it reads as 0).

use terraria_rs::tile_dust::{self, part3::TORCH_DUST, Ctx, DustEnv as KillDustEnv, DustTile};
use trs_present::dust::{new_dust, Color, Dust, DustEnv, DustPool, Rect, Spawn, Vec2};
use trs_present::gore::{is_drip, new_gore, new_gore_perfect, to_tile_coordinates, Gore, GoreEnv, GorePool, GORE_ID_COUNT};
use trs_world::draw::tiles_visible as is_visible;
use trs_world::draw::sight;
use trs_world::draw::specials::{lens_middle, queue, Queue, Way};
use trs_world::draw::trees::leaf_ground;
use trs_world::draw::{tile_data::tile_draw_data, Area, DrawEnv};
use trs_world::rng::UnifiedRandom;
use trs_world::tables::{main, tile_sets, wall_sets};
use trs_world::{Tile, World};

use crate::native_world::{LightCall, NativeWorld};

/// What the rules read besides the world and the draw environment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    pub water_style: i32,
    /// `Main.SceneMetrics.ZoneCorrupt`, `ZoneCrimson`, `ZoneHallow` (the sand drip's colour).
    pub zones: [bool; 3],
}

/// The pools and the world one walk writes and reads.
pub struct Emitter<'a, 'w> {
    pub dust: &'a mut DustPool,
    pub gore: &'a mut GorePool,
    pub denv: &'a DustEnv,
    pub genv: &'a GoreEnv,
    pub nw: &'a mut NativeWorld<'w>,
    pub rng: &'a mut UnifiedRandom,
    pub world: &'a World,
    pub env: &'a DrawEnv,
    pub facts: Facts,
    /// Gore types wanted whose sheet is not loaded yet: the caller requests them, and the gore is skipped this time.
    pub wanted: Vec<i32>,
    /// The effects of `ParticleOrchestrator` they begin (V-6).
    pub particles: Vec<(i32, trs_present::particles::Settings)>,
}

/// How vanilla's draw reaches a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    /// `DrawSingleTile`, with the tile targets.
    Plain,
    /// A special pass, every frame, one in four.
    Special,
    /// Vines: their pass emits nothing.
    None,
    /// `EmitLiquidDrops`, with the tile targets.
    Drip,
}

/// The switch of `TileDrawing.Draw` (and `ShouldSwayInWind`).
fn pass(env: &DrawEnv, t: &Tile) -> Pass {
    let fx = t.frame_x as i32;
    match t.tile_type {
        52 | 62 | 115 | 205 | 382 | 528 | 636 | 638 | 549 => Pass::None,
        373 | 374 | 375 | 461 | 709 => Pass::Drip,
        34 | 698 | 454 | 42 | 270 | 271 | 572 | 581 | 660 | 91 | 95 | 126 | 444 | 465 | 591 | 592 => Pass::Special,
        27 | 236 | 238 | 702 | 233 | 652 | 651 | 485 | 489 | 490 | 521..=527 | 493 | 184 => Pass::Special,
        530 if fx < 270 => Pass::Special,
        705 if fx % 486 < 270 => Pass::Special,
        519 if fx / 18 <= 4 => Pass::Special,
        227 if matches!(fx, 204 | 238 | 408 | 442 | 476) => Pass::Plain,
        ty if env.anim.tiles_sway_in_wind && tile_sets::SWAYS_IN_WIND_BASIC.has(ty as u32) => Pass::Special,
        _ => Pass::Plain,
    }
}

/// `TileDrawing.UpdateLeafFrequency`.
fn leaf_frequency(wind: f32) -> i32 {
    let steps = [(0.1, 2000), (0.2, 1000), (0.3, 450), (0.4, 300), (0.5, 200), (0.6, 130), (0.7, 75), (0.8, 50), (0.9, 40), (1.0, 30), (1.1, 20)];
    7 * steps.iter().find(|s| wind.abs() <= s.0).map_or(10, |s| s.1)
}

fn mul(v: &mut Vec2, k: f32) {
    v.x *= k;
    v.y *= k;
}

const WHITE: Color = Color::new(255, 255, 255, 255);

/// `WorldGen.SolidTile(i, j)`; a cell outside the world is solid, as a null tile is.
fn solid(w: &World, x: i32, y: i32) -> bool {
    if !w.in_bounds(x, y) {
        return true;
    }
    let t = w.tile(x, y);
    let ty = t.tile_type as u32;
    t.active() && !t.in_active() && main::TILE_SOLID.has(ty) && !main::TILE_SOLID_TOP.has(ty) && !t.half_brick() && t.slope() == 0
}

/// The world as `WorldGen.KillTile_MakeTileDust` reads it.
struct KillDust<'a> {
    w: &'a World,
    rng: &'a mut UnifiedRandom,
}

impl KillDustEnv for KillDust<'_> {
    fn rand_next(&mut self, max: i32) -> i32 {
        self.rng.next_max(max)
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        self.rng.next_range(min, max)
    }
    fn tile(&mut self, x: i32, y: i32) -> Option<DustTile> {
        self.w.in_bounds(x, y).then(|| {
            let t = self.w.tile(x, y);
            DustTile { active: t.active(), ty: t.tile_type as i32, solid: main::TILE_SOLID.has(t.tile_type as u32) }
        })
    }
    fn solid_tile(&mut self, x: i32, y: i32) -> bool {
        self.w.in_bounds(x, y) && solid(self.w, x, y)
    }
    fn max_tiles_x(&self) -> i32 {
        self.w.width as i32
    }
}

impl Emitter<'_, '_> {
    /// One effect tick over `area` (the view's tiles): `tick` picks the fourth on which the plain tiles emit.
    /// The bubbles of `LiquidRenderer.InternalPrepareDraw` (LiquidRenderer.cs 561-583).
    fn lava_bubbles(&mut self, x: i32, y: i32, t: &Tile) {
        let ty = t.tile_type as u32;
        let solid = t.active() && !t.in_active() && main::TILE_SOLID.has(ty) && !main::TILE_SOLID_TOP.has(ty) && !t.half_brick();
        if solid || self.dust.statics.lava_bubbles >= 200 {
            return;
        }
        if self.one_in(700) {
            self.dust_with(x * 16, y * 16, (16, 16), 35, 0, WHITE, 1.0);
        }
        if self.one_in(350) {
            let rise = [self.rng.next_range(1, 7) as f32 * 0.1, if self.one_in(10) { self.rng.next_range(2, 5) as f32 } else { 1.0 }];
            let d = self.dust_with(x * 16, y * 16, (16, 8), 35, 50, WHITE, 1.5);
            d.velocity.x *= 1.6;
            d.velocity.y = (d.velocity.y * 0.8 - rise[0]) * rise[1];
            d.no_gravity = true;
        }
    }

    pub fn run(&mut self, area: Area, tick: u64) {
        let (w, env) = (self.world, self.env);
        let leaves = leaf_frequency(env.wind_for_visuals);
        let plain = tick % 4 == 0;
        let area = area.grown(12, w.width as i32, w.height as i32);
        for y in area.y0..(area.y1 + 4).min(w.height as i32 - 1) {
            for x in (area.x0 - 2).max(1)..(area.x1 + 2).min(w.width as i32 - 1) {
                let t = w.tile(x, y);
                if plain && t.liquid > 0 && t.liquid_type() == 1 {
                    self.lava_bubbles(x, y, t);
                }
                if !t.active() {
                    continue;
                }
                if matches!(t.tile_type, 5 | 583..=589 | 596 | 616) && t.frame_y >= 198 && t.frame_x >= 22 {
                    self.tree_leaves(x, y, t, leaves);
                }
                let way = pass(env, t);
                match queue(env, t) {
                    Way::Both(Queue::Lens) => self.lens(x, y),
                    // What `DrawTeleportationPylons` asks of the tile in the middle of the pylon.
                    Way::Both(Queue::Pylon) if w.tile(x + 1, y + 1).active() && is_visible(w.tile(x + 1, y + 1), env) && self.one_in(4) && self.one_in(10) => self.pylon(x, y, t),
                    _ => {}
                }
                let due = match way {
                    Pass::None => {
                        self.biome_sight(x, y, t);
                        false
                    }
                    Pass::Plain => plain && !(t.liquid > 0 && t.tile_type == 518),
                    Pass::Special => is_visible(t, env) && self.one_in(4),
                    Pass::Drip => {
                        if plain {
                            self.liquid_drops(x, y, t);
                        }
                        false
                    }
                };
                if due {
                    self.sight(x, y, t);
                    self.tile(x, y, t, leaves / 4);
                }
            }
        }
    }

    /// Flies over what stinks and over flowers, and the rainbow boulder's glints (TileDrawing.cs 6989-7034).
    fn orchestra(&mut self, i: i32, j: i32, t: &Tile) {
        let at = |x: i32, y: i32| Vec2::new((i * 16 + x) as f32, (j * 16 + y) as f32);
        let begin = |position: Vec2| trs_present::particles::Settings { position, ..Default::default() };
        if matches!(t.tile_type, 666 | 712) && t.liquid == 0 && j > 1 && self.one_in(100) {
            let above = self.world.tile(i, j - 1);
            let k = above.tile_type as u32;
            let walkable = above.active() && !above.in_active() && (main::TILE_SOLID.has(k) || main::TILE_SOLID_TOP.has(k));
            if !walkable && above.liquid == 0 {
                self.particles.push((31, begin(at(8, -8))));
            }
        }
        if t.tile_type == 711 && t.frame_x == 0 && t.frame_y == 0 {
            if self.one_in(45) {
                self.particles.push((49, begin(at(16, 16))));
            }
            if !self.one_in(3) {
                let position = at(16, 16) + trs_present::particles::circular(self.rng, 16.0, 16.0);
                let movement = trs_present::particles::circular(self.rng, 1.0, 0.5) * 0.5;
                self.particles.push((48, trs_present::particles::Settings { position, movement, ..Default::default() }));
            }
        }
        if tile_sets::SPAWNS_NATURE_FLIES.has(t.tile_type as u32) && t.liquid == 0 {
            let calm = trs_present::particles::lerp_value(0.08, 0.18, self.env.wind_for_visuals.abs()) + 0.3;
            if self.rng.next_float() < calm && (self.one_in(600) || (self.env.anim.wind_grid.passed(i, j, 8).0 > 0 && self.one_in(48))) {
                self.particles.push((53, begin(at(8, 0))));
            }
        }
    }

    fn next(&mut self, max: i32) -> i32 {
        self.rng.next_max(max)
    }

    /// `_rand.Next(n) == 0`.
    fn one_in(&mut self, n: i32) -> bool {
        self.rng.next_max(n) == 0
    }

    /// `Dust.NewDust` in a box of `size` at world pixel (`x`, `y`).
    fn dust(&mut self, x: i32, y: i32, size: (i32, i32), kind: i32, alpha: i32) -> &mut Dust {
        self.dust_with(x, y, size, kind, alpha, Color::default(), 1.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn dust_with(&mut self, x: i32, y: i32, (width, height): (i32, i32), kind: i32, alpha: i32, color: Color, scale: f32) -> &mut Dust {
        let spawn = Spawn { width, height, alpha, color, scale, ..Spawn::at(Vec2::new(x as f32, y as f32), kind) };
        let i = new_dust(self.dust, self.denv, self.nw, self.rng, spawn);
        &mut self.dust.dust[i]
    }

    /// `Gore.NewGore` (`perfect`: `NewGorePerfect`); `None` while the type's sheet is not loaded.
    fn gore(&mut self, position: Vec2, velocity: Vec2, kind: i32, scale: f32, perfect: bool) -> Option<&mut Gore> {
        if !(0..GORE_ID_COUNT).contains(&kind) || self.nw.gore_sizes.get(kind as usize).is_none_or(|s| s.is_none()) {
            if !self.wanted.contains(&kind) {
                self.wanted.push(kind);
            }
            return None;
        }
        let spawn = if perfect { new_gore_perfect } else { new_gore };
        let i = spawn(self.gore, self.genv, self.nw, self.rng, position, velocity, kind, scale);
        Some(&mut self.gore.gore[i])
    }

    /// The spark of a flame: two in three float, and it rises.
    fn spark(&mut self, x: i32, y: i32, size: (i32, i32), kind: i32) -> &mut Dust {
        let i = self.dust(x, y, size, kind, 100).dust_index as usize;
        let floats = self.next(3) != 0;
        let d = &mut self.dust.dust[i];
        if floats {
            d.no_gravity = true;
        }
        mul(&mut d.velocity, 0.3);
        d.velocity.y -= 1.5;
        d
    }

    /// `DrawTiles_EmitParticles(j, i, ...)`.
    fn tile(&mut self, i: i32, j: i32, t: &Tile, leaf_frequency: i32) {
        let (w, env) = (self.world, self.env);
        let ty = t.tile_type as i32;
        let d = tile_draw_data(w, env, i, j);
        let (fx, fy) = (d.frame_x as i32, d.frame_y as i32);
        let (px, py) = (i * 16, j * 16);
        let at = |x: i32, y: i32| Vec2::new(x as f32, y as f32);
        let wind = env.wind_for_visuals;
        if ty == 718 && !env.anim.day_time && self.one_in(3) && !self.solid3(i, j - 1) {
            self.glitter(px, py);
        }
        if ty == 244 && fx == 18 && fy == 18 && self.one_in(2) {
            for (chance, kind) in [(500, 415), (250, 414), (80, 413), (10, 412), (3, 411)] {
                if self.one_in(chance) {
                    let scale = self.rng.next_range(51, 101) as f32 * 0.01;
                    self.gore(at(px + 8, py + 8), Vec2::ZERO, kind, scale, false);
                    break;
                }
            }
        }
        if ty == 565 && fx == 0 && fy == 18 && self.one_in(3) {
            let scale = 8.0 + self.rng.next_float() * 1.6;
            let a = self.circle(0.7, 0.25, true);
            let b = self.circle(1.0, 0.4, false);
            let velocity = Vec2::new((a.x * 0.4 + b.x * 0.1) * 4.0, (a.y * 0.4 + b.y * 0.1) * 4.0);
            self.gore(at(px + 8, py + 8 - 18), velocity, 1202, scale, true);
        }
        if ty == 215 && fy < 36 && self.one_in(3) && fy == 0 {
            self.smoke(px + 2, py - 4, fx);
        }
        if ty == 592 && fy == 18 && self.one_in(3) {
            self.smoke(px + 2, py + 4, fx);
        } else if ty == 406 && fy == 54 && fx == 0 && self.one_in(3) {
            let velocity = Vec2::new(if wind < 0.0 { -wind } else { 0.0 }, 0.0);
            let kind = self.rng.next_range(825, 828);
            let k = if self.one_in(4) {
                0.2
            } else if self.one_in(2) {
                0.3
            } else {
                0.4
            };
            let scale = self.rng.next_float() * k + k;
            self.gore(at(px + 16, py + 8), velocity, kind, scale, false);
        } else if ty == 452 && fy == 0 && fx == 0 && self.one_in(3) {
            let velocity = Vec2::new(if wind < 0.0 { -wind } else { 0.0 }, 0.0);
            let kind = 907 + env.tile_frame(452) / 5;
            if self.one_in(2) {
                let scale = self.rng.next_float() * 0.4 + 0.4;
                self.gore(at(px + 16, py + 8), velocity, kind, scale, false);
            }
        }
        if ty == 192 && self.one_in(leaf_frequency) {
            self.living_tree_leaf(i, j, 910);
        }
        if ty == 384 && self.one_in(leaf_frequency) {
            self.living_tree_leaf(i, j, 914);
        }
        self.orchestra(i, j, t);
        if self.one_in(1200) {
            self.rubble(i, j, t);
        }
        if !is_visible(t, env) {
            return;
        }
        if ty == 238 && self.one_in(10) {
            let d = self.dust(px, py, (16, 16), 168, 0);
            d.no_gravity = true;
            d.alpha = 200;
        }
        if ty == 139 {
            if t.frame_x == 36 && t.frame_y % 36 == 0 && env.anim.time_for_visual_effects as i32 % 7 == 0 && self.one_in(3) {
                let kind = self.rng.next_range(570, 573);
                let vx = wind * 2.0 * (1.0 + self.rng.next_range(-50, 51) as f32 * 0.01);
                let vy = -0.5 * (1.0 + self.rng.next_range(-50, 51) as f32 * 0.01);
                let left = match kind {
                    572 => 8,
                    571 => 4,
                    _ => 0,
                };
                self.gore(at(px + 8 - left, py - 8), Vec2::new(vx, vy), kind, 0.8, false);
            }
        } else if ty == 463 {
            if fy == 54 && fx == 0 {
                for _ in 0..4 {
                    if self.next(2) != 0 {
                        let d = self.dust(px + 4, py, (36, 8), 16, 0);
                        d.no_gravity = true;
                        d.alpha = 140;
                        d.fade_in = 1.2;
                        d.velocity = Vec2::ZERO;
                    }
                }
            }
            if fy == 18 && (fx == 0 || fx == 36) && self.one_in(13) {
                let i = self.dust(px, py, (8, 8), 274, 0).dust_index as usize;
                let vy = self.rng.next_float_direction() * 1.2;
                let d = &mut self.dust.dust[i];
                d.position = at(px + 8 + if fx == 36 { 4 } else { -4 }, py + 8);
                d.no_gravity = true;
                d.alpha = 128;
                d.fade_in = 1.2;
                d.no_light = true;
                d.velocity = Vec2::new(0.0, vy);
            }
        } else if ty == 497 {
            if t.frame_y / 40 == 31 && t.frame_y % 40 == 0 && self.one_in(10) {
                let d = self.dust(px, py + 8, (16, 12), 43, 0);
                d.no_gravity = true;
                d.alpha = 254;
                d.color = WHITE;
                d.scale = 0.7;
                d.velocity = Vec2::ZERO;
                d.no_light = true;
            }
        } else if ty == 165 && (162..=214).contains(&fx) && fy == 72 {
            if self.one_in(60) {
                let i = self.dust(px + 2, py + 6, (8, 4), 153, 0).dust_index as usize;
                let less = self.next(3) as f32 * 0.1;
                let d = &mut self.dust.dust[i];
                d.scale -= less;
                d.velocity.y = 0.0;
                d.velocity.x *= 0.05;
                d.alpha = 100;
            }
        } else if ty == 42 && fx == 0 && fy / 18 % 2 == 1 {
            self.lantern(px, py, fy / 36);
        }
        if ty == 4 && self.one_in(40) && fx < 66 {
            let kind = TORCH_DUST[(t.frame_y as i32 / 22).clamp(0, 23) as usize];
            let x = match fx {
                22 => 6,
                44 => 2,
                _ => 4,
            };
            let disco = env.disco();
            let d = self.spark(px + x, py, (4, 4), kind);
            if kind == 66 {
                d.color = Color::new(disco[0], disco[1], disco[2], 255);
                d.no_gravity = true;
            }
        }
        if ty == 93 && self.one_in(40) && fx == 0 && fy / 18 % 3 == 0 {
            let kind = match fy / 54 {
                0 | 6 | 7 | 8 | 10 | 14 | 15 | 16 => 6,
                20 => 59,
                44 => 57,
                45 => 242,
                _ => -1,
            };
            if kind != -1 {
                self.spark(px + 4, py + 2, (4, 4), kind);
            }
        }
        if ty == 100 && self.one_in(40) && fx < 36 && fy / 18 % 2 == 0 {
            let kind = match fy / 36 {
                0 | 5 | 7 | 8 | 10 | 12 | 14 | 15 | 16 => 6,
                20 => 59,
                44 => 57,
                45 => 242,
                _ => -1,
            };
            if kind != -1 {
                let x = match (fx != 0, self.next(3) != 0) {
                    (true, true) => 0,
                    (true, false) => 6,
                    (false, true) => 14,
                    (false, false) => 4,
                };
                self.spark(px + x, py + 2, (4, 4), kind);
            }
        }
        if ty == 98 && self.one_in(40) && fy == 0 && fx == 0 {
            self.spark(px + 12, py + 2, (4, 4), 6);
        }
        if (ty == 49 || ty == 372) && fx == 0 && self.one_in(2) {
            let kind = if ty == 49 { 172 } else { 242 };
            let i = self.dust(px + 4, py - 4, (4, 4), kind, 100).dust_index as usize;
            let small = self.one_in(3);
            let d = &mut self.dust.dust[i];
            d.scale = if small { 0.5 } else { 0.9 };
            if !small {
                d.no_gravity = true;
            }
            mul(&mut d.velocity, 0.3);
            d.velocity.y -= 1.5;
        }
        if ty == 34 && self.one_in(40) && fx % 108 < 54 {
            let style = fy / 54 + if fx >= 108 { 37 * (fx / 108) } else { 0 };
            if fy / 18 % 3 == 1 && fx / 18 % 3 != 1 {
                let kind = match style {
                    0..=5 | 12 | 13 | 16 | 19 | 21 => 6,
                    25 => 59,
                    50 => 57,
                    51 => 242,
                    _ => -1,
                };
                if kind != -1 {
                    self.spark(px, py + 2, (14, 6), kind);
                }
            }
        }
        if ty == 83 && self.harvestable(fx / 18, j) {
            self.herb(px, py, fx / 18);
        }
        self.ambient(i, j, t, fx, fy);
    }

    /// The last `else if` chain of `DrawTiles_EmitParticles`: evil and hallowed ground, furnaces, hellstone, and `Main.tileShine`.
    fn ambient(&mut self, i: i32, j: i32, t: &Tile, fx: i32, fy: i32) {
        let env = self.env;
        let (px, py) = (i * 16, j * 16);
        let ty = t.tile_type as i32;
        let full = (16, 16);
        if ty == 22 && self.one_in(400) || matches!(ty, 23 | 24 | 32) && self.one_in(500) || matches!(ty, 25 | 112) && self.one_in(700) {
            self.dust(px, py, full, 14, 0);
        } else if matches!(ty, 31 | 696) && self.one_in(20) {
            if fx >= 36 {
                let d = self.dust(px, py, full, 5, 100);
                d.velocity.y = 0.0;
                d.velocity.x *= 0.3;
            } else {
                self.dust(px, py, full, 14, 100);
            }
        } else if matches!(ty, 26 | 695) && self.one_in(20) {
            if fx >= 54 {
                let d = self.dust(px, py, full, 5, 100);
                d.scale = 1.5;
                d.no_gravity = true;
                mul(&mut d.velocity, 0.75);
            } else {
                self.dust(px, py, full, 14, 100);
            }
        } else if matches!(ty, 71 | 72) && t.color() == 0 && self.one_in(500) {
            self.dust_with(px, py, full, 41, 250, Color::default(), 0.8);
        } else if matches!(ty, 17 | 77 | 133) && self.one_in(40) {
            if fx == 18 && fy == 18 {
                self.fire(px - 4, py - 6, (8, 6), 3);
            }
        } else if ty == 405 && self.one_in(20) {
            if fx == 18 && fy == 18 {
                self.fire(px - 4, py - 6, (24, 10), 5);
            }
        } else if matches!(ty, 37 | 58 | 76 | 684) && self.one_in(250) {
            let scale = self.next(3) as f32;
            let d = self.dust_with(px, py, full, 6, 0, Color::default(), scale);
            if d.scale > 1.0 {
                d.no_gravity = true;
            }
            if ty != 37 {
                d.no_light = true;
            }
        } else if matches!(ty, 61 | 703) {
            if fx == 144 && self.one_in(60) {
                self.dust_with(px, py, full, 44, 250, Color::default(), 0.4).fade_in = 0.7;
            }
        } else if main::TILE_SHINE.get(ty as u32) > 0 {
            // As the potions show it: an ore that Spelunker lights up glitters more, and its glitter gives light.
            let light = sight::seen_light(env, t, [fx, fy], env.light(i, j));
            let most = light[0].max(light[1]).max(light[2]);
            if most <= 20 || self.next(main::TILE_SHINE.get(ty as u32)) >= most as i32 / 30 {
                return;
            }
            // Of the chests only the gold ones and their like glint.
            if matches!(ty, 21 | 441) && !(36..180).contains(&fx) && !(396..=409).contains(&fx) || matches!(ty, 467 | 468) && !(144..180).contains(&fx) {
                return;
            }
            if ty == 617 {
                let (x, y) = (i - t.frame_x as i32 / 18 % 3, j - t.frame_y as i32 / 18 % 4);
                let top = if self.world.in_bounds(x + 1, y + 1) && !is_visible(self.world.tile(x + 1, y + 1), env) { y + 3 } else { y };
                if j < top {
                    return;
                }
            }
            let color = match ty {
                178 => match fx / 18 {
                    0 => [255, 0, 255],
                    1 | 6 => [255, 255, 0],
                    2 => [0, 0, 255],
                    3 => [0, 255, 0],
                    4 => [255, 0, 0],
                    _ => [255, 255, 255],
                },
                63 | 639 => [0, 0, 255],
                64 | 12 | 665 | 204 => [255, 0, 0],
                65 => [0, 255, 0],
                66 | 566 => [255, 255, 0],
                67 => [255, 0, 255],
                211 => [50, 255, 100],
                _ => [255, 255, 255],
            };
            self.dust_with(px, py, full, 43, 254, Color::new(color[0], color[1], color[2], 255), 0.5).velocity = Vec2::ZERO;
        } else if main::TILE_SOLID.has(ty as u32) && env.shimmer_alpha > 0.0 {
            let light = sight::seen_light(env, t, [fx, fy], env.light(i, j));
            let most = light[0].max(light[1]).max(light[2]);
            if most > 20 && (self.next(500) as f32) < 2.0 * env.shimmer_alpha {
                self.dust_with(px, py, full, 43, 254, WHITE, (most as f32 / 255.0 + 1.0) / 2.0).velocity = Vec2::ZERO;
            }
        }
    }

    /// A furnace's fire: all but one in `n` float.
    fn fire(&mut self, x: i32, y: i32, size: (i32, i32), n: i32) {
        let i = self.dust(x, y, size, 6, 100).dust_index as usize;
        if self.next(n) != 0 {
            self.dust.dust[i].no_gravity = true;
        }
    }

    /// The campfire's smoke (and the hanging brazier's, 592).
    fn smoke(&mut self, x: i32, y: i32, frame_x: i32) {
        let i = self.dust(x, y, (4, 8), 31, 100).dust_index as usize;
        let shift = match frame_x {
            0 => self.next(8),
            36 => -self.next(8),
            _ => 0,
        };
        let (alpha, up, fade) = (self.next(100), self.next(10), self.next(10));
        let d = &mut self.dust.dust[i];
        d.position.x += shift as f32;
        d.alpha += alpha;
        mul(&mut d.velocity, 0.2);
        d.velocity.y -= 0.5 + up as f32 * 0.1;
        d.fade_in = 0.5 + fade as f32 * 0.1;
    }

    /// The lit half of a hanging lantern (42), by style.
    fn lantern(&mut self, px: i32, py: i32, style: i32) {
        match style {
            7 => {
                if self.one_in(50) {
                    mul(&mut self.dust(px + 4, py + 4, (8, 8), 58, 150).velocity, 0.5);
                }
                if self.one_in(100) {
                    let kind = self.rng.next_range(16, 18);
                    if let Some(g) = self.gore(Vec2::new((px - 2) as f32, (py - 4) as f32), Vec2::ZERO, kind, 1.0, false) {
                        g.scale *= 0.7;
                        mul(&mut g.velocity, 0.25);
                    }
                }
            }
            29 if self.one_in(40) => {
                self.spark(px + 4, py, (8, 8), 59);
            }
            50 if self.one_in(10) => {
                self.spark(px + 4, py, (8, 8), 57);
            }
            51 if self.one_in(40) => {
                self.spark(px + 4, py + 2, (4, 4), 242);
            }
            _ => {}
        }
    }

    /// Tile 718 at night: two star gores and a sparkle, rising. `RollLuck` with luck 0.
    fn glitter(&mut self, px: i32, py: i32) {
        for (range, kind, a, b) in [(100, 16, 31, 41), (60, 17, 41, 51)] {
            if !self.one_in(range) {
                continue;
            }
            let x = px + self.next(16);
            let Some(first) = self.gore(Vec2::new(x as f32, (py - 12) as f32), Vec2::ZERO, kind, 1.0, false).map(|g| g.gore_index as usize) else { continue };
            let (scale, up, more, halve) = self.rise(a, b);
            let g = &mut self.gore.gore[first];
            g.scale *= scale;
            shape(&mut g.velocity, up + more, halve, g.scale);
            // Vanilla makes a second gore in the same place.
            let (s, p, v) = (g.scale, g.position, g.velocity);
            if let Some(g) = self.gore(Vec2::new(px as f32, py as f32), Vec2::ZERO, kind, 1.0, false) {
                (g.scale, g.position, g.velocity) = (s, p, v);
            }
        }
        if self.one_in(30) {
            let i = self.dust(px, py - 2, (1, 1), 58, 150).dust_index as usize;
            let (scale, up, more, halve) = self.rise(51, 61);
            let d = &mut self.dust.dust[i];
            d.scale *= scale;
            d.color = Color::new(255, 255, 255, 0);
            shape(&mut d.velocity, up + more, halve, d.scale);
        }
    }

    /// The draws of `glitter`: the scale factor, the lift, the extra lift (one in five) and the halving (one in three).
    fn rise(&mut self, a: i32, b: i32) -> (f32, f32, f32, bool) {
        let scale = self.rng.next_float() * 0.5 + 0.75;
        let up = self.rng.next_range(5, a) as f32 * 0.1;
        let more = if self.one_in(5) { self.rng.next_range(5, b) as f32 * 0.1 } else { 0.0 };
        (scale, up, more, self.one_in(3))
    }

    /// `WorldGen.SolidTile3(i, j)`.
    fn solid3(&self, i: i32, j: i32) -> bool {
        let w = self.world;
        if i < 1 || j < 1 || i >= w.width as i32 - 1 || j >= w.height as i32 - 1 {
            return false;
        }
        let t = w.tile(i, j);
        t.active() && !t.in_active() && main::TILE_SOLID.has(t.tile_type as u32) && !main::TILE_SOLID_TOP.has(t.tile_type as u32)
    }

    /// `NextVector2Circular(w, h)` (`inside`) or `NextVector2CircularEdge(w, h)`.
    fn circle(&mut self, w: f32, h: f32, inside: bool) -> Vec2 {
        let a = std::f32::consts::TAU * self.rng.next_float();
        let k = if inside { self.rng.next_float() } else { 1.0 };
        Vec2::new(a.cos() * w * k, a.sin() * h * k)
    }

    /// The crumbs under a ceiling, or rarely in the open: `KillTile_MakeTileDust`, up to three times.
    fn rubble(&mut self, i: i32, j: i32, t: &Tile) {
        let w = self.world;
        let mut skip = false;
        let mut faint = false;
        let mut count = 3;
        if (j as f64) < w.world_surface {
            if self.next(10) != 0 {
                skip = true;
            } else {
                count -= 1;
                faint = true;
            }
        }
        skip |= !tile_sets::MAKES_RUBBLE_DUST.has(t.tile_type as u32);
        // `ActiveAndWalkableTile(i, j + 1)`.
        if !skip && w.in_bounds(i, j + 1) {
            let b = w.tile(i, j + 1);
            skip = b.active() && main::TILE_SOLID.has(b.tile_type as u32) && !b.in_active();
        }
        if !skip && !wall_sets::ALLOWS_WIND.has(t.wall as u32) {
            if self.one_in(2) {
                skip = true;
            } else {
                count -= 1;
            }
        }
        if skip {
            return;
        }
        let ctx = Ctx { i, j, ty: t.tile_type as i32, fx: t.frame_x as i32, fy: t.frame_y as i32, liq: t.liquid as i32 };
        for _ in 0..count {
            let s = tile_dust::choose(&ctx, &mut KillDust { w, rng: self.rng });
            let Some(slot) = self.kill_dust(i * 16, j * 16, &s) else { continue };
            let d = &mut self.dust.dust[slot];
            d.position.y += 8.0;
            mul(&mut d.velocity, 0.1);
            if faint {
                d.scale -= 0.3;
            }
        }
    }

    /// The `Dust.NewDust` call `KillTile_MakeTileDust` ends with (`TileDustSpawn.cs`), for the variants the rubble blocks can give.
    fn kill_dust(&mut self, px: i32, py: i32, s: &tile_dust::DustSpawn) -> Option<usize> {
        let full = (16, 16);
        let d = match s.variant {
            tile_dust::SPAWN_PLAIN => self.dust(px, py, full, s.dust_type, 0),
            tile_dust::SPAWN_NO_LIGHT => {
                let d = self.dust_with(px, py, full, s.dust_type, 75, Color::default(), 0.75);
                d.no_light = true;
                d
            }
            tile_dust::SPAWN_BLUE_193 => self.dust_with(px, py, full, s.dust_type, 75, Color::new(0, 80, 255, 100), 0.75),
            tile_dust::SPAWN_BLUE_197 => self.dust_with(px, py, full, s.dust_type, 75, Color::new(97, 200, 255, 100), 0.75),
            tile_dust::SPAWN_DISCO_NO_EMIT => {
                let c = self.env.disco();
                let d = self.dust_with(px, py, full, s.dust_type, 0, Color::new(c[0], c[1], c[2], 255), 1.0);
                d.no_gravity = true;
                d.no_light_emittance = true;
                d
            }
            _ => return None,
        };
        Some(d.dust_index as usize)
    }

    /// The glints of Dangersense, Spelunker and Biome Sight (`DrawSingleTile`, `DrawAnimatedTile_AdjustForVisionChangers`).
    fn sight(&mut self, i: i32, j: i32, t: &Tile) {
        let env = self.env;
        let s = env.anim.sight;
        let (px, py, full) = (i * 16, j * 16, (16, 16));
        if s.danger && sight::is_dangerous(&s, t) && self.one_in(30) {
            let d = self.dust_with(px, py, full, 60, 100, Color::default(), 0.3);
            (d.fade_in, d.no_light, d.no_gravity) = (1.0, true, true);
            mul(&mut d.velocity, 0.1);
        }
        if s.treasure && sight::is_treasure(t.tile_type, t.frame_x as i32, t.frame_y as i32) && self.one_in(60) {
            let d = self.dust_with(px, py, full, 204, 150, Color::default(), 0.3);
            (d.fade_in, d.no_light) = (1.0, true);
            mul(&mut d.velocity, 0.1);
        }
        self.biome_sight(i, j, t);
    }

    fn biome_sight(&mut self, i: i32, j: i32, t: &Tile) {
        if !self.env.anim.sight.biome {
            return;
        }
        let Some([r, g, b]) = sight::biome_color(self.env, t.tile_type) else { return };
        if self.one_in(480) {
            let d = self.dust_with(i * 16, j * 16, (16, 16), 267, 150, Color::new(r, g, b, 255), 0.3);
            (d.fade_in, d.no_gravity, d.no_light_emittance) = (1.0, true, true);
            mul(&mut d.velocity, 0.1);
        }
    }

    /// `TeleportPylonsSystem.SpawnInWorldDust` about the crystal at (`x`, `y`)'s pylon.
    fn pylon(&mut self, x: i32, y: i32, t: &Tile) {
        let (r, g, b) = match t.frame_x / 54 {
            0 | 9 | 10 => (0.05, 0.8, 0.3),
            1 => (0.7, 0.8, 0.05),
            2 => (0.5, 0.3, 0.7),
            3 => (0.4, 0.4, 0.6),
            4 => (0.2, 0.2, 0.95),
            5 => (0.85, 0.45, 0.1),
            6 => (1.0, 1.0, 1.2),
            7 => (0.4, 0.7, 1.2),
            8 => (0.7, 0.7, 0.7),
            _ => (1.0, 1.0, 1.0),
        };
        // A mod's: its own light.
        let (r, g, b) = match self.world.own_at(x, y).and_then(|n| self.world.own_lights.get(n as usize - terraria_rs::item::modded::VANILLA_TILES as usize).copied().flatten()) {
            Some([r, g, b]) => (r, g, b),
            None => (r, g, b),
        };
        let ch = |v: f32| (v * 255.0).min(255.0) as u8;
        let bob = ((self.env.anim.global_time_wrapped_hourly * std::f32::consts::TAU / 5.0) as f64).sin() as f32 * 4.0;
        let d = self.dust_with(x * 16 + 24 - 15, (y * 16 + 24 - 23) + bob as i32, (30, 46), 43, 254, Color::new(ch(r), ch(g), ch(b), 255), 0.5);
        mul(&mut d.velocity, 0.1);
        d.velocity.y -= 0.2;
    }

    /// `VoidLensHelper.Update`: the portal's light, and the sparks that turn into it.
    fn lens(&mut self, x: i32, y: i32) {
        let [cx, cy] = lens_middle(x, y);
        self.nw.light_calls.push(LightCall::Rgb(cx as i32 / 16, cy as i32 / 16, [0.4, 0.2, 0.9]));
        if !self.one_in(3) {
            return;
        }
        let near = self.one_in(2);
        let tau = std::f64::consts::TAU;
        let angle = self.rng.next_double() * tau - self.rng.next_double() * tau;
        let v = Vec2::new(-angle.sin() as f32 * 0.5, angle.cos() as f32);
        let kind = [86, 88][self.next(2) as usize];
        let spawn = Spawn { width: 0, height: 0, ..Spawn::at(Vec2::new(cx - v.x * 30.0, cy - v.y * 30.0), kind) };
        let i = new_dust(self.dust, self.denv, self.nw, self.rng, spawn);
        let far = if near { self.rng.next_range(10, 21) } else { self.rng.next_range(5, 10) } as f32 / (v.x * v.x + v.y * v.y).sqrt();
        let speed = if near { Vec2::new(-v.y * 2.0, v.x * 2.0) } else { Vec2::new(v.y * 3.0, -v.x * 3.0) };
        let scale = 0.5 + self.rng.next_float();
        let d = &mut self.dust.dust[i];
        (d.no_gravity, d.no_light_emittance, d.scale, d.fade_in) = (true, true, scale, 0.5);
        d.position = Vec2::new(cx - v.x * far + speed.x * 10.0, cy - v.y * far + speed.y * 10.0);
        d.velocity = Vec2::new(-speed.x, -speed.y);
    }

    fn harvestable(&self, style: i32, y: i32) -> bool {
        sight::is_harvestable(self.world, self.env, style, y)
    }

    /// `EmitAlchemyHerbParticles`.
    fn herb(&mut self, px: i32, py: i32, style: i32) {
        let full = (16, 16);
        match style {
            0 if self.one_in(100) => {
                let d = self.dust_with(px, py - 4, full, 19, 160, Color::default(), 0.1);
                d.velocity.x /= 2.0;
                d.velocity.y /= 2.0;
                d.no_gravity = true;
                d.fade_in = 1.0;
            }
            1 if self.one_in(100) => {
                self.dust_with(px, py, full, 41, 250, Color::default(), 0.8);
            }
            3 => {
                if self.one_in(200) {
                    self.dust_with(px, py, full, 14, 100, Color::default(), 0.2).fade_in = 1.2;
                }
                if self.one_in(75) {
                    mul(&mut self.dust(px, py, full, 27, 100).velocity, 0.5);
                }
            }
            4 if self.one_in(150) => {
                let d = self.dust(px, py, (16, 8), 16, 0);
                d.velocity.x /= 3.0;
                d.velocity.y /= 3.0;
                d.velocity.y -= 0.7;
                d.alpha = 50;
                d.scale *= 0.1;
                d.fade_in = 0.9;
                d.no_gravity = true;
            }
            5 if self.one_in(40) => {
                let d = self.dust_with(px, py - 6, full, 6, 0, Color::default(), 1.5);
                d.velocity.y -= 2.0;
                d.no_gravity = true;
            }
            6 if self.one_in(30) => {
                self.dust_with(px, py, full, 43, 254, Color::new(50, 255, 255, 255), 0.5).velocity = Vec2::ZERO;
            }
            _ => {}
        }
    }

    /// `EmitLivingTreeLeaf`: below the leaf block, and half the time from its windward side.
    fn living_tree_leaf(&mut self, x: i32, y: i32, kind: i32) {
        let (w, wind) = (self.world, self.env.wind_for_visuals);
        let paint = w.tile(x, y).color();
        let open = |x: i32, y: i32| !solid(w, x, y) && w.tile(x, y).liquid == 0;
        let blocked = wind < -0.2 && (solid(w, x - 1, y + 1) || solid(w, x - 2, y + 1)) || wind > 0.2 && (solid(w, x + 1, y + 1) || solid(w, x + 2, y + 1));
        if open(x, y + 1) && !blocked {
            if let Some(g) = self.gore(Vec2::new((x * 16) as f32, (y * 16 + 16) as f32), Vec2::ZERO, kind, 1.0, true) {
                g.frame.current_column = paint;
            }
        }
        if self.one_in(2) {
            let side = if wind > 0.2 {
                1
            } else if wind < -0.2 {
                -1
            } else {
                0
            };
            if open(x + side, y) {
                let px = x * 16 + 8 + 4 * side + if side == -1 { -10 } else { 0 };
                if let Some(g) = self.gore(Vec2::new(px as f32, (y * 16 + 8) as f32), Vec2::ZERO, kind, 1.0, true) {
                    g.frame.current_column = paint;
                }
            }
        }
    }

    /// `EmitLiquidDrops`: a drip, unless one is already falling there.
    fn liquid_drops(&mut self, i: i32, j: i32, t: &Tile) {
        let ty = t.tile_type;
        let num = match ty {
            374 => 120,
            375 | 461 => 180,
            _ => 60,
        };
        if t.liquid != 0 || !self.one_in(num * 2) {
            return;
        }
        let near = Rect { x: i * 16 - 34, y: j * 16 - 100, width: 16 + 68, height: 400 };
        let falling = |g: &Gore| g.active && is_drip(g.kind) && near.intersects(&Rect { x: g.position.x as i32, y: g.position.y as i32, width: 16, height: 16 });
        if self.gore.gore[..self.gore.capacity()].iter().any(falling) {
            return;
        }
        let kind = match (ty, self.facts.water_style) {
            (374, _) => 716,
            (375, _) => 717,
            (709, _) => 1383,
            (461, _) => match self.facts.zones {
                [_, _, true] => 1162,
                [_, true, _] => 1161,
                [true, _, _] => 1160,
                _ => 943,
            },
            (_, 13 | 14) => 706,
            (_, 12) => 1147,
            (_, s) if s > 1 => 706 + s - 1,
            _ => 706,
        };
        if let Some(g) = self.gore(Vec2::new((i * 16) as f32, (j * 16) as f32), Vec2::ZERO, kind, 1.0, false) {
            g.velocity = Vec2::ZERO;
        }
    }

    /// `EmitTreeLeaves`: a leaf from a tree's top or branch.
    fn tree_leaves(&mut self, x: i32, y: i32, t: &Tile, leaf_frequency: i32) {
        let (w, env) = (self.world, self.env);
        let side = match t.frame_x {
            22 => 0,
            44 => 1,
            66 => -1,
            _ => return,
        };
        // The draw reaches a tree's foliage only when its tile is lit.
        if t.liquid > 0 || env.light(x, y)[..3] == [0; 3] {
            return;
        }
        let Some(ground) = leaf_ground(w, t.tile_type, x, y, side) else { return };
        let kind = tree_leaf(x, t, ground, env.anim.hallow_bg);
        if matches!(kind, -1 | 912 | 913 | 1278) {
            return;
        }
        let hallow = matches!(kind, 917..=925 | 1113..=1121);
        let mut chance = leaf_frequency;
        if hallow {
            chance /= 2;
        }
        if ((y as f64) < w.world_surface) == env.anim.remix_world {
            chance = 10000;
        }
        if side != 0 {
            chance *= 3;
        }
        if !self.one_in(chance) {
            return;
        }
        let mut at = Vec2::new((x * 16 + 8) as f32, (y * 16 + 8) as f32);
        if side != 0 {
            // `tilePosX - grassPosX`: away from the trunk.
            at.x += (-side * 12) as f32;
            let row = match t.frame_y {
                220 => 1,
                242 => 2,
                _ => 0,
            };
            let (dx, dy) = match (t.frame_x == 66, row) {
                (true, 2) => (0.0, 8.0),
                (true, _) => (0.0, -6.0),
                (false, 0) => (0.0, 4.0),
                (false, 1) => (2.0, -6.0),
                (false, _) => (6.0, -6.0),
            };
            at.x += dx;
            at.y += dy;
        } else {
            at.x -= 16.0;
            at.y -= 16.0;
            if hallow {
                at.y -= (self.next(28) * 4) as f32;
            }
        }
        let (cx, cy) = to_tile_coordinates(at);
        if solid(w, cx, cy) {
            return;
        }
        // `Utils.RandomVector2(Main.rand, -2, 2)`.
        let velocity = Vec2::new(self.rng.next_float() * 4.0 - 2.0, self.rng.next_float() * 4.0 - 2.0);
        let scale = 0.7 + self.rng.next_float() * 0.6;
        if let Some(g) = self.gore(at, velocity, kind, scale, false) {
            g.frame.current_column = t.color();
        }
    }
}

/// `velocity *= 0.2; velocity.Y -= up; (*= 0.5); /= scale` of tile 718's particles.
fn shape(v: &mut Vec2, up: f32, halve: bool, scale: f32) {
    mul(v, 0.2);
    v.y -= up;
    if halve {
        mul(v, 0.5);
    }
    v.x /= scale;
    v.y /= scale;
}

/// `WorldGen.GetTreeLeaf`'s `passStyle`: the leaf gore of a tree, by its own type, then by the ground it stands on.
fn tree_leaf(x: i32, top: &Tile, ground: u16, hallow_bg: i32) -> i32 {
    match top.tile_type {
        596 => return 1248,
        616 => return 1257,
        634 => return 1278,
        ty @ 583..=589 => return 1249 + (ty as i32 - 583),
        _ => {}
    }
    match ground {
        2 | 477 => 910,
        60 => 914,
        70 => 912,
        23 | 112 => 915,
        199 | 234 => 916,
        53 => 911,
        116 => 919,
        147 => 913,
        633 => 1278,
        109 | 492 => {
            let frame = match top.frame_y {
                220 => 1,
                242 => 2,
                _ => 0,
            };
            // `GetHollowTreeFoliageStyle() == 20`.
            if matches!(hallow_bg, 2 | 3) {
                917 + 196 + [0, 0, 0, 1, 2, 1, 3, 4, 5, 6, 6, 6, 7, 7, 7, 8, 8, 8][(frame + x % 6 * 3) as usize]
            } else {
                917 + [2, 1, 7, 4, 5, 6, 3, 8, 0][(frame + x % 3 * 3) as usize]
            }
        }
        _ => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        let mut w = World::new(60, 60);
        w.world_surface = 40.0;
        w
    }

    fn put(w: &mut World, x: i32, y: i32, ty: u16, fx: i16, fy: i16) {
        let t = w.tile_mut(x, y);
        t.set_active(true);
        t.tile_type = ty;
        t.frame_x = fx;
        t.frame_y = fy;
    }

    /// Runs `ticks` walks over the world and returns every dust and gore made, as (type, position, velocity).
    fn walk(w: &World, env: &DrawEnv, ticks: u64) -> (Vec<Dust>, Vec<Gore>) {
        walk_area(w, env, ticks, Area { x0: 5, x1: 55, y0: 5, y1: 50 })
    }

    fn walk_area(w: &World, env: &DrawEnv, ticks: u64, area: Area) -> (Vec<Dust>, Vec<Gore>) {
        let denv = DustEnv {
            game_menu: false,
            game_paused: false,
            generating_world: false,
            server: false,
            screen_position: Vec2::new(0.0, 0.0),
            screen_width: 960,
            screen_height: 960,
            max_dust_to_draw: 6000,
            child_safety_enabled: false,
            sandstorm_visuals: false,
        };
        let mut nw = NativeWorld::new(w, trs_world::light::LightView::default());
        nw.gore_sizes = vec![Some((16, 16)); GORE_ID_COUNT as usize + 1];
        let mut rng = UnifiedRandom::new(7);
        let (mut dusts, mut gores) = (Vec::new(), Vec::new());
        for tick in 0..ticks {
            let (mut dust, mut gore) = (DustPool::new(6000), GorePool::new(600));
            let mut e = Emitter {
                dust: &mut dust,
                gore: &mut gore,
                denv: &denv,
                genv: &GoreEnv::default(),
                nw: &mut nw,
                rng: &mut rng,
                world: w,
                env,
                facts: Facts::default(),
                wanted: Vec::new(),
                particles: Vec::new(),
            };
            e.run(area, tick);
            dusts.extend(dust.dust.into_iter().filter(|d| d.active));
            gores.extend(gore.gore.into_iter().filter(|g| g.active));
        }
        (dusts, gores)
    }

    #[test]
    fn a_campfire_smokes_every_fourth_tick_one_in_three() {
        let mut w = world();
        for x in 0..3 {
            for y in 0..2 {
                put(&mut w, 20 + x, 20 + y, 215, 18 * x as i16, 18 * y as i16);
            }
        }
        let (dust, _) = walk(&w, &DrawEnv::default(), 4000);
        // Three top tiles, 1000 walks, one in three.
        assert!((900..1100).contains(&dust.len()), "{}", dust.len());
        assert!(dust.iter().all(|d| d.kind == 31 && d.velocity.y < 0.0 && d.alpha >= 100 && d.position.x >= 315.0 && d.position.x <= 370.0));
        // Put out (the lower half of the sheet), it does not.
        for x in 0..3 {
            w.tile_mut(20 + x, 20).frame_y = 36;
            w.tile_mut(20 + x, 21).frame_y = 54;
        }
        assert!(walk(&w, &DrawEnv::default(), 4000).0.is_empty());
    }

    #[test]
    fn a_torch_sparks_in_its_dust_and_an_unlit_one_does_not() {
        let mut w = world();
        put(&mut w, 20, 20, 4, 0, 7 * 22);
        let (dust, _) = walk(&w, &DrawEnv::default(), 16000);
        assert!((60..140).contains(&dust.len()), "{}", dust.len());
        assert!(dust.iter().all(|d| d.kind == 65));
        w.tile_mut(20, 20).frame_x = 66;
        assert!(walk(&w, &DrawEnv::default(), 16000).0.is_empty());
    }

    #[test]
    fn a_dripping_block_drips_once_and_a_vine_gives_nothing() {
        let mut w = world();
        put(&mut w, 20, 20, 374, 0, 0);
        put(&mut w, 30, 20, 52, 0, 0);
        let (dust, gore) = walk(&w, &DrawEnv::default(), 4800);
        assert!(dust.is_empty() && !gore.is_empty());
        assert!(gore.iter().all(|g| g.kind == 716 && g.velocity == Vec2::ZERO));
    }

    #[test]
    fn rubble_falls_from_a_stone_ceiling_underground() {
        let mut w = world();
        w.world_surface = 6.0;
        for x in 5..55 {
            put(&mut w, x, 20, 1, 18, 18);
        }
        let (dust, _) = walk(&w, &DrawEnv::default(), 8000);
        assert!(dust.len() > 50 && dust.iter().all(|d| d.kind == 1), "{}", dust.len());
        // Standing on a floor it does not.
        for x in 5..55 {
            put(&mut w, x, 21, 19, 0, 0);
        }
        assert!(walk(&w, &DrawEnv::default(), 8000).0.is_empty());
    }

    #[test]
    fn a_tree_top_and_a_branch_drop_leaves_in_the_wind() {
        let mut w = world();
        put(&mut w, 20, 15, 5, 22, 198);
        put(&mut w, 30, 15, 5, 44, 198);
        for x in [20, 31] {
            put(&mut w, x, 25, 2, 18, 0);
        }
        let env = DrawEnv { wind_for_visuals: 1.5, ..DrawEnv::default() };
        let (_, gore) = walk(&w, &env, 7000);
        assert!(gore.iter().all(|g| g.kind == 910));
        // One in 70 a tick from the top, a third of that from the branch.
        let (top, branch): (Vec<_>, Vec<_>) = gore.iter().partition(|g| g.position.x < 400.0);
        assert!((70..135).contains(&top.len()) && (18..55).contains(&branch.len()), "{} {}", top.len(), branch.len());
        // Under water, and without ground, nothing falls.
        w.tile_mut(20, 15).liquid = 255;
        w.tile_mut(31, 25).set_active(false);
        w.tile_mut(31, 25).tile_type = 0;
        assert!(walk(&w, &env, 7000).1.is_empty());
    }

    /// `cargo test --release -p trs_client --lib walk_cost -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement"]
    fn walk_cost() {
        let mut w = World::new(200, 160);
        for x in 0..200 {
            for y in 0..160 {
                put(&mut w, x, y, 1, 18, 18);
            }
        }
        let start = std::time::Instant::now();
        walk_area(&w, &DrawEnv::default(), 400, Area { x0: 40, x1: 162, y0: 40, y1: 112 });
        println!("{:.0} us a tick", start.elapsed().as_micros() as f64 / 400.0);
    }

    #[test]
    fn leaves_follow_the_ground_and_the_wind() {
        let mut top = Tile::default();
        top.tile_type = 5;
        top.frame_y = 220;
        assert_eq!(tree_leaf(10, &top, 2, 0), 910);
        assert_eq!(tree_leaf(10, &top, 109, 0), 917 + 5);
        assert_eq!(tree_leaf(10, &top, 109, 2), 1113 + 7);
        assert_eq!((leaf_frequency(0.05), leaf_frequency(-0.55), leaf_frequency(2.0)), (14000, 910, 70));
    }
}
