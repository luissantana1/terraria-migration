//! The particles of `ParticleOrchestrator` in the client (plan 80, V-6): what the game's message says began, what the client's own draws
//! begin, their step in every tick and their pictures. The effects themselves are `trs_present::particles`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use terraria_rs::sim::snapshot::{EntitySnap, PlayerSnap, SNAP_PLAYER, SNAP_PROJECTILE};
use trs_present::dust::{Color, DustEnv, DustPool, DustWorld, Vec2};
use trs_present::gore::{GoreEnv, GorePool};
use trs_present::item_world::ItemDraw;
use trs_present::player_buffs;
use trs_present::particles::{Cx, Drawn, Look, Particles, Proj, Settings, Who};
use trs_render::{MiscImageId, Renderer, Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

use crate::content::Content;
use crate::looks::Looks;
use crate::native_world::NativeWorld;
use crate::projectiles::MiscOwned;
use crate::sound_effects::FxSound;

/// The picture of the lightning's shader (`GameShaders.Misc["StormLightning"]`).
const LIGHTNING: &str = "Images/Extra_288";
/// The red lightning's colour (`Projectile.GetLightningColor(1122)`), packed.
const RED: i32 = i32::from_le_bytes([255, 60, 60, 255]);
/// `Main.OffsetsPlayerOnhand`, by the body's frame.
const ON_HAND: [[f32; 2]; 20] = [
    [6.0, 19.0], [5.0, 10.0], [12.0, 10.0], [13.0, 17.0], [12.0, 19.0], [5.0, 10.0], [7.0, 17.0], [6.0, 16.0], [6.0, 16.0], [6.0, 16.0],
    [6.0, 17.0], [7.0, 17.0], [7.0, 17.0], [7.0, 17.0], [8.0, 17.0], [9.0, 16.0], [9.0, 12.0], [8.0, 17.0], [7.0, 17.0], [7.0, 17.0],
];

/// `StormLightningParticle.GetPlayerAnchorPos`: the hand of a player, whose body has the frame `frame`.
fn hand(middle: [f32; 2], frame: i32, direction: i32, gravity: f32) -> Vec2 {
    let [mut x, mut y] = ON_HAND[(frame.max(0) as usize).min(19)].map(|v| v * 2.0);
    if direction != 1 {
        x = 40.0 - x;
    }
    if gravity != 1.0 {
        y = 56.0 - y;
    }
    Vec2::new(middle[0] + x - 10.0 - 10.0, middle[1] + y - 7.0 - 21.0)
}

#[derive(Default)]
pub struct WorldParticles {
    all: Particles,
    /// What begins in the next tick.
    queue: Vec<(i32, Settings)>,
    who: Vec<Who>,
    projs: Vec<Proj>,
    sheets: BTreeMap<String, (TextureId, (i32, i32))>,
    wanted: RefCell<BTreeSet<String>>,
    lightning: Option<(MiscImageId, (i32, i32))>,
    pub sounds: Vec<FxSound>,
    /// Where a storm's lightning struck, which way it shakes and how hard.
    pub strikes: Vec<([f32; 2], [f32; 2], f32)>,
    /// `SceneState.outsideWeatherEffectIntensity`.
    pub outside: f32,
    pub water_style: i32,
    ticks: u64,
    /// `TRS_PARTICLES=first,ticks`: every so many ticks the next effect, above the first player (to look at them).
    show: Option<(i32, u64)>,
    /// The players' buffs that spark, by slot.
    sparks: Vec<(i32, u32)>,
}

impl WorldParticles {
    pub fn from_env() -> Self {
        let show = std::env::var("TRS_PARTICLES").ok().and_then(|v| {
            let (first, every) = v.split_once(',')?;
            Some((first.parse().ok()?, every.parse::<u64>().ok()?.max(1)))
        });
        Self { show, ..Self::default() }
    }

    pub fn add(&mut self, all: impl IntoIterator<Item = (i32, Settings)>) {
        self.queue.extend(all);
        self.queue.truncate(4000);
    }
    /// The chests' top left tiles items have begun to fly to, with the ticks they open for.
    pub fn meals(&mut self) -> Vec<((i32, i32), i32)> {
        self.all.meals.drain(..).map(|(to, time)| ((((to.x - 8.0) / 16.0).floor() as i32, ((to.y - 8.0) / 16.0).floor() as i32), time)).collect()
    }
    pub fn clear(&mut self) {
        self.all.clear();
        self.queue.clear();
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// The players and projectiles of the newest snapshot.
    pub fn set_entities(&mut self, entities: &[EntitySnap], players: &[PlayerSnap], looks: Option<&Looks>) {
        self.who = vec![Who::default(); 256];
        self.projs.clear();
        self.sparks = looks.map_or(Vec::new(), |l| l.players.iter().map(|(k, p)| (*k, p.buffs.on)).collect());
        for e in entities {
            let position = Vec2::new(e.x, e.y);
            match e.kind {
                SNAP_PLAYER => {
                    let (Some(slot), Some(p)) = (self.who.get_mut(e.index.max(0) as usize), players.iter().find(|p| p.index == e.index)) else { continue };
                    let copied = { p.copied };
                    *slot = Who {
                        position,
                        velocity: Vec2::new(e.velocity_x, e.velocity_y),
                        mounted_center: Vec2::new(p.mounted_center[0], p.mounted_center[1]),
                        hand: hand(p.mounted_center, e.frame / 56, i32::from(e.direction), p.grav_dir),
                        width: e.width,
                        height: e.height,
                        active: true,
                        c_head: copied[0],
                        c_flame_waker: copied[24],
                        c_mount: p.c_mount,
                        direction: i32::from(e.direction),
                        grav_dir: p.grav_dir,
                    };
                }
                SNAP_PROJECTILE => self.projs.push(Proj {
                    slot: e.index,
                    kind: e.type_,
                    key: looks.and_then(|l| l.projectiles.get(&{ e.index })).map_or(u32::MAX, |p| p.1),
                    center: Vec2::new(e.x + e.width as f32 / 2.0, e.y + e.height as f32 / 2.0),
                    top: Vec2::new(e.x + e.width as f32 / 2.0, e.y),
                    ai: [e.ai[0], e.ai[1]],
                }),
                _ => {}
            }
        }
    }

    /// A tick: what was asked for begins, and all of them move.
    pub fn tick(&mut self, dusts: &mut DustPool, gores: &mut GorePool, denv: &DustEnv, genv: &GoreEnv, nw: &mut NativeWorld, rng: &mut UnifiedRandom) {
        self.ticks += 1;
        let can_hit = |a: Vec2, b: Vec2| terraria_rs::npc::can_hit_points(a.x, a.y, 1, 1, b.x, b.y, 1, 1).unwrap_or(false);
        let mut queue = std::mem::take(&mut self.queue);
        if let (Some((next, every)), Some(p)) = (self.show, self.who.first().filter(|p| p.active)) {
            if self.ticks % every == 0 {
                let position = p.mounted_center + Vec2::new(0.0, -100.0);
                queue.push((next, Settings { position, movement: Vec2::new(4.0, -2.0), info: if next == 24 { 0x0100_0000 | 757 } else { 0 }, player: 0 }));
                eprintln!("[client] effect {next} at tick {}", self.ticks);
                self.show = Some(((next + 1) % 82, every));
            }
        }
        for (call, s) in queue.iter().filter(|q| q.0 >= 210) {
            // Whose bobber it is the message does not say: the one with this item on its hook.
            if let Some(p) = self.projs.iter().find(|p| p.ai[1] == s.info as f32 && p.ai[0] >= 0.0).or_else(|| self.projs.iter().find(|p| (360..=366).contains(&p.kind))) {
                self.all.fish(call - 209, *p, s.info, &can_hit, rng);
            }
        }
        // `Player.UpdateParticles`: who walks on the screen scares them.
        for p in self.who.iter().filter(|p| p.active && p.velocity != Vec2::ZERO) {
            let feet = Vec2::new(p.position.x + p.width as f32 / 2.0, p.position.y + p.height as f32);
            let at = feet - denv.screen_position;
            if (0.0..denv.screen_width as f32).contains(&at.x) && (0.0..denv.screen_height as f32).contains(&at.y) {
                self.all.repel(feet, (p.height / 2) as f32, nw, rng);
            }
        }
        // The lightning buffs' sparks (PlayerDrawSet.cs 1222-1240); the red ones have the colour of projectile 1122.
        for (slot, bits) in &self.sparks {
            for (bit, kind, info) in [(player_buffs::BLUE_LIGHTNING, 37, 0), (player_buffs::RED_LIGHTNING, 77, RED)] {
                let Some(p) = self.who.get(*slot as usize).filter(|p| p.active && bits & bit != 0) else { continue };
                if rng.next_max(10) == 0 {
                    let movement = trs_present::particles::circular(rng, 1.0, 1.0);
                    let x = p.position.x + rng.next_float() * p.width as f32;
                    queue.push((kind, Settings { position: Vec2::new(x, p.position.y + rng.next_float() * p.height as f32), movement, info, player: 0 }));
                }
            }
        }
        let mut cx = Cx {
            dusts,
            gores,
            denv,
            genv,
            w: nw,
            rng,
            who: &self.who,
            projs: &self.projs,
            water_style: self.water_style,
            flies: 0,
            behind: Vec::new(),
            over: Vec::new(),
            sounds: Vec::new(),
            outside: self.outside,
            strikes: Vec::new(),
        };
        for (kind, s) in queue.into_iter().filter(|q| q.0 < 210) {
            self.all.spawn(&mut cx, kind, s);
        }
        self.all.update(&mut cx);
        let sounds = cx.sounds.iter().map(|s| FxSound::Style { name: s.name, x: s.at.x as i32, y: s.at.y as i32, pitch_offset: s.pitch, volume_scale: s.volume });
        self.sounds.extend(sounds);
        self.strikes.extend(cx.strikes.iter().map(|(at, v, power)| ([at.x, at.y], [v.x, v.y], *power)));
    }

    /// Asks for the pictures the last draws missed.
    pub fn prepare(&mut self, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        let wanted = std::mem::take(&mut *self.wanted.borrow_mut());
        for name in wanted {
            if let Some((id, (w, h))) = content.texture(&name, renderer).and_then(|id| Some((id, size_of(id)?))) {
                self.sheets.insert(name, (id, (w as i32, h as i32)));
            }
        }
    }
    pub fn prepare_lightning(&mut self, content: &mut Content, renderer: &mut dyn Renderer) {
        if self.lightning.is_none() && !self.all.is_empty() {
            self.lightning = content.misc_image(LIGHTNING, renderer);
        }
    }

    /// `ParticleSystem_World_OverPlayers` or `_BehindPlayers`. `sprites` is how many sprites come before these; `dye` colours one with a dye.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, over: bool, nw: &NativeWorld, screen: Vec2, px: (u32, u32), zoom: f32, look: ItemDraw, time: f32, dye: &mut dyn FnMut(&mut Sprite, i32, i32), sprites: &mut Vec<Sprite>, strips: &mut Vec<MiscOwned>) {
        let sheet = |name: &str| {
            let found = self.sheets.get(name).copied();
            if found.is_none() && !name.is_empty() {
                self.wanted.borrow_mut().insert(name.to_string());
            }
            found
        };
        let light = |at: (i32, i32)| -> Color { DustWorld::light_color(nw, at.0, at.1) };
        let item = |t: i32| crate::item_defaults::defaults_for(t).map_or(ItemDraw { item_type: t, scale: 1.0, ..look }, |r| ItemDraw { item_type: t, scale: r.scale, alpha: r.alpha as i32, glow_mask: r.glow_mask as i32, ..look });
        let d = Look {
            screen,
            size: Vec2::new(px.0 as f32 / zoom, px.1 as f32 / zoom),
            sheet: &sheet,
            light: &light,
            item: &item,
            who: &self.who,
            seed: self.ticks / 5,
        };
        let mut out = Vec::new();
        self.all.draw(over, &d, &mut out);
        for one in out {
            match one {
                Drawn::Sprite(mut s, index, direction) => {
                    if index > 0 {
                        dye(&mut s, index, direction);
                    }
                    sprites.extend(crate::effects::zoomed(vec![s], zoom));
                }
                Drawn::Strip(s) => {
                    if let Some(image) = self.lightning {
                        strips.extend(MiscOwned::strip(&s.draw, time, &[Some(image), None, None], [zoom, px.0 as f32, px.1 as f32], sprites.len()));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every effect begins, moves and is drawn, over open air and over the ground, until all are gone.
    #[test]
    fn all_effects_run_their_course() {
        let mut world = trs_world::World::new(200, 200);
        for x in 0..200 {
            for y in 100..200 {
                let t = world.tile_mut(x, y);
                t.tile_type = 1;
                t.set_active(true);
            }
        }
        let light = trs_world::light::LightView::default();
        let (mut dusts, mut gores) = (DustPool::new(6000), GorePool::new(600));
        let (denv, genv) = (crate::effects::dust_env(Vec2::new(1000.0, 1000.0), 1280, 720), GoreEnv::default());
        let mut rng = UnifiedRandom::new(3);
        let mut p = WorldParticles { outside: 1.0, ..Default::default() };
        p.who = vec![Who { position: Vec2::new(1500.0, 1400.0), velocity: Vec2::new(1.0, 0.0), mounted_center: Vec2::new(1510.0, 1421.0), hand: Vec2::new(1515.0, 1420.0), width: 20, height: 42, active: true, direction: 1, grav_dir: 1.0, ..Who::default() }; 2];
        p.projs = vec![Proj { slot: 1, kind: 360, key: 0, center: Vec2::new(1600.0, 1500.0), top: Vec2::new(1600.0, 1490.0), ai: [0.0; 2] }];
        let (mut silent, mut drawn) = (Vec::new(), 0);
        for kind in (0..=81).chain(200..=204).chain(210..=212) {
            let mut seen = false;
            for (position, player) in [(Vec2::new(1500.0, 1300.0), 0), (Vec2::new(1500.0, 1590.0), 255)] {
                for info in [0, 1, 757] {
                    p.add([(kind, Settings { position, movement: Vec2::new(60.0, 1.0), info, player })]);
                    for _ in 0..12 {
                        let mut nw = NativeWorld::new(&world, light.clone());
                        p.tick(&mut dusts, &mut gores, &denv, &genv, &mut nw, &mut rng);
                        let (mut sprites, mut strips) = (Vec::new(), Vec::new());
                        for over in [false, true] {
                            p.draw(over, &nw, Vec2::new(1000.0, 1000.0), (1280, 720), 1.0, ItemDraw::default(), 0.0, &mut |_, _, _| {}, &mut sprites, &mut strips);
                        }
                        drawn += sprites.len();
                        seen |= !p.is_empty() || !p.sounds.is_empty() || dusts.dust.iter().any(|d| d.active) || gores.gore.iter().any(|g| g.active);
                    }
                    p.sounds.clear();
                    dusts = DustPool::new(6000);
                    gores = GorePool::new(600);
                }
            }
            if !seen {
                silent.push(kind);
            }
            p.all.clear();
        }
        // The game plays 46 and tells 41 by its tiles; 63 has a player's number as its place; 210 to 212 are calls.
        assert_eq!(silent, [41, 46, 63, 210, 211, 212]);
        assert_eq!(drawn, 0, "no picture is there without content");
        let wanted = p.wanted.borrow();
        assert!(wanted.len() > 20, "{wanted:?}");
        assert!(wanted.iter().all(|n| n.starts_with("Images/")));
    }

    #[test]
    fn the_hand_is_mirrored_with_the_player() {
        // Frame 0: (6, 19) twice, in a frame of 40 x 56 that lies 10 and 7 beside and above the box of 20 x 42.
        assert_eq!(hand([100.0, 100.0], 0, 1, 1.0), Vec2::new(92.0, 110.0));
        assert_eq!(hand([100.0, 100.0], 0, -1, 1.0), Vec2::new(108.0, 110.0));
        assert_eq!(hand([100.0, 100.0], 0, 1, -1.0), Vec2::new(92.0, 90.0));
    }
}
