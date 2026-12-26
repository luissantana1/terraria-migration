//! The map's heads on the native client (plan 72, 10a.9 leftovers round 4, item 2): the player heads of `MapHeadRenderer` and the
//! outlined town and boss heads of `OutlinedTextureRenderer`, drawn into CPU render targets (`trs_render::target`) and handed to
//! the renderer as textures.
//!
//! Vanilla (pristine `Graphics/Renderers/MapHeadRenderer.cs` 39-53, `GameContent/PlayerHeadDrawRenderTargetContent.cs`,
//! `AnOutlinedDrawRenderTargetContent.cs`, `OutlinedDrawRenderTargetContent.cs`):
//! - a player's head is an 84 by 84 target (`width`, `height` of `AnOutlinedDrawRenderTargetContent`). `DrawTheContent` runs
//!   `PlayerDrawHeadSet.BoringSetup(player, ..., width / 2, height / 2, 1, 1)` and the head layers 00-08 (here
//!   `trs_present::player_body_feed::head_quads`), then `DrawPlayer_RenderAllLayers`, which draws each quad after
//!   `SetShaderForData` (the armour and hair dyes, run on the CPU through the dye programs of `trs_present::dye_draw`) into the
//!   helper target; the final target is the helper drawn with the black and border outline rings (`trs_render::target::outline`);
//! - `MapHeadRenderer.DrawPlayerHead` draws that target at the head's position, origin at its centre, with `Color.White` (the
//!   map's `draw_head`);
//! - a town or boss head is `OutlinedDrawRenderTargetContent`: a target the texture's size plus 8, the texture drawn at (4, 4), the
//!   border `Color.White` (the field's default), the same outline.
//!
//! The target is re-drawn when its inputs change (vanilla re-requests it every frame it is drawn, one frame behind: the first draw
//! of a head shows nothing, as `IsReady` is false until the target is prepared). The border colour is the caller's
//! (`Main.GetPlayerHeadBordersColor`).
//!
//! Stand-ins: the hair colour is `GetHairColor(false)` (a wired legacy hair dye's colour, else the raw hair colour of the snapshot);
//! `HeightMapOffset` is 0 (not in the snapshot); the CPU rasterisation differs from the GPU's only on the
//! quads' border pixels for fractional positions (`trs_render::target`).

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use terraria_rs::sim::snapshot::{self, EntitySnap, PlayerSnap, Snapshot, UiSection, WorldSnap};
use terraria_rs::unified_random::UnifiedRandom;
use trs_assets::{AssetRoot, Texture};
use trs_present::dye_draw::{dye_pass, program, ImageTex};
use trs_present::player_body::BodyEnv;
use trs_present::player_body_feed::head_quads;
use trs_present::player_dye::{block_for, dye_of, image_of, Dye, QuadInputs};
use trs_present::player_quad::{DrawData, FLIP_H, FLIP_V};
use trs_present::shader_ref::Tex2D;
use trs_render::target::{outline, CpuTexture, RenderTarget, TargetDraw, TargetShader, TexelIn};
use trs_render::{Renderer, TextureId};
use trs_ui::draw::Tex;
use trs_ui::map_icons::{MapHeadTex, MapHeads, PlayerIcon};

use crate::players::{hair_dye_colour, HairWorld};

/// `AnOutlinedDrawRenderTargetContent.width` and `height`.
pub const HEAD_TARGET: u32 = 84;

/// The extra size of an outlined texture's target (`OutlinedDrawRenderTargetContent.SetTexture`: width + 8, height + 8).
pub const OUTLINE_MARGIN: u32 = 8;

/// `Color.White`, the border of a town or boss head (`_borderColor`'s default).
pub const WHITE: [u8; 4] = [255; 4];

/// `Main.teamColor` (Main.cs 6802-6807).
pub const TEAM_COLOURS: [[u8; 4]; 6] =
    [[255, 255, 255, 255], [218, 59, 59, 255], [59, 218, 85, 255], [59, 149, 218, 255], [242, 221, 100, 255], [224, 100, 242, 255]];

/// Loads a content key to a CPU texture (`None` when it does not exist).
pub type Loader = Box<dyn Fn(&str) -> Option<CpuTexture>>;

/// The CPU copies of the sheets the head draws read, loaded on first use and kept (a sheet that does not load stays `None`).
pub struct HeadSheets {
    load: Loader,
    cache: RefCell<HashMap<String, Option<Arc<CpuTexture>>>>,
}

impl HeadSheets {
    pub fn new(load: Loader) -> Self {
        Self { load, cache: RefCell::new(HashMap::new()) }
    }

    /// Sheets read from the content root (`Images/Player_Hair_1`...), with no root nothing loads.
    pub fn from_root(root: Option<Arc<AssetRoot>>) -> Self {
        Self::new(Box::new(move |key| {
            let root = root.as_ref()?;
            let file = root.read(key).ok()?;
            let t = Texture::from_xnb(&file).ok()?;
            Some(CpuTexture::new(t.width, t.height, t.rgba))
        }))
    }

    pub fn get(&self, key: &str) -> Option<Arc<CpuTexture>> {
        if let Some(t) = self.cache.borrow().get(key) {
            return t.clone();
        }
        let t = (self.load)(key).map(Arc::new);
        self.cache.borrow_mut().insert(key.to_string(), t.clone());
        t
    }
}

/// A texture the renderer holds for a head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Placed {
    id: TextureId,
    size: [u32; 2],
}

impl Placed {
    fn tex(self) -> Tex {
        Tex { id: self.id, size: self.size }
    }
}

struct PlayerHead {
    /// What the target was drawn from (the quads, what their dyes read, and the border): a change draws it again.
    sig: u64,
    placed: Option<Placed>,
}

/// `MapHeadRenderer` and `OutlinedTextureRenderer` for the map: asks come in through [`MapHeads`] while the map draws, the targets
/// are made by [`MapHeadRenderer::prepare`] before the next draw.
pub struct MapHeadRenderer {
    sheets: HeadSheets,
    rng: UnifiedRandom,
    players: HashMap<usize, PlayerHead>,
    towns: HashMap<i32, Option<Placed>>,
    bosses: HashMap<i32, Option<Placed>>,
    want_players: RefCell<Vec<(usize, [u8; 4])>>,
    /// `Player.beard` by player.
    pub beards: HashMap<i32, i32>,
    want_towns: RefCell<BTreeSet<i32>>,
    want_bosses: RefCell<BTreeSet<i32>>,
    /// The UI set's texture of each target's renderer texture (plan 72, 10a.11 follow-up 0: the layers' sprites carry the UI set's ids,
    /// which `UiBridge::remap` maps to the renderer; a head must be registered there like the map pieces, or the draw is dropped).
    ui_tex: HashMap<TextureId, Tex>,
    /// Unit tests use the renderer's ids as they are (no UI set).
    identity: bool,
    /// Targets drawn and uploaded so far (the tests and the report read it).
    pub drawn: u64,
}

impl Default for MapHeadRenderer {
    fn default() -> Self {
        Self::new(HeadSheets::from_root(None))
    }
}

impl MapHeadRenderer {
    pub fn new(sheets: HeadSheets) -> Self {
        Self {
            sheets,
            rng: UnifiedRandom::new(20261219),
            players: HashMap::new(),
            towns: HashMap::new(),
            bosses: HashMap::new(),
            want_players: RefCell::new(Vec::new()),
            beards: HashMap::new(),
            want_towns: RefCell::new(BTreeSet::new()),
            want_bosses: RefCell::new(BTreeSet::new()),
            ui_tex: HashMap::new(),
            identity: cfg!(test),
            drawn: 0,
        }
    }

    /// Reads the sheets from this content root from now on (the sheets loaded so far are dropped).
    pub fn attach(&mut self, root: Option<Arc<AssetRoot>>) {
        self.sheets = HeadSheets::from_root(root);
        self.players.clear();
        self.towns.clear();
        self.bosses.clear();
        // (the renderer keeps the old textures; their UI registrations stay valid)
    }

    /// Every target the renderer holds that the UI set does not know yet: `(name, size, renderer texture)` for
    /// `UiBridge::register_external`. A target updated in place keeps its texture, so each is listed once.
    pub fn unregistered(&self) -> Vec<(String, [u32; 2], TextureId)> {
        let mut out = Vec::new();
        let placed = self.players.values().filter_map(|h| h.placed).chain(self.towns.values().flatten().copied()).chain(self.bosses.values().flatten().copied());
        for p in placed {
            if !self.ui_tex.contains_key(&p.id) {
                out.push((format!("MapHead:{}", p.id.0), p.size, p.id));
            }
        }
        out
    }

    /// Records the UI set's texture of a target's renderer texture (the result of `register_external`).
    pub fn set_ui_tex(&mut self, id: TextureId, tex: Tex) {
        self.ui_tex.insert(id, tex);
    }

    fn ui_of(&self, p: Placed) -> Option<Tex> {
        self.ui_tex.get(&p.id).copied().or_else(|| self.identity.then(|| p.tex()))
    }

    /// The targets the last draw asked for. Call once a frame before the map draws.
    pub fn prepare(&mut self, renderer: &mut dyn Renderer, snap: &Snapshot, hair: &HairWorld) {
        let towns: Vec<i32> = std::mem::take(&mut *self.want_towns.borrow_mut()).into_iter().collect();
        for head in towns {
            if !self.towns.contains_key(&head) {
                let placed = self.outlined_texture(renderer, &format!("Images/NPC_Head_{head}"));
                self.towns.insert(head, placed);
            }
        }
        let bosses: Vec<i32> = std::mem::take(&mut *self.want_bosses.borrow_mut()).into_iter().collect();
        for head in bosses {
            if !self.bosses.contains_key(&head) {
                let placed = self.outlined_texture(renderer, &format!("Images/NPC_Head_Boss_{head}"));
                self.bosses.insert(head, placed);
            }
        }
        let mut wanted: Vec<(usize, [u8; 4])> = std::mem::take(&mut *self.want_players.borrow_mut());
        // The last ask of a slot wins; each slot is drawn once.
        let mut seen = BTreeSet::new();
        wanted.reverse();
        wanted.retain(|(slot, _)| seen.insert(*slot));
        for (slot, border) in wanted {
            self.prepare_player(renderer, snap, hair, slot, border);
        }
    }

    /// `OutlinedDrawRenderTargetContent` of one texture: the target is the texture plus 8 each way, the texture at (4, 4).
    fn outlined_texture(&mut self, renderer: &mut dyn Renderer, key: &str) -> Option<Placed> {
        let sheet = self.sheets.get(key)?;
        let mut helper = RenderTarget::new(sheet.width + OUTLINE_MARGIN, sheet.height + OUTLINE_MARGIN);
        helper.draw(&TargetDraw::whole(&sheet, [4.0, 4.0]));
        let target = outline(&helper, WHITE);
        self.drawn += 1;
        upload(renderer, None, &target)
    }

    fn prepare_player(&mut self, renderer: &mut dyn Renderer, snap: &Snapshot, hair: &HairWorld, slot: usize, border: [u8; 4]) {
        let Some(e) = snap.entities.iter().copied().find(|e| e.kind == snapshot::SNAP_PLAYER && e.index as usize == slot) else { return };
        let Some(p) = snapshot::player_of(&snap.players, e.index).copied() else { return };
        let known = self.players.get(&slot).filter(|k| k.placed.is_some()).map(|k| k.sig);
        let (Some(target), sig, complete) = self.player_target(&e, &p, &snap.world, hair, border, known) else { return };
        let known = self.players.get(&slot);
        let existing = known.and_then(|k| k.placed);
        let placed = upload(renderer, existing, &target);
        self.drawn += 1;
        // A target made while a sheet was still missing is not remembered, so the next frame draws it again.
        let sig = if complete { sig } else { sig ^ u64::MAX };
        self.players.insert(slot, PlayerHead { sig, placed });
    }

    /// The finished (outlined) target of one player (none: its inputs are those of `known`), the signature of its inputs, and whether every
    /// sheet was there.
    fn player_target(&mut self, e: &EntitySnap, p: &PlayerSnap, world: &WorldSnap, hair: &HairWorld, border: [u8; 4], known: Option<u64>) -> (Option<RenderTarget>, u64, bool) {
        let mut helper = RenderTarget::new(HEAD_TARGET, HEAD_TARGET);
        let mut complete = true;
        let mut hasher = DefaultHasher::new();
        border.hash(&mut hasher);
        // `if (_player != null && !_player.ShouldNotDraw)`: the snapshot's hidden-player rows are the map block's `should_not_draw`,
        // which the caller folds into the border (a hidden player is not asked for); a player row with the ghost fade at 0 draws.
        let p = *p;
        // `GetHairColor(false)`: a wired legacy dye's colour with white light, else the raw hair colour (`head_quads`).
        let hair_unlit = hair_dye_colour(e, &p, world, hair, None);
        let sheets = &self.sheets;
        let missing = RefCell::new(false);
        let size = |name: &str| -> (i32, i32) {
            match sheets.get(name) {
                Some(t) => (t.width as i32, t.height as i32),
                None => {
                    *missing.borrow_mut() = true;
                    (0, 0)
                }
            }
        };
        let mut liquid_alpha = [0f32; 15];
        liquid_alpha[0] = 1.0;
        let mut env = BodyEnv {
            screen: [0.0, 0.0],
            size: &size,
            rand: &mut self.rng,
            global_time: world.global_time_wrapped_hourly,
            wind: world.wind_speed,
            liquid_alpha,
            time_for_visual_effects: world.time_for_visual_effects,
            mouse_text_color: i32::from(world.mouse_text_color),
            dust: None,
            light: None,
            lit_colours: false,
            extra: trs_present::player_body::BodyExtra { beard: self.beards.get(&{ p.index }).copied().unwrap_or(0), ..Default::default() },
        };
        let half = (HEAD_TARGET / 2) as f32;
        let quads = match head_quads(e, &p, &mut env, half, half, hair_unlit) {
            Ok(out) => out.quads,
            Err(_) => Vec::new(),
        };
        drop(env);
        // Each quad with its sheet, its dye program and the dye image (the draw's pass), in draw order.
        struct Prepared {
            draw: DrawData,
            sheet: Arc<CpuTexture>,
            dye: Option<(trs_present::shader_ref::PsProgram, Option<Arc<CpuTexture>>)>,
        }
        let mut prepared: Vec<Prepared> = Vec::new();
        for q in &quads {
            let d = &q.draw;
            let Some(tex) = d.texture.as_ref() else { continue };
            let Some(sheet) = sheets.get(&tex.name) else {
                complete = false;
                continue;
            };
            let mut dye_part = None;
            let dye = dye_of(d.shader, p.head, p.c_head);
            if !matches!(dye, Dye::None) {
                let src = d.source.map_or([0.0, 0.0, sheet.width as f32, sheet.height as f32], |r| [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32]);
                let rotation = if d.effect & FLIP_H != 0 { -d.rotation } else { d.rotation };
                let qi = QuadInputs {
                    src,
                    size: [sheet.width as f32, sheet.height as f32],
                    position: d.position,
                    rotation,
                    direction: f32::from(e.direction),
                    time: world.global_time_wrapped_hourly,
                    camera: [0.0, 0.0],
                };
                let image = image_of(&dye).and_then(|k| sheets.get(k));
                let pass_name = match dye {
                    Dye::Armour(a) => Some(a.pass),
                    Dye::Hair(h) => h.pass,
                    _ => None,
                };
                // A pass that reads sampler 1 without its image is not drawn with the dye (the body path's rule).
                let needs_image = image_of(&dye).is_some();
                if let (Some((_, block)), Some(pass)) = (block_for(&dye, &qi), pass_name.and_then(dye_pass)) {
                    if !needs_image || image.is_some() {
                        if let Ok(prog) = program(pass, &block) {
                            // A dye that moves with the time is drawn again as the time goes on.
                            pass.name.hash(&mut hasher);
                            prog.read_consts().iter().for_each(|(r, v)| (r, v.map(f32::to_bits)).hash(&mut hasher));
                            dye_part = Some((prog, image));
                        }
                    }
                }
            }
            format!("{d:?}").hash(&mut hasher);
            prepared.push(Prepared { draw: d.clone(), sheet, dye: dye_part });
        }
        complete &= !*missing.borrow();
        let sig = hasher.finish();
        if complete && known == Some(sig) {
            return (None, sig, complete);
        }
        // The draws, in order, each with the colour, flips and pass of its quad.
        let samplers: Vec<CpuSampler> = prepared.iter().map(|q| CpuSampler { t: q.sheet.clone() }).collect();
        let passes: Vec<Option<Box<dyn Fn(&TexelIn) -> [f32; 4] + '_>>> = prepared
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let (prog, image) = q.dye.as_ref()?;
                let s0 = &samplers[i];
                let f = move |t: &TexelIn| -> [f32; 4] {
                    let white = ImageTex { width: 1, height: 1, rgba: &[255, 255, 255, 255] };
                    let img = image.as_ref().map(|im| ImageTex { width: im.width as usize, height: im.height as usize, rgba: &im.rgba });
                    let s1: &dyn Tex2D = match &img {
                        Some(i) => i,
                        None => &white,
                    };
                    match prog.run(t.color, t.uv, &[s0, s1]) {
                        Ok(c) => [c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0), c[3].clamp(0.0, 1.0)],
                        Err(_) => [0.0; 4],
                    }
                };
                Some(Box::new(f) as Box<dyn Fn(&TexelIn) -> [f32; 4]>)
            })
            .collect();
        let list: Vec<TargetDraw<'_>> = prepared
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let d = &q.draw;
                TargetDraw {
                    texture: &q.sheet,
                    src: d.source.unwrap_or([0, 0, q.sheet.width as i32, q.sheet.height as i32]),
                    position: d.position,
                    origin: d.origin,
                    scale: d.scale,
                    rotation: d.rotation,
                    flip_x: d.effect & FLIP_H != 0,
                    flip_y: d.effect & FLIP_V != 0,
                    color: [d.color.r, d.color.g, d.color.b, d.color.a],
                    shader: match &passes[i] {
                        Some(f) => TargetShader::Custom(f.as_ref()),
                        None => TargetShader::Plain,
                    },
                }
            })
            .collect();
        helper.render(&list);
        (Some(outline(&helper, border)), sig, complete)
    }
}

/// Sampler 0 of a dye program: the quad's own sheet, point sampled and clamped (`SamplerState.PointClamp`).
struct CpuSampler {
    t: Arc<CpuTexture>,
}

impl Tex2D for CpuSampler {
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = ((u * self.t.width as f32).floor() as i32).clamp(0, self.t.width as i32 - 1);
        let y = ((v * self.t.height as f32).floor() as i32).clamp(0, self.t.height as i32 - 1);
        self.t.texel(x, y).map(|c| c as f32 / 255.0)
    }
}

/// The target as a texture: re-uploaded in place when the slot has one of the same size, else added.
fn upload(renderer: &mut dyn Renderer, existing: Option<Placed>, target: &RenderTarget) -> Option<Placed> {
    let data = target.to_texture_data(trs_assets::atlas::PAD);
    let size = [target.width(), target.height()];
    if let Some(p) = existing.filter(|p| p.size == size) {
        return renderer.update_texture(p.id, data).ok().map(|()| p);
    }
    renderer.add_texture(data).ok().map(|id| Placed { id, size })
}

impl MapHeads for MapHeadRenderer {
    fn town_head(&self, head: i32) -> Option<MapHeadTex> {
        let sheet = self.sheets.get(&format!("Images/NPC_Head_{head}"))?;
        if !self.towns.contains_key(&head) {
            self.want_towns.borrow_mut().insert(head);
        }
        Some(MapHeadTex { raw_size: [sheet.width, sheet.height], outlined: self.towns.get(&head).copied().flatten().and_then(|p| self.ui_of(p)) })
    }

    fn boss_head(&self, head: i32) -> Option<MapHeadTex> {
        let sheet = self.sheets.get(&format!("Images/NPC_Head_Boss_{head}"))?;
        if !self.bosses.contains_key(&head) {
            self.want_bosses.borrow_mut().insert(head);
        }
        Some(MapHeadTex { raw_size: [sheet.width, sheet.height], outlined: self.bosses.get(&head).copied().flatten().and_then(|p| self.ui_of(p)) })
    }

    fn player_head(&self, player: usize, border: [u8; 4]) -> Option<Tex> {
        self.want_players.borrow_mut().push((player, border));
        self.players.get(&player).and_then(|h| h.placed).and_then(|p| self.ui_of(p))
    }
}

/// The player rows the map icons read (`Main.player[i]`), by slot, from the snapshot: the player side table (team, name, ghost,
/// dead), the UI section's slots (`Player.hostile`) and the v58 map rows (`active`, `lastDeathPostion`, `showLastDeath`,
/// `ShouldNotDraw`). The map centre is `(position.X + width / 2, position.Y + gfxOffY + height / 2)` of the entity row.
pub fn player_icons(snap: &Snapshot) -> Vec<PlayerIcon> {
    let ui: &UiSection = &snap.ui;
    // One entry per slot (`Main.player`), an inactive default where the snapshot has no row: the icon loops index by slot.
    let mut out: Vec<PlayerIcon> = (0..ui.map_players.len())
        .map(|index| PlayerIcon {
            index,
            active: false,
            should_not_draw: false,
            hostile: false,
            team: 0,
            dead: false,
            ghost: false,
            show_last_death: false,
            name: String::new(),
            map_centre: [0.0; 2],
            last_death: [0.0; 2],
        })
        .collect();
    for e in snap.entities.iter().filter(|e| e.kind == snapshot::SNAP_PLAYER) {
        let slot = e.index as usize;
        let Some(p) = snapshot::player_of(&snap.players, e.index) else { continue };
        let Some(icon) = out.get_mut(slot) else { continue };
        let map = ui.map_players[slot];
        let p = *p;
        let (name, name_len) = (p.name, (p.name_len as usize).min(20));
        *icon = PlayerIcon {
            index: slot,
            active: map.active,
            should_not_draw: map.should_not_draw,
            hostile: ui.players.get(slot).is_some_and(|s| s.flags & snapshot::UI_PLAYER_HOSTILE != 0),
            team: p.team,
            dead: p.dead != 0,
            ghost: p.ghost != 0,
            show_last_death: map.show_last_death,
            name: String::from_utf16_lossy(&name[..name_len]),
            map_centre: [e.x + e.width as f32 / 2.0, e.y + p.gfx_off_y + e.height as f32 / 2.0],
            last_death: map.last_death,
        };
    }
    out
}

/// `Player.position.Y` per slot (the style 2 overlay's player head and death marker read the raw Y), 0 for a slot with no row.
pub fn player_raw_y(snap: &Snapshot) -> Vec<f32> {
    let mut out = vec![0.0; snap.ui.map_players.len()];
    for e in snap.entities.iter().filter(|e| e.kind == snapshot::SNAP_PLAYER) {
        if let Some(y) = out.get_mut(e.index as usize) {
            *y = e.y;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::{FrameStats, FrameStatus, RenderError, Scene, TextureData, TextureId};

    /// A renderer that keeps the uploaded textures.
    #[derive(Default)]
    struct Rec {
        textures: Vec<TextureData>,
        updates: usize,
    }

    impl Renderer for Rec {
        fn resize(&mut self, _w: u32, _h: u32) {}
        fn render(&mut self, _scene: &Scene<'_>) -> Result<FrameStatus, RenderError> {
            Ok(FrameStatus::Rendered)
        }
        fn stats(&self) -> FrameStats {
            FrameStats::default()
        }
        fn add_texture(&mut self, data: TextureData) -> Result<TextureId, RenderError> {
            self.textures.push(data);
            Ok(TextureId(self.textures.len() as u32))
        }
        fn texture_ready(&self, _id: TextureId) -> bool {
            true
        }
        fn update_texture(&mut self, id: TextureId, data: TextureData) -> Result<(), RenderError> {
            self.textures[id.0 as usize - 1] = data;
            self.updates += 1;
            Ok(())
        }
        fn add_dye_image(&mut self, _d: TextureData) -> Result<trs_render::DyeImageId, RenderError> {
            Err(RenderError("no".into()))
        }
        fn add_misc_image(&mut self, _d: TextureData) -> Result<trs_render::MiscImageId, RenderError> {
            Err(RenderError("no".into()))
        }
    }

    /// A town head sheet of `w` by `h` opaque white texels, under `Images/NPC_Head_1`.
    fn sheets_with_head(w: u32, h: u32) -> HeadSheets {
        HeadSheets::new(Box::new(move |key| {
            (key == "Images/NPC_Head_1" || key == "Images/NPC_Head_Boss_2").then(|| CpuTexture::new(w, h, vec![255; (w * h * 4) as usize]))
        }))
    }

    /// `OutlinedDrawRenderTargetContent.SetTexture`: the target is the texture plus 8 each way, the texture at (4, 4), white border:
    /// a 2 by 2 white head gives a 10 by 10 target with the content at 4..6 and the white border ring (|i| + |j| = 2 steps) around it.
    #[test]
    fn a_town_head_is_the_texture_plus_eight_with_the_outline() {
        let mut r = MapHeadRenderer::new(sheets_with_head(2, 2));
        let mut gpu = Rec::default();
        // The first draw asks and shows nothing (vanilla: the target is not ready until `PrepareRenderTarget`).
        let first = r.town_head(1).unwrap();
        assert_eq!(first.raw_size, [2, 2]);
        assert_eq!(first.outlined, None);
        r.prepare(&mut gpu, &Snapshot::default(), &HairWorld { world_surface: 0.0, rock_layer: 0.0, max_tiles_y: 0, disco: [0; 3] });
        let again = r.town_head(1).unwrap();
        assert_eq!(again.outlined.map(|t| t.size), Some([10, 10]));
        // The upload is padded by the atlas pad: 10 + 2 * 2.
        let d = &gpu.textures[0];
        assert_eq!((d.width, d.height, d.pad), (14, 14, 2));
        let px = |x: usize, y: usize| -> [u8; 4] {
            let i = ((y + 2) * 14 + x + 2) * 4;
            [d.rgba[i], d.rgba[i + 1], d.rgba[i + 2], d.rgba[i + 3]]
        };
        // The content: opaque white at 4..6. Offsets (+-2, 0), (0, +-2) of the 2 by 2 block are white (border), and the black ring
        // is the offsets of |i| + |j| = 4: the block spans 4..6, so black reaches x 0 (offset -4) and x 9 (offset +4 reaches 8..10).
        assert_eq!(px(4, 4), [255; 4]);
        assert_eq!(px(5, 5), [255; 4]);
        assert_eq!(px(2, 4), [255; 4], "the border ring at offset (-2, 0)");
        assert_eq!(px(0, 4), [0, 0, 0, 255], "the black ring at offset (-4, 0)");
        assert_eq!(px(9, 5), [0, 0, 0, 255], "the black ring at offset (+4, 0): columns 8..10");
        assert_eq!(px(0, 0), [0; 4], "the far corner is empty");
        assert_eq!(r.drawn, 1);
    }

    /// A boss head uses its own sheet and the same recipe.
    #[test]
    fn a_boss_head_is_its_own_outlined_target() {
        let mut r = MapHeadRenderer::new(sheets_with_head(3, 5));
        let mut gpu = Rec::default();
        assert!(r.boss_head(2).unwrap().outlined.is_none());
        assert!(r.boss_head(7).is_none(), "no such sheet");
        r.prepare(&mut gpu, &Snapshot::default(), &HairWorld { world_surface: 0.0, rock_layer: 0.0, max_tiles_y: 0, disco: [0; 3] });
        assert_eq!(r.boss_head(2).unwrap().outlined.map(|t| t.size), Some([11, 13]));
    }

    /// The team colours of `Main.teamColor` (Main.cs 6802-6807).
    #[test]
    fn the_team_colours_are_vanilla_s() {
        assert_eq!(TEAM_COLOURS[0], [255, 255, 255, 255]);
        assert_eq!(TEAM_COLOURS[1], [218, 59, 59, 255]);
        assert_eq!(TEAM_COLOURS[5], [224, 100, 242, 255]);
    }

    /// The map icon rows: the centre is (x + width / 2, y + gfxOffY + height / 2) of the entity, the name is the UTF-16 units.
    #[test]
    fn the_icon_rows_follow_the_snapshot() {
        let mut snap = Snapshot::default();
        snap.entities.push(EntitySnap { kind: snapshot::SNAP_PLAYER, index: 0, x: 100.0, y: 200.0, width: 20, height: 42, ..EntitySnap::default() });
        let mut p = PlayerSnap { index: 0, team: 3, gfx_off_y: -2.0, name_len: 3, ..PlayerSnap::default() };
        let mut name = [0u16; 20];
        name[..3].copy_from_slice(&[b'A' as u16, b'b' as u16, b'c' as u16]);
        p.name = name;
        snap.players.push(p);
        snap.ui.map_players[0] = snapshot::UiMapPlayer { active: true, last_death: [5.0, 6.0], show_last_death: true, should_not_draw: false };
        let icons = player_icons(&snap);
        assert_eq!(icons.len(), snap.ui.map_players.len(), "one entry per slot");
        assert!(!icons[1].active);
        assert_eq!(icons[1].index, 1);
        let i = &icons[0];
        assert_eq!((i.index, i.active, i.team, i.name.as_str()), (0, true, 3, "Abc"));
        assert_eq!(i.map_centre, [110.0, 219.0]);
        assert_eq!(i.last_death, [5.0, 6.0]);
        assert!(i.show_last_death);
        assert_eq!(player_raw_y(&snap)[0], 200.0);
        assert_eq!(player_raw_y(&snap)[1], 0.0);
    }

    /// With no sheets the player head is not made (nothing to draw), and a later frame with the sheets draws it: the head asked for
    /// twice in a frame is made once.
    #[test]
    fn an_unknown_player_is_not_drawn() {
        let mut r = MapHeadRenderer::new(HeadSheets::from_root(None));
        let mut gpu = Rec::default();
        assert!(r.player_head(0, WHITE).is_none());
        assert!(r.player_head(0, WHITE).is_none());
        r.prepare(&mut gpu, &Snapshot::default(), &HairWorld { world_surface: 0.0, rock_layer: 0.0, max_tiles_y: 0, disco: [0; 3] });
        assert!(gpu.textures.is_empty());
        assert!(r.player_head(0, WHITE).is_none());
    }

    /// Plan 72, 10a.11 follow-up 0: the heads' textures live on the renderer, but the layers' sprites carry the UI set's ids. A head the
    /// set does not know is not handed out (it would be dropped, or mapped to another sheet); once registered, the set's texture is.
    #[test]
    fn a_head_is_handed_out_only_as_a_ui_set_texture() {
        let sheets = HeadSheets::new(Box::new(|_| Some(CpuTexture::new(40, 56, vec![255u8; 40 * 56 * 4]))));
        let mut r = MapHeadRenderer::new(sheets);
        r.identity = false;
        let mut snap = Snapshot::default();
        snap.entities.push(EntitySnap { kind: snapshot::SNAP_PLAYER, index: 0, direction: 1, x: 100.0, y: 200.0, width: 20, height: 42, ..EntitySnap::default() });
        snap.players.push(PlayerSnap { index: 0, hair: 1, width: 20, height: 42, body_frame_width: 40, body_frame_height: 56, leg_frame: [0, 0, 40, 56], ..PlayerSnap::default() });
        let mut gpu = Rec::default();
        let hair = HairWorld { world_surface: 0.0, rock_layer: 0.0, max_tiles_y: 0, disco: [0; 3] };
        let _ = r.player_head(0, WHITE);
        r.prepare(&mut gpu, &snap, &hair);
        assert!(r.player_head(0, WHITE).is_none(), "made on the renderer but not in the UI set yet");
        let un = r.unregistered();
        assert_eq!(un.len(), 1);
        let ui = Tex { id: TextureId(900), size: un[0].1 };
        r.set_ui_tex(un[0].2, ui);
        assert!(r.unregistered().is_empty());
        assert_eq!(r.player_head(0, WHITE), Some(ui));
    }

    /// A player's head: 84 by 84 target, the head drawn at `BoringSetup`'s position, the outline rings around it, the border colour in
    /// the inner ring. Hand-computed from PlayerDrawHeadSet.cs 92-155 and PlayerDrawHeadLayers.cs 52-60 (layer 01, no helmet, no
    /// face): `Position = (42, 42) - (6, 4) = (36, 38)`; the quad is at `(Position.X - bodyFrame.Width / 2 + width / 2,
    /// Position.Y + height - bodyFrame.Height + 4) + headVect` = `(36 - 20 + 10, 38 + 42 - 56 + 4) + (20, 22.4)` = `(46, 50.4)`, with
    /// the origin `headVect` (`legFrame.Width * 0.5`, `legFrame.Height * 0.4`), so the sheet's top-left lands at `(26, 28)`.
    #[test]
    fn a_player_head_lands_at_the_boring_setup_position_with_the_outline() {
        // Player_0_0 (the skin sheet) has one opaque white texel at (5, 7); every other sheet is empty.
        let sheets = HeadSheets::new(Box::new(|key| {
            let mut rgba = vec![0u8; 40 * 56 * 4];
            if key == "Images/Player_0_0" {
                let i = (7 * 40 + 5) * 4;
                rgba[i..i + 4].copy_from_slice(&[255; 4]);
            }
            Some(CpuTexture::new(40, 56, rgba))
        }));
        let mut r = MapHeadRenderer::new(sheets);
        let mut snap = Snapshot::default();
        snap.entities.push(EntitySnap { kind: snapshot::SNAP_PLAYER, index: 0, direction: 1, x: 100.0, y: 200.0, width: 20, height: 42, ..EntitySnap::default() });
        snap.players.push(PlayerSnap {
            index: 0,
            hair: 1,
            width: 20,
            height: 42,
            body_frame_width: 40,
            body_frame_height: 56,
            leg_frame: [0, 0, 40, 56],
            skin_color: [255, 125, 90, 255],
            eye_color: [105, 90, 75, 255],
            hair_color_raw: [215, 90, 55, 255],
            ..PlayerSnap::default()
        });
        let mut gpu = Rec::default();
        let hair = HairWorld { world_surface: 0.0, rock_layer: 0.0, max_tiles_y: 0, disco: [0; 3] };
        let border = [218, 59, 59, 255];
        assert!(r.player_head(0, border).is_none(), "the first draw only asks");
        r.prepare(&mut gpu, &snap, &hair);
        let tex = r.player_head(0, border).expect("ready after prepare");
        assert_eq!(tex.size, [HEAD_TARGET, HEAD_TARGET]);
        let d = &gpu.textures[0];
        assert_eq!((d.width, d.height, d.pad), (88, 88, 2));
        let px = |x: usize, y: usize| -> [u8; 4] {
            let i = ((y + 2) * 88 + x + 2) * 4;
            [d.rgba[i], d.rgba[i + 1], d.rgba[i + 2], d.rgba[i + 3]]
        };
        // The texel (5, 7) at (26 + 5, 28 + 7), tinted by the skin colour (255, 125, 90).
        assert_eq!(px(31, 35), [255, 125, 90, 255]);
        // The inner ring (offset 2 from the texel) is the border colour, the outer ring (offset 4) black; the odd offsets are empty.
        assert_eq!(px(29, 35), border);
        assert_eq!(px(33, 35), border);
        assert_eq!(px(31, 37), border);
        assert_eq!(px(27, 35), [0, 0, 0, 255]);
        assert_eq!(px(31, 31), [0, 0, 0, 255]);
        assert_eq!(px(30, 35), [0; 4]);
        assert_eq!(px(0, 0), [0; 4]);
        // The same inputs again draw nothing new; a new border colour draws the target again, in place.
        let drawn = r.drawn;
        let _ = r.player_head(0, border);
        r.prepare(&mut gpu, &snap, &hair);
        assert_eq!(r.drawn, drawn, "unchanged inputs keep the target");
        let other = [59, 218, 85, 255];
        let _ = r.player_head(0, other);
        r.prepare(&mut gpu, &snap, &hair);
        assert_eq!(r.drawn, drawn + 1);
        assert_eq!(gpu.updates, 1, "the same texture is updated in place");
        assert_eq!(gpu.textures.len(), 1);
        let i = ((35 + 2) * 88 + 29 + 2) * 4;
        assert_eq!(&gpu.textures[0].rgba[i..i + 4], &other);
    }

    /// A ghost or dead player's border is transparent (`GetPlayerHeadBordersColor`): the inner ring then draws nothing, the black ring stays.
    #[test]
    fn a_transparent_border_keeps_only_the_black_ring() {
        let sheets = HeadSheets::new(Box::new(|key| {
            let mut rgba = vec![0u8; 40 * 56 * 4];
            if key == "Images/Player_0_0" {
                let i = (7 * 40 + 5) * 4;
                rgba[i..i + 4].copy_from_slice(&[255; 4]);
            }
            Some(CpuTexture::new(40, 56, rgba))
        }));
        let mut r = MapHeadRenderer::new(sheets);
        let mut snap = Snapshot::default();
        snap.entities.push(EntitySnap { kind: snapshot::SNAP_PLAYER, index: 0, direction: 1, width: 20, height: 42, ..EntitySnap::default() });
        snap.players.push(PlayerSnap { index: 0, width: 20, height: 42, body_frame_width: 40, body_frame_height: 56, leg_frame: [0, 0, 40, 56], skin_color: [255; 4], ..PlayerSnap::default() });
        let mut gpu = Rec::default();
        let _ = r.player_head(0, [0; 4]);
        r.prepare(&mut gpu, &snap, &HairWorld { world_surface: 0.0, rock_layer: 0.0, max_tiles_y: 0, disco: [0; 3] });
        let d = &gpu.textures[0];
        let px = |x: usize, y: usize| -> [u8; 4] {
            let i = ((y + 2) * 88 + x + 2) * 4;
            [d.rgba[i], d.rgba[i + 1], d.rgba[i + 2], d.rgba[i + 3]]
        };
        assert_eq!(px(31, 35), [255; 4]);
        assert_eq!(px(29, 35), [0; 4]);
        assert_eq!(px(27, 35), [0, 0, 0, 255]);
    }
}
