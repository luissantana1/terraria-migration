//! Plan 72, 10a visual follow-up item 13 (hits, no bump): the host's hit feed (down-frame kind 0x93, `csharp/common/PortDiag/HitFeed.cs`)
//! and the client's side of it. The host runs vanilla's `StrikeNPC` and `NPC.HitEffect` but, as a dedicated server, `Dust.NewDust`,
//! `Gore.NewGore` and `CombatText.NewText` return at once there. The rewriter's `hit-feed` mode lets the dust run once in a hit window
//! and records its final state, and records the gore and combat text calls' arguments. The client puts the dust in its pool as the host
//! made it (the same fields, after `HitEffect`'s own changes), spawns the gore with its `NewGore` port and runs vanilla's combat text
//! (`CombatText.NewText`, `Update`, and `Main.DoDraw`'s draw loop, Main.cs 63694-63768).

use trs_world::rng::UnifiedRandom;
use trs_present::dust::{Color as DustColor, Dust, DustPool, Rect as DustRect, Vec2};

/// The feed's kind byte.
pub const HIT_KIND: u8 = 0x93;
pub const HIT_DUST_MAX: usize = 1024;
pub const HIT_GORE_MAX: usize = 128;
pub const HIT_TEXT_MAX: usize = 32;
pub const HIT_TEXT_UNITS: usize = 64;

/// One dust of a hit, as the host left it after `HitEffect`.
#[derive(Clone, Debug, PartialEq)]
pub struct HitDust {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub fade_in: f32,
    pub scale: f32,
    pub rotation: f32,
    pub no_gravity: bool,
    pub no_light: bool,
    pub no_light_emittance: bool,
    pub full_bright: bool,
    pub first_frame: bool,
    pub kind: i32,
    pub color: [u8; 4],
    pub alpha: i32,
    pub frame: [i32; 4],
}

/// The arguments of one `Gore.NewGore(Position, Velocity, Type, Scale)` of a hit.
#[derive(Clone, Debug, PartialEq)]
pub struct HitGore {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub kind: i32,
    pub scale: f32,
    pub edits: GoreEdits,
}

/// What the caller of `NewGore` changed on the gore afterwards (`None`: left as `NewGore` made it). `shift` is added to the position.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GoreEdits {
    pub velocity: Option<[f32; 2]>,
    pub shift: Option<[f32; 2]>,
    pub alpha: Option<i32>,
    pub time_left: Option<i32>,
    pub scale: Option<f32>,
    pub sticky: Option<bool>,
    /// The velocity it was made with, times the first, less the second upwards.
    pub slowed: Option<[f32; 2]>,
}

impl GoreEdits {
    /// Writes the changes over a gore `NewGore` has just made.
    pub fn apply(&self, g: &mut trs_present::gore::Gore) {
        if let Some(v) = self.velocity {
            g.velocity = Vec2::new(v[0], v[1]);
        }
        if let Some([keep, up]) = self.slowed {
            g.velocity = Vec2::new(g.velocity.x * keep, g.velocity.y * keep - up);
        }
        if let Some(s) = self.shift {
            g.position = Vec2::new(g.position.x + s[0], g.position.y + s[1]);
        }
        if let Some(a) = self.alpha {
            g.alpha = a;
        }
        if let Some(t) = self.time_left {
            g.time_left = t;
        }
        if let Some(s) = self.scale {
            g.scale = s;
        }
        if let Some(s) = self.sticky {
            g.sticky = s;
        }
    }
}

/// The arguments of one `CombatText.NewText(location, color, text, dramatic, dot)`.
#[derive(Clone, Debug, PartialEq)]
pub struct HitText {
    pub rect: [i32; 4],
    pub color: [u8; 4],
    pub dramatic: bool,
    pub dot: bool,
    pub text: String,
}

/// The hit feed of one tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostHitFeed {
    pub dust: Vec<HitDust>,
    pub gore: Vec<HitGore>,
    pub text: Vec<HitText>,
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.b.len() < self.at + n {
            return Err(format!("hit feed cut short at byte {}", self.at));
        }
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

/// Decodes a hit feed payload (see `HitFeed.cs`). Refuses a wrong kind, counts over the host's bounds, a short or over-long payload.
pub fn decode_hit_feed(b: &[u8]) -> Result<HostHitFeed, String> {
    let mut r = Reader { b, at: 0 };
    let kind = r.u8()?;
    if kind != HIT_KIND {
        return Err(format!("hit feed kind {kind:#x}, want {HIT_KIND:#x}"));
    }
    r.u8()?;
    let (nd, ng, nt) = (r.u16()? as usize, r.u16()? as usize, r.u16()? as usize);
    if nd > HIT_DUST_MAX || ng > HIT_GORE_MAX || nt > HIT_TEXT_MAX {
        return Err(format!("hit feed counts {nd}/{ng}/{nt} are above {HIT_DUST_MAX}/{HIT_GORE_MAX}/{HIT_TEXT_MAX}"));
    }
    let mut feed = HostHitFeed::default();
    for _ in 0..nd {
        let position = [r.f32()?, r.f32()?];
        let velocity = [r.f32()?, r.f32()?];
        let (fade_in, scale, rotation) = (r.f32()?, r.f32()?, r.f32()?);
        let flags = r.u8()?;
        let kind = r.i32()?;
        let color = [r.u8()?, r.u8()?, r.u8()?, r.u8()?];
        let alpha = r.i32()?;
        let frame = [r.i32()?, r.i32()?, r.i32()?, r.i32()?];
        feed.dust.push(HitDust { position, velocity, fade_in, scale, rotation, no_gravity: flags & 1 != 0, no_light: flags & 2 != 0, no_light_emittance: flags & 4 != 0, full_bright: flags & 8 != 0, first_frame: flags & 16 != 0, kind, color, alpha, frame });
    }
    for _ in 0..ng {
        let (position, velocity, kind, scale) = ([r.f32()?, r.f32()?], [r.f32()?, r.f32()?], r.i32()?, r.f32()?);
        let flags = r.u8()?;
        let (v, shift, alpha, time_left, s) = ([r.f32()?, r.f32()?], [r.f32()?, r.f32()?], r.i32()?, r.i32()?, r.f32()?);
        let on = |bit: u8| flags & bit != 0;
        let edits = GoreEdits { slowed: None, velocity: on(1).then_some(v), shift: on(2).then_some(shift), alpha: on(4).then_some(alpha), time_left: on(8).then_some(time_left), scale: on(16).then_some(s), sticky: on(32).then_some(on(64)) };
        feed.gore.push(HitGore { position, velocity, kind, scale, edits });
    }
    for _ in 0..nt {
        let rect = [r.i32()?, r.i32()?, r.i32()?, r.i32()?];
        let color = [r.u8()?, r.u8()?, r.u8()?, r.u8()?];
        let (dramatic, dot) = (r.u8()? != 0, r.u8()? != 0);
        let units = r.u16()? as usize;
        if units > HIT_TEXT_UNITS {
            return Err(format!("hit text of {units} units is above {HIT_TEXT_UNITS}"));
        }
        let mut v = Vec::with_capacity(units);
        for _ in 0..units {
            v.push(r.u16()?);
        }
        let text = String::from_utf16(&v).map_err(|_| "hit text is not UTF-16".to_string())?;
        feed.text.push(HitText { rect, color, dramatic, dot, text });
    }
    if r.at != b.len() {
        return Err(format!("hit feed has {} trailing bytes", b.len() - r.at));
    }
    Ok(feed)
}

/// Puts the host's dust in the pool: the first free slot below the capacity, with the host's final fields (the slot's index kept).
/// Returns false when the pool is full (vanilla's `NewDust` returns the dummy slot then).
pub fn insert_dust(pool: &mut DustPool, h: &HitDust) -> bool {
    let cap = pool.capacity();
    let Some(i) = (0..cap).find(|&i| !pool.dust[i].active) else { return false };
    let index = pool.dust[i].dust_index;
    pool.dust[i] = Dust {
        dust_index: index,
        position: Vec2::new(h.position[0], h.position[1]),
        velocity: Vec2::new(h.velocity[0], h.velocity[1]),
        fade_in: h.fade_in,
        no_gravity: h.no_gravity,
        scale: h.scale,
        rotation: h.rotation,
        no_light: h.no_light,
        no_light_emittance: h.no_light_emittance,
        full_bright: h.full_bright,
        active: true,
        kind: h.kind,
        color: DustColor { r: h.color[0], g: h.color[1], b: h.color[2], a: h.color[3] },
        alpha: h.alpha,
        frame: DustRect { x: h.frame[0], y: h.frame[1], width: h.frame[2], height: h.frame[3] },
        first_frame: h.first_frame,
        ..Dust::default()
    };
    true
}

/// `Main.combatText[i]` (CombatText.cs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CombatText {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub alpha: f32,
    pub alpha_dir: i32,
    pub text: String,
    pub scale: f32,
    pub rotation: f32,
    pub color: [u8; 4],
    pub active: bool,
    pub life_time: i32,
    pub crit: bool,
    pub dot: bool,
}

/// `CombatText.TargetScale`.
const TARGET_SCALE: f32 = 1.0;

/// The 100 slots of `Main.combatText`.
pub struct CombatTextPool {
    pub slots: Vec<CombatText>,
}

impl Default for CombatTextPool {
    fn default() -> Self {
        Self { slots: vec![CombatText::default(); 100] }
    }
}

/// One `DrawString` of the combat text loop (a fill of five passes per text: four outlines, then the colour).
#[derive(Clone, Debug, PartialEq)]
pub struct CombatDraw {
    /// `FontAssets.CombatText[0]` (normal) or `[1]` (crit).
    pub font: usize,
    pub text: String,
    pub position: [f32; 2],
    pub color: [u8; 4],
    pub rotation: f32,
    pub origin: [f32; 2],
    pub scale: f32,
}

impl CombatTextPool {
    /// `CombatText.NewText(location, color, text, dramatic, dot)` (CombatText.cs 59-107). `measure(text, crit)` is
    /// `FontAssets.CombatText[crit].MeasureString`; `grav_flipped` is `player[myPlayer].gravDir == -1`. The draws come from `rng`
    /// (`Main.rand`, here the client's presentation stream). Returns the slot, or 100 when none is free.
    pub fn new_text(&mut self, rect: [i32; 4], color: [u8; 4], text: &str, dramatic: bool, dot: bool, measure: &dyn Fn(&str, bool) -> [f32; 2], grav_flipped: bool, rng: &mut UnifiedRandom) -> usize {
        let Some(i) = self.slots.iter().position(|s| !s.active) else { return 100 };
        let size = measure(text, dramatic);
        let [lx, ly, lw, lh] = rect;
        let s = &mut self.slots[i];
        *s = CombatText::default();
        s.alpha = 1.0;
        s.alpha_dir = -1;
        s.active = true;
        s.scale = 0.0;
        s.rotation = 0.0;
        s.position[0] = lx as f32 + lw as f32 * 0.5 - size[0] * 0.5;
        s.position[1] = ly as f32 + lh as f32 * 0.25 - size[1] * 0.5;
        s.position[0] += rng.next_range(-((lw as f64 * 0.5) as i32), (lw as f64 * 0.5) as i32 + 1) as f32;
        s.position[1] += rng.next_range(-((lh as f64 * 0.5) as i32), (lh as f64 * 0.5) as i32 + 1) as f32;
        s.color = color;
        s.text = text.to_string();
        s.velocity[1] = -7.0;
        if grav_flipped {
            s.velocity[1] *= -1.0;
            s.position[1] = ly as f32 + lh as f32 * 0.75 + size[1] * 0.5;
        }
        s.life_time = 60;
        s.crit = dramatic;
        s.dot = dot;
        if dramatic {
            s.life_time *= 2;
            s.velocity[1] *= 2.0;
            s.velocity[0] = rng.next_range(-25, 26) as f32 * 0.05;
            s.rotation = (s.life_time / 2) as f32 * 0.002;
            if s.velocity[0] < 0.0 {
                s.rotation *= -1.0;
            }
        }
        if dot {
            s.velocity[1] = -4.0;
            s.life_time = 40;
        }
        i
    }

    /// `CombatText.UpdateCombatText`: one tick of every active text.
    pub fn update(&mut self) {
        for s in self.slots.iter_mut().filter(|s| s.active) {
            s.update();
        }
    }

    /// `Main.DoDraw`'s combat text loop (Main.cs 63694-63768) for the view at `screen_position` (`screenHeight` for a flipped gravity).
    pub fn draws(&self, screen_position: [f32; 2], screen_height: f32, grav_flipped: bool, measure: &dyn Fn(&str, bool) -> [f32; 2]) -> Vec<CombatDraw> {
        let mut out = Vec::new();
        let target = TARGET_SCALE;
        for s in self.slots.iter().filter(|s| s.active) {
            let font = usize::from(s.crit);
            let size = measure(&s.text, s.crit);
            let half = [size[0] * 0.5, size[1] * 0.5];
            let k = s.scale / target;
            let mut r = f32::from(s.color[0]) * k * s.alpha * 0.3;
            let mut b = f32::from(s.color[2]) * k * s.alpha * 0.3;
            let mut g = f32::from(s.color[1]) * k * s.alpha * 0.3;
            let mut a = f32::from(s.color[3]) * k * s.alpha;
            // `new Color(int, int, int, int)` clamps each channel to 0..255.
            let c = |v: f32| (v as i32).clamp(0, 255) as u8;
            let mut color = [c(r), c(g), c(b), c(a)];
            for pass in 0..5 {
                let (mut dx, mut dy) = (0.0f32, 0.0f32);
                match pass {
                    0 => dx -= target,
                    1 => dx += target,
                    2 => dy -= target,
                    3 => dy += target,
                    _ => {
                        r = f32::from(s.color[0]) * k * s.alpha;
                        b = f32::from(s.color[2]) * k * s.alpha;
                        g = f32::from(s.color[1]) * k * s.alpha;
                        a = f32::from(s.color[3]) * k * s.alpha;
                        color = [c(r), c(g), c(b), c(a)];
                    }
                }
                let y = if grav_flipped { screen_height - (s.position[1] - screen_position[1]) } else { s.position[1] - screen_position[1] };
                out.push(CombatDraw { font, text: s.text.clone(), position: [s.position[0] - screen_position[0] + dx + half[0], y + dy + half[1]], color, rotation: s.rotation, origin: half, scale: s.scale });
            }
        }
        out
    }
}

impl CombatText {
    /// `CombatText.Update` (CombatText.cs 134-208).
    fn update(&mut self) {
        let target = TARGET_SCALE;
        self.alpha += self.alpha_dir as f32 * 0.05;
        if f64::from(self.alpha) <= 0.6 {
            self.alpha_dir = 1;
        }
        if self.alpha >= 1.0 {
            self.alpha = 1.0;
            self.alpha_dir = -1;
        }
        if self.dot {
            self.velocity[1] += 0.15;
        } else {
            self.velocity[1] *= 0.92;
            if self.crit {
                self.velocity[1] *= 0.92;
            }
        }
        self.velocity[0] *= 0.93;
        self.position[0] += self.velocity[0];
        self.position[1] += self.velocity[1];
        self.life_time -= 1;
        if self.life_time <= 0 {
            self.scale -= 0.1 * target;
            if f64::from(self.scale) < 0.1 {
                self.active = false;
            }
            self.life_time = 0;
            if self.crit {
                self.alpha_dir = -1;
                self.scale += 0.07 * target;
            }
            return;
        }
        if self.crit {
            if self.velocity[0] < 0.0 {
                self.rotation += 0.001;
            } else {
                self.rotation -= 0.001;
            }
        }
        if self.dot {
            self.scale += 0.5 * target;
            if f64::from(self.scale) > 0.8 * f64::from(target) {
                self.scale = 0.8 * target;
            }
            return;
        }
        if self.scale < target {
            self.scale += 0.1 * target;
        }
        if self.scale > target {
            self.scale = target;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure(s: &str, _crit: bool) -> [f32; 2] {
        [s.len() as f32 * 10.0, 20.0]
    }

    fn payload(nd: u16, ng: u16, nt: u16, body: &[u8]) -> Vec<u8> {
        let mut v = vec![HIT_KIND, 0];
        for n in [nd, ng, nt] {
            v.extend_from_slice(&n.to_le_bytes());
        }
        v.extend_from_slice(body);
        v
    }

    fn dust_bytes() -> Vec<u8> {
        let mut b = Vec::new();
        for f in [10.0f32, 20.0, 1.5, -2.5, 0.0, 1.25, 0.5] {
            b.extend_from_slice(&f.to_le_bytes());
        }
        b.push(1 | 4 | 16);
        b.extend_from_slice(&4i32.to_le_bytes());
        b.extend_from_slice(&[0, 80, 255, 80]);
        b.extend_from_slice(&0i32.to_le_bytes());
        for v in [0i32, 10, 8, 8] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn a_feed_round_trips_dust_gore_and_text() {
        let mut body = dust_bytes();
        for f in [1.0f32, 2.0, 3.0, 4.0] {
            body.extend_from_slice(&f.to_le_bytes());
        }
        body.extend_from_slice(&517i32.to_le_bytes());
        body.extend_from_slice(&1.0f32.to_le_bytes());
        body.push(1 | 8 | 32);
        for f in [0.5f32, -0.25, 9.0, 9.0] {
            body.extend_from_slice(&f.to_le_bytes());
        }
        for v in [7i32, 60] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend_from_slice(&3.0f32.to_le_bytes());
        for v in [100i32, 200, 20, 30] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend_from_slice(&[255, 160, 80, 255, 1, 0]);
        body.extend_from_slice(&2u16.to_le_bytes());
        for c in "12".encode_utf16() {
            body.extend_from_slice(&c.to_le_bytes());
        }
        let f = decode_hit_feed(&payload(1, 1, 1, &body)).unwrap();
        assert_eq!(f.dust[0].kind, 4);
        assert!(f.dust[0].no_gravity && !f.dust[0].no_light && f.dust[0].no_light_emittance && f.dust[0].first_frame);
        assert_eq!(f.dust[0].color, [0, 80, 255, 80]);
        assert_eq!(f.dust[0].frame, [0, 10, 8, 8]);
        assert_eq!(f.gore[0], HitGore { position: [1.0, 2.0], velocity: [3.0, 4.0], kind: 517, scale: 1.0, edits: GoreEdits { velocity: Some([0.5, -0.25]), time_left: Some(60), sticky: Some(false), ..GoreEdits::default() } });
        let mut g = trs_present::gore::Gore { alpha: 5, sticky: true, ..Default::default() };
        f.gore[0].edits.apply(&mut g);
        assert_eq!((g.velocity.x, g.velocity.y, g.alpha, g.time_left, g.sticky), (0.5, -0.25, 5, 60, false));
        assert_eq!(f.text[0], HitText { rect: [100, 200, 20, 30], color: [255, 160, 80, 255], dramatic: true, dot: false, text: "12".into() });
    }

    #[test]
    fn a_bad_feed_is_refused() {
        assert!(decode_hit_feed(&[0x86, 0, 0, 0, 0, 0, 0, 0]).unwrap_err().contains("kind"));
        assert!(decode_hit_feed(&payload(1025, 0, 0, &[])).unwrap_err().contains("above"));
        assert!(decode_hit_feed(&payload(1, 0, 0, &[1, 2])).unwrap_err().contains("cut short"));
        assert!(decode_hit_feed(&payload(0, 0, 0, &[9])).unwrap_err().contains("trailing"));
        assert!(decode_hit_feed(&payload(0, 0, 0, &[])).unwrap().dust.is_empty());
    }

    #[test]
    fn host_dust_lands_in_the_first_free_slot_with_its_fields() {
        let mut pool = DustPool::new(8);
        pool.dust[0].active = true;
        let f = decode_hit_feed(&payload(1, 0, 0, &dust_bytes())).unwrap();
        assert!(insert_dust(&mut pool, &f.dust[0]));
        let d = &pool.dust[1];
        assert!(d.active);
        assert_eq!((d.dust_index, d.kind, d.alpha), (1, 4, 0));
        assert_eq!((d.position.x, d.velocity.y, d.scale, d.rotation), (10.0, -2.5, 1.25, 0.5));
        assert_eq!((d.color.g, d.frame.y), (80, 10));
        let mut full = DustPool::new(1);
        full.dust[0].active = true;
        assert!(!insert_dust(&mut full, &f.dust[0]));
    }

    #[test]
    fn a_new_text_is_placed_over_the_rectangle_and_moves_up() {
        let mut pool = CombatTextPool::default();
        let mut rng = UnifiedRandom::new(5);
        let i = pool.new_text([100, 200, 20, 40], [255, 160, 80, 255], "12", false, false, &measure, false, &mut rng);
        assert_eq!(i, 0);
        let s = &pool.slots[0];
        assert!(s.active && s.alpha == 1.0 && s.alpha_dir == -1 && s.life_time == 60 && s.velocity[1] == -7.0 && s.scale == 0.0);
        // x: 100 + 10 - 10 (half the text) plus a draw of -10..=10; y: 200 + 10 - 10 plus a draw of -20..=20.
        assert!((100.0..=120.0).contains(&s.position[0]) || (90.0..=110.0).contains(&s.position[0]));
        assert!((180.0..=220.0).contains(&s.position[1]));
        let y0 = s.position[1];
        pool.update();
        let s = &pool.slots[0];
        assert!((s.position[1] - (y0 - 7.0 * 0.92)).abs() < 1e-4, "velocity.Y x 0.92 then added");
        assert!((s.scale - 0.1).abs() < 1e-6 && (s.alpha - 0.95).abs() < 1e-6);
    }

    #[test]
    fn a_crit_text_lives_twice_as_long_and_is_turned() {
        let mut pool = CombatTextPool::default();
        let mut rng = UnifiedRandom::new(9);
        pool.new_text([0, 0, 10, 10], [255, 100, 30, 255], "30", true, false, &measure, false, &mut rng);
        let s = &pool.slots[0];
        assert_eq!((s.life_time, s.velocity[1]), (120, -14.0));
        assert!(s.rotation.abs() == 60.0 * 0.002);
    }

    #[test]
    fn a_text_fades_out_after_its_life_time() {
        let mut pool = CombatTextPool::default();
        let mut rng = UnifiedRandom::new(1);
        pool.new_text([0, 0, 10, 10], [255, 160, 80, 255], "5", false, false, &measure, false, &mut rng);
        for _ in 0..200 {
            pool.update();
        }
        assert!(!pool.slots[0].active);
    }

    #[test]
    fn the_draw_is_four_dim_outlines_then_the_colour() {
        let mut pool = CombatTextPool::default();
        let mut rng = UnifiedRandom::new(3);
        pool.new_text([0, 0, 10, 10], [200, 100, 50, 255], "7", false, false, &measure, false, &mut rng);
        for _ in 0..12 {
            pool.update();
        }
        let d = pool.draws([0.0, 0.0], 1000.0, false, &measure);
        assert_eq!(d.len(), 5);
        let s = &pool.slots[0];
        assert_eq!(s.scale, 1.0);
        let a = s.alpha;
        // Outlines: the colour times 0.3 (alpha at full), the last pass the colour itself.
        assert_eq!(d[0].color, [(200.0 * a * 0.3) as u8, (100.0 * a * 0.3) as u8, (50.0 * a * 0.3) as u8, (255.0 * a) as u8]);
        assert_eq!(d[4].color, [(200.0 * a) as u8, (100.0 * a) as u8, (50.0 * a) as u8, (255.0 * a) as u8]);
        assert_eq!(d[1].position[0] - d[0].position[0], 2.0);
        assert_eq!(d[3].position[1] - d[2].position[1], 2.0);
        assert_eq!(d[4].position[0], d[0].position[0] + 1.0);
    }
}
