//! Emote bubbles (`GameContent/UI/EmoteBubble.cs`; plan 69, 7c part 3): the record, the pool, `NewBubble`, `UpdateAll`,
//! `OnBubbleChange` and `DrawAll`, as ported from vanilla's pristine source (read only). A presentation pool like dust and
//! gore: the emotes that the town block spawns at draw time (`ai[0]` 11) are made here, the random draws come from the
//! presentation stream, and the draw is sprites in the draw list.
//!
//! Vanilla's dictionary (`byID`) has no capacity, so the pool is a growable list in insertion order. The sheet's rows come
//! from the content registry: `EMOTE_SHEET_VERTICAL_FRAMES = 2 + (EmoteID.Count - 1) / 4`, so the pool takes the count
//! (`EmoteID.Count`, 151) rather than a constant here. The extension slot ([`EmoteExt`], rule 5) is zero by default.
//!
//! Not ported: `NewBubbleNPC` and `PickNPCEmote` (the random emote pick reads the world, the town NPCs, the biomes and the
//! events; a separate step), `CheckForNPCsToReactToEmoteBubble`, the net sends (`netMode` 2), and the head bubble's
//! texture size, which the caller supplies for emote -1.

use trs_render::{Blend, Sprite, TextureId};

use crate::dust::Vec2;
use crate::emote_pick::{pick_npc_emote, EmoteContext, EmoteGate};
use crate::draw_list::{DrawList, SortKey};

/// `EmoteBubble.EMOTE_SHEET_HORIZONTAL_FRAMES`.
pub const EMOTE_SHEET_HORIZONTAL_FRAMES: i32 = 8;
/// `EmoteBubble.EMOTE_SHEET_EMOTES_PER_ROW`.
pub const EMOTE_SHEET_EMOTES_PER_ROW: i32 = 4;
/// `EmoteBubble.frameSpeed`.
const FRAME_SPEED: i32 = 8;

/// The extension slot (`PLATFORM_ARCHITECTURE.md` §10, rule 5). Vanilla never reads it; zero by default, copied by clone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmoteExt {
    pub slots: [i64; 4],
}

/// `EmoteBubble.EMOTE_SHEET_VERTICAL_FRAMES` for a registry of `emote_count` emotes (`EmoteID.Count`).
pub fn sheet_vertical_frames(emote_count: i32) -> i32 {
    2 + (emote_count - 1) / EMOTE_SHEET_EMOTES_PER_ROW
}

/// The entity kinds a bubble can be anchored to (`WorldUIAnchor.AnchorType.Entity` with an NPC, a player or a projectile).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityKind {
    Npc,
    Player,
    Projectile,
}

/// `WorldUIAnchor`: what a bubble is drawn at. `Screen` is vanilla's default (the middle of the screen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anchor {
    Entity { kind: EntityKind, index: usize },
    /// `AnchorType.Pos`: a world point in pixels.
    Pos([f32; 2]),
    /// `AnchorType.Tile`: the centre of a tile box (`WorldUIAnchor(int, int, int, int)`), with its size in pixels.
    Tile { pos: [f32; 2], size: [f32; 2] },
    Screen,
}

/// What vanilla's `GetPosition` reads from an anchored entity at draw time: `Top.X`, `VisualPosition.Y`, `direction` and
/// `width`. The caller supplies it (the entity's own state; not the snapshot's interpolation, which the bubbles do not use).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntityPose {
    pub top_x: f32,
    pub visual_y: f32,
    pub direction: i32,
    pub width: i32,
}

/// One bubble (`EmoteBubble`): the anchor, the emote and its metadata (the head's NPC type for emote -1), the lifetime
/// and the two-frame cycle of the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bubble {
    pub id: i32,
    pub anchor: Anchor,
    pub emote: i32,
    pub metadata: i32,
    pub life_time: i32,
    pub life_time_start: i32,
    pub frame_counter: i32,
    pub frame: i32,
    pub ext: EmoteExt,
}

/// The scalar state the bubble draw reads from `Main`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmoteEnv {
    pub screen_position: Vec2,
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Main.player[Main.myPlayer].gravDir == -1`: the bubble is drawn upside down (`ReverseGravitySupport`).
    pub reverse_gravity: bool,
}

/// The emote sheet (`TextureAssets.Extra[48]`) and its size, the head textures (`TextureAssets.NpcHead`, for emote -1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmoteSheet {
    pub texture: TextureId,
    pub width: i32,
    pub height: i32,
}

/// The pool: the live bubbles in insertion order (vanilla's `byID`, whose order is the insertion order when nothing is
/// removed between two adds), and `NextID`.
#[derive(Clone, Debug)]
pub struct EmotePool {
    pub bubbles: Vec<Bubble>,
    next_id: i32,
    vertical_frames: i32,
}

impl EmotePool {
    /// A pool for a registry of `emote_count` emotes (`EmoteID.Count`).
    pub fn new(emote_count: i32) -> Self {
        Self { bubbles: Vec::new(), next_id: 0, vertical_frames: sheet_vertical_frames(emote_count) }
    }

    /// `EMOTE_SHEET_VERTICAL_FRAMES`: the rows of the sheet (39 for 151 emotes).
    pub fn vertical_frames(&self) -> i32 {
        self.vertical_frames
    }

    /// `EmoteBubble.NewBubble(emoticon, bubbleAnchor, time)` on a client or single player (no net send): assigns the next
    /// ID, adds the bubble, and runs `OnBubbleChange`. Returns the ID.
    pub fn new_bubble(&mut self, emote: i32, anchor: Anchor, time: i32) -> i32 {
        let id = self.next_id;
        self.next_id += 1;
        self.bubbles.push(Bubble {
            id,
            anchor,
            emote,
            metadata: 0,
            life_time: time,
            life_time_start: time,
            frame_counter: 0,
            frame: 0,
            ext: EmoteExt::default(),
        });
        self.on_bubble_change(id);
        id
    }

    /// `EmoteBubble.OnBubbleChange(bubbleID)`: when the new bubble is anchored to a player, every other bubble on that
    /// player is set to 6 ticks (vanilla sets it whatever its lifetime was).
    fn on_bubble_change(&mut self, id: i32) {
        let Some(new) = self.bubbles.iter().find(|b| b.id == id) else { return };
        let Anchor::Entity { kind: EntityKind::Player, index } = new.anchor else { return };
        for b in self.bubbles.iter_mut() {
            if b.id != id && b.anchor == (Anchor::Entity { kind: EntityKind::Player, index }) {
                b.life_time = 6;
            }
        }
    }

    /// `Update()` of one bubble: the lifetime goes down by one, and while it is above 0 the frame counter goes up and the
    /// frame flips between 0 and 1 every eight ticks. Vanilla's `&&` stops the counter once the bubble has expired.
    fn update(b: &mut Bubble) {
        b.life_time -= 1;
        if b.life_time > 0 {
            b.frame_counter += 1;
            if b.frame_counter >= FRAME_SPEED {
                b.frame_counter = 0;
                b.frame += 1;
                if b.frame >= 2 {
                    b.frame = 0;
                }
            }
        }
    }

    /// `EmoteBubble.UpdateAll()`: every bubble updates, and the ones whose lifetime reached 0 or below are removed.
    pub fn update_all(&mut self) {
        for b in self.bubbles.iter_mut() {
            Self::update(b);
        }
        self.bubbles.retain(|b| b.life_time > 0);
    }

    /// `EmoteBubble.DrawAll(sb)`: every bubble's sprites, in insertion order, at `layer`. `poses` gives the anchored
    /// entity's pose (`None` drops the bubble's entity sprites: the entity is gone); `heads` gives an NPC head's texture
    /// and size for emote -1 (`None` draws no head).
    pub fn draw_all(
        &self,
        list: &mut DrawList,
        layer: i32,
        env: &EmoteEnv,
        sheet: &EmoteSheet,
        poses: &dyn Fn(EntityKind, usize) -> Option<EntityPose>,
        heads: &dyn Fn(i32) -> Option<(TextureId, i32, i32)>,
    ) {
        let mut seq = 0;
        let mut out = Vec::new();
        for b in &self.bubbles {
            draw_bubble(b, env, sheet, self.vertical_frames, poses, heads, &mut out);
        }
        for s in out {
            list.push(SortKey { layer, order: seq }, s);
            seq += 1;
        }
    }
}

/// A `Texture2D.Frame(hFrames, vFrames, frameX, frameY)` rectangle: (x, y, w, h), vanilla's integer division.
fn frame(sheet: &EmoteSheet, vertical: i32, frame_x: i32, frame_y: i32) -> [i32; 4] {
    let w = sheet.width / EMOTE_SHEET_HORIZONTAL_FRAMES;
    let h = sheet.height / vertical;
    [w * frame_x, h * frame_y, w, h]
}

/// `EmoteBubble.GetPosition` (EmoteBubble.cs 'GetPosition'): the anchor's world position minus the screen, and the
/// horizontal flip an entity anchor gets (`direction != -1`).
fn get_position(
    anchor: Anchor,
    env: &EmoteEnv,
    poses: &dyn Fn(EntityKind, usize) -> Option<EntityPose>,
) -> Option<(Vec2, bool)> {
    let sp = env.screen_position;
    match anchor {
        Anchor::Entity { kind, index } => {
            let p = poses(kind, index)?;
            let flip = p.direction != -1;
            // new Vector2(Top.X, VisualPosition.Y) + new Vector2((float)(-direction * width) * 0.75f, 2f) - screenPosition
            let off_x = ((-p.direction * p.width) as f32) * 0.75;
            let x = (p.top_x + off_x) - sp.x;
            let y = (p.visual_y + 2.0) - sp.y;
            Some((Vec2::new(x, y), flip))
        }
        Anchor::Pos(p) => Some((Vec2::new(p[0] - sp.x, p[1] - sp.y), false)),
        Anchor::Tile { pos, size } => {
            // anchor.pos - screenPosition + new Vector2(0, (0 - size.Y) / 2)
            Some((Vec2::new(pos[0] - sp.x, pos[1] - sp.y + (0.0 - size[1]) / 2.0), false))
        }
        Anchor::Screen => Some((Vec2::new(env.screen_width as f32 / 2.0, env.screen_height as f32 / 2.0), false)),
    }
}

fn sprite(tex: TextureId, src: [i32; 4], pos: Vec2, origin: Vec2, flip_x: bool, flip_y: bool, scale: f32) -> Sprite {
    let s = [src[0] as f32, src[1] as f32, src[2] as f32, src[3] as f32];
    Sprite {
        texture: tex,
        src: s,
        dst: [pos.x, pos.y, s[2] * scale, s[3] * scale],
        color: [1.0, 1.0, 1.0, 1.0],
        corners: None,
        rot: 0.0,
        origin: [origin.x, origin.y],
        flip_x,
        flip_y,
        blend: Blend::Alpha,
        shader: trs_render::ShaderId::NONE,
        params: [0.0; 8],
        dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point,
    }
}

/// `EmoteBubble.Draw(SpriteBatch sb)` for one bubble: the background cell (cell 1 of row 0 while the bubble is shown,
/// cell 0 while it blinks at either end), then the emote cell and, for emote -1, the NPC head.
fn draw_bubble(
    b: &Bubble,
    env: &EmoteEnv,
    sheet: &EmoteSheet,
    vertical: i32,
    poses: &dyn Fn(EntityKind, usize) -> Option<EntityPose>,
    heads: &dyn Fn(i32) -> Option<(TextureId, i32, i32)>,
    out: &mut Vec<Sprite>,
) {
    let Some((pos, mut flip)) = get_position(b.anchor, env, poses) else { return };
    // Vector2.Floor (Utils.cs 1790) is an (int) cast: it truncates toward zero, not down.
    let mut position = Vec2::new(pos.x.trunc(), pos.y.trunc());
    let flag = b.life_time < 6 || b.life_time_start - b.life_time < 6;
    let bg = frame(sheet, vertical, if flag { 0 } else { 1 }, 0);
    // new Vector2(value2.Width / 2, value2.Height): the width's integer half, the height whole.
    let mut origin = Vec2::new((bg[2] / 2) as f32, bg[3] as f32);
    let mut flip_y = false;
    if env.reverse_gravity {
        origin.y = 0.0;
        flip_y = true;
        // ReverseGravitySupport(position): pos.Y = screenHeight - pos.Y - 0.
        position.y = env.screen_height as f32 - position.y;
    }
    out.push(sprite(sheet.texture, bg, position, origin, flip, flip_y, 1.0));
    if flag {
        return;
    }
    if b.emote >= 0 {
        // Emotes 87 and 89 are drawn unflipped, 4 pixels to the right, when the bubble faces right.
        if (b.emote == 87 || b.emote == 89) && flip {
            flip = false;
            position.x += 4.0;
        }
        let cell = frame(
            sheet,
            vertical,
            b.emote * 2 % EMOTE_SHEET_HORIZONTAL_FRAMES + b.frame,
            1 + b.emote / EMOTE_SHEET_EMOTES_PER_ROW,
        );
        out.push(sprite(sheet.texture, cell, position, origin, flip, flip_y, 1.0));
    } else if b.emote == -1 {
        let Some((tex, w, h)) = heads(b.metadata) else { return };
        // The head's scale: at most 22 wide and 16 high (vanilla's 1f / num comparison).
        let mut num = 1.0f32;
        if w as f32 / 22.0 > 1.0 {
            num = 22.0 / w as f32;
        }
        if h as f32 / 16.0 > 1.0 / num {
            num = 16.0 / h as f32;
        }
        let dx = if flip { 1.0 } else { -1.0 };
        let p = Vec2::new(position.x + dx, position.y + (-bg[3] + 3) as f32);
        let head_origin = Vec2::new((w / 2) as f32, 0.0);
        out.push(sprite(tex, [0, 0, w, h], p, head_origin, flip, flip_y, num));
    }
}

/// `EmoteBubble.DrawTemporaryBubble(spritebatch, emoteId, maxLifetime, currentLifetime, anchor)` (EmoteBubble.cs 189-197):
/// vanilla's one static bubble (`_temporaryBubble`, made with frame 0 and never updated, so its `frame` stays 0) anchored to
/// the entity `pose`, with `lifeTimeStart = max_lifetime` and `lifeTime = current_lifetime`, drawn at once (696's
/// distressed bubble). Not added to any pool. `vertical` is [`EmotePool::vertical_frames`].
#[allow(clippy::too_many_arguments)]
pub fn draw_temporary_bubble(emote: i32, max_lifetime: i32, current_lifetime: i32, pose: EntityPose, env: &EmoteEnv, sheet: &EmoteSheet, vertical: i32, out: &mut Vec<Sprite>) {
    let b = Bubble {
        id: 0,
        anchor: Anchor::Entity { kind: EntityKind::Npc, index: 0 },
        emote,
        metadata: 0,
        life_time: current_lifetime,
        life_time_start: max_lifetime,
        frame_counter: 0,
        frame: 0,
        ext: EmoteExt::default(),
    };
    draw_bubble(&b, env, sheet, vertical, &|_, _| Some(pose), &|_| None, out);
}

/// `EmoteBubble.NewBubbleNPC(bubbleAnchor, time)` on a client or single player (`Main.netMode` 0, vanilla NPC.cs and
/// EmoteBubble.cs 134-147 without the server's net send): a new bubble whose emote is `PickNPCEmote` over `ctx` (no
/// other anchor), or 0 when the candidate list is empty. The gate is the presentation stream. Returns the ID.
pub fn new_bubble_npc<G: EmoteGate>(pool: &mut EmotePool, ctx: &EmoteContext, gate: &mut G, anchor: Anchor, time: i32) -> i32 {
    let emote = pick_npc_emote(ctx, gate).unwrap_or(0);
    pool.new_bubble(emote, anchor, time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_bubble_npc_takes_the_picked_emote_and_its_time() {
        use trs_world::rng::UnifiedRandom;
        let ctx = EmoteContext::default();
        let mut pool = EmotePool::new(151);
        let mut gate = UnifiedRandom::new(11);
        let mut probe = gate.clone();
        let want = crate::emote_pick::pick_npc_emote(&ctx, &mut probe).unwrap_or(0);
        let id = new_bubble_npc(&mut pool, &ctx, &mut gate, Anchor::Screen, 112);
        assert_eq!(id, 0);
        assert_eq!(pool.bubbles[0].emote, want);
        assert_eq!(pool.bubbles[0].life_time, 112);
        assert_eq!(gate.next_max(1000), probe.next_max(1000), "the gate advanced exactly as the pick did");
    }

    fn sheet() -> EmoteSheet {
        // The real sheet is 272 x 1092 (8 columns, 39 rows): cells 34 x 28.
        EmoteSheet { texture: TextureId(7), width: 272, height: 1092 }
    }

    fn env(reverse: bool) -> EmoteEnv {
        EmoteEnv { screen_position: Vec2::new(6000.0, 4500.0), screen_width: 800, screen_height: 600, reverse_gravity: reverse }
    }

    fn npc_pose(direction: i32) -> impl Fn(EntityKind, usize) -> Option<EntityPose> {
        move |_, _| Some(EntityPose { top_x: 6009.0, visual_y: 4400.0, direction, width: 18 })
    }

    /// A bubble is in its blink for its first six ticks (`lifeTimeStart - lifeTime < 6`): the emote shows after them.
    fn past_blink(pool: &mut EmotePool) {
        for _ in 0..6 {
            pool.update_all();
        }
    }

    fn no_heads(_: i32) -> Option<(TextureId, i32, i32)> {
        None
    }

    fn draw(pool: &EmotePool, env: &EmoteEnv, poses: &dyn Fn(EntityKind, usize) -> Option<EntityPose>) -> Vec<Sprite> {
        let mut list = DrawList::default();
        pool.draw_all(&mut list, 0, env, &sheet(), poses, &no_heads);
        let mut out = Vec::new();
        list.append_sorted(&mut out);
        out
    }

    #[test]
    fn sheet_rows_from_the_registry() {
        assert_eq!(sheet_vertical_frames(151), 39);
        assert_eq!(EmotePool::new(151).vertical_frames(), 39);
    }

    #[test]
    fn lifetime_and_the_two_frame_cycle() {
        let mut pool = EmotePool::new(151);
        pool.new_bubble(3, Anchor::Screen, 20);
        for _ in 0..8 {
            pool.update_all();
        }
        let b = pool.bubbles[0];
        assert_eq!((b.life_time, b.frame, b.frame_counter), (12, 1, 0));
        for _ in 0..8 {
            pool.update_all();
        }
        assert_eq!((pool.bubbles[0].frame, pool.bubbles[0].life_time), (0, 4));
        for _ in 0..4 {
            pool.update_all();
        }
        assert!(pool.bubbles.is_empty(), "removed at lifetime 0");
    }

    #[test]
    fn a_new_player_bubble_sets_the_others_to_six_ticks() {
        let mut pool = EmotePool::new(151);
        let player = Anchor::Entity { kind: EntityKind::Player, index: 0 };
        pool.new_bubble(1, player, 180);
        pool.new_bubble(89, Anchor::Entity { kind: EntityKind::Npc, index: 2 }, 90);
        assert_eq!(pool.bubbles[0].life_time, 180, "an NPC bubble does not change it");
        pool.new_bubble(89, player, 360);
        assert_eq!(pool.bubbles[0].life_time, 6);
        assert_eq!(pool.bubbles[2].life_time, 360, "the new bubble keeps its time");
    }

    #[test]
    fn npc_bubble_position_and_the_facing_flip() {
        let mut pool = EmotePool::new(151);
        pool.new_bubble(16, Anchor::Entity { kind: EntityKind::Npc, index: 0 }, 120);
        past_blink(&mut pool);
        let facing = draw(&pool, &env(false), &npc_pose(1));
        // (top.X + (-1 * 18) * 0.75, visualY + 2) - screen = (6009 - 13.5, 4402) - (6000, 4500) = (-4.5, -98)
        assert_eq!(facing[0].dst, [-4.0, -98.0, 34.0, 28.0], "truncated: -4.5 -> -4 (Vector2.Floor is an int cast)");
        assert!(facing[0].flip_x);
        assert_eq!(facing[0].origin, [17.0, 28.0]);
        assert_eq!(facing[0].src, [34.0, 0.0, 34.0, 28.0], "shown: background cell 1");
        assert_eq!(facing[1].src, [0.0, 140.0, 34.0, 28.0], "emote 16: cell (16*2 % 8 + 0, 1 + 16/4) = (0, 5)");
    }

    #[test]
    fn emote_87_and_89_are_unflipped_and_four_right() {
        let mut pool = EmotePool::new(151);
        pool.new_bubble(89, Anchor::Entity { kind: EntityKind::Npc, index: 0 }, 90);
        past_blink(&mut pool);
        let s = draw(&pool, &env(false), &npc_pose(1));
        assert!(!s[1].flip_x, "the emote itself is not flipped");
        assert_eq!(s[1].dst[0], 0.0, "-4.5 truncated to -4, then +4 = 0");
        assert!(s[0].flip_x, "the background keeps the flip");
    }

    #[test]
    fn a_left_facing_npc_is_not_flipped() {
        let mut pool = EmotePool::new(151);
        pool.new_bubble(16, Anchor::Entity { kind: EntityKind::Npc, index: 1 }, 120);
        past_blink(&mut pool);
        let s = draw(&pool, &env(false), &npc_pose(-1));
        assert!(!s[0].flip_x);
        // (6009 + 18 * 0.75) - 6000 = 22.5 -> 22
        assert_eq!(s[0].dst[0], 22.0);
    }

    #[test]
    fn the_first_six_ticks_blink_with_background_cell_zero() {
        let mut pool = EmotePool::new(151);
        pool.new_bubble(16, Anchor::Screen, 120);
        let mut list = DrawList::default();
        pool.draw_all(&mut list, 0, &env(false), &sheet(), &npc_pose(1), &no_heads);
        let mut out = Vec::new();
        list.append_sorted(&mut out);
        assert_eq!(out.len(), 1, "blinking: no emote cell");
        assert_eq!(out[0].src, [0.0, 0.0, 34.0, 28.0]);
    }

    #[test]
    fn blinking_at_both_ends_draws_the_background_only() {
        let mut pool = EmotePool::new(151);
        pool.new_bubble(16, Anchor::Screen, 120);
        // Five ticks left: lifeTime < 6, so the blink cell (0, 0) and no emote cell.
        pool.bubbles[0].life_time = 5;
        let mut list = DrawList::default();
        pool.draw_all(&mut list, 0, &env(false), &sheet(), &npc_pose(1), &no_heads);
        let mut out = Vec::new();
        list.append_sorted(&mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].src, [0.0, 0.0, 34.0, 28.0]);
    }

    #[test]
    fn reversed_gravity_flips_vertically_and_moves_the_bubble() {
        let mut pool = EmotePool::new(151);
        pool.new_bubble(16, Anchor::Pos([6100.0, 4500.0]), 120);
        past_blink(&mut pool);
        let mut list = DrawList::default();
        pool.draw_all(&mut list, 0, &env(true), &sheet(), &npc_pose(1), &no_heads);
        let mut out = Vec::new();
        list.append_sorted(&mut out);
        assert!(out[0].flip_y);
        assert_eq!(out[0].origin, [17.0, 0.0]);
        // Pos anchor: (100, 0) - screen -> y = 600 - 0 = 600.
        assert_eq!(out[0].dst[1], 600.0);
    }

    #[test]
    fn extension_slot_is_zero_by_default() {
        let mut pool = EmotePool::new(151);
        pool.new_bubble(1, Anchor::Screen, 10);
        assert_eq!(pool.bubbles[0].ext, EmoteExt::default());
    }
}
