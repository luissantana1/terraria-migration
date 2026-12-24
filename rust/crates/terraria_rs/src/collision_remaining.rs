//! The final `Terraria.Collision` migration slices.
//!
//! Managed callers retain object identity and host services; this module owns the arithmetic,
//! tile iteration and ordered decisions.  All exports are transactional: outputs are written only
//! after the complete operation succeeds.

use crate::tile_grid::{
    build_contacts, compose_tile, grid, hit_line, ComposeState, Grid, TileRecord, TrsPoint,
    BAD_ARGUMENT, OK, WRONG_SIZE,
};

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct TrsVec2 {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TrsHurtTile {
    pub tile_type: i32,
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct TrsEntityState {
    pub x: f32,
    pub y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub width: i32,
    pub height: i32,
    pub step_speed: f32,
    pub gfx_off_y: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TrsCollisionCommand {
    pub kind: i32,
    pub x: i32,
    pub y: i32,
    pub a: i32,
    pub b: i32,
}

fn bool_arg(v: i32) -> Result<bool, i32> {
    match v {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(BAD_ARGUMENT),
    }
}
fn active(t: TileRecord) -> bool {
    t.present != 0 && t.s_header & 0x20 != 0
}
fn inactive(t: TileRecord) -> bool {
    t.s_header & 0x40 != 0
}
fn nactive(t: TileRecord) -> bool {
    active(t) && !inactive(t)
}
fn half(t: TileRecord) -> bool {
    t.s_header & 0x400 != 0
}
fn slope(t: TileRecord) -> i32 {
    i32::from((t.s_header & 0x7000) >> 12)
}
fn tile<'a>(g: &'a Grid, x: i32, y: i32) -> Option<TileRecord> {
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        None
    } else {
        Some(g.records[x as usize * g.height + y as usize])
    }
}
fn valid_world(g: &Grid, max_x: i32, max_y: i32) -> bool {
    max_x > 0 && max_y > 40 && max_x as usize <= g.width && max_y as usize <= g.height
}
fn write_slice<T: Copy>(values: &[T], out: *mut T, cap: i32, count: *mut i32) -> i32 {
    if count.is_null() || cap < 0 || (cap > 0 && out.is_null()) {
        return BAD_ARGUMENT;
    }
    unsafe {
        *count = values.len() as i32;
    }
    if cap < values.len() as i32 {
        return WRONG_SIZE;
    }
    if !values.is_empty() {
        unsafe {
            std::ptr::copy_nonoverlapping(values.as_ptr(), out, values.len());
        }
    }
    OK
}

fn overlap_points(a: f32, b: f32) -> Vec<f32> {
    let lo = a.min(b).max(0.0);
    let hi = a.max(b).min(1.0);
    if lo > hi {
        vec![]
    } else if lo != hi {
        vec![lo, hi]
    } else {
        vec![lo]
    }
}
fn point_on_line(p: TrsVec2, a: TrsVec2, b: TrsVec2, epsilon: f32) -> bool {
    let dx = f64::from(b.x - a.x);
    let dy = f64::from(b.y - a.y);
    let px = f64::from(a.x - p.x);
    let py = f64::from(a.y - p.y);
    let len = (dx * dx + dy * dy).sqrt();
    len >= f64::from(epsilon) && (dx * py - px * dy).abs() / len < f64::from(epsilon)
}
fn line_intersection(
    a1: TrsVec2,
    a2: TrsVec2,
    b1: TrsVec2,
    b2: TrsVec2,
    epsilon: f32,
) -> Result<Vec<TrsVec2>, i32> {
    if !epsilon.is_finite() || epsilon <= 0.0 {
        return Err(BAD_ARGUMENT);
    }
    if a1 == a2 && b1 == b2 {
        return Ok(if a1 == b1 { vec![a1] } else { vec![] });
    }
    if b1 == b2 {
        return Ok(if point_on_line(b1, a1, a2, epsilon) {
            vec![b1]
        } else {
            vec![]
        });
    }
    if a1 == a2 {
        return Ok(if point_on_line(a1, b1, b2, epsilon) {
            vec![a1]
        } else {
            vec![]
        });
    }
    let n = (b2.x - b1.x) * (a1.y - b1.y) - (b2.y - b1.y) * (a1.x - b1.x);
    let n2 = (a2.x - a1.x) * (a1.y - b1.y) - (a2.y - a1.y) * (a1.x - b1.x);
    let d = (b2.y - b1.y) * (a2.x - a1.x) - (b2.x - b1.x) * (a2.y - a1.y);
    if !(-epsilon < d && d < epsilon) {
        let u = n / d;
        let v = n2 / d;
        return Ok(if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
            vec![TrsVec2 {
                x: a1.x + u * (a2.x - a1.x),
                y: a1.y + u * (a2.y - a1.y),
            }]
        } else {
            vec![]
        });
    }
    if (-epsilon < n && n < epsilon) || (-epsilon < n2 && n2 < epsilon) {
        let (p, q, r, s, dx, dy) = if a1 == a2 {
            (b1, b2, a1, a2, b2.x - b1.x, b2.y - b1.y)
        } else {
            (a1, a2, b1, b2, a2.x - a1.x, a2.y - a1.y)
        };
        let (u, v) = if dx.abs() > dy.abs() {
            ((r.x - p.x) / dx, (s.x - p.x) / dx)
        } else {
            ((r.y - p.y) / dy, (s.y - p.y) / dy)
        };
        return Ok(overlap_points(u, v)
            .into_iter()
            .map(|t| TrsVec2 {
                x: q.x * t + p.x * (1.0 - t),
                y: q.y * t + p.y * (1.0 - t),
            })
            .collect());
    }
    Ok(vec![])
}

#[no_mangle]
pub extern "C" fn trs_check_line_v_line(
    a1: TrsVec2,
    a2: TrsVec2,
    b1: TrsVec2,
    b2: TrsVec2,
    epsilon: f32,
    out: *mut TrsVec2,
    cap: i32,
    count: *mut i32,
) -> i32 {
    crate::guard(|| match line_intersection(a1, a2, b1, b2, epsilon) {
        Ok(v) => write_slice(&v, out, cap, count),
        Err(e) => e,
    })
}

fn outcode(p: TrsVec2, d: TrsVec2, q: TrsVec2) -> i32 {
    let right = p.x + d.x;
    let bottom = p.y + d.y;
    let mut c = 0;
    if d.x <= 0.0 {
        c |= 5
    } else if q.x < p.x {
        c |= 1
    } else if q.x - right > 0.0 {
        c |= 4
    }
    if d.y <= 0.0 {
        c |= 10
    } else if q.y < p.y {
        c |= 2
    } else if q.y - bottom > 0.0 {
        c |= 8
    }
    c
}
fn aabb_line(p: TrsVec2, d: TrsVec2, mut a: TrsVec2, b: TrsVec2) -> bool {
    let end = outcode(p, d, b);
    if end == 0 {
        return true;
    }
    loop {
        let c = outcode(p, d, a);
        if c == 0 {
            return true;
        }
        if c & end != 0 {
            return false;
        }
        if c & 5 != 0 {
            let mut x = p.x;
            if c & 4 != 0 {
                x += d.x
            }
            a.y += (x - a.x) * (b.y - a.y) / (b.x - a.x);
            a.x = x
        } else {
            let mut y = p.y;
            if c & 8 != 0 {
                y += d.y
            }
            a.x += (y - a.y) * (b.x - a.x) / (b.y - a.y);
            a.y = y
        }
    }
}

#[no_mangle]
pub extern "C" fn trs_check_aabb_line(
    p: TrsVec2,
    d: TrsVec2,
    a: TrsVec2,
    b: TrsVec2,
    out: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return BAD_ARGUMENT;
        }
        let r = aabb_line(p, d, a, b);
        unsafe { *out = r as i32 };
        OK
    })
}

#[no_mangle]
pub extern "C" fn trs_in_tile_bounds(
    x: i32,
    y: i32,
    lx: i32,
    ly: i32,
    hx: i32,
    hy: i32,
    out: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return BAD_ARGUMENT;
        }
        unsafe { *out = (x >= lx && x <= hx && y >= ly && y <= hy) as i32 };
        OK
    })
}

/// `Collision.GetTileRotation(position)` over the held grid, for native callers (plans/61: the drill mount's frame).
pub(crate) fn get_tile_rotation(x: f32, y: f32, max_y: i32) -> Result<f32, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    tile_rotation(g, x, y, max_y)
}

fn tile_rotation(g: &Grid, x: f32, y: f32, max_y: i32) -> Result<f32, i32> {
    if max_y <= 0 || max_y as usize > g.height {
        return Err(BAD_ARGUMENT);
    }
    let rem = y % 16.0;
    let tx = (x / 16.0) as i32;
    let mut ty = (y / 16.0) as i32;
    let mut t = tile(g, tx, ty).ok_or(BAD_ARGUMENT)?;
    if t.present == 0 {
        return Ok(0.0);
    }
    let mut below = false;
    for _ in (0..=2).rev() {
        if active(t) {
            let typ = t.tile_type as usize;
            if *g.solid.get(typ).ok_or(BAD_ARGUMENT)? != 0 {
                let block = if half(t) {
                    1
                } else {
                    let s = slope(t);
                    if s > 0 {
                        s + 1
                    } else {
                        0
                    }
                };
                if t.tile_type != 19 {
                    return Ok(match block {
                        2 => std::f32::consts::FRAC_PI_4,
                        3 => -std::f32::consts::FRAC_PI_4,
                        _ => 0.0,
                    });
                }
                let f = i32::from(t.frame_x) / 18;
                if ((0..=7).contains(&f) || (12..=16).contains(&f)) && (rem == 0.0 || below) {
                    return Ok(0.0);
                }
                match f {
                    8 | 19 | 21 | 23 => return Ok(-std::f32::consts::FRAC_PI_4),
                    10 | 20 | 22 | 24 => return Ok(std::f32::consts::FRAC_PI_4),
                    25 | 26 => {
                        if below {
                            return Ok(0.0);
                        }
                        if block == 2 {
                            return Ok(std::f32::consts::FRAC_PI_4);
                        }
                        if block == 3 {
                            return Ok(-std::f32::consts::FRAC_PI_4);
                        }
                    }
                    _ => {}
                }
            } else if *g.solid_top.get(typ).ok_or(BAD_ARGUMENT)? != 0 && t.frame_y == 0 && below {
                return Ok(0.0);
            }
        }
        ty += 1;
        if ty >= max_y {
            return Ok(0.0);
        }
        t = tile(g, tx, ty).ok_or(BAD_ARGUMENT)?;
        if t.present == 0 {
            return Ok(0.0);
        }
        below = true
    }
    Ok(0.0)
}

#[no_mangle]
pub extern "C" fn trs_get_tile_rotation(x: f32, y: f32, max_y: i32, out: *mut f32) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match tile_rotation(g, x, y, max_y) {
            Ok(v) => {
                unsafe { *out = v };
                OK
            }
            Err(e) => e,
        }
    })
}

fn edge_tiles(
    x: f32,
    y: f32,
    w: i32,
    h: i32,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
) -> Vec<TrsPoint> {
    let (mut l, mut t) = (x as i32, y as i32);
    let (mut r, mut b) = ((x + w as f32) as i32, (y + h as f32) as i32);
    if l % 16 == 0 {
        l -= 1
    }
    if t % 16 == 0 {
        t -= 1
    }
    if r % 16 == 0 {
        r += 1
    }
    if b % 16 == 0 {
        b += 1
    }
    let (nx, ny) = (r / 16 - l / 16, b / 16 - t / 16);
    l /= 16;
    t /= 16;
    let mut v = Vec::new();
    for i in l..=l + nx {
        if up {
            v.push(TrsPoint { x: i, y: t })
        }
        if down {
            v.push(TrsPoint { x: i, y: t + ny })
        }
    }
    for j in t..t + ny {
        if left {
            v.push(TrsPoint { x: l, y: j })
        }
        if right {
            v.push(TrsPoint { x: l + nx, y: j })
        }
    }
    v
}

#[no_mangle]
pub extern "C" fn trs_get_entity_edge_tiles(
    x: f32,
    y: f32,
    w: i32,
    h: i32,
    left: i32,
    right: i32,
    up: i32,
    down: i32,
    out: *mut TrsPoint,
    cap: i32,
    count: *mut i32,
) -> i32 {
    crate::guard(|| {
        let Ok(l) = bool_arg(left) else {
            return BAD_ARGUMENT;
        };
        let Ok(r) = bool_arg(right) else {
            return BAD_ARGUMENT;
        };
        let Ok(u) = bool_arg(up) else {
            return BAD_ARGUMENT;
        };
        let Ok(d) = bool_arg(down) else {
            return BAD_ARGUMENT;
        };
        write_slice(&edge_tiles(x, y, w, h, l, r, u, d), out, cap, count)
    })
}

fn tiles_in(
    g: &Grid,
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    max_x: i32,
    max_y: i32,
) -> Result<Vec<TrsPoint>, i32> {
    if !valid_world(g, max_x, max_y) {
        return Err(BAD_ARGUMENT);
    }
    let x0 = ((ax as i32) >> 4).clamp(0, max_x - 1);
    let y0 = ((ay as i32) >> 4).clamp(0, max_y - 40);
    let x1 = ((bx as i32) >> 4).clamp(0, max_x - 1);
    let y1 = ((by as i32) >> 4).clamp(0, max_y - 40);
    let mut v = Vec::new();
    for x in x0..=x1 {
        for y in y0..=y1 {
            if tile(g, x, y).unwrap().present != 0 {
                v.push(TrsPoint { x, y })
            }
        }
    }
    Ok(v)
}

#[no_mangle]
pub extern "C" fn trs_get_tiles_in(
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    max_x: i32,
    max_y: i32,
    out: *mut TrsPoint,
    cap: i32,
    count: *mut i32,
) -> i32 {
    crate::guard(|| {
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match tiles_in(g, ax, ay, bx, by, max_x, max_y) {
            Ok(v) => write_slice(&v, out, cap, count),
            Err(e) => e,
        }
    })
}

fn solid3(g: &Grid, x: i32, y: i32, max_x: i32, max_y: i32) -> Result<bool, i32> {
    if x < 1 || x >= max_x - 1 || y < 1 || y >= max_y - 1 {
        return Ok(false);
    }
    let t = tile(g, x, y).ok_or(BAD_ARGUMENT)?;
    if t.present == 0 {
        return Ok(false);
    }
    let ty = t.tile_type as usize;
    Ok(nactive(t)
        && *g.solid.get(ty).ok_or(BAD_ARGUMENT)? != 0
        && *g.solid_top.get(ty).ok_or(BAD_ARGUMENT)? == 0)
}

pub(crate) fn projectile_expand_vertically(x:i32,y:i32,max_up:i32,max_down:i32,max_x:i32,max_y:i32)->Result<(i32,i32),i32>{
    if !((x>=10&&x<max_x-10)&&(y>=10&&y<max_y-10)){return Ok((y,y))}
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());
    let g=lock.as_ref().ok_or(BAD_ARGUMENT)?;
    let(mut top,mut bottom)=(y,y);
    for _ in 0..max_up.max(0){if top<=0||top<10{break}let Some(t)=tile(g,x,top)else{break};if t.present==0||solid3(g,x,top,max_x,max_y).unwrap_or(true){break}top-=1}
    for _ in 0..max_down.max(0){if bottom>=max_y-10{break}let Some(t)=tile(g,x,bottom)else{break};if t.present==0||solid3(g,x,bottom,max_x,max_y).unwrap_or(true){break}bottom+=1}
    Ok((top,bottom))
}
#[no_mangle]
pub extern "C" fn trs_expand_vertically(
    x: i32,
    y: i32,
    max_up: i32,
    max_down: i32,
    max_x: i32,
    max_y: i32,
    out_top: *mut i32,
    out_bottom: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_top.is_null()
            || out_bottom.is_null()
            || !((x >= 10 && x < max_x - 10) && (y >= 10 && y < max_y - 10))
        {
            if !out_top.is_null() {
                unsafe { *out_top = y }
            }
            if !out_bottom.is_null() {
                unsafe { *out_bottom = y }
            }
            return if out_top.is_null() || out_bottom.is_null() {
                BAD_ARGUMENT
            } else {
                OK
            };
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        let (mut top, mut bottom) = (y, y);
        for _ in 0..max_up.max(0) {
            if top <= 0 || top < 10 {
                break;
            }
            let Some(t) = tile(g, x, top) else { break };
            if t.present == 0 || solid3(g, x, top, max_x, max_y).unwrap_or(true) {
                break;
            }
            top -= 1
        }
        for _ in 0..max_down.max(0) {
            if bottom >= max_y - 10 {
                break;
            }
            let Some(t) = tile(g, x, bottom) else { break };
            if t.present == 0 || solid3(g, x, bottom, max_x, max_y).unwrap_or(true) {
                break;
            }
            bottom += 1
        }
        unsafe {
            *out_top = top;
            *out_bottom = bottom
        };
        OK
    })
}

fn can_hurt(
    g: &Grid,
    ty: usize,
    good: bool,
    starve: bool,
    has_player: bool,
    fire_walk: bool,
) -> Result<bool, i32> {
    if ty == 230 && !good {
        return Ok(false);
    }
    if ty == 80 && !starve {
        return Ok(false);
    }
    Ok(*g.touch_damage_bleeding.get(ty).ok_or(BAD_ARGUMENT)? != 0
        || *g.suffocate.get(ty).ok_or(BAD_ARGUMENT)? != 0
        || *g.touch_damage_immediate.get(ty).ok_or(BAD_ARGUMENT)? > 0
        || (*g.touch_damage_hot.get(ty).ok_or(BAD_ARGUMENT)? != 0 && (!has_player || !fire_walk)))
}

#[no_mangle]
pub extern "C" fn trs_can_tile_hurt(
    ty: i32,
    good: i32,
    starve: i32,
    has_player: i32,
    fire_walk: i32,
    out: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out.is_null() || ty < 0 {
            return BAD_ARGUMENT;
        }
        let Ok(good) = bool_arg(good) else {
            return BAD_ARGUMENT;
        };
        let Ok(starve) = bool_arg(starve) else {
            return BAD_ARGUMENT;
        };
        let Ok(has) = bool_arg(has_player) else {
            return BAD_ARGUMENT;
        };
        let Ok(fire) = bool_arg(fire_walk) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match can_hurt(g, ty as usize, good, starve, has, fire) {
            Ok(v) => {
                unsafe { *out = v as i32 };
                OK
            }
            Err(e) => e,
        }
    })
}

pub(crate) fn hurt_tiles(
    g: &Grid,
    px: f32,
    py: f32,
    w: i32,
    h: i32,
    good: bool,
    starve: bool,
    has: bool,
    fire: bool,
    max_x: i32,
    max_y: i32,
) -> Result<TrsHurtTile, i32> {
    if !valid_world(g, max_x, max_y) {
        return Err(BAD_ARGUMENT);
    }
    let x0 = ((px / 16.0) as i32 - 1).max(0);
    let x1 = (((px + w as f32) / 16.0) as i32 + 2).min(max_x);
    let y0 = ((py / 16.0) as i32 - 1).max(0);
    let y1 = (((py + h as f32) / 16.0) as i32 + 2).min(max_y - 40);
    for x in x0..x1 {
        for y in y0..y1 {
            let t = tile(g, x, y).unwrap();
            if !nactive(t) {
                continue;
            }
            let mut top = (y * 16) as f32;
            let mut th = 16;
            if half(t) {
                top += 8.0;
                th -= 8
            }
            let ty = t.tile_type as usize;
            let fluff = if *g.suffocate.get(ty).ok_or(BAD_ARGUMENT)? != 0 {
                2
            } else {
                0
            };
            if px + w as f32 - (fluff as f32) < (x * 16) as f32
                || px + fluff as f32 > (x * 16 + 16) as f32
                || py + h as f32 - (fluff as f32) < top - 0.5
                || py + fluff as f32 > top + th as f32 + 0.5
                || !can_hurt(g, ty, good, starve, has, fire)?
            {
                continue;
            }
            let s = slope(t);
            if s > 0 {
                if fluff > 0 {
                    continue;
                }
                let mut misses = 0;
                if (s == 1 || s == 3) && px > (x * 16) as f32 {
                    misses += 1
                }
                if (s == 2 || s == 4) && px + (w as f32) < (x * 16 + 16) as f32 {
                    misses += 1
                }
                if (s == 3 || s == 4) && py > top {
                    misses += 1
                }
                if (s == 1 || s == 2) && py + (h as f32) < top + th as f32 {
                    misses += 1
                }
                if misses == 2 {
                    continue;
                }
            }
            return Ok(TrsHurtTile {
                tile_type: ty as i32,
                x,
                y,
            });
        }
    }
    Ok(TrsHurtTile {
        tile_type: -1,
        x: 0,
        y: 0,
    })
}

#[no_mangle]
pub extern "C" fn trs_hurt_tiles(
    px: f32,
    py: f32,
    w: i32,
    h: i32,
    good: i32,
    starve: i32,
    has_player: i32,
    fire_walk: i32,
    max_x: i32,
    max_y: i32,
    out: *mut TrsHurtTile,
) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return BAD_ARGUMENT;
        }
        let Ok(good) = bool_arg(good) else {
            return BAD_ARGUMENT;
        };
        let Ok(starve) = bool_arg(starve) else {
            return BAD_ARGUMENT;
        };
        let Ok(has) = bool_arg(has_player) else {
            return BAD_ARGUMENT;
        };
        let Ok(fire) = bool_arg(fire_walk) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match hurt_tiles(g, px, py, w, h, good, starve, has, fire, max_x, max_y) {
            Ok(v) => {
                unsafe { *out = v };
                OK
            }
            Err(e) => e,
        }
    })
}

fn laser_scan(
    g: &Grid,
    sx: f32,
    sy: f32,
    dx: f32,
    dy: f32,
    width: f32,
    distance: f32,
    n: usize,
    max_x: i32,
    max_y: i32,
) -> Result<Vec<f32>, i32> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let f = i as f32 / (n as f32 - 1.0);
        let ox = -dy * (f - 0.5) * width;
        let oy = dx * (f - 0.5) * width;
        let x = sx + ox;
        let y = sy + oy;
        let x0 = (x as i32) / 16;
        let y0 = (y as i32) / 16;
        let x1 = ((x + dx * distance) as i32) / 16;
        let y1 = ((y + dy * distance) as i32) / 16;
        let (hit, col) = hit_line(g, x0, y0, x1, y1, 0, 0, &[], max_x, max_y)?;
        let d = (((x0 - col.x).abs() as f32).powi(2) + ((y0 - col.y).abs() as f32).powi(2)).sqrt()
            * 16.0;
        out.push(if hit && col.x == x1 && col.y == y1 {
            distance
        } else {
            d
        })
    }
    Ok(out)
}

// Collision.LaserScan on the native grid, for the projectile AI.
pub(crate) fn projectile_laser_scan(sx:f32,sy:f32,dx:f32,dy:f32,width:f32,distance:f32,n:usize,max_x:i32,max_y:i32)->Result<Vec<f32>,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(g)=lock.as_ref()else{return Err(BAD_ARGUMENT)};laser_scan(g,sx,sy,dx,dy,width,distance,n,max_x,max_y)
}

#[no_mangle]
pub extern "C" fn trs_laser_scan(
    sx: f32,
    sy: f32,
    dx: f32,
    dy: f32,
    width: f32,
    distance: f32,
    out: *mut f32,
    count: i32,
    max_x: i32,
    max_y: i32,
) -> i32 {
    crate::guard(|| {
        if count < 0 || (count > 0 && out.is_null()) {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match laser_scan(
            g,
            sx,
            sy,
            dx,
            dy,
            width,
            distance,
            count as usize,
            max_x,
            max_y,
        ) {
            Ok(v) => {
                if !v.is_empty() {
                    unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out, v.len()) }
                }
                OK
            }
            Err(e) => e,
        }
    })
}

fn float_intersect(ax: f32, ay: f32, aw: f32, ah: f32, bx: f32, by: f32, bw: i32, bh: i32) -> bool {
    ax < bx + bw as f32 && bx < ax + aw && ay < by + bh as f32 && by < ay + ah
}
fn rect_intersect(ax: i32, ay: i32, aw: i32, ah: i32, bx: i32, by: i32, bw: i32, bh: i32) -> bool {
    bx < ax.wrapping_add(aw)
        && ax < bx.wrapping_add(bw)
        && by < ay.wrapping_add(ah)
        && ay < by.wrapping_add(bh)
}

fn step_down(
    g: &Grid,
    mut s: TrsEntityState,
    grav: i32,
    water_walk: bool,
    bottom_world: f32,
    max_x: i32,
    max_y: i32,
) -> Result<TrsEntityState, i32> {
    if !valid_world(g, max_x, max_y) || !(grav == -1 || grav == 1) {
        return Err(BAD_ARGUMENT);
    }
    let vx = s.x + s.velocity_x;
    let vy = ((s.y + s.height as f32) / 16.0).floor() * 16.0 - s.height as f32;
    let x0 = (vx / 16.0) as i32;
    let x1 = ((vx + s.width as f32) / 16.0) as i32;
    let y0 = ((vy + s.height as f32 + 4.0) / 16.0) as i32;
    let rows = s.height / 16 + if s.height % 16 != 0 { 1 } else { 0 };
    let mut nearest = ((y0 + rows) * 16) as f32;
    let bottom = bottom_world / 16.0 - 42.0;
    for x in x0..=x1 {
        for y in y0..=y0 + 1 {
            if x < 1 || x >= max_x - 1 || y < 1 || y >= max_y - 1 {
                continue;
            }
            let t = tile(g, x, y).unwrap();
            let above = tile(g, x, y - 1).unwrap();
            if water_walk && t.liquid > 0 && above.liquid == 0 {
                let depth = i32::from(t.liquid) / 32 * 2 + 2;
                let surface = y * 16 + 16 - depth;
                if rect_intersect(
                    x * 16,
                    y * 16 - 17,
                    16,
                    16,
                    s.x as i32,
                    s.y as i32,
                    s.width,
                    s.height,
                ) && (surface as f32) < nearest
                {
                    nearest = surface as f32
                }
            }
            let ty = t.tile_type as usize;
            let blocking = y as f32 >= bottom
                || (nactive(t)
                    && (*g.solid.get(ty).unwrap_or(&0) != 0
                        || *g.solid_top.get(ty).unwrap_or(&0) != 0));
            if blocking {
                let top = y * 16 + if half(t) { 8 } else { 0 };
                if float_intersect(
                    (x * 16) as f32,
                    (y * 16 - 17) as f32,
                    16.0,
                    16.0,
                    s.x,
                    s.y,
                    s.width,
                    s.height,
                ) && (top as f32) < nearest
                {
                    nearest = top as f32
                }
            }
        }
    }
    let delta = nearest - (s.y + s.height as f32);
    if delta > 7.0 && delta < 17.0 {
        s.step_speed = if delta > 9.0 { 2.5 } else { 1.5 };
        s.gfx_off_y += s.y + s.height as f32 - nearest;
        s.y = nearest - s.height as f32
    }
    Ok(s)
}

#[no_mangle]
pub extern "C" fn trs_step_down(
    input: TrsEntityState,
    grav: i32,
    water_walk: i32,
    bottom_world: f32,
    max_x: i32,
    max_y: i32,
    out: *mut TrsEntityState,
) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return BAD_ARGUMENT;
        }
        let Ok(water) = bool_arg(water_walk) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match step_down(g, input, grav, water, bottom_world, max_x, max_y) {
            Ok(v) => {
                unsafe { *out = v };
                OK
            }
            Err(e) => e,
        }
    })
}

fn step_up(
    g: &Grid,
    mut e: TrsEntityState,
    grav: i32,
    holds: bool,
    special: i32,
    max_x: i32,
    max_y: i32,
) -> Result<TrsEntityState, i32> {
    if !valid_world(g, max_x, max_y) || !(grav == -1 || grav == 1) {
        return Err(BAD_ARGUMENT);
    }
    let dir = e.velocity_x.signum() as i32;
    let moved_x = e.x + e.velocity_x;
    let tx = ((moved_x + (e.width / 2) as f32 + ((e.width / 2 + 1) * dir) as f32) / 16.0) as i32;
    let mut ty = ((e.y as f64 + 0.1) / 16.0) as i32;
    if grav == 1 {
        ty = ((e.y + e.height as f32 - 1.0) / 16.0) as i32
    }
    let rows = e.height / 16 + if e.height % 16 != 0 { 1 } else { 0 };
    let inside = |x: i32, y: i32| x >= 1 && x < max_x - 1 && y >= 1 && y < max_y - 1;
    if !inside(tx, ty) || ty >= max_y - 40 {
        return Ok(e);
    }
    if tile(g, tx, ty).map_or(true, |t| t.present == 0) {
        return Ok(e);
    }
    for i in 1..rows + 2 {
        if !inside(tx, ty - i * grav) || tile(g, tx, ty - i * grav).map_or(true, |t| t.present == 0)
        {
            return Ok(e);
        }
    }
    if !inside(tx - dir, ty - rows * grav)
        || tile(g, tx - dir, ty - rows * grav).map_or(true, |t| t.present == 0)
    {
        return Ok(e);
    }
    let clear = |t: TileRecord| {
        let k = t.tile_type as usize;
        !nactive(t) || *g.solid.get(k).unwrap_or(&0) == 0 || *g.solid_top.get(k).unwrap_or(&0) != 0
    };
    let mut body = true;
    for j in 2..rows + 1 {
        body &= clear(tile(g, tx, ty - j * grav).unwrap())
    }
    let side = clear(tile(g, tx - dir, ty - rows * grav).unwrap());
    let one = tile(g, tx, ty - grav).unwrap();
    let cap = tile(g, tx, ty - (rows + 1) * grav).unwrap();
    let current = tile(g, tx, ty).unwrap();
    let neighbor = tile(g, tx, ty - grav).unwrap();
    let center = e.x + (e.width / 2) as f32;
    let k = current.tile_type as usize;
    let nk = neighbor.tile_type as usize;
    let (head, mut floor) = if grav == 1 {
        let head = clear(one)
            || (slope(one) == 1 && center > (tx * 16) as f32)
            || (slope(one) == 2 && center < (tx * 16 + 16) as f32)
            || (half(one) && clear(cap));
        let allowed = special != 1 || *g.ignored_by_npc_step_up.get(k).unwrap_or(&0) == 0;
        let slope_ok = slope(current) == 0
            || (slope(current) == 1 && center < (tx * 16) as f32)
            || (slope(current) == 2 && center > (tx * 16 + 16) as f32);
        let solid = *g.solid.get(k).unwrap_or(&0) != 0 && *g.solid_top.get(k).unwrap_or(&0) == 0;
        let matching = holds
            && ((*g.solid_top.get(k).unwrap_or(&0) != 0 && current.frame_y == 0)
                || *g.platforms.get(k).unwrap_or(&0) != 0
                || current.tile_type == 380)
            && (*g.solid.get(nk).unwrap_or(&0) == 0 || !nactive(neighbor))
            && allowed;
        let floor = (nactive(current)
            && slope_ok
            && (!matches!(slope(current), 1 | 2) || e.y + e.height as f32 > (ty * 16) as f32)
            && (solid || matching))
            || (half(neighbor) && nactive(neighbor));
        (head, floor)
    } else {
        let head = clear(one) || slope(one) != 0 || (half(one) && clear(cap));
        let floor = (nactive(current)
            && ((*g.solid.get(k).unwrap_or(&0) != 0 && *g.solid_top.get(k).unwrap_or(&0) == 0)
                || (holds
                    && *g.solid_top.get(k).unwrap_or(&0) != 0
                    && current.frame_y == 0
                    && (*g.solid.get(nk).unwrap_or(&0) == 0 || !nactive(neighbor)))))
            || (half(neighbor) && nactive(neighbor));
        (head, floor)
    };
    if grav == 1 {
        floor &= *g.solid_top.get(k).unwrap_or(&0) == 0 || *g.solid_top.get(nk).unwrap_or(&0) == 0
    }
    if !(((tx * 16) as f32) < moved_x + e.width as f32 && ((tx * 16 + 16) as f32) > moved_x)
        || !(floor && head && body && side)
    {
        return Ok(e);
    }
    if grav == 1 {
        let mut top = (ty * 16) as f32;
        if half(tile(g, tx, ty - 1).unwrap()) {
            top -= 8.0
        } else if half(current) {
            top += 8.0
        }
        if top < e.y + e.height as f32 {
            let d = e.y + e.height as f32 - top;
            if d as f64 <= 16.1 {
                e.gfx_off_y += e.y + e.height as f32 - top;
                e.y = top - e.height as f32;
                e.step_speed = if d < 9.0 { 1.0 } else { 2.0 }
            }
        }
    } else {
        if matches!(slope(current), 3 | 4)
            || *g.platforms.get(neighbor.tile_type as usize).unwrap_or(&0) != 0
        {
            return Ok(e);
        }
        let bottom = (ty * 16 + 16) as f32;
        if bottom > e.y {
            let d = bottom - e.y;
            if d as f64 <= 16.1 {
                e.gfx_off_y -= bottom - e.y;
                e.y = bottom;
                e.velocity_y = 0.0;
                e.step_speed = if d < 9.0 { 1.0 } else { 2.0 }
            }
        }
    }
    Ok(e)
}

// NPC module (plans/56, N28-003): `Collision.StepUp`/`StepDown` with every argument, for `npc.rs`.
pub(crate) fn npc_step_up(input:TrsEntityState,grav:i32,holds_matching:bool,special:i32,max_x:i32,max_y:i32)->Result<TrsEntityState,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(g)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    step_up(g,input,grav,holds_matching,special,max_x,max_y)
}
pub(crate) fn npc_step_down(input:TrsEntityState,grav:i32,water_walk:bool,bottom_world:f32,max_x:i32,max_y:i32)->Result<TrsEntityState,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(g)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    step_down(g,input,grav,water_walk,bottom_world,max_x,max_y)
}

pub(crate) fn projectile_step_up(
    input: TrsEntityState,
    max_x: i32,
    max_y: i32,
) -> Result<TrsEntityState, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(BAD_ARGUMENT); };
    step_up(g, input, 1, false, 0, max_x, max_y)
}

#[no_mangle]
pub extern "C" fn trs_step_up(
    input: TrsEntityState,
    grav: i32,
    holds: i32,
    special: i32,
    max_x: i32,
    max_y: i32,
    out: *mut TrsEntityState,
) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return BAD_ARGUMENT;
        }
        let Ok(holds) = bool_arg(holds) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match step_up(g, input, grav, holds, special, max_x, max_y) {
            Ok(v) => {
                unsafe { *out = v };
                OK
            }
            Err(e) => e,
        }
    })
}

fn hit_commands(
    g: &Grid,
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    circle: bool,
    max_x: i32,
    max_y: i32,
) -> Result<Vec<TrsCollisionCommand>, i32> {
    if !valid_world(g, max_x, max_y) {
        return Err(BAD_ARGUMENT);
    }
    let nx = px + vx;
    let ny = py + vy;
    let x0 = ((px / 16.0) as i32 - 1).max(0);
    let x1 = (((px + w as f32) / 16.0) as i32 + 2).min(max_x);
    let y0 = ((py / 16.0) as i32 - 1).max(0);
    let y1 = (((py + h as f32) / 16.0) as i32 + 2).min(max_y - 40);
    let mut out = Vec::new();
    for x in x0..x1 {
        for y in y0..y1 {
            let t = tile(g, x, y).unwrap();
            if !nactive(t) {
                continue;
            }
            let k = t.tile_type as usize;
            if *g.solid.get(k).ok_or(BAD_ARGUMENT)? == 0
                && (*g.solid_top.get(k).ok_or(BAD_ARGUMENT)? == 0 || t.frame_y != 0)
            {
                continue;
            }
            let top = (y * 16 + if half(t) { 8 } else { 0 }) as f32;
            let th = if half(t) { 8.0 } else { 16.0 };
            let overlap = nx + w as f32 >= (x * 16) as f32
                && nx <= (x * 16 + 16) as f32
                && ny + h as f32 >= top
                && ny <= top + th;
            if overlap
                && (!circle || {
                    let dx = nx + (w / 2) as f32 - (x * 16 + 8) as f32;
                    let dy = ny + (h / 2) as f32 - (top + 8.0);
                    (dx * dx + dy * dy).sqrt() < ((w + h) / 4) as f32
                })
            {
                out.push(TrsCollisionCommand {
                    kind: 1,
                    x,
                    y,
                    a: 1,
                    b: 1,
                })
            }
        }
    }
    Ok(out)
}

#[no_mangle]
pub extern "C" fn trs_hit_tiles(
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    circle: i32,
    max_x: i32,
    max_y: i32,
    out: *mut TrsCollisionCommand,
    cap: i32,
    count: *mut i32,
) -> i32 {
    crate::guard(|| {
        let Ok(circle) = bool_arg(circle) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match hit_commands(g, px, py, vx, vy, w, h, circle, max_x, max_y) {
            Ok(v) => write_slice(&v, out, cap, count),
            Err(e) => e,
        }
    })
}

fn sticky(
    g: &Grid,
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    max_x: i32,
    max_y: i32,
) -> Result<(TrsVec2, bool), i32> {
    if !valid_world(g, max_x, max_y) {
        return Err(BAD_ARGUMENT);
    }
    let x0 = ((px / 16.0) as i32 - 1).max(0);
    let x1 = (((px + w as f32) / 16.0) as i32 + 2).min(max_x);
    let y0 = ((py / 16.0) as i32 - 1).max(0);
    let y1 = (((py + h as f32) / 16.0) as i32 + 2).min(max_y - 40);
    for x in x0..x1 {
        for y in y0..y1 {
            let t = tile(g, x, y).unwrap();
            if !nactive(t) {
                continue;
            }
            if t.tile_type == 51 {
                if px + w as f32 > (x * 16) as f32
                    && px < (x * 16 + 16) as f32
                    && py + h as f32 > (y * 16) as f32
                    && py < (y * 16 + 16) as f32 + 0.01
                {
                    return Ok((
                        TrsVec2 {
                            x: x as f32,
                            y: y as f32,
                        },
                        vx.abs() + vy.abs() > 0.7,
                    ));
                }
            } else if t.tile_type == 229 && slope(t) == 0 {
                let top = (y * 16 + if half(t) { 8 } else { 0 }) as f32;
                let th = if half(t) { 8.01 } else { 16.01 };
                if px + w as f32 > (x * 16 - 1) as f32
                    && px < (x * 16 + 17) as f32
                    && py + h as f32 > top
                    && py < top + th
                {
                    return Ok((
                        TrsVec2 {
                            x: x as f32,
                            y: y as f32,
                        },
                        false,
                    ));
                }
            }
        }
    }
    Ok((TrsVec2 { x: -1.0, y: -1.0 }, false))
}

#[no_mangle]
pub extern "C" fn trs_sticky_tiles(
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    max_x: i32,
    max_y: i32,
    out_pos: *mut TrsVec2,
    out_rng: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_pos.is_null() || out_rng.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match sticky(g, px, py, vx, vy, w, h, max_x, max_y) {
            Ok((p, r)) => {
                unsafe {
                    *out_pos = p;
                    *out_rng = r as i32
                };
                OK
            }
            Err(e) => e,
        }
    })
}

fn apply_conveyor(
    g: &Grid,
    mut e: TrsEntityState,
    max_x: i32,
    max_y: i32,
) -> Result<(TrsEntityState, bool), i32> {
    let contacts = build_contacts(g, e.x, e.y, e.width, e.height, max_x, max_y)?;
    if contacts.is_empty() {
        return Ok((e, false));
    }
    let (mut right_stop, mut left_stop) = (-1isize, -1isize);
    let (mut rising, mut top_rising) = (2, 2);
    let (mut half_rising, mut vertical, mut horizontal, mut bottom) = (false, false, false, false);
    let (mut fx, mut fy) = (0.0f32, 0.0f32);
    for (i, c) in contacts.iter().enumerate() {
        let dir = *g
            .conveyor_direction
            .get(c.tile_type as usize)
            .ok_or(BAD_ARGUMENT)? as i32;
        match c.side {
            0 => {
                fy += (dir * c.overlap) as f32;
                vertical |= dir != 0
            }
            1 => {
                fy += (-dir * c.overlap) as f32;
                vertical |= dir != 0
            }
            2 => {
                fx += (-dir * c.overlap) as f32;
                horizontal = dir != 0
            }
            3 => {
                bottom = true;
                fx += (dir * c.overlap) as f32;
                horizontal = dir != 0;
                if c.slope == 1 && ((c.x * 16) as f32) < e.x {
                    if let Some(t) = tile(g, c.x, c.y - 1) {
                        if active(t) && slope(t) == 3 {
                            left_stop = i as isize
                        }
                    }
                } else if c.slope == 2 && ((c.x * 16 + 16) as f32) > e.x + e.width as f32 {
                    if let Some(t) = tile(g, c.x, c.y - 1) {
                        if active(t) && slope(t) == 4 {
                            right_stop = i as isize
                        }
                    }
                }
            }
            4 => {
                if dir == -1 {
                    let t = tile(g, c.x, c.y - 1).unwrap_or_default();
                    if !active(t)
                        || (slope(t) == 1
                            && *g.conveyor_direction.get(t.tile_type as usize).unwrap_or(&0) == -1)
                    {
                        rising = 4;
                        half_rising = half(tile(g, c.x, c.y).unwrap_or_default())
                    }
                }
                if dir == 1 {
                    top_rising = 4
                }
            }
            5 => {
                if dir == 1 {
                    let t = tile(g, c.x, c.y - 1).unwrap_or_default();
                    if !active(t)
                        || (slope(t) == 2
                            && *g.conveyor_direction.get(t.tile_type as usize).unwrap_or(&0) == 1)
                    {
                        rising = 5;
                        half_rising = half(tile(g, c.x, c.y).unwrap_or_default())
                    }
                }
                if dir == -1 {
                    top_rising = 5
                }
            }
            _ => return Err(BAD_ARGUMENT),
        }
    }
    fx = if fx < 0.0 {
        if fx < -8.0 {
            -2.5
        } else if fx < -4.0 {
            -1.25
        } else {
            -0.75
        }
    } else if fx > 0.0 {
        if fx > 8.0 {
            2.5
        } else if fx > 4.0 {
            1.25
        } else {
            0.75
        }
    } else {
        0.0
    };
    fy = if fy < 0.0 {
        if fy < 8.0 {
            -2.5
        } else {
            -1.25
        }
    } else if fy > 0.0 {
        if fy > 8.0 {
            2.5
        } else {
            1.25
        }
    } else {
        0.0
    };
    if fy == 0.0 && vertical && e.velocity_y <= 1.0 {
        e.velocity_y = 0.0
    }
    let mut moved = false;
    if fy == 0.0 {
        if e.velocity_y < 0.11 && rising != 2 && !bottom {
            moved = true;
            let mut by = ((e.y + e.height as f32) as i32 + 8) / 16 * 16;
            if half_rising {
                by += 8
            }
            e.y = by as f32 - e.height as f32;
            e.velocity_y = 0.0;
            if rising == 4 {
                e.velocity_x = -1.25;
                fx = -2.5
            } else {
                e.velocity_x = 1.25;
                fx = 2.5
            }
        } else if e.velocity_y < 0.3 && !bottom {
            if top_rising == 5 && e.velocity_x <= 0.75 && e.velocity_x >= -2.5 && !vertical {
                moved = true;
                e.x = ((e.x as i32 + 8) / 16 * 16) as f32;
                e.velocity_x = 0.0;
                e.velocity_y = 0.75;
                fy = 2.5
            } else if top_rising == 4 && e.velocity_x >= -0.75 && e.velocity_x <= 2.5 && !vertical {
                moved = true;
                let right = e.x + e.width as f32;
                e.x = (((right as i32 + 8) / 16 * 16) as f32) - e.width as f32;
                e.velocity_x = 0.0;
                e.velocity_y = 0.75;
                fy = 2.5
            }
        }
    }
    moved |= horizontal || vertical;
    if fy < 0.0 {
        e.velocity_y = (e.velocity_y + fy * 6.0 / 60.0).max(fy)
    } else if fy > 0.0 {
        e.velocity_y = (e.velocity_y + fy * 6.0 / 60.0).min(fy)
    }
    if fx < 0.0 && e.velocity_x > fx {
        e.velocity_x = (e.velocity_x + fx * 6.0 / 60.0).max(fx)
    }
    if fx > 0.0 && e.velocity_x < fx {
        e.velocity_x = (e.velocity_x + fx * 6.0 / 60.0).min(fx)
    }
    if right_stop >= 0 && e.velocity_x > 0.0 {
        let c = contacts[right_stop as usize];
        let stop = c.x * 16 + (16 - e.height / 2).max(0);
        let right = e.x + e.width as f32;
        if right + e.velocity_x > stop as f32 {
            if right >= stop as f32 {
                e.x = stop as f32 - e.width as f32;
                e.velocity_x = 0.0
            } else {
                e.velocity_x = stop as f32 - right
            }
        }
    }
    if left_stop >= 0 && e.velocity_x < 0.0 {
        let c = contacts[left_stop as usize];
        let stop = c.x * 16 + (e.height / 2).min(16);
        if e.x + e.velocity_x < stop as f32 {
            if e.x <= stop as f32 {
                e.x = stop as f32;
                e.velocity_x = 0.0
            } else {
                e.velocity_x = stop as f32 - e.x
            }
        }
    }
    Ok((e, moved))
}

/// `Collision.ApplyConveyorBeltMovementToVelocity` for a world item: the entity after the belt (its position and velocity)
/// and whether it is on a belt, over the native grid. The same rules as `trs_apply_conveyor`.
pub(crate) fn item_apply_conveyor(e: TrsEntityState, max_x: i32, max_y: i32) -> Result<(TrsEntityState, bool), i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else {
        return Err(BAD_ARGUMENT);
    };
    apply_conveyor(g, e, max_x, max_y)
}

#[no_mangle]
pub extern "C" fn trs_apply_conveyor(
    input: TrsEntityState,
    max_x: i32,
    max_y: i32,
    out: *mut TrsEntityState,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out.is_null() || out_result.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match apply_conveyor(g, input, max_x, max_y) {
            Ok((e, r)) => {
                unsafe {
                    *out = e;
                    *out_result = r as i32
                };
                OK
            }
            Err(s) => s,
        }
    })
}

fn closest_point(p: TrsVec2, a: TrsVec2, b: TrsVec2) -> TrsVec2 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let den = dx * dx + dy * dy;
    if den == 0.0 {
        return a;
    }
    let t = ((p.x - a.x) * dx + (p.y - a.y) * dy) / den;
    let t = t.clamp(0.0, 1.0);
    TrsVec2 {
        x: a.x + dx * t,
        y: a.y + dy * t,
    }
}
fn between(p: TrsVec2, a: TrsVec2, b: TrsVec2) -> bool {
    p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y
}
fn line2(p: TrsVec2, size: TrsVec2, a: TrsVec2, b: TrsVec2) -> bool {
    let br = TrsVec2 {
        x: p.x + size.x,
        y: p.y + size.y,
    };
    if between(a, p, br) || between(b, p, br) {
        return true;
    }
    let c = closest_point(p, a, b);
    if between(c, p, TrsVec2 { x: p.x, y: br.y }) {
        return true;
    }
    crate::line_width_collision(
        [p.x, p.y],
        [size.x, size.y],
        [a.x, a.y],
        [b.x, b.y],
        0.0001,
        0.0,
    )
    .0
}

fn step_conveyor(
    g: &Grid,
    mut e: TrsEntityState,
    grav: f32,
    is_player: bool,
    gfx: f32,
    grap: i32,
    pulley: bool,
    on_track: bool,
    artificial: bool,
    max_x: i32,
    max_y: i32,
) -> Result<(TrsEntityState, Option<(bool, bool)>), i32> {
    if is_player && (gfx.abs() > 2.0 || grap > 0 || pulley) {
        return Ok((e, None));
    }
    let original_height = e.height;
    if is_player {
        e.height -= 5;
        e.y += 5.0
    }
    // `int num3 = (int)entity.position.Y + entity.height;` (a pixel row) compared with the tile row `point.Y`, as
    // pristine does.
    let bottom_y = (e.y as i32).wrapping_add(e.height);
    let points = edge_tiles(e.x, e.y, e.width, e.height, false, false, true, true);
    let mut horizontal = 0;
    let mut vertical = 0;
    let mut found = false;
    for p in points {
        if p.x < 0
            || p.y < 0
            || p.x >= max_x
            || p.y >= max_y
            || (is_player && on_track && p.y < bottom_y)
        {
            continue;
        }
        let t = tile(g, p.x, p.y).unwrap();
        if !nactive(t) {
            continue;
        }
        let dir = *g
            .conveyor_direction
            .get(t.tile_type as usize)
            .ok_or(BAD_ARGUMENT)? as i32;
        if dir == 0 {
            continue;
        }
        let x = (p.x * 16) as f32;
        let y = (p.y * 16) as f32;
        let (mut a, mut b, mut c, mut d) = (
            TrsVec2 { x, y: y + 16.0 },
            TrsVec2 {
                x: x + 16.0,
                y: y + 16.0,
            },
            TrsVec2 { x, y },
            TrsVec2 { x: x + 16.0, y },
        );
        match slope(t) {
            1 => {
                c.y = y;
                d.y = y + 16.0
            }
            2 => {
                c.y = y + 16.0;
                d.y = y
            }
            3 => {
                a.y = y + 16.0;
                b.y = y;
                c.y = y;
                d.y = y
            }
            4 => {
                a.y = y;
                b.y = y + 16.0;
                c.y = y;
                d.y = y
            }
            _ => {
                c.y = if half(t) { y + 8.0 } else { y };
                d.y = c.y
            }
        }
        let pos = TrsVec2 {
            x: e.x - 0.0001,
            y: e.y - 0.0001,
        };
        let size = TrsVec2 {
            x: e.width as f32 + 0.0002,
            y: e.height as f32 + 0.0002,
        };
        let mut n = 0;
        if *g.platforms.get(t.tile_type as usize).unwrap_or(&0) == 0 && line2(pos, size, a, b) {
            n -= 1
        }
        if line2(pos, size, c, d) {
            n += 1
        }
        if n != 0 {
            found = true;
            horizontal += dir * n * grav as i32;
            if matches!(slope(t), 2 | 4) {
                vertical += grav as i32 * -dir
            }
            if matches!(slope(t), 1 | 3) {
                vertical -= grav as i32 * -dir
            }
        }
    }
    if is_player {
        e.height = original_height;
        e.y -= 5.0
    }
    if !found {
        return Ok((e, None));
    }
    if artificial {
        vertical = -1
    }
    let mut touched = None;
    if horizontal != 0 || artificial {
        let hx = horizontal.signum() as f32 * grav;
        let vy = vertical.signum() as f32;
        let len = (hx * hx + vy * vy).sqrt();
        let vel = if len == 0.0 {
            TrsVec2::default()
        } else {
            TrsVec2 {
                x: hx / len * 2.5,
                y: vy / len * 2.5,
            }
        };
        let mut state = ComposeState::default();
        let (vx, vy) = compose_tile(
            g,
            &mut state,
            e.x,
            e.y,
            vel.x,
            vel.y,
            e.width,
            e.height,
            false,
            false,
            grav as i32,
            max_x,
            max_y,
        )?;
        e.x += vx;
        e.y += vy;
        if !artificial {
            let (vx, vy) = compose_tile(
                g,
                &mut state,
                e.x,
                e.y,
                0.0,
                2.5 * grav,
                e.width,
                e.height,
                false,
                false,
                grav as i32,
                max_x,
                max_y,
            )?;
            e.x += vx;
            e.y += vy
        } else {
            let raw = TrsVec2 {
                x: horizontal.signum() as f32,
                y: vertical.signum() as f32,
            };
            let (vx, vy) = compose_tile(
                g,
                &mut state,
                e.x - raw.x,
                e.y - raw.y,
                raw.x,
                raw.y,
                e.width,
                e.height,
                false,
                false,
                grav as i32,
                max_x,
                max_y,
            )?;
            e.x += vx;
            e.y += vy
        }
        touched = Some(state.up_down());
    }
    Ok((e, touched))
}

/// `Collision.StepConveyorBelt(player, gravDir)` for the player module: the moved entity and, when a belt moved it,
/// the `Collision.up` / `down` its last `TileCollision` wrote.
pub(crate) fn player_step_conveyor(
    e: TrsEntityState,
    grav: f32,
    gfx: f32,
    grap: i32,
    pulley: u8,
    on_track: bool,
    max_x: i32,
    max_y: i32,
) -> Result<(TrsEntityState, Option<(bool, bool)>), i32> {
    if !(grav == 1.0 || grav == -1.0) {
        return Err(BAD_ARGUMENT);
    }
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else {
        return Err(BAD_ARGUMENT);
    };
    step_conveyor(g, e, grav, true, gfx, grap, pulley != 0, on_track, false, max_x, max_y)
}

#[no_mangle]
pub extern "C" fn trs_step_conveyor(
    input: TrsEntityState,
    grav: f32,
    is_player: i32,
    gfx: f32,
    grap: i32,
    pulley: i32,
    on_track: i32,
    artificial: i32,
    max_x: i32,
    max_y: i32,
    out: *mut TrsEntityState,
) -> i32 {
    crate::guard(|| {
        if out.is_null() || !(grav == 1.0 || grav == -1.0) {
            return BAD_ARGUMENT;
        }
        let Ok(ip) = bool_arg(is_player) else {
            return BAD_ARGUMENT;
        };
        let Ok(pu) = bool_arg(pulley) else {
            return BAD_ARGUMENT;
        };
        let Ok(track) = bool_arg(on_track) else {
            return BAD_ARGUMENT;
        };
        let Ok(art) = bool_arg(artificial) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match step_conveyor(g, input, grav, ip, gfx, grap, pu, track, art, max_x, max_y) {
            Ok((v, _)) => {
                unsafe { *out = v };
                OK
            }
            Err(s) => s,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_try_conveyor_rising(
    x: f32,
    y: f32,
    w: i32,
    h: i32,
    grav: f32,
    is_world_item: i32,
    max_x: i32,
    max_y: i32,
    out: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return BAD_ARGUMENT;
        }
        let Ok(item) = bool_arg(is_world_item) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        let mut sum = 0.0;
        if item {
            for (px, py, sign) in [
                (x - 0.5, y + h as f32 - 0.01, 1.0),
                (x + w as f32 + 0.5, y + h as f32 - 0.01, -1.0),
            ] {
                let tx = (px as i32) >> 4;
                let ty = (py as i32) >> 4;
                if tx >= 0 && ty >= 0 && tx < max_x && ty < max_y {
                    let t = tile(g, tx, ty).unwrap();
                    if nactive(t) && slope(t) == 0 {
                        sum += *g.conveyor_direction.get(t.tile_type as usize).unwrap_or(&0) as f32
                            * grav
                            * sign
                    }
                }
            }
        }
        unsafe { *out = (sum < 0.0) as i32 };
        OK
    })
}

fn switch_commands(
    g: &Grid,
    px: f32,
    py: f32,
    w: i32,
    h: i32,
    ox: f32,
    oy: f32,
    obj: i32,
    net_mode: i32,
    my_player: i32,
    max_x: i32,
    max_y: i32,
) -> Result<(bool, Vec<TrsCollisionCommand>), i32> {
    if !valid_world(g, max_x, max_y) {
        return Err(BAD_ARGUMENT);
    }
    let x0 = ((px / 16.0) as i32 - 1).max(0);
    let x1 = (((px + w as f32) / 16.0) as i32 + 2).min(max_x);
    let y0 = ((py / 16.0) as i32 - 1).max(0);
    let y1 = (((py + h as f32) / 16.0) as i32 + 2).min(max_y - 40);
    let mut out = Vec::new();
    for x in x0..x1 {
        for y in y0..y1 {
            let t = tile(g, x, y).unwrap();
            let ty = t.tile_type;
            if !active(t) || ![135, 210, 442, 443].contains(&ty) {
                continue;
            }
            if ty == 442 {
                if obj == 4 {
                    let f = i32::from(t.frame_x) / 22;
                    let (rx, ry, rw, rh) = match f {
                        0 => ((x * 16) as f32, (y * 16 + 6) as f32, 16.0, 10.0),
                        1 => ((x * 16) as f32, (y * 16) as f32, 16.0, 10.0),
                        2 => ((x * 16) as f32, (y * 16) as f32, 10.0, 16.0),
                        3 => ((x * 16 + 6) as f32, (y * 16) as f32, 10.0, 16.0),
                        _ => (0.0, 0.0, 0.0, 0.0),
                    };
                    if float_intersect(rx, ry, rw, rh, px, py, w, h)
                        && !float_intersect(rx, ry, rw, rh, ox, oy, w, h)
                    {
                        out.push(TrsCollisionCommand {
                            kind: 2,
                            x,
                            y,
                            a: 0,
                            b: 0,
                        });
                        out.push(TrsCollisionCommand {
                            kind: 3,
                            x,
                            y,
                            a: 59,
                            b: 0,
                        });
                        return Ok((true, out));
                    }
                }
                continue;
            }
            let top = (y * 16 + 12) as f32;
            let hit = px + w as f32 > (x * 16) as f32
                && px < (x * 16 + 16) as f32
                && py + h as f32 > top
                && (py as f64) < top as f64 + 4.01;
            let old = ox + w as f32 > (x * 16) as f32
                && ox < (x * 16 + 16) as f32
                && oy + h as f32 > top
                && (oy as f64) < top as f64 + 16.01;
            if !hit || old {
                continue;
            }
            if ty == 210 {
                out.push(TrsCollisionCommand {
                    kind: 2,
                    x,
                    y,
                    a: 0,
                    b: 0,
                });
                out.push(TrsCollisionCommand {
                    kind: 3,
                    x,
                    y,
                    a: 59,
                    b: 0,
                });
                continue;
            }
            if ty == 443 {
                if obj == 1 || obj == 5 {
                    out.push(TrsCollisionCommand {
                        kind: 2,
                        x,
                        y,
                        a: 0,
                        b: 0,
                    });
                    out.push(TrsCollisionCommand {
                        kind: 3,
                        x,
                        y,
                        a: 59,
                        b: 0,
                    })
                }
                continue;
            }
            let f = i32::from(t.frame_y) / 18;
            let allowed = !([2, 3, 4, 6, 7].contains(&f) && obj != 5)
                && !(f == 5 && (obj == 1 || obj == 4 || obj == 5));
            if !allowed {
                continue;
            }
            if net_mode == 1 && obj == 5 {
                out.push(TrsCollisionCommand {
                    kind: 4,
                    x: my_player,
                    y: 0,
                    a: 13,
                    b: 0,
                })
            }
            out.push(TrsCollisionCommand {
                kind: 2,
                x,
                y,
                a: 0,
                b: 0,
            });
            out.push(TrsCollisionCommand {
                kind: 3,
                x,
                y,
                a: 59,
                b: 0,
            });
            if f == 7 {
                out.push(TrsCollisionCommand {
                    kind: 5,
                    x,
                    y,
                    a: 0,
                    b: 0,
                });
                if net_mode == 1 {
                    out.push(TrsCollisionCommand {
                        kind: 6,
                        x,
                        y,
                        a: 17,
                        b: 0,
                    })
                }
            }
            return Ok((true, out));
        }
    }
    Ok((false, out))
}

/// Whether `Collision.SwitchTiles` returns false and does nothing for this box (no pressure plate or detector in reach acts).
/// False also when the grid cannot answer: the host then runs the method.
#[allow(clippy::too_many_arguments)]
pub(crate) fn switches_nothing(px: f32, py: f32, w: i32, h: i32, ox: f32, oy: f32, obj: i32, net_mode: i32, my_player: i32, max_x: i32, max_y: i32) -> bool {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return false };
    matches!(switch_commands(g, px, py, w, h, ox, oy, obj, net_mode, my_player, max_x, max_y), Ok((false, v)) if v.is_empty())
}

#[no_mangle]
pub extern "C" fn trs_switch_tiles(
    px: f32,
    py: f32,
    w: i32,
    h: i32,
    ox: f32,
    oy: f32,
    obj: i32,
    net_mode: i32,
    my_player: i32,
    max_x: i32,
    max_y: i32,
    out_result: *mut i32,
    out: *mut TrsCollisionCommand,
    cap: i32,
    count: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match switch_commands(
            g, px, py, w, h, ox, oy, obj, net_mode, my_player, max_x, max_y,
        ) {
            Ok((r, v)) => {
                let s = write_slice(&v, out, cap, count);
                if s == OK {
                    unsafe { *out_result = r as i32 }
                }
                s
            }
            Err(e) => e,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    fn sample_grid() -> Grid {
        let width = 64usize;
        let height = 100usize;
        let mut records = vec![TileRecord::default(); width * height];
        for t in &mut records {
            t.present = 1
        }
        let n = 800;
        Grid {
            width,
            height,
            records,
            solid: vec![0; n],
            solid_top: vec![0; n],
            platforms: vec![0; n],
            no_attach: vec![0; n],
            closed_doors: vec![0; n],
            wall_house: vec![0; n],
            conveyor_direction: vec![0; n],
            ignored_by_npc_step_up: vec![0; n],
            touch_damage_bleeding: vec![0; n],
            suffocate: vec![0; n],
            touch_damage_immediate: vec![0; n],
            touch_damage_hot: vec![0; n],
            platform_frame_width: 18,
            alias_root: BTreeMap::new(),
            alias_groups: BTreeMap::new(),
            dirty: BTreeMap::new(),
        }
    }
    fn place(g: &mut Grid, x: usize, y: usize, ty: u16) {
        g.records[x * g.height + y] = TileRecord {
            tile_type: ty,
            s_header: 0x20,
            present: 1,
            ..Default::default()
        };
    }
    #[test]
    fn line_overlap_preserves_order() {
        let v = line_intersection(
            TrsVec2 { x: 0.0, y: 0.0 },
            TrsVec2 { x: 10.0, y: 0.0 },
            TrsVec2 { x: 8.0, y: 0.0 },
            TrsVec2 { x: 2.0, y: 0.0 },
            std::f32::consts::E,
        )
        .unwrap();
        assert_eq!(v, [TrsVec2 { x: 2.0, y: 0.0 }, TrsVec2 { x: 8.0, y: 0.0 }]);
    }
    #[test]
    fn aabb_line_strict_outcodes() {
        assert!(aabb_line(
            TrsVec2 { x: 0.0, y: 0.0 },
            TrsVec2 { x: 10.0, y: 10.0 },
            TrsVec2 { x: -1.0, y: 5.0 },
            TrsVec2 { x: 11.0, y: 5.0 }
        ));
        assert!(!aabb_line(
            TrsVec2 { x: 0.0, y: 0.0 },
            TrsVec2 { x: 10.0, y: 10.0 },
            TrsVec2 { x: -1.0, y: -1.0 },
            TrsVec2 { x: -2.0, y: -2.0 }
        ));
    }
    #[test]
    fn edge_tiles_keep_corner_duplicates() {
        let v = edge_tiles(16.0, 16.0, 16, 16, true, true, true, true);
        assert!(v.len() >= 8);
        assert_eq!(v[0], TrsPoint { x: 0, y: 0 });
    }
    #[test]
    fn hazards_observe_world_flags_and_player_immunity() {
        let mut g = sample_grid();
        g.touch_damage_hot[230] = 1;
        g.touch_damage_bleeding[48] = 1;
        assert!(!can_hurt(&g, 230, false, false, false, false).unwrap());
        assert!(can_hurt(&g, 230, true, false, false, false).unwrap());
        assert!(!can_hurt(&g, 230, true, false, true, true).unwrap());
        assert!(can_hurt(&g, 48, false, false, true, true).unwrap());
    }
    #[test]
    fn step_down_moves_only_for_the_original_seven_to_seventeen_range() {
        let mut g = sample_grid();
        g.solid[1] = 1;
        place(&mut g, 10, 20, 1);
        let e = TrsEntityState {
            x: 160.0,
            y: 294.0,
            width: 16,
            height: 16,
            ..Default::default()
        };
        let r = step_down(&g, e, 1, false, 1600.0, 64, 100).unwrap();
        assert_eq!(r.y, 304.0);
        assert_eq!(r.step_speed, 2.5);
        let e = TrsEntityState { y: 280.0, ..e };
        assert_eq!(
            step_down(&g, e, 1, false, 1600.0, 64, 100).unwrap().y,
            288.0
        );
    }
    #[test]
    fn hit_and_sticky_decisions_preserve_scan_order() {
        let mut g = sample_grid();
        g.solid[1] = 1;
        place(&mut g, 10, 20, 1);
        place(&mut g, 11, 20, 51);
        let hits = hit_commands(&g, 160.0, 304.0, 0.0, 0.0, 16, 16, false, 64, 100).unwrap();
        assert_eq!((hits[0].x, hits[0].y), (10, 20));
        let (p, rng) = sticky(&g, 176.0, 320.0, 1.0, 0.0, 16, 16, 64, 100).unwrap();
        assert_eq!(p, TrsVec2 { x: 11.0, y: 20.0 });
        assert!(rng);
    }
    #[test]
    fn switch_commands_return_ordered_host_work() {
        let mut g = sample_grid();
        place(&mut g, 10, 20, 135);
        g.records[10 * g.height + 20].frame_y = 0;
        let (result, commands) =
            switch_commands(&g, 160.0, 328.0, 16, 16, 160.0, 300.0, 1, 0, 0, 64, 100).unwrap();
        assert!(result);
        assert_eq!(
            commands.iter().map(|c| c.kind).collect::<Vec<_>>(),
            vec![2, 3]
        );
    }
    #[test]
    fn conveyor_rising_and_velocity_use_native_rule_table() {
        let mut g = sample_grid();
        g.solid[421] = 1;
        g.conveyor_direction[421] = 1;
        place(&mut g, 10, 20, 421);
        let e = TrsEntityState {
            x: 160.0,
            y: 304.0,
            width: 16,
            height: 16,
            ..Default::default()
        };
        let (_, moved) = apply_conveyor(&g, e, 64, 100).unwrap();
        assert!(moved);
    }
}
