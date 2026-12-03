//! Minecart tracks (plans/61 unit 47): pristine `Minecart.cs` over the native tile grid, with the generated tables of
//! `minecart_table`. Pure functions: what pristine writes to the world (FrameTrack's track frames, its `KillTile`) and its
//! delegate calls (the landing sound and sparks inside TrackCollision) come back as data for the caller to send.
//!
//! Pristine: TrackCollision 562, FrameTrack 958, GetNearbyTilesSetLookupIndex 1185, GetOnTrack 1215, OnTrack 1260,
//! TrackRotation 1272, GetWheelsPositions 1284, GetMagnetPosition 1307. A tile is `Main.tile[x, y]`: a missing one reads as
//! `new Tile()` (all zero); outside the grid is an error (pristine's IndexOutOfRangeException).

use super::minecart_table::{
    BOOST_LEFT, FIRST_PRESSURE_FRAME, LEFT_SIDE_CONNECTION, RIGHT_SIDE_CONNECTION, TILE_HEIGHT, TRACK_SWITCH_OPTIONS, TRACK_TYPE,
};
use crate::tile_grid::{Grid, TileRecord};

/// A grid read out of range or a track frame outside the tables (pristine throws).
pub const TRACK_ERR: i32 = -1;

const TRACK_TILE: u16 = 314;

/// `Minecart.Customization` (`Player.MinecartSettings`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Customization {
    pub texture_width: f32,
    pub wheel_offset: (f32, f32),
    pub magnet_offset: (f32, f32),
}

impl Customization {
    /// `Customization.Default`.
    pub const DEFAULT: Customization = Customization { texture_width: 50.0, wheel_offset: (12.0, 0.0), magnet_offset: (25.0, 26.0) };
}

fn tile(g: &Grid, x: i32, y: i32) -> Result<TileRecord, i32> {
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        return Err(TRACK_ERR);
    }
    let t = g.records[x as usize * g.height + y as usize];
    Ok(if t.present == 0 { TileRecord::default() } else { t })
}

fn front(t: &TileRecord) -> i32 {
    t.frame_x as i32
}

fn back(t: &TileRecord) -> i32 {
    t.frame_y as i32
}

fn frame(f: i32) -> Result<usize, i32> {
    usize::try_from(f).ok().filter(|f| *f < TRACK_TYPE.len()).ok_or(TRACK_ERR)
}

fn height(f: i32, k: i32) -> Result<i32, i32> {
    let k = usize::try_from(k).ok().filter(|k| *k < 8).ok_or(TRACK_ERR)?;
    Ok(TILE_HEIGHT[frame(f)?][k])
}

/// `tile.nactive() && tile.type == 314`.
fn is_track(t: &TileRecord) -> bool {
    t.s_header & 0x20 != 0 && t.s_header & 0x40 == 0 && t.tile_type == TRACK_TILE
}

// TrackState.
const NO_TRACK: i32 = -1;
const ABOVE_TRACK: i32 = 0;
const ON_TRACK: i32 = 1;
const BELOW_TRACK: i32 = 2;
const ABOVE_FRONT: i32 = 3;
const ABOVE_BACK: i32 = 4;
const ON_FRONT: i32 = 5;
const ON_BACK: i32 = 6;

/// What TrackCollision leaves: the BitsByte, the `ref` arguments, and how many times its landing branch ran
/// (`delegatesData.MinecartLandingSound` and `WheelSparks(.., 10, ..)`, both with the unchanged `Position`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackOut {
    pub bits: u8,
    pub position: (f32, f32),
    pub velocity: (f32, f32),
    pub last_boost: (f32, f32),
    pub landings: i32,
}

/// `(float)Math.Round(value, 2)` (banker's rounding on the double, as the reference source).
fn round2(v: f32) -> f32 {
    let d = v as f64;
    if d.abs() < 1e16 {
        ((d * 100.0).round_ties_even() / 100.0) as f32
    } else {
        v
    }
}

/// XNA `Vector2.Normalize()` (a reciprocal multiply; a zero vector becomes NaN).
fn normalize(x: f32, y: f32) -> (f32, f32) {
    let k = 1.0f32 / ((x * x + y * y) as f64).sqrt() as f32;
    (x * k, y * k)
}

/// `Minecart.TrackCollision(player, ref Position, ref Velocity, ref lastBoost, Width, Height, followDown, followUp,
/// fallStart, trackOnly, delegatesData)`; `default_gravity` is `Player.defaultGravity`.
#[allow(clippy::too_many_arguments)]
pub fn track_collision(
    g: &Grid,
    s: &Customization,
    default_gravity: f32,
    position: (f32, f32),
    velocity: (f32, f32),
    last_boost: (f32, f32),
    width: i32,
    height_px: i32,
    mut follow_down: bool,
    mut follow_up: bool,
    fall_start: i32,
    track_only: bool,
) -> Result<TrackOut, i32> {
    if follow_down & follow_up {
        follow_down = false;
        follow_up = false;
    }
    let (mut pos, mut vel, mut last_boost) = (position, velocity, last_boost);
    let vector = ((width / 2) as f32 - s.texture_width / 2.0, (height_px / 2) as f32);
    let vector2 = (position.0 + vector.0 + s.magnet_offset.0, position.1 + vector.1 + s.magnet_offset.1);
    let mut num = ((velocity.0 * velocity.0 + velocity.1 * velocity.1) as f64).sqrt() as f32;
    let mut vector3 = normalize(velocity.0, velocity.1);
    let mut vector4 = vector2;
    let mut tile_rec = TileRecord::default();
    let mut flag = false;
    let mut flag2 = true;
    let (mut num2, mut num3, mut num4) = (-1i32, -1i32, -1i32);
    let mut track_state = NO_TRACK;
    let (mut flag3, mut flag4, mut flag5, mut flag6) = (false, false, false, false);
    let mut vector5 = (0.0f32, 0.0f32);
    let mut vector6 = (0.0f32, 0.0f32);
    let mut result = 0u8;
    let mut landings = 0;
    loop {
        let num5 = (vector4.0 / 16.0) as i32;
        let mut num6 = (vector4.1 / 16.0) as i32;
        let num7 = (vector4.0 as i32) % 16 / 2;
        if flag2 {
            num4 = num7;
        }
        let flag7 = num7 != num4;
        if (track_state == ON_BACK || track_state == ON_TRACK || track_state == ON_FRONT) && num5 != num2 {
            let num8 = if track_state != ON_BACK { front(&tile_rec) } else { back(&tile_rec) };
            let conn = if !(vector3.0 < 0.0) { RIGHT_SIDE_CONNECTION[frame(num8)?] } else { LEFT_SIDE_CONNECTION[frame(num8)?] };
            match conn {
                0 => {
                    num6 -= 1;
                    vector4.1 -= 2.0;
                }
                2 => {
                    num6 += 1;
                    vector4.1 += 2.0;
                }
                _ => {}
            }
        }
        let mut track_state2 = NO_TRACK;
        let mut flag8 = false;
        if num5 != num2 || num6 != num3 {
            if flag2 {
                flag2 = false;
            } else {
                flag8 = true;
            }
            tile_rec = tile(g, num5, num6)?;
            flag = is_track(&tile_rec);
        }
        if flag {
            let mut track_state3 = NO_TRACK;
            let num9 = front(&tile_rec);
            let num10 = back(&tile_rec);
            let num11 = height(num9, num7)?;
            match num11 {
                -4 => {
                    if track_state == ON_FRONT {
                        if track_only {
                            vector4 = (vector4.0 - vector6.0, vector4.1 - vector6.1);
                            num = 0.0;
                            track_state2 = ON_FRONT;
                            flag6 = true;
                        } else {
                            track_state2 = NO_TRACK;
                            flag5 = true;
                        }
                    }
                }
                -1 => {
                    if track_state == ON_FRONT {
                        vector4 = (vector4.0 - vector6.0, vector4.1 - vector6.1);
                        num = 0.0;
                        track_state2 = ON_FRONT;
                        flag6 = true;
                    }
                }
                -2 => {
                    if track_state == ON_FRONT {
                        if track_only {
                            vector4 = (vector4.0 - vector6.0, vector4.1 - vector6.1);
                            num = 0.0;
                            track_state2 = ON_FRONT;
                            flag6 = true;
                        } else {
                            if vector3.0 < 0.0 {
                                let num14 = (num5 * 16 + (num7 + 1) * 2) as f32 - vector4.0;
                                vector4.0 += num14;
                                num += num14 / vector3.0;
                            }
                            vector3.0 = 0.0 - vector3.0;
                            result |= 1 << 1;
                            track_state2 = ON_FRONT;
                        }
                    }
                }
                -3 => {
                    if track_state == ON_FRONT {
                        track_state = NO_TRACK;
                        let q = std::f32::consts::PI / 4.0;
                        let angle = if velocity.0 > 0.0 {
                            if LEFT_SIDE_CONNECTION[frame(num9)?] != 2 { q } else { -q }
                        } else if RIGHT_SIDE_CONNECTION[frame(num9)?] != 2 {
                            -q
                        } else {
                            q
                        };
                        // Vector2.Transform(new Vector2(Velocity.X, 0), Matrix.CreateRotationZ(angle)).Y; X is Velocity.X.
                        let (c, sn) = ((angle as f64).cos() as f32, (angle as f64).sin() as f32);
                        let y = velocity.0 * sn + 0.0 * c + 0.0;
                        vector5 = (velocity.0, y);
                        flag4 = true;
                        num = 0.0;
                    }
                }
                _ => {
                    let num12 = (num6 * 16 + num11) as f32;
                    if num5 != num2 && track_state == NO_TRACK && vector4.1 > num12 && vector4.1 - num12 < 2.0 {
                        flag8 = false;
                        track_state = ABOVE_FRONT;
                    }
                    let track_state4 = if !(vector4.1 < num12) {
                        if !(vector4.1 > num12) { ON_TRACK } else { BELOW_TRACK }
                    } else {
                        ABOVE_TRACK
                    };
                    if num10 != -1 {
                        let num13 = (num6 * 16 + height(num10, num7)?) as f32;
                        track_state3 = if !(vector4.1 < num13) {
                            if !(vector4.1 > num13) { ON_TRACK } else { BELOW_TRACK }
                        } else {
                            ABOVE_TRACK
                        };
                    }
                    match track_state4 {
                        ON_TRACK => track_state2 = if track_state3 == ON_TRACK { ON_TRACK } else { ON_FRONT },
                        ABOVE_TRACK => {
                            track_state2 = match track_state3 {
                                ON_TRACK => ON_BACK,
                                BELOW_TRACK => ABOVE_FRONT,
                                ABOVE_TRACK => ABOVE_TRACK,
                                _ => ABOVE_FRONT,
                            }
                        }
                        BELOW_TRACK => {
                            track_state2 = match track_state3 {
                                ON_TRACK => ON_BACK,
                                ABOVE_TRACK => ABOVE_BACK,
                                BELOW_TRACK => BELOW_TRACK,
                                _ => BELOW_TRACK,
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if !flag8 {
            if track_state != track_state2 {
                let mut flag9 = false;
                if flag7 || vector3.1 > 0.0 {
                    match track_state {
                        ABOVE_TRACK => match track_state2 {
                            ABOVE_FRONT => track_state2 = ON_BACK,
                            ABOVE_BACK => track_state2 = ON_FRONT,
                            ABOVE_TRACK => track_state2 = ON_TRACK,
                            _ => {}
                        },
                        ABOVE_FRONT => {
                            if track_state2 == BELOW_TRACK {
                                track_state2 = ON_FRONT;
                            }
                        }
                        ABOVE_BACK => {
                            if track_state2 == BELOW_TRACK {
                                track_state2 = ON_BACK;
                            }
                        }
                        ON_FRONT => {
                            track_state2 = ON_FRONT;
                            flag9 = true;
                        }
                        ON_BACK => {
                            track_state2 = ON_BACK;
                            flag9 = true;
                        }
                        ON_TRACK => {
                            let num15 = height(front(&tile_rec), num7)?;
                            let num16 = height(back(&tile_rec), num7)?;
                            track_state2 = if follow_down {
                                if num15 >= num16 { ON_FRONT } else { ON_BACK }
                            } else if follow_up {
                                if num15 >= num16 { ON_BACK } else { ON_FRONT }
                            } else {
                                ON_FRONT
                            };
                            flag9 = true;
                        }
                        _ => {}
                    }
                    let num17 = match track_state2 {
                        ON_TRACK | ON_FRONT => front(&tile_rec),
                        ON_BACK => back(&tile_rec),
                        _ => -1,
                    };
                    if num17 != -1 {
                        if !flag9 && velocity.1 > default_gravity {
                            let num18 = (position.1 / 16.0) as i32;
                            if fall_start < num18 - 1 {
                                landings += 1;
                            }
                        }
                        if track_state == ABOVE_FRONT && TRACK_TYPE[frame(num17)?] == 1 {
                            flag3 = true;
                        }
                        vector3.1 = 0.0;
                        vector4.1 = (num6 * 16 + height(num17, num7)?) as f32;
                    }
                }
            }
        } else if track_state2 == ON_FRONT || track_state2 == ON_BACK || track_state2 == ON_TRACK {
            if flag && TRACK_TYPE[frame(front(&tile_rec))?] == 1 {
                flag3 = true;
            }
            vector3.1 = 0.0;
        }
        if track_state2 == ON_FRONT {
            let num19 = front(&tile_rec);
            let f19 = frame(num19)?;
            if TRACK_TYPE[f19] == 2 && last_boost.0 == 0.0 && last_boost.1 == 0.0 {
                last_boost = (num5 as f32, num6 as f32);
                if BOOST_LEFT[f19] {
                    result |= 1 << 4;
                } else {
                    result |= 1 << 5;
                }
            }
        }
        num4 = num7;
        track_state = track_state2;
        num2 = num5;
        num3 = num6;
        if num > 0.0 {
            let num20 = vector4.0 % 2.0;
            let num21 = vector4.1 % 2.0;
            let mut num22 = 3.0f32;
            let mut num23 = 3.0f32;
            if vector3.0 < 0.0 {
                num22 = num20 + 0.125;
            } else if vector3.0 > 0.0 {
                num22 = 2.0 - num20;
            }
            if vector3.1 < 0.0 {
                num23 = num21 + 0.125;
            } else if vector3.1 > 0.0 {
                num23 = 2.0 - num21;
            }
            if num22 == 3.0 && num23 == 3.0 {
                break;
            }
            let num24 = (num22 / vector3.0).abs();
            let num25 = (num23 / vector3.1).abs();
            let num26 = if num24 < num25 { num24 } else { num25 };
            if num26 > num {
                vector6 = (vector3.0 * num, vector3.1 * num);
                num = 0.0;
            } else {
                vector6 = (vector3.0 * num26, vector3.1 * num26);
                num -= num26;
            }
            vector4 = (vector4.0 + vector6.0, vector4.1 + vector6.1);
            continue;
        }
        if last_boost.0 != num2 as f32 || last_boost.1 != num3 as f32 {
            last_boost = (0.0, 0.0);
        }
        break;
    }
    if flag3 {
        result |= 1 << 3;
    }
    if flag5 {
        vel.0 = vector4.0 - vector2.0;
        vel.1 = default_gravity;
    } else if flag4 {
        result |= 1 << 2;
        vel = vector5;
    } else if result & (1 << 1) != 0 {
        vel.0 = 0.0 - vel.0;
        pos.0 = vector4.0 - s.magnet_offset.0 - vector.0 - vel.0;
        if vector3.1 == 0.0 {
            vel.1 = 0.0;
        }
    } else {
        if flag6 {
            vel.0 = vector4.0 - vector2.0;
        }
        if vector3.1 == 0.0 {
            vel.1 = 0.0;
        }
    }
    pos.1 += vector4.1 - vector2.1 - vel.1;
    pos.1 = round2(pos.1);
    if track_state == ON_TRACK || track_state == ON_FRONT || track_state == ON_BACK {
        result |= 1;
    }
    Ok(TrackOut { bits: result, position: pos, velocity: vel, last_boost, landings })
}

/// `GetWheelsPositions(player, Position, Width, Height, followDown, followUp, delegatesData, out left, out right)`.
pub fn wheels_positions(g: &Grid, s: &Customization, default_gravity: f32, position: (f32, f32), width: i32, height_px: i32, follow_down: bool, follow_up: bool) -> Result<((f32, f32), (f32, f32)), i32> {
    let w = s.wheel_offset;
    let l = track_collision(g, s, default_gravity, position, (w.0 * -1.0, w.1 * 1.0), (0.0, 0.0), width, height_px, follow_down, follow_up, 0, true)?;
    let left = (l.position.0 + l.velocity.0, l.position.1 + l.velocity.1);
    // The second call starts from the first's lastBoost (one variable in pristine).
    let r = track_collision(g, s, default_gravity, position, w, l.last_boost, width, height_px, follow_down, follow_up, 0, true)?;
    let right = (r.position.0 + r.velocity.0, r.position.1 + r.velocity.1);
    Ok((left, right))
}

/// `TrackRotation(player, ref rotation, Position, Width, Height, followDown, followUp, delegatesData)`: (the return
/// value, the new rotation).
pub fn track_rotation(g: &Grid, s: &Customization, default_gravity: f32, position: (f32, f32), width: i32, height_px: i32, follow_down: bool, follow_up: bool) -> Result<(f32, f32), i32> {
    let (lw, rw) = wheels_positions(g, s, default_gravity, position, width, height_px, follow_down, follow_up)?;
    let num = rw.1 - lw.1;
    let num2 = rw.0 - lw.0;
    let num3 = num / num2;
    let num4 = lw.1 + (position.0 - lw.0) * num3;
    let num5 = (position.0 - (position.0 as i32) as f32) * num3;
    let rotation = (num as f64).atan2(num2 as f64) as f32;
    Ok((num4 - position.1 + num5, rotation))
}

/// `GetMagnetPosition(Position, Width, Height, settings)`.
pub fn magnet_position(s: &Customization, position: (f32, f32), width: i32, height_px: i32) -> (f32, f32) {
    (position.0 + ((width / 2) as f32 - s.texture_width / 2.0) + s.magnet_offset.0, position.1 + (height_px / 2) as f32 + s.magnet_offset.1)
}

/// `OnTrack(Position, Width, Height, settings)`.
pub fn on_track(g: &Grid, s: &Customization, position: (f32, f32), width: i32, height_px: i32) -> Result<bool, i32> {
    let v = magnet_position(s, position, width, height_px);
    let (x, y) = ((v.0 / 16.0) as i32, (v.1 / 16.0) as i32);
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        return Err(TRACK_ERR);
    }
    let t = g.records[x as usize * g.height + y as usize];
    Ok(t.present != 0 && t.tile_type == TRACK_TILE)
}

/// `GetOnTrack(tileX, tileY, ref Position, Width, Height, settings)`: the new position when it returns true.
pub fn get_on_track(g: &Grid, s: &Customization, tile_x: i32, tile_y: i32, position: (f32, f32), width: i32, height_px: i32) -> Result<Option<(f32, f32)>, i32> {
    let t = tile(g, tile_x, tile_y)?;
    if t.tile_type != TRACK_TILE {
        return Ok(None);
    }
    let vector = ((width / 2) as f32 - s.texture_width / 2.0, (height_px / 2) as f32);
    let mut vector2 = (position.0 + vector.0 + s.magnet_offset.0, position.1 + vector.1 + s.magnet_offset.1);
    let num = (vector2.0 as i32) % 16 / 2;
    let row = TILE_HEIGHT[frame(t.frame_x as i32)?];
    let mut num2 = -1;
    let mut num3 = 0;
    for i in num..8 {
        num3 = row[usize::try_from(i).map_err(|_| TRACK_ERR)?];
        if num3 >= 0 {
            num2 = i;
            break;
        }
    }
    if num2 == -1 {
        let mut k = num - 1;
        while k >= 0 {
            num3 = row[k as usize];
            if num3 >= 0 {
                num2 = k;
                break;
            }
            k -= 1;
        }
    }
    if num2 == -1 {
        return Ok(None);
    }
    vector2.0 = (tile_x * 16 + num2 * 2) as f32;
    vector2.1 = (tile_y * 16 + num3) as f32;
    vector2 = (vector2.0 - s.magnet_offset.0, vector2.1 - s.magnet_offset.1);
    vector2 = (vector2.0 - vector.0, vector2.1 - vector.1);
    Ok(Some(vector2))
}

/// `GetNearbyTilesSetLookupIndex(i, j)` (a null neighbour does not count; `type` alone, as pristine).
fn nearby_lookup_index(g: &Grid, i: i32, j: i32) -> Result<usize, i32> {
    let mut num = 0;
    for (k, (dx, dy)) in [(-1, -1), (-1, 0), (-1, 1), (1, -1), (1, 0), (1, 1)].iter().enumerate() {
        let (x, y) = (i + dx, j + dy);
        if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
            return Err(TRACK_ERR);
        }
        let t = g.records[x as usize * g.height + y as usize];
        if t.present != 0 && t.tile_type == TRACK_TILE {
            num += 1 << k;
        }
    }
    Ok(num)
}

/// What `FrameTrack(i, j, pound, mute)` does: its return value, the track frames it writes (`tile.FrontTrack(f)`,
/// `BackTrack(b)`; the tile is created when null, as pristine) and whether it then calls `WorldGen.KillTile(i, j, fail:
/// true)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramePlan {
    pub result: bool,
    pub write: Option<(i16, i16)>,
    pub kill: bool,
}

/// `Minecart.FrameTrack(i, j, pound, mute)`, planned.
pub fn frame_track(g: &Grid, i: i32, j: i32, pound: bool, mute: bool) -> Result<FramePlan, i32> {
    let t = tile(g, i, j)?;
    if mute && t.tile_type != TRACK_TILE {
        return Ok(FramePlan { result: false, write: None, kill: false });
    }
    let lookup = nearby_lookup_index(g, i, j)?;
    let num = front(&t);
    let num2 = back(&t);
    let num3 = if num >= 0 && (num as usize) < TRACK_TYPE.len() { TRACK_TYPE[num as usize] } else { 0 };
    let mut num4: i32 = -1;
    let mut num5: i32 = -1;
    let Some(array) = TRACK_SWITCH_OPTIONS[lookup] else {
        if pound {
            return Ok(FramePlan { result: false, write: None, kill: false });
        }
        return Ok(FramePlan { result: false, write: Some((0, -1)), kill: false });
    };
    let n = array.len() as i32;
    let at = |k: i32| -> Result<usize, i32> { usize::try_from(k).ok().filter(|k| *k < array.len()).map(|k| array[k] as usize).ok_or(TRACK_ERR) };
    let open = |f: usize| LEFT_SIDE_CONNECTION[f] == -1 || RIGHT_SIDE_CONNECTION[f] == -1;
    if !pound {
        let mut num6 = -1;
        let mut num7 = -1;
        let mut flag = false;
        for k in 0..n {
            let num8 = at(k)?;
            if num2 == array[k as usize] {
                num5 = k;
            }
            if TRACK_TYPE[num8] != num3 {
                continue;
            }
            if open(num8) {
                if num == array[k as usize] {
                    num4 = k;
                    flag = true;
                }
                if num6 == -1 {
                    num6 = k;
                }
            } else {
                if num == array[k as usize] {
                    num4 = k;
                    flag = false;
                }
                if num7 == -1 {
                    num7 = k;
                }
            }
        }
        if num7 != -1 {
            if (num4 == -1) | flag {
                num4 = num7;
            }
        } else {
            if num4 == -1 {
                if num3 == 2 || num3 == 1 {
                    return Ok(FramePlan { result: false, write: None, kill: false });
                }
                num4 = num6;
            }
            num5 = -1;
        }
    } else {
        for l in 0..n {
            if num == array[l as usize] {
                num4 = l;
            }
            if num2 == array[l as usize] {
                num5 = l;
            }
        }
        let mut num9 = 0;
        let mut num10 = 0;
        for m in 0..n {
            let f = at(m)?;
            if TRACK_TYPE[f] == num3 {
                if open(f) {
                    num10 += 1;
                } else {
                    num9 += 1;
                }
            }
        }
        if num9 < 2 && num10 < 2 {
            return Ok(FramePlan { result: false, write: None, kill: false });
        }
        let flag2 = num9 == 0;
        let mut flag3 = false;
        if !flag2 {
            while !flag3 {
                num5 += 1;
                if num5 >= n {
                    num5 = -1;
                    break;
                }
                let (f5, f4) = (at(num5)?, at(num4)?);
                if (LEFT_SIDE_CONNECTION[f5] != LEFT_SIDE_CONNECTION[f4] || RIGHT_SIDE_CONNECTION[f5] != RIGHT_SIDE_CONNECTION[f4])
                    && TRACK_TYPE[f5] == num3
                    && LEFT_SIDE_CONNECTION[f5] != -1
                    && RIGHT_SIDE_CONNECTION[f5] != -1
                {
                    flag3 = true;
                }
            }
        }
        if !flag3 {
            loop {
                num4 += 1;
                if num4 >= n {
                    num4 = -1;
                    loop {
                        num4 += 1;
                        let f = at(num4)?;
                        if !(TRACK_TYPE[f] != num3 || open(f) != flag2) {
                            break;
                        }
                    }
                    break;
                }
                let f = at(num4)?;
                if !(TRACK_TYPE[f] != num3 || open(f) != flag2) {
                    break;
                }
            }
        }
    }
    let new_front: i16 = match num4 {
        -2 => FIRST_PRESSURE_FRAME,
        -1 => 0,
        k => at(k)? as i16,
    };
    let new_back: i16 = if num5 == -1 { -1 } else { at(num5)? as i16 };
    let flag4 = front(&t) != new_front as i32 || back(&t) != new_back as i32;
    Ok(FramePlan { result: true, write: Some((new_front, new_back)), kill: pound && flag4 && !mute })
}

// ---- the player's view: MinecartSettings from the facts, the held grid -------------------------------------------------

/// `player.MinecartSettings` (packed in the facts).
pub fn settings_of(f: &super::PlayerFacts) -> Customization {
    Customization {
        texture_width: f.minecart_texture_width,
        wheel_offset: (f.minecart_wheel_offset_x, f.minecart_wheel_offset_y),
        magnet_offset: (f.minecart_magnet_offset_x, f.minecart_magnet_offset_y),
    }
}

/// Run `f` with the held grid; a missing grid or a pristine exception is `PLAYER_ERR_GRID` (the entry fails, runs managed).
pub fn on_grid<R>(f: impl FnOnce(&Grid) -> Result<R, i32>) -> Result<R, i32> {
    with_grid(f).map_err(|_| super::PLAYER_ERR_GRID)
}

/// `Minecart.OnTrack(position, width, height, MinecartSettings)` for the pumped player.
pub fn player_on_track(r: &super::record::PlayerRecord, f: &super::PlayerFacts) -> Result<bool, i32> {
    let s = settings_of(f);
    on_grid(|g| on_track(g, &s, (r.position_x, r.position_y), r.width, r.height))
}

/// The CALL that applies a FrameTrack plan on the host (op MOUNT_FX_FRAME_TRACK_APPLY): it echoes the result as
/// bool_value.
pub fn frame_track_apply(i: i32, j: i32, p: &FramePlan) -> super::PlayerCommand {
    let mut c = super::call(super::PLAYER_CALL_MOUNT_FX);
    c.ints[1] = super::MOUNT_FX_FRAME_TRACK_APPLY;
    c.ints[2] = i;
    c.ints[3] = j;
    let (f, b) = p.write.unwrap_or((0, 0));
    c.ints[4] = f as i32;
    c.ints[5] = b as i32;
    c.ints[6] = p.write.is_some() as i32 | (p.kill as i32) << 1;
    c.ints[7] = p.result as i32;
    c
}

// ---- exports for MinecartSweep (MINECART_SWEEP=1): the table and the functions, managed vs native --------------------

fn with_grid<R>(f: impl FnOnce(&Grid) -> Result<R, i32>) -> Result<R, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(TRACK_ERR) };
    f(g)
}

/// A table value: kind 0 left, 1 right, 2 type, 3 boostLeft (frame a); 4 height[a][b]; 5 the length of
/// `_trackSwitchOptions[a]` (-1 for null); 6 its element b; 7 the first pressure / left boost / right boost frame (a).
#[no_mangle]
pub extern "C" fn trs_minecart_table_value(kind: i32, a: i32, b: i32, out: *mut i32) -> i32 {
    if out.is_null() {
        return TRACK_ERR;
    }
    let fa = usize::try_from(a).ok();
    let v = match (kind, fa) {
        (0, Some(f)) if f < TRACK_TYPE.len() => LEFT_SIDE_CONNECTION[f],
        (1, Some(f)) if f < TRACK_TYPE.len() => RIGHT_SIDE_CONNECTION[f],
        (2, Some(f)) if f < TRACK_TYPE.len() => TRACK_TYPE[f],
        (3, Some(f)) if f < TRACK_TYPE.len() => BOOST_LEFT[f] as i32,
        (4, Some(f)) if f < TRACK_TYPE.len() && (0..8).contains(&b) => TILE_HEIGHT[f][b as usize],
        (5, Some(m)) if m < 64 => TRACK_SWITCH_OPTIONS[m].map_or(-1, |o| o.len() as i32),
        (6, Some(m)) if m < 64 => match TRACK_SWITCH_OPTIONS[m].and_then(|o| o.get(b as usize)) {
            Some(v) => *v,
            None => return TRACK_ERR,
        },
        (7, Some(0)) => FIRST_PRESSURE_FRAME as i32,
        (7, Some(1)) => super::minecart_table::FIRST_LEFT_BOOST_FRAME as i32,
        (7, Some(2)) => super::minecart_table::FIRST_RIGHT_BOOST_FRAME as i32,
        _ => return TRACK_ERR,
    };
    // SAFETY: checked non-null; the caller owns one i32.
    unsafe { *out = v };
    0
}

fn settings(s: *const f32) -> Customization {
    // SAFETY: the caller passes five floats (texture width, wheel offset x / y, magnet offset x / y).
    let v = unsafe { std::slice::from_raw_parts(s, 5) };
    Customization { texture_width: v[0], wheel_offset: (v[1], v[2]), magnet_offset: (v[3], v[4]) }
}

/// TrackCollision over the native grid. `io`: position, velocity, lastBoost in, the same out (6 floats); `out_ints`:
/// bits, landings. Returns 0, or TRACK_ERR where pristine throws.
#[no_mangle]
pub extern "C" fn trs_minecart_track_collision(io: *mut f32, w: i32, h: i32, follow_down: i32, follow_up: i32, fall_start: i32, track_only: i32, set: *const f32, default_gravity: f32, out_ints: *mut i32) -> i32 {
    crate::guard(|| {
        if io.is_null() || set.is_null() || out_ints.is_null() {
            return TRACK_ERR;
        }
        // SAFETY: six floats in / out, two ints out (the caller's buffers).
        let v = unsafe { std::slice::from_raw_parts_mut(io, 6) };
        let s = settings(set);
        match with_grid(|g| track_collision(g, &s, default_gravity, (v[0], v[1]), (v[2], v[3]), (v[4], v[5]), w, h, follow_down != 0, follow_up != 0, fall_start, track_only != 0)) {
            Ok(o) => {
                v.copy_from_slice(&[o.position.0, o.position.1, o.velocity.0, o.velocity.1, o.last_boost.0, o.last_boost.1]);
                unsafe {
                    *out_ints = o.bits as i32;
                    *out_ints.add(1) = o.landings;
                }
                0
            }
            Err(e) => e,
        }
    })
}

/// TrackRotation: `io` = position in, (return value, rotation) out.
#[no_mangle]
pub extern "C" fn trs_minecart_track_rotation(io: *mut f32, w: i32, h: i32, follow_down: i32, follow_up: i32, set: *const f32, default_gravity: f32) -> i32 {
    crate::guard(|| {
        if io.is_null() || set.is_null() {
            return TRACK_ERR;
        }
        let v = unsafe { std::slice::from_raw_parts_mut(io, 2) };
        let s = settings(set);
        match with_grid(|g| track_rotation(g, &s, default_gravity, (v[0], v[1]), w, h, follow_down != 0, follow_up != 0)) {
            Ok((r, rot)) => {
                v[0] = r;
                v[1] = rot;
                0
            }
            Err(e) => e,
        }
    })
}

/// GetOnTrack: `io` = position in and out; `out_ok` 1 when it returned true. OnTrack: `out_on`.
#[no_mangle]
pub extern "C" fn trs_minecart_get_on_track(tile_x: i32, tile_y: i32, io: *mut f32, w: i32, h: i32, set: *const f32, out_ok: *mut i32, out_on: *mut i32) -> i32 {
    crate::guard(|| {
        if io.is_null() || set.is_null() || out_ok.is_null() || out_on.is_null() {
            return TRACK_ERR;
        }
        let v = unsafe { std::slice::from_raw_parts_mut(io, 2) };
        let s = settings(set);
        let on = match with_grid(|g| on_track(g, &s, (v[0], v[1]), w, h)) {
            Ok(b) => b,
            Err(e) => return e,
        };
        match with_grid(|g| get_on_track(g, &s, tile_x, tile_y, (v[0], v[1]), w, h)) {
            Ok(p) => {
                unsafe {
                    *out_ok = p.is_some() as i32;
                    *out_on = on as i32;
                }
                if let Some(p) = p {
                    v[0] = p.0;
                    v[1] = p.1;
                }
                0
            }
            Err(e) => e,
        }
    })
}

/// FrameTrack planned: `out` = result, wrote (0/1), front, back, kill.
#[no_mangle]
pub extern "C" fn trs_minecart_frame_track(i: i32, j: i32, pound: i32, mute: i32, out: *mut i32) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return TRACK_ERR;
        }
        match with_grid(|g| frame_track(g, i, j, pound != 0, mute != 0)) {
            Ok(p) => {
                let (w, f, b) = match p.write {
                    Some((f, b)) => (1, f as i32, b as i32),
                    None => (0, 0, 0),
                };
                let v = [p.result as i32, w, f, b, p.kill as i32];
                unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out, 5) };
                0
            }
            Err(e) => e,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round2_is_bankers_on_the_double() {
        assert_eq!(round2(1.005), 1.0); // 1.005f32 is 1.00499999523 as a double
        assert_eq!(round2(2.125), 2.12);
        assert_eq!(round2(-3.335), -3.34);
    }

    #[test]
    fn tables_follow_pristine_spot_values() {
        assert_eq!((LEFT_SIDE_CONNECTION[4], RIGHT_SIDE_CONNECTION[4], TILE_HEIGHT[4][0], TILE_HEIGHT[0][0]), (2, 1, 14, -4));
        // No neighbour: the frames with no connection (the lone piece and its pressure plate); both middle sides (2 |
        // 0x10): the straight piece is an option.
        assert_eq!(TRACK_SWITCH_OPTIONS[0], Some(&[0, 20][..]));
        assert!(TRACK_SWITCH_OPTIONS[0x12].unwrap().contains(&1));
    }
}
