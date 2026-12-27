//! The scenes between the names of the title's credits (`CreditsRollSky.Draw` and `Animations/Segments.cs`): the townspeople, the player, the
//! drawings and the emotes. What happens when: `trs_game/src/credits_scenes.rs`; how the living move: `trs_game/src/credits.rs`, which plays
//! them on a thread of its own when the page opens. This draws the tick the roll is at.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use terraria_rs::sim::snapshot::{EntitySnap, PlayerSnap, WorldSnap};
use trs_game::credits::{sprite_at, Act, Actor, Cast, Flight, PlayerPose, Pose, Scene, Segment, What, SCENES};
use trs_present::npc_draw::{generic_draw, item_draw_frame, npc_add_height, sprite, type_offsets, NpcDraw, OffsetInput};
use trs_present::town_extras;
use trs_render::{MiscImageId, Renderer, Sprite, TextureId};
use trs_ui::credits_roll::CreditsRoll;
use trs_world::rng::UnifiedRandom;

use crate::content::Content;
use crate::players::{HairWorld, PlayerLayer};
use crate::projectiles::{masked_quad, MiscOwned};

/// The mask that takes the edges of the drawings away.
const MASK: &str = "Images/Extra_216";
const EMOTES: &str = "Images/Extra_48";

type Size<'a> = &'a dyn Fn(TextureId) -> Option<(u32, u32)>;

/// What the title's sky says to `NPC.GetPartyHatColor`, and the picture.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub size: [f32; 2],
    pub day_time: bool,
    pub moon_phase: i32,
    /// `Main.timeForVisualEffects`, in ticks.
    pub ticks: u64,
}

pub struct Stage {
    save_folder: PathBuf,
    /// Plays for the character of this file (`None`: nobody was chosen yet).
    of: Option<Option<String>>,
    rehearsal: Option<JoinHandle<Cast>>,
    cast: Cast,
    /// The pictures that go through a pass; one is loaded per frame.
    masked: BTreeMap<&'static str, (MiscImageId, (i32, i32))>,
    player: Option<PlayerLayer>,
    flights: BTreeMap<i32, Flight>,
    rng: UnifiedRandom,
}

/// The rows are the snapshot's packed ones, written by `host_write`; numbers only, of which every pattern of bits is one.
pub(crate) fn row<T: Copy>(bytes: &[u8]) -> Option<T> {
    (bytes.len() == std::mem::size_of::<T>()).then(|| unsafe { std::ptr::read_unaligned(bytes.as_ptr().cast()) })
}

fn segments() -> impl Iterator<Item = &'static Segment> {
    SCENES.iter().flat_map(|s| s.segments)
}

fn sheet_of(a: &Actor) -> String {
    town_extras::town_sheet(a.npc, a.alt_texture, a.variant).unwrap_or_else(|| format!("Images/NPC_{}", a.npc))
}

impl Stage {
    pub fn new(save_folder: &Path, seed: i32) -> Self {
        Stage {
            save_folder: save_folder.into(),
            of: None,
            rehearsal: None,
            cast: Cast::default(),
            masked: BTreeMap::new(),
            player: None,
            flights: BTreeMap::new(),
            rng: UnifiedRandom::new(seed),
        }
    }

    /// One frame of the roll, before it is drawn: the first of a roll has the parts played, the next ones load the pictures. `chosen`: the file of
    /// the character that was last played (`Main.LocalPlayer`). `wait`: for a test, do not go on without the cast.
    pub fn prepare(&mut self, roll: &CreditsRoll, chosen: Option<&str>, wait: bool, content: &mut Content, renderer: &mut dyn Renderer) {
        if !roll.is_seen() {
            return;
        }
        if self.of.as_ref().is_none_or(|o| o.as_deref() != chosen) {
            self.of = Some(chosen.map(str::to_string));
            let (folder, file) = (self.save_folder.to_string_lossy().into_owned(), chosen.map(PathBuf::from));
            // The game's start needs more stack than a thread has.
            self.rehearsal = std::thread::Builder::new().name("credits".into()).stack_size(1 << 28).spawn(move || trs_game::credits::cast(&folder, file.as_deref())).ok();
            for k in segments().flat_map(|s| s.acts).filter_map(|a| if let Act::Toss(k) = a.2 { Some(k) } else { None }) {
                let flight = self.toss(k);
                self.flights.insert(k, flight);
            }
        }
        if self.rehearsal.as_ref().is_some_and(|t| wait || t.is_finished()) {
            match self.rehearsal.take().map(JoinHandle::join) {
                Some(Ok(c)) => self.cast = c,
                _ => eprintln!("[credits] the scenes could not be played"),
            }
        }
        let next = std::iter::once(MASK).chain(segments().filter_map(|s| match s.what {
            What::Sprite { sheet, masked: true, .. } => Some(sheet),
            _ => None,
        }));
        for sheet in next {
            if !self.masked.contains_key(sheet) {
                if let Some(i) = content.misc_image(sheet, renderer) {
                    self.masked.insert(sheet, i);
                    break;
                }
            }
        }
        for sheet in self.cast.actors.iter().map(sheet_of) {
            content.texture(&sheet, renderer);
        }
        for sheet in [town_extras::HATS, EMOTES, "Images/Projectile_582", "Images/Glow_166", "Images/Glow_167"] {
            content.texture(sheet, renderer);
        }
        for s in segments() {
            if let What::Sprite { sheet, masked: false, .. } = s.what {
                content.texture(sheet, renderer);
            }
            for (_, _, act) in s.acts {
                if let Act::ShowItem(item) = act {
                    content.texture(&format!("Images/Item_{item}"), renderer);
                }
            }
        }
        if !self.cast.player.is_empty() {
            let pl = self.player.get_or_insert_with(PlayerLayer::for_stage);
            pl.prepare_dyes(content, renderer);
            pl.prepare_misc(content, renderer);
        }
    }

    /// `PlaySegment_..._SkeletonMerchant`: where the k-th bone is thrown.
    fn toss(&mut self, k: i32) -> Flight {
        let r = &mut self.rng;
        let high = 0.3 + r.next_float() * 0.2;
        let angle = std::f32::consts::TAU * r.next_float();
        let far = r.next_float();
        let v = [angle.cos() * 2.5 * far, angle.sin() * high * far];
        let turn = f64::from(k as f32 * std::f32::consts::TAU * 0.1);
        let (sin, cos) = (turn.sin() as f32, turn.cos() as f32);
        ([v[0] * cos - v[1] * sin, -5.0 + v[0] * sin + v[1] * cos], r.next_float_direction() * 0.2)
    }

    /// The names that are drawn before what is on stage now: the blocks up to and with the one the scene follows.
    pub fn names_behind(&self, roll: &CreditsRoll) -> usize {
        SCENES.iter().filter(|s| playing(s, roll).is_some()).filter_map(|s| roll.block(s.after)).map(|k| k + 1).max().unwrap_or(0)
    }

    /// The stage at the roll's tick, in vanilla's order; the quads of the returned draws count from the start of `out`.
    pub fn draw(&mut self, roll: &CreditsRoll, v: &View, name_of: &dyn Fn(i32) -> String, content: &mut Content, renderer: &dyn Renderer, size_of: Size, out: &mut Vec<Sprite>) -> Vec<MiscOwned> {
        if let Some(pl) = &mut self.player {
            pl.prepare_body(content, renderer, size_of);
        }
        let mut passed = Vec::new();
        let anchor = [(v.size[0] as i32) as f32 / 2.0, 300.0];
        let shown = roll.opacity();
        let mut texture = |name: &str| content.texture(name, renderer).and_then(|id| size_of(id).map(|s| (id, (s.0 as i32, s.1 as i32))));
        let mut nth = 0;
        for scene in SCENES {
            let time = playing(scene, roll);
            for s in scene.segments {
                let npc = matches!(s.what, What::Npc(_)).then(|| {
                    nth += 1;
                    nth - 1
                });
                let Some(t) = time.map(|t| t - s.at).filter(|t| (0..=s.lasts).contains(t)) else { continue };
                let at = [anchor[0] + s.offset[0], anchor[1] + s.offset[1]];
                match s.what {
                    What::Npc(_) => {
                        let Some(a) = npc.and_then(|k: usize| self.cast.actors.get(k)) else { continue };
                        let Some(p) = a.poses.get(t as usize) else { continue };
                        draw_npc(a, p, anchor, shown, v, name_of, &mut texture, out);
                    }
                    What::Player => {
                        if let (Some(pl), Some(p)) = (&mut self.player, self.cast.player.get(t as usize)) {
                            draw_player(pl, p, anchor, shown, v.size, out);
                        }
                    }
                    What::Emote { id, flip, velocity } if t < s.lasts => {
                        let Some(sheet) = texture(EMOTES) else { continue };
                        emote(id, flip, [0, 1].map(|k| at[k] + velocity[k] * t as f32), t, s.lasts, shown, sheet, out);
                    }
                    What::Emote { .. } => {}
                    What::Sprite { sheet, src, origin, flip, masked } => {
                        let flight = s.acts.iter().find_map(|a| if let Act::Toss(k) = a.2 { self.flights.get(&k) } else { None }).copied().unwrap_or_default();
                        let l = sprite_at(s, src, t, flight);
                        let c = [(255.0 * l.opacity * shown) as u8; 4];
                        let draw = |id| sprite(id, l.src.map(|v| v as f32), [at[0] + l.position[0], at[1] + l.position[1]], c, l.rotation, origin, 1.0, flip);
                        if c[3] == 0 {
                            continue;
                        }
                        if !masked {
                            out.extend(texture(sheet).map(|t| draw(t.0)));
                        } else if let (Some(&i), Some(&m)) = (self.masked.get(sheet), self.masked.get(MASK)) {
                            passed.extend(masked_quad(&draw(TextureId(0)), [i, m], [1.0, v.size[0], v.size[1]], out.len()));
                        }
                    }
                }
            }
        }
        passed
    }
}

/// The tick of a scene on its own clock, while anybody of it is on stage.
fn playing(s: &Scene, roll: &CreditsRoll) -> Option<i32> {
    let t = roll.time_after(s.after)?;
    s.segments.iter().any(|g| (0..=g.lasts).contains(&(t - g.at))).then_some(t)
}

/// `NPCSegment.Draw`: `DrawNPCDirect` in full light, and what comes with it.
#[allow(clippy::too_many_arguments)]
fn draw_npc(a: &Actor, p: &Pose, anchor: [f32; 2], shown: f32, v: &View, name_of: &dyn Fn(i32) -> String, texture: &mut dyn FnMut(&str) -> Option<(TextureId, (i32, i32))>, out: &mut Vec<Sprite>) {
    if p.alpha >= 255 {
        return;
    }
    let Some((tex, (tw, th))) = texture(&sheet_of(a)) else { return };
    // `Opacity *= DisplayOpacity`.
    let alpha = ((1.0 - (1.0 - p.alpha as f32 / 255.0) * shown) * 255.0).clamp(0.0, 255.0) as i32;
    let high = th / trs_present::npc_frame_count::frame_count(a.npc).max(1);
    let offsets = type_offsets(
        &OffsetInput { npc_type: a.npc, ai2: p.ai[2], ai3: p.ai[3], local_ai0: 0.0, frame_y: p.frame * high, direction: p.direction, wet: false },
        npc_add_height(a.npc, a.scale, false, false),
        a.scale,
    );
    let n = NpcDraw {
        dummy: false,
        npc_type: a.npc,
        position: [anchor[0] + p.position[0], anchor[1] + p.position[1]],
        width: a.size[0],
        height: a.size[1],
        scale: a.scale,
        rotation: p.rotation,
        sprite_direction: p.sprite_direction,
        gfx_offset_y: 0.0,
        alpha,
        color: a.color,
        frame: [0, p.frame * high, tw, high],
        light: [255; 4],
        shimmer: 0.0,
        num45: offsets[0],
        num46: offsets[1],
        num47: offsets[2],
        screen: [0.0; 2],
        ai0: p.ai[0],
        ai1: p.ai[1],
        ai3: p.ai[3],
        visual_time: v.ticks as f64,
        wet: false,
        ai2: p.ai[2],
        local_ai: [0.0; 4],
        velocity: p.velocity,
        global_time: (v.ticks % 216_000) as f32 / 60.0,
    };
    let item = p.ai[2] as i32;
    let mut asked = BTreeMap::new();
    let glow = match a.npc {
        124 => Some("Images/Projectile_582"),
        160 => Some("Images/Glow_166"),
        209 => Some("Images/Glow_167"),
        _ => None,
    };
    if let Some(name) = glow {
        asked.insert(name, texture(name));
    }
    let named = |name: &str| asked.get(name).copied().flatten();
    trs_present::npc_draw_boss::mechanic_wrench_draw(&n, a.variant, &named, out);
    generic_draw(&n, tex, (tw, th), out);
    trs_present::npc_draw_boss::town_glow_draw(&n, (tw, th), a.variant, a.alt_texture, &named, out);
    if let Some(hats) = texture(town_extras::HATS).filter(|_| a.party_hat) {
        let color = town_extras::party_hat_color(&name_of(a.npc), 0, v.moon_phase, v.day_time);
        town_extras::party_hat(&n, color, false, hats, out);
    }
    if p.ai[0] == 23.0 {
        if let Some(sheet) = texture(&format!("Images/Item_{item}")) {
            town_extras::shown_item(&n, p.frame_counter, sheet, item_draw_frame(item, sheet.1, v.ticks), out);
        }
    }
}

/// `PlayerSegment.Draw`.
fn draw_player(pl: &mut PlayerLayer, p: &PlayerPose, anchor: [f32; 2], shown: f32, view: [f32; 2], out: &mut Vec<Sprite>) {
    let seen = p.opacity * shown;
    let (Some(mut e), Some(mut s)) = (row::<EntitySnap>(&p.entity), row::<PlayerSnap>(&p.side)) else { return };
    if seen <= 0.0 {
        return;
    }
    (e.x, e.y) = (e.x + anchor[0], e.y + anchor[1]);
    (e.prev_x, e.prev_y) = (e.x, e.y);
    let at = s.position;
    s.position = [at[0] + anchor[0], at[1] + anchor[1]];
    pl.draw_on_stage(&WorldSnap::default(), (e, s), seen, p.beard, view, &HairWorld { world_surface: 0.0, rock_layer: 0.0, max_tiles_y: 0, disco: [0; 3] }, out);
}

/// `EmoteSegment.Draw`.
#[allow(clippy::too_many_arguments)]
fn emote(id: i32, flip: bool, at: [f32; 2], t: i32, lasts: i32, shown: f32, sheet: (TextureId, (i32, i32)), out: &mut Vec<Sprite>) {
    let (w, h) = (sheet.1 .0 / 8, sheet.1 .1 / 39);
    let at = at.map(|v| (v as i32) as f32);
    let blinks = t < 6 || t >= lasts - 6;
    let cell = |x: i32, y: i32| [(w * x) as f32, (h * y) as f32, w as f32, h as f32];
    let origin = [(w / 2) as f32, h as f32];
    out.push(sprite(sheet.0, cell(i32::from(!blinks), 0), at, [(255.0 * shown) as u8; 4], 0.0, origin, 1.0, flip));
    if blinks {
        return;
    }
    let turned = flip && matches!(id, 87 | 89);
    let src = cell(id % 4 * 2 + i32::from(t % 20 >= 10), id / 4 + 1);
    out.push(sprite(sheet.0, src, [at[0] + if turned { 4.0 } else { 0.0 }, at[1]], [255; 4], 0.0, origin, 1.0, flip && !turned));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roll() -> CreditsRoll {
        let mut r = CreditsRoll::default();
        r.start(&|name| vec![name.into(); 3]);
        r
    }

    #[test]
    fn every_scene_follows_a_block_of_names_and_ends_before_the_roll() {
        let mut r = roll();
        assert!(SCENES.iter().all(|s| roll().block(s.after).is_some()));
        let mut seen = [false; 15];
        for _ in 0..25_000 {
            r.tick(true);
            for (k, s) in SCENES.iter().enumerate() {
                seen[k] |= r.is_seen() && playing(s, &r).is_some();
            }
        }
        assert!(!r.is_seen());
        assert_eq!(seen, [true; 15]);
    }

    #[test]
    fn an_emote_opens_and_closes_with_an_empty_bubble() {
        let draw = |t| {
            let mut out = Vec::new();
            emote(87, true, [10.7, 20.2], t, 60, 1.0, (TextureId(1), (272, 1092)), &mut out);
            out
        };
        assert_eq!((draw(5).len(), draw(6).len(), draw(53).len(), draw(54).len()), (1, 2, 2, 1));
        let s = draw(16);
        assert_eq!((s[0].src, s[0].dst[0], s[0].flip_x), ([34.0, 0.0, 34.0, 28.0], 10.0, true));
        assert_eq!((s[1].src, s[1].dst[0], s[1].flip_x), ([238.0, 616.0, 34.0, 28.0], 14.0, false));
    }

    #[test]
    fn the_rows_of_the_cast_are_the_snapshots_own() {
        assert!(row::<PlayerSnap>(&[0; 3]).is_none());
        assert!(row::<EntitySnap>(&vec![0; std::mem::size_of::<EntitySnap>()]).is_some());
    }
}
