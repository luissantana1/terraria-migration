//! `GameInput/LockOnHelper.cs` 1-538 (plan 71, 9a7): the gamepad lock-on. The modes (`LockOnMode`), the target search
//! (`RefreshTargets`, `GetClosestTarget`, `ValidTarget`), `Update`, `HandlePressing`, the cycling of the focus and 3DS
//! modes, `CycleUseModes`, `PredictedPosition` (with the aim rules of `ItemID.Sets`), the lock position written to the
//! mouse (`SetUP`/`SetDOWN`), and `Draw` (the layer 5 plate and the lock-on cursor, as draw records).
//!
//! The static fields of vanilla are the fields of `LockOn`. The NPC rows, the local player, the world and the item sets
//! come through `LockOnEnv` (a caller trait; this crate depends on no game crate). `Main.mouseX`/`Main.mouseY` are caller
//! values: `set_up` and `set_down` return them and the caller copies them to `Main`. `Draw` returns the draw calls in the
//! order vanilla makes them; the caller draws them with the texture `LOCK_ON_CURSOR_ASSET`.
//!
//! Vector2 and Color arithmetic follows XNA/Terraria in f32 with the same operation order (see the notes on
//! `vnorm`, `multiply_rgba` and `color_mul`). `AddInputSnapshotComponents` (495-538) lists the fields of `LockOn`; the
//! snapshot is not changed here.

use crate::input_state::InputState;
use crate::triggers::TriggersPack;

/// `LOCKON_RANGE` (LockOnHelper.cs 20).
pub const LOCKON_RANGE: f32 = 2000.0;
/// `LOCKON_HOLD_LIFETIME` (LockOnHelper.cs 22).
pub const LOCKON_HOLD_LIFETIME: i32 = 40;
/// The arrow display lifetime set with the hold lifetime (LockOnHelper.cs 137 and 217).
pub const LOCKON_ARROW_DISPLAY_LIFETIME: i32 = 30;
/// `TextureAssets.LockOnCursor` (AssetInitializer.cs 649).
pub const LOCK_ON_CURSOR_ASSET: &str = "Images\\UI\\LockOn_Cursor";

/// A 2D vector as XNA's `Vector2` (f32 components).
pub type Vec2 = (f32, f32);

/// `LockOnHelper.LockOnMode` (LockOnHelper.cs 13-18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockOnMode {
    FocusTarget,
    TargetClosest,
    ThreeDS,
}

/// The NPC fields the lock-on reads (`Main.npc[i]`). `position` is `NPC.position` (the top-left corner), `width` and
/// `height` are the NPC's size, and `ai0` is `ai[0]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LockOnNpc {
    pub active: bool,
    pub dont_take_damage: bool,
    pub friendly: bool,
    pub is_like_a_town_npc: bool,
    pub life: i32,
    pub immortal: bool,
    pub ai_style: i32,
    pub ai0: f32,
    pub position: Vec2,
    pub width: i32,
    pub height: i32,
    pub velocity: Vec2,
}

impl LockOnNpc {
    /// `Entity.Center`: `position + (width / 2f, height / 2f)`.
    pub fn center(&self) -> Vec2 {
        (self.position.0 + self.width as f32 / 2.0, self.position.1 + self.height as f32 / 2.0)
    }

    /// `NPC.Top` (Entity.cs 86): `position + (width / 2f, 0)`.
    pub fn top(&self) -> Vec2 {
        (self.position.0 + self.width as f32 / 2.0, self.position.1)
    }

    /// `Entity.Hitbox`: `new Rectangle((int)position.X, (int)position.Y, width, height)`.
    pub fn hitbox(&self) -> Rect {
        Rect { x: self.position.0 as i32, y: self.position.1 as i32, w: self.width, h: self.height }
    }

    /// `Entity.Distance(Other)` = `Vector2.Distance(Center, Other)` (Entity.cs 195).
    pub fn distance(&self, other: Vec2) -> f32 {
        vdist(self.center(), other)
    }

    /// `Entity.DirectionFrom(Source)` = `Vector2.Normalize(Center - Source)` (Entity.cs 210).
    pub fn direction_from(&self, source: Vec2) -> Vec2 {
        vnorm(vsub(self.center(), source))
    }
}

/// The local player's fields the lock-on reads (`Main.player[Main.myPlayer]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LockOnPlayer {
    /// `Player.Center`.
    pub center: Vec2,
    /// `Player.dead`.
    pub dead: bool,
    /// `Player.gravDir` (1 or -1).
    pub grav_dir: f32,
    /// `Player.inventory[Player.selectedItem].type`.
    pub held_item_type: i32,
}

impl LockOnPlayer {
    /// `Entity.DirectionTo(Destination)` = `Vector2.Normalize(Destination - Center)` (Entity.cs 205).
    pub fn direction_to(&self, destination: Vec2) -> Vec2 {
        vnorm(vsub(destination, self.center))
    }
}

/// A rectangle as XNA's `Rectangle` (integer edges; `right = x + w`, `bottom = y + h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn right(&self) -> i32 {
        self.x + self.w
    }

    fn bottom(&self) -> i32 {
        self.y + self.h
    }

    /// `Rectangle.Intersects(value)`: the strict overlap of the two rectangles.
    pub fn intersects(&self, value: &Rect) -> bool {
        value.x < self.right() && self.x < value.right() && value.y < self.bottom() && self.y < value.bottom()
    }
}

/// `Utils.CenteredRectangle(Vector2 center, Vector2 size)` (Utils.cs 961-964).
pub fn centered_rectangle(center: Vec2, size: Vec2) -> Rect {
    Rect {
        x: (center.0 - size.0 / 2.0) as i32,
        y: (center.1 - size.1 / 2.0) as i32,
        w: size.0 as i32,
        h: size.1 as i32,
    }
}

/// One draw call of `LockOnHelper.Draw` (`spriteBatch.Draw(texture, position, source, color, rotation, origin, scale,
/// SpriteEffects.None, 0)`). The texture is `LOCK_ON_CURSOR_ASSET`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LockOnDraw {
    pub position: Vec2,
    pub source: Rect,
    /// The XNA colour as RGBA bytes.
    pub color: [u8; 4],
    pub rotation: f32,
    pub origin: Vec2,
    pub scale: Vec2,
}

/// The caller's values. Every method is read at call time, as the C# reads the static it names.
pub trait LockOnEnv {
    /// `Main.npc` (`Main.maxNPCs` rows).
    fn npcs(&self) -> &[LockOnNpc];
    /// `Main.player[Main.myPlayer]`.
    fn player(&self) -> LockOnPlayer;
    /// `Main.MouseWorld`.
    fn mouse_world(&self) -> Vec2;
    /// `Main.MaxWorldViewSize`.
    fn max_world_view_size(&self) -> (i32, i32);
    /// `Main.screenPosition`.
    fn screen_position(&self) -> Vec2;
    /// `Main.screenHeight`.
    fn screen_height(&self) -> i32;
    /// `Main.gameMenu`.
    fn game_menu(&self) -> bool;
    /// `WorldGen.InWorld(x, y, fluff)`.
    fn in_world(&self, x: i32, y: i32, fluff: i32) -> bool;
    /// `WorldGen.SolidTile(x, y)`.
    fn solid_tile(&self, x: i32, y: i32) -> bool;
    /// `Collision.CanHit(a, 0, 0, b, 0, 0)` (zero-size bodies).
    fn can_hit(&self, a: Vec2, b: Vec2) -> bool;
    /// `Collision.CanHitLine(a, 0, 0, b, 0, 0)` (zero-size bodies).
    fn can_hit_line(&self, a: Vec2, b: Vec2) -> bool;
    /// `Lighting.GetSubLight(position)` as (x, y, z).
    fn sub_light(&self, position: Vec2) -> (f32, f32, f32);
    /// `NPC.GetNPCLocation(npc, seekHead: true, averageDirection: false, out index, out pos)`: the segment index and
    /// its position, or `None` when the function returns false.
    fn npc_location(&self, npc: i32) -> Option<(i32, Vec2)>;
    /// `ItemID.Sets.LockOnAimAbove[type]`.
    fn lock_on_aim_above(&self, item_type: i32) -> i32;
    /// `ItemID.Sets.LockOnAimCompensation[type]` (a nullable float set).
    fn lock_on_aim_compensation(&self, item_type: i32) -> Option<f32>;
    /// `ItemID.Sets.NeverLocksOn[type]`.
    fn never_locks_on(&self, item_type: i32) -> bool;
    /// `ItemID.Sets.LockOnIgnoresCollision[type]`.
    fn lock_on_ignores_collision(&self, item_type: i32) -> bool;
    /// `Main.OurFavoriteColor` as RGBA bytes.
    fn our_favorite_color(&self) -> [u8; 4];
    /// `Main.GlobalTimeWrappedHourly`.
    fn global_time_wrapped_hourly(&self) -> f32;
    /// `TextureAssets.LockOnCursor.Value.Width`.
    fn lock_on_cursor_width(&self) -> i32;
}

/// The lock-on state: the statics of `LockOnHelper`.
#[derive(Clone, Debug, PartialEq)]
pub struct LockOn {
    /// `UseMode` (default `ThreeDS`).
    pub use_mode: LockOnMode,
    /// `ForceUsability` (default false).
    pub force_usability: bool,
    enabled: bool,
    can_lock_on: bool,
    /// `_targets`: NPC indices in `Main.npc` order.
    targets: Vec<i32>,
    /// `_pickedTarget` (an index into `targets`; C# default 0, -1 when none).
    picked_target: i32,
    lifetime_counter: i32,
    lifetime_arrow_display: i32,
    three_ds_target: i32,
    target_closest_target: i32,
    /// `_drawProgress[maxNPCs, 2]`.
    draw_progress: Vec<[f32; 2]>,
}

impl LockOn {
    /// A fresh state for `max_npcs` NPC rows (`Main.maxNPCs`; the C# field defaults).
    pub fn new(max_npcs: usize) -> Self {
        LockOn {
            use_mode: LockOnMode::ThreeDS,
            force_usability: false,
            enabled: false,
            can_lock_on: false,
            targets: Vec::new(),
            picked_target: 0,
            lifetime_counter: 0,
            lifetime_arrow_display: 0,
            three_ds_target: -1,
            target_closest_target: -1,
            draw_progress: vec![[0.0, 0.0]; max_npcs],
        }
    }

    /// `(_lifeTimeCounter, _lifeTimeArrowDisplay)`, read by the probe E2 dump (probe_e2.rs).
    pub(crate) fn lifetimes(&self) -> (i32, i32) {
        (self.lifetime_counter, self.lifetime_arrow_display)
    }

    /// `LockOnHelper.Enabled`.
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// `_canLockOn` (set by `Update`).
    pub fn can_lock_on(&self) -> bool {
        self.can_lock_on
    }

    /// `_targets` (NPC indices).
    pub fn targets(&self) -> &[i32] {
        &self.targets
    }

    /// `_pickedTarget` (an index into `targets`).
    pub fn picked_target(&self) -> i32 {
        self.picked_target
    }

    /// `_threeDSTarget`.
    pub fn three_ds_target(&self) -> i32 {
        self.three_ds_target
    }

    /// `_targetClosestTarget`.
    pub fn target_closest_target(&self) -> i32 {
        self.target_closest_target
    }

    /// `LockOnHelper.AimedTarget` (148-157 of the property): the NPC index, or `None` when there is no target.
    pub fn aimed_target(&self) -> Option<i32> {
        if self.picked_target == -1 || self.targets.is_empty() {
            return None;
        }
        self.targets.get(self.picked_target as usize).copied()
    }

    /// `LockOnHelper.PredictedPosition` (LockOnHelper.cs 58-100): the aim point of the aimed target. `(0, 0)` with no
    /// target.
    pub fn predicted_position(&self, env: &dyn LockOnEnv) -> Vec2 {
        let Some(aimed) = self.aimed_target() else {
            return (0.0, 0.0);
        };
        let npcs = env.npcs();
        let aimed_npc = npcs[aimed as usize];
        let player = env.player();
        let mut vector = aimed_npc.center();
        if let Some((index, pos)) = env.npc_location(aimed) {
            vector = pos;
            let n = npcs[index as usize];
            // Main.npc[index].Distance(player.Center) / 2000f * velocity * 45f
            let k = n.distance(player.center) / 2000.0;
            vector.0 += n.velocity.0 * k * 45.0;
            vector.1 += n.velocity.1 * k * 45.0;
        }
        let item = player.held_item_type;
        // Aim above: up to `LockOnAimAbove` tiles, while the point is above y = 100 and the tile above is not solid.
        let mut num = env.lock_on_aim_above(item);
        while num > 0 && vector.1 > 100.0 {
            let tx = (vector.0 as i32) >> 4;
            let ty = ((vector.1 as i32) >> 4) - 4;
            if !env.in_world(tx, ty, 10) || env.solid_tile(tx, ty) {
                break;
            }
            vector.1 -= 16.0;
            num -= 1;
        }
        if let Some(comp) = env.lock_on_aim_compensation(item) {
            vector.1 -= (aimed_npc.height / 2) as f32;
            let v = vsub(vector, player.center);
            let mut v2 = vsafe_normalize(v, (0.0, 0.0));
            v2.1 -= 1.0;
            let mut num3 = vlen(v);
            num3 = ((num3 / 700.0) as f64).powf(2.0) as f32 * 700.0;
            vector.1 += v2.1 * num3 * comp * 1.0;
            vector.0 += (0.0 - v2.0) * num3 * comp * 1.0;
        }
        vector
    }

    /// `CycleUseModes` (LockOnHelper.cs 104-118): FocusTarget goes to TargetClosest; TargetClosest and ThreeDS go to
    /// each other.
    pub fn cycle_use_modes(&mut self) {
        self.use_mode = match self.use_mode {
            LockOnMode::FocusTarget => LockOnMode::TargetClosest,
            LockOnMode::TargetClosest => LockOnMode::ThreeDS,
            LockOnMode::ThreeDS => LockOnMode::TargetClosest,
        };
    }

    /// `CanUseLockonSystem` (179-186): `ForceUsability`, or the gamepad is in use.
    pub fn can_use_lockon_system(&self, state: &InputState) -> bool {
        if !self.force_usability {
            return state.using_gamepad();
        }
        true
    }

    /// `LockOnHelper.Update` (120-177), with the triggers and the input state of the tick.
    pub fn update(&mut self, triggers: &TriggersPack, state: &InputState, env: &dyn LockOnEnv) {
        self.can_lock_on = false;
        if !self.can_use_lockon_system(state) {
            self.set_active(false, env);
            return;
        }
        self.lifetime_arrow_display -= 1;
        if self.lifetime_arrow_display < 0 {
            self.lifetime_arrow_display = 0;
        }
        self.three_ds_target = self.find_most_viable_target(LockOnMode::ThreeDS, state, env);
        self.target_closest_target = self.find_most_viable_target(LockOnMode::TargetClosest, state, env);
        if triggers.just_pressed.lock_on() && !state.writing_text {
            self.lifetime_counter = LOCKON_HOLD_LIFETIME;
            self.lifetime_arrow_display = LOCKON_ARROW_DISPLAY_LIFETIME;
            self.handle_pressing(env);
        }
        if !self.enabled {
            return;
        }
        if self.use_mode == LockOnMode::FocusTarget && triggers.current.lock_on() {
            if self.lifetime_counter <= 0 {
                self.set_active(false, env);
                return;
            }
            self.lifetime_counter -= 1;
        }
        // The aimed target is read once here; the TargetClosest re-enable below does not update it (as in vanilla).
        let aimed = self.aimed_target();
        if !aimed.map_or(false, |i| valid_target(&env.npcs()[i as usize])) {
            self.set_active(false, env);
        }
        if self.use_mode == LockOnMode::TargetClosest {
            self.set_active(false, env);
            let on = self.can_enable(env);
            self.set_active(on, env);
        }
        if self.enabled {
            let player = env.player();
            let predicted = self.predicted_position(env);
            let item = player.held_item_type;
            // Vanilla evaluates `aimedTarget.Center` here; a null aimed target (possible after the TargetClosest
            // re-enable) would throw there. The port counts that test as false (see the status, open questions).
            let aimed_center = aimed.map(|i| env.npcs()[i as usize].center());
            let never = env.never_locks_on(item);
            if !never
                && (env.lock_on_ignores_collision(item)
                    || env.can_hit(player.center, predicted)
                    || env.can_hit_line(player.center, predicted)
                    || aimed_center.map_or(false, |c| env.can_hit(player.center, c) || env.can_hit_line(player.center, c)))
            {
                self.can_lock_on = true;
            }
        }
    }

    /// `SetUP` (188-195): while a lock is possible, the mouse moves to the aim point. Returns the `Main.mouseX` and
    /// `Main.mouseY` values to write, or `None`.
    pub fn set_up(&mut self, state: &mut InputState, env: &dyn LockOnEnv) -> Option<(i32, i32)> {
        if !self.can_lock_on {
            return None;
        }
        let predicted = self.predicted_position(env);
        let pos = reverse_gravity_support(vsub(predicted, env.screen_position()), 0.0, env);
        Some(set_lock_position(pos, state))
    }

    /// `SetDOWN` (197-203): while a lock was possible, the mouse position is restored. Returns the `Main` mouse values.
    pub fn set_down(&self, state: &mut InputState) -> Option<(i32, i32)> {
        if !self.can_lock_on {
            return None;
        }
        state.lock_on_uncache_position();
        Some((state.mouse_x, state.mouse_y))
    }

    /// `Toggle(forceOff)` (214-223).
    pub fn toggle(&mut self, force_off: bool, env: &dyn LockOnEnv) {
        self.lifetime_counter = LOCKON_HOLD_LIFETIME;
        self.lifetime_arrow_display = LOCKON_ARROW_DISPLAY_LIFETIME;
        self.handle_pressing(env);
        if force_off {
            self.enabled = false;
        }
    }

    /// `FindMostViableTarget` (225-244): the closest target of `context` for the current mouse, found with a fresh list
    /// and the active list put back afterwards. Returns -1 when the context is not the active mode.
    fn find_most_viable_target(&mut self, context: LockOnMode, state: &InputState, env: &dyn LockOnEnv) -> i32 {
        if self.use_mode != context || !self.can_use_lockon_system(state) {
            return -1;
        }
        let saved_targets = std::mem::take(&mut self.targets);
        let saved_picked = self.picked_target;
        self.picked_target = -1;
        let mouse = env.mouse_world();
        self.refresh_targets(mouse, LOCKON_RANGE, env);
        self.get_closest_target(mouse, env);
        let candidates = std::mem::replace(&mut self.targets, saved_targets);
        let candidate_picked = self.picked_target;
        self.picked_target = saved_picked;
        if candidate_picked >= 0 {
            candidates[candidate_picked as usize]
        } else {
            -1
        }
    }

    /// `HandlePressing` (246-271).
    fn handle_pressing(&mut self, env: &dyn LockOnEnv) {
        match self.use_mode {
            LockOnMode::TargetClosest => {
                let on = !self.enabled;
                self.set_active(on, env);
            }
            LockOnMode::ThreeDS => {
                if !self.enabled {
                    self.set_active(true, env);
                } else {
                    self.cycle_target_three_ds(env);
                }
            }
            LockOnMode::FocusTarget => {
                if !self.enabled {
                    self.set_active(true, env);
                } else {
                    self.cycle_target_focus(env);
                }
            }
        }
    }

    /// `_targets[_pickedTarget]` as the cycling functions read it (-1 when there is no picked entry; vanilla throws).
    fn targets_at_picked(&self) -> i32 {
        self.aimed_target().unwrap_or(-1)
    }

    /// `CycleTargetFocus` (273-291): the next target (by NPC index) after the current one, or off.
    fn cycle_target_focus(&mut self, env: &dyn LockOnEnv) {
        let num = self.targets_at_picked();
        self.refresh_targets(env.mouse_world(), LOCKON_RANGE, env);
        if self.targets.is_empty() || (self.targets.len() == 1 && num == self.targets[0]) {
            self.set_active(false, env);
            return;
        }
        self.picked_target = 0;
        for i in 0..self.targets.len() {
            if self.targets[i] > num {
                self.picked_target = i as i32;
                break;
            }
        }
    }

    /// `CycleTargetThreeDS` (293-302): the best target for the aim, or off when it is still the same one.
    fn cycle_target_three_ds(&mut self, env: &dyn LockOnEnv) {
        let num = self.targets_at_picked();
        self.refresh_targets(env.mouse_world(), LOCKON_RANGE, env);
        self.get_closest_target(env.mouse_world(), env);
        if self.targets.is_empty() || (self.targets.len() == 1 && num == self.targets[0]) || num == self.targets_at_picked() {
            self.set_active(false, env);
        }
    }

    /// `CanEnable` (304-311): the local player is alive.
    fn can_enable(&self, env: &dyn LockOnEnv) -> bool {
        !env.player().dead
    }

    /// `SetActive` (313-335).
    fn set_active(&mut self, on: bool, env: &dyn LockOnEnv) {
        if on {
            if self.can_enable(env) {
                let mouse = env.mouse_world();
                self.refresh_targets(mouse, LOCKON_RANGE, env);
                self.get_closest_target(mouse, env);
                if self.picked_target >= 0 {
                    self.enabled = true;
                }
            }
        } else {
            self.enabled = false;
            self.targets.clear();
            self.lifetime_counter = 0;
            self.three_ds_target = -1;
            self.target_closest_target = -1;
        }
    }

    /// `RefreshTargets` (337-351): the valid NPCs within `radius` of `position`, inside the view rectangle around the
    /// player, and lit (sub-light length over 3 at least 0.03).
    fn refresh_targets(&mut self, position: Vec2, radius: f32, env: &dyn LockOnEnv) {
        self.targets.clear();
        let player = env.player();
        let (w, h) = env.max_world_view_size();
        let rect = centered_rectangle(player.center, (w as f32, h as f32));
        for (i, n) in env.npcs().iter().enumerate() {
            if valid_target(n)
                && !(n.distance(position) > radius)
                && rect.intersects(&n.hitbox())
                && !(vlen3(env.sub_light(n.center())) / 3.0 < 0.03)
            {
                self.targets.push(i as i32);
            }
        }
    }

    /// `GetClosestTarget` (353-384): in ThreeDS mode the target most aligned with the aim direction; otherwise the one
    /// closest to `position`. Ties keep the earlier target.
    fn get_closest_target(&mut self, position: Vec2, env: &dyn LockOnEnv) {
        self.picked_target = -1;
        let mut num = -1.0f32;
        let npcs = env.npcs();
        if self.use_mode == LockOnMode::ThreeDS {
            let player = env.player();
            let center = player.center;
            let value = player.direction_to(env.mouse_world());
            for i in 0..self.targets.len() {
                let obj = npcs[self.targets[i] as usize];
                let num3 = vdot(obj.direction_from(center), value);
                if valid_target(&obj) && (self.picked_target == -1 || !(num3 <= num)) {
                    self.picked_target = i as i32;
                    num = num3;
                }
            }
            return;
        }
        for j in 0..self.targets.len() {
            let n = npcs[self.targets[j] as usize];
            if valid_target(&n) && (self.picked_target == -1 || !(n.distance(position) >= num)) {
                self.picked_target = j as i32;
                num = n.distance(position);
            }
        }
    }

    /// `Draw` (413-493): the layer 5 plate (the bar over an NPC's head, `_drawProgress[i, 0]`) and the rotating
    /// lock-on cursor around the picked target (`_drawProgress[i, 1]`). Returns the draw calls in vanilla's order.
    pub fn draw(&mut self, env: &dyn LockOnEnv) -> Vec<LockOnDraw> {
        let mut out = Vec::new();
        if env.game_menu() {
            return out;
        }
        let width = env.lock_on_cursor_width();
        let rect = Rect { x: 0, y: 0, w: width, h: 12 };
        let rect2 = Rect { x: 0, y: 16, w: width, h: 12 };
        let origin = (width as f32 / 2.0, 12.0 / 2.0);
        let mut t = multiply_rgba(env.our_favorite_color(), color_from_floats(0.75, 0.75, 0.75, 1.0));
        t[3] = 220;
        let mut t2 = env.our_favorite_color();
        t2[3] = 220;
        let gt = env.global_time_wrapped_hourly();
        let num = 0.94f32 + ((gt * (std::f32::consts::PI * 2.0)) as f64).sin() as f32 * 0.06;
        t2 = color_mul(t2, num);
        t = color_mul(t, num);
        std::mem::swap(&mut t, &mut t2);
        let color = multiply_rgba(t, color_from_floats(0.8, 0.8, 0.8, 0.8));
        let color2 = color;
        let player = env.player();
        let grav = player.grav_dir;
        let num2 = 1.0f32;
        let num3 = 0.1f32;
        let num4 = 0.8f32;
        // `num5` is declared outside the loop in vanilla and shrinks for small NPCs for every later NPC too.
        let mut num5 = 1.0f32;
        let num6 = 10.0f32;
        let num7 = 10.0f32;
        let aimed = self.aimed_target();
        let npcs = env.npcs();
        let sp = env.screen_position();
        for i in 0..self.draw_progress.len() {
            let ii = i as i32;
            let num8 = if aimed == Some(ii) {
                2
            } else if (self.use_mode == LockOnMode::ThreeDS && self.three_ds_target == ii)
                || (self.use_mode == LockOnMode::TargetClosest && self.target_closest_target == ii)
            {
                1
            } else {
                0
            };
            let dp = &mut self.draw_progress[i];
            dp[0] = clamp_f32(dp[0] + if num8 == 1 { num3 } else { 0.0 - num3 }, 0.0, 1.0);
            dp[1] = clamp_f32(dp[1] + if num8 == 2 { num3 } else { 0.0 - num3 }, 0.0, 1.0);
            let dp = *dp;
            let Some(n) = npcs.get(i) else {
                continue;
            };

            let num9 = dp[0];
            if num9 > 0.0 {
                let num10 = 1.0 - num9 * num9;
                let offset = (0.0 * grav, (0.0 - num7 - num10 * num6) * grav);
                let top = n.top();
                let pos = vsub((top.0 + offset.0, top.1 + offset.1), sp);
                let pos = reverse_gravity_support(pos, n.height as f32, env);
                let scale = (
                    0.58f32 * num2 * num4 * (1.0 + num9) / 2.0,
                    1.0f32 * num2 * num4 * (1.0 + num9) / 2.0,
                );
                out.push(LockOnDraw { position: pos, source: rect, color: color_mul(color, num9), rotation: 0.0, origin, scale });
                out.push(LockOnDraw {
                    position: pos,
                    source: rect2,
                    color: color_mul(color_mul(color2, num9), num9),
                    rotation: 0.0,
                    origin,
                    scale,
                });
            }

            let num11 = dp[1];
            if num11 > 0.0 {
                let mut num12 = n.width;
                if n.height > num12 {
                    num12 = n.height;
                }
                num12 += 20;
                if (num12 as f32) < 70.0 {
                    num5 *= num12 as f32 / 70.0;
                }
                let num13 = 3.0f32;
                let mut vector = n.center();
                if aimed == Some(ii) {
                    if let Some((_, pos2)) = env.npc_location(ii) {
                        vector = pos2;
                    }
                }
                for j in 0..3 {
                    let num14 = std::f32::consts::PI * 2.0 / num13 * j as f32 + gt * (std::f32::consts::PI * 2.0) * 0.25;
                    // Vector2(0, num12 / 2).RotatedBy(num14): the integer division of vanilla is kept.
                    let r = (num12 / 2) as f32;
                    let c = (num14 as f64).cos() as f32;
                    let s = (num14 as f64).sin() as f32;
                    let v2 = (0.0 * c - r * s, 0.0 * s + r * c);
                    let pos3 = (vector.0 + v2.0 - sp.0, vector.1 + v2.1 - sp.1);
                    let pos3 = reverse_gravity_support(pos3, 0.0, env);
                    let sign = if grav == 1.0 { 1.0f32 } else { -1.0 };
                    let rotation = num14 * sign + std::f32::consts::PI * (if grav == 1.0 { 1.0f32 } else { 0.0 });
                    let scale = (
                        0.58f32 * num2 * num5 * (1.0 + num11) / 2.0,
                        1.0f32 * num2 * num5 * (1.0 + num11) / 2.0,
                    );
                    out.push(LockOnDraw {
                        position: pos3,
                        source: rect,
                        color: color_mul(t, num11),
                        rotation,
                        origin,
                        scale,
                    });
                    out.push(LockOnDraw {
                        position: pos3,
                        source: rect2,
                        color: color_mul(color_mul(t2, num11), num11),
                        rotation,
                        origin,
                        scale,
                    });
                }
            }
        }
        out
    }
}

/// `valid_target` (LockOnHelper.cs 386-397).
pub fn valid_target(n: &LockOnNpc) -> bool {
    if !n.active || n.dont_take_damage || n.friendly || n.is_like_a_town_npc || n.life < 1 || n.immortal {
        return false;
    }
    if n.ai_style == 25 && n.ai0 == 0.0 {
        return false;
    }
    true
}

/// `SetLockPosition` (399-404): caches the mouse, then writes the aim point into it. Returns `Main.mouseX/Y`.
fn set_lock_position(position: Vec2, state: &mut InputState) -> (i32, i32) {
    state.lock_on_cache_position();
    state.mouse_x = position.0 as i32;
    state.mouse_y = position.1 as i32;
    (state.mouse_x, state.mouse_y)
}

/// `Main.ReverseGravitySupport(pos, height)` (Main.cs 3242-3250).
fn reverse_gravity_support(pos: Vec2, height: f32, env: &dyn LockOnEnv) -> Vec2 {
    if env.player().grav_dir != -1.0 {
        return pos;
    }
    (pos.0, env.screen_height() as f32 - pos.1 - height)
}

/// `MathHelper.Clamp(value, min, max)`.
fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
    if value < min {
        return min;
    }
    if value > max {
        return max;
    }
    value
}

/// `Vector2.Distance`: the root of the squared differences, in f32.
fn vdist(a: Vec2, b: Vec2) -> f32 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    (dx * dx + dy * dy).sqrt()
}

/// `Vector2.Length`.
fn vlen(a: Vec2) -> f32 {
    (a.0 * a.0 + a.1 * a.1).sqrt()
}

/// `Vector3.Length` of the sub-light.
fn vlen3(a: (f32, f32, f32)) -> f32 {
    (a.0 * a.0 + a.1 * a.1 + a.2 * a.2).sqrt()
}

/// `Vector2.Normalize`: the length is taken as the reciprocal and multiplied in (XNA's form; see the status for the
/// source note).
fn vnorm(a: Vec2) -> Vec2 {
    let f = (a.0 * a.0 + a.1 * a.1).sqrt();
    let f = 1.0f32 / f;
    (a.0 * f, a.1 * f)
}

/// `Utils.SafeNormalize(v, defaultValue)` (Utils.cs 1936-1943).
fn vsafe_normalize(a: Vec2, default: Vec2) -> Vec2 {
    if (a.0 == 0.0 && a.1 == 0.0) || a.0.is_nan() || a.1.is_nan() {
        return default;
    }
    vnorm(a)
}

fn vsub(a: Vec2, b: Vec2) -> Vec2 {
    (a.0 - b.0, a.1 - b.1)
}

fn vdot(a: Vec2, b: Vec2) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

/// `Color.MultiplyRGBA` (Utils.cs 2116): each channel is `(a * b) / 255f`, cast to a byte.
fn multiply_rgba(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    std::array::from_fn(|i| ((a[i] as i32 * b[i] as i32) as f32 / 255.0) as u8)
}

/// `new Color(r, g, b, a)` from floats: each channel is `value * 255`, cast to a byte.
fn color_from_floats(r: f32, g: f32, b: f32, a: f32) -> [u8; 4] {
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, (a * 255.0) as u8]
}

/// XNA's `Color * float`: each channel is its value times the factor, truncated and clamped to a byte.
fn color_mul(c: [u8; 4], f: f32) -> [u8; 4] {
    let m = |v: u8| ((v as f32 * f) as i32).clamp(0, 255) as u8;
    [m(c[0]), m(c[1]), m(c[2]), m(c[3])]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::InputMode;

    /// A caller with a fixed world: every NPC is in the view and lit, the tiles are open, the collision hits.
    struct Mock {
        npcs: Vec<LockOnNpc>,
        player: LockOnPlayer,
        mouse: Vec2,
        screen: Vec2,
        screen_h: i32,
        menu: bool,
        solid: bool,
        hit: bool,
        hit_line: bool,
        light: (f32, f32, f32),
        loc: Vec<Option<(i32, Vec2)>>,
        aim_above: i32,
        comp: Option<f32>,
        ignores: bool,
        never: bool,
        fav: [u8; 4],
        time: f32,
        cursor_w: i32,
        view: (i32, i32),
    }

    impl Mock {
        fn new(npcs: Vec<LockOnNpc>, player_center: Vec2) -> Self {
            Mock {
                npcs,
                player: LockOnPlayer { center: player_center, dead: false, grav_dir: 1.0, held_item_type: 0 },
                mouse: (600.0, 300.0),
                screen: (0.0, 0.0),
                screen_h: 600,
                menu: false,
                solid: false,
                hit: true,
                hit_line: false,
                light: (1.0, 1.0, 1.0),
                loc: Vec::new(),
                aim_above: 0,
                comp: None,
                ignores: false,
                never: false,
                fav: [100, 150, 200, 255],
                time: 0.0,
                cursor_w: 40,
                view: (1920, 1080),
            }
        }
    }

    impl LockOnEnv for Mock {
        fn npcs(&self) -> &[LockOnNpc] {
            &self.npcs
        }
        fn player(&self) -> LockOnPlayer {
            self.player
        }
        fn mouse_world(&self) -> Vec2 {
            self.mouse
        }
        fn max_world_view_size(&self) -> (i32, i32) {
            self.view
        }
        fn screen_position(&self) -> Vec2 {
            self.screen
        }
        fn screen_height(&self) -> i32 {
            self.screen_h
        }
        fn game_menu(&self) -> bool {
            self.menu
        }
        fn in_world(&self, _x: i32, _y: i32, _fluff: i32) -> bool {
            true
        }
        fn solid_tile(&self, _x: i32, _y: i32) -> bool {
            self.solid
        }
        fn can_hit(&self, _a: Vec2, _b: Vec2) -> bool {
            self.hit
        }
        fn can_hit_line(&self, _a: Vec2, _b: Vec2) -> bool {
            self.hit_line
        }
        fn sub_light(&self, _position: Vec2) -> (f32, f32, f32) {
            self.light
        }
        fn npc_location(&self, npc: i32) -> Option<(i32, Vec2)> {
            self.loc.get(npc as usize).copied().flatten()
        }
        fn lock_on_aim_above(&self, _item_type: i32) -> i32 {
            self.aim_above
        }
        fn lock_on_aim_compensation(&self, _item_type: i32) -> Option<f32> {
            self.comp
        }
        fn never_locks_on(&self, _item_type: i32) -> bool {
            self.never
        }
        fn lock_on_ignores_collision(&self, _item_type: i32) -> bool {
            self.ignores
        }
        fn our_favorite_color(&self) -> [u8; 4] {
            self.fav
        }
        fn global_time_wrapped_hourly(&self) -> f32 {
            self.time
        }
        fn lock_on_cursor_width(&self) -> i32 {
            self.cursor_w
        }
    }

    /// An NPC whose centre is `center` (20 by 20, so `position = center - 10`).
    fn npc(center: Vec2) -> LockOnNpc {
        LockOnNpc {
            active: true,
            life: 100,
            position: (center.0 - 10.0, center.1 - 10.0),
            width: 20,
            height: 20,
            ..Default::default()
        }
    }

    /// Layout A: three NPCs in a row. Indices 0, 1, 2 (centres (500,300), (720,300), (900,300)).
    fn layout_row() -> Vec<LockOnNpc> {
        vec![npc((500.0, 300.0)), npc((720.0, 300.0)), npc((900.0, 300.0))]
    }

    /// Layout B: a scattered set. Indices 0, 1, 2 (centres (560,300), (600,200), (300,450)).
    fn layout_scattered() -> Vec<LockOnNpc> {
        vec![npc((560.0, 300.0)), npc((600.0, 200.0)), npc((300.0, 450.0))]
    }

    /// Layout C: a town NPC (0, excluded), a valid NPC (1, centre (650,300)), a dead one (2, life 0, excluded), one out
    /// of range (3, centre (3000,300), excluded) and a valid one (4, centre (560,380)).
    fn layout_mixed() -> Vec<LockOnNpc> {
        let mut town = npc((600.0, 310.0));
        town.is_like_a_town_npc = true;
        let mut dead = npc((100.0, 300.0));
        dead.life = 0;
        vec![town, npc((650.0, 300.0)), dead, npc((3000.0, 300.0)), npc((560.0, 380.0))]
    }

    /// The target `refresh_targets` + `get_closest_target` choose for `mode` (the same two calls `SetActive` makes).
    fn pick(npcs: Vec<LockOnNpc>, player: Vec2, mode: LockOnMode) -> Option<i32> {
        let m = Mock::new(npcs, player);
        let mut lock = LockOn::new(m.npcs.len());
        lock.use_mode = mode;
        let mouse = m.mouse_world();
        lock.refresh_targets(mouse, LOCKON_RANGE, &m);
        lock.get_closest_target(mouse, &m);
        lock.aimed_target()
    }

    #[test]
    fn target_choice_three_ds_and_closest_over_three_layouts_and_three_positions() {
        // Mouse at (600,300) in every case. ThreeDS: the target whose direction from the player is closest to the
        // direction to the mouse (Dot, LockOnHelper.cs 357-372, first wins ties). Closest: the nearest to the mouse
        // (353-384). Hand derivations:
        // Row, P1 (400,400): aim (200,-100) at -26.6 deg; a (100,-100) -45 (diff 18.4), b (320,-100) -17.4 (diff 9.2),
        //   c (500,-100) -11.3 (diff 15.3) -> b (1). Closest a (dist 100).
        // Row, P2 (700,100): aim (-100,200) at 116.6; a diff 8.3? no: a (-200,200) 135 (diff 18.4), b (20,200) 84.3 (32.3),
        //   c (200,200) 45 (71.6) -> a (0). Closest a.
        // Row, P3 (600,600): aim (0,-300) at -90; a (-100,-300) -108.4 (18.4), b (120,-300) -68.2 (21.8) -> a (0).
        let row = layout_row();
        assert_eq!(pick(row.clone(), (400.0, 400.0), LockOnMode::ThreeDS), Some(1));
        assert_eq!(pick(row.clone(), (700.0, 100.0), LockOnMode::ThreeDS), Some(0));
        assert_eq!(pick(row.clone(), (600.0, 600.0), LockOnMode::ThreeDS), Some(0));
        for p in [(400.0, 400.0), (700.0, 100.0), (600.0, 600.0)] {
            assert_eq!(pick(row.clone(), p, LockOnMode::TargetClosest), Some(0));
        }
        // Scattered, P1 (400,400): a (160,-100) -32.0 (diff 5.4) wins -> 0. P2 (700,100): a (-140,200) 124.9 (diff 8.3),
        //   b 135 (18.4), c 138.8 (22.2) -> 0. P3 (600,500): aim (0,-200) at -90; b (0,-300) -90 (diff 0) -> 1.
        // Closest: a (dist 40) for all.
        let sc = layout_scattered();
        assert_eq!(pick(sc.clone(), (400.0, 400.0), LockOnMode::ThreeDS), Some(0));
        assert_eq!(pick(sc.clone(), (700.0, 100.0), LockOnMode::ThreeDS), Some(0));
        assert_eq!(pick(sc.clone(), (600.0, 500.0), LockOnMode::ThreeDS), Some(1));
        for p in [(400.0, 400.0), (700.0, 100.0), (600.0, 500.0)] {
            assert_eq!(pick(sc.clone(), p, LockOnMode::TargetClosest), Some(0));
        }
        // Mixed: valid targets are 1 and 4 only (targets list [1, 4]). P1 (400,300): e (1,0) dot 1.0, h cos 0.89 -> 1.
        // P2 (560,450): e (90,-150) cos 0.9615, h (0,-70) cos 0.9664 -> 4. P3 (300,100): e (350,200) cos 0.9974,
        // h (260,280) cos 0.9725 -> 1. Closest: e (dist 50).
        let mx = layout_mixed();
        assert_eq!(pick(mx.clone(), (400.0, 300.0), LockOnMode::ThreeDS), Some(1));
        assert_eq!(pick(mx.clone(), (560.0, 450.0), LockOnMode::ThreeDS), Some(4));
        assert_eq!(pick(mx.clone(), (300.0, 100.0), LockOnMode::ThreeDS), Some(1));
        for p in [(400.0, 300.0), (560.0, 450.0), (300.0, 100.0)] {
            assert_eq!(pick(mx.clone(), p, LockOnMode::TargetClosest), Some(1));
        }
    }

    #[test]
    fn mixed_layout_targets_list_keeps_only_valid_npcs_in_range() {
        let m = Mock::new(layout_mixed(), (560.0, 450.0));
        let mut lock = LockOn::new(5);
        lock.refresh_targets(m.mouse, LOCKON_RANGE, &m);
        assert_eq!(lock.targets(), &[1, 4]);
        // Unlit NPCs (sub-light length over 3 below 0.03) are not targets either.
        let mut dark = Mock::new(layout_row(), (400.0, 400.0));
        dark.light = (0.0, 0.0, 0.0);
        lock.refresh_targets(dark.mouse, LOCKON_RANGE, &dark);
        assert!(lock.targets().is_empty());
    }

    #[test]
    fn valid_target_rules() {
        let mut n = npc((0.0, 0.0));
        assert!(valid_target(&n));
        n.ai_style = 25;
        assert!(!valid_target(&n), "aiStyle 25 with ai[0] == 0 is not a target");
        n.ai0 = 1.0;
        assert!(valid_target(&n));
        n.immortal = true;
        assert!(!valid_target(&n));
    }

    #[test]
    fn handle_pressing_threedS_selects_then_cycles_off() {
        let m = Mock::new(layout_row(), (400.0, 400.0));
        let mut lock = LockOn::new(3);
        lock.use_mode = LockOnMode::ThreeDS;
        lock.handle_pressing(&m);
        assert!(lock.enabled());
        assert_eq!(lock.aimed_target(), Some(1), "the ThreeDS best (row, P1)");
        // The second press finds the same best target, so the lock goes off.
        lock.handle_pressing(&m);
        assert!(!lock.enabled());
        assert!(lock.targets().is_empty());
    }

    #[test]
    fn handle_pressing_focus_cycles_to_the_next_npc_index() {
        let m = Mock::new(layout_row(), (400.0, 400.0));
        let mut lock = LockOn::new(3);
        lock.use_mode = LockOnMode::FocusTarget;
        lock.handle_pressing(&m);
        assert!(lock.enabled());
        assert_eq!(lock.aimed_target(), Some(0), "focus starts at the closest to the mouse (a)");
        // CycleTargetFocus: the first target with an index above 0 (b).
        lock.handle_pressing(&m);
        assert!(lock.enabled());
        assert_eq!(lock.aimed_target(), Some(1));
    }

    #[test]
    fn handle_pressing_target_closest_toggles() {
        let m = Mock::new(layout_row(), (400.0, 400.0));
        let mut lock = LockOn::new(3);
        lock.use_mode = LockOnMode::TargetClosest;
        lock.handle_pressing(&m);
        assert!(lock.enabled());
        assert_eq!(lock.aimed_target(), Some(0));
        lock.handle_pressing(&m);
        assert!(!lock.enabled());
    }

    #[test]
    fn cycle_use_modes_order() {
        let mut lock = LockOn::new(1);
        assert_eq!(lock.use_mode, LockOnMode::ThreeDS);
        lock.cycle_use_modes();
        assert_eq!(lock.use_mode, LockOnMode::TargetClosest);
        lock.cycle_use_modes();
        assert_eq!(lock.use_mode, LockOnMode::ThreeDS);
        lock.use_mode = LockOnMode::FocusTarget;
        lock.cycle_use_modes();
        assert_eq!(lock.use_mode, LockOnMode::TargetClosest);
    }

    #[test]
    fn update_hold_time_in_focus_mode() {
        let mut m = Mock::new(layout_row(), (400.0, 400.0));
        m.hit = true;
        let mut state = InputState::new();
        state.input_mode = InputMode::XBoxGamepad;
        let mut tp = TriggersPack::new();
        tp.initialize();
        let mut lock = LockOn::new(3);
        lock.use_mode = LockOnMode::FocusTarget;
        // The press (just pressed) sets the lifetime to 40 and enables the lock.
        tp.just_pressed.set_lock_on(true);
        tp.current.set_lock_on(true);
        lock.update(&tp, &state, &m);
        assert!(lock.enabled());
        tp.just_pressed.set_lock_on(false);
        // The press tick also takes one from the lifetime (Update 147-151 runs after HandlePressing): 40 -> 39.
        // Held ticks take one each: 39 -> 0 over 39 ticks; the next held tick sees 0 and switches the lock off.
        for _ in 0..39 {
            lock.update(&tp, &state, &m);
        }
        assert!(lock.enabled(), "still on while the lifetime is above 0");
        lock.update(&tp, &state, &m);
        assert!(!lock.enabled(), "off on the first held tick at lifetime 0 (the 41st tick)");
    }

    #[test]
    fn update_requires_the_gamepad_and_sets_can_lock_on() {
        let m = Mock::new(layout_row(), (400.0, 400.0));
        let mut state = InputState::new();
        let mut tp = TriggersPack::new();
        tp.initialize();
        tp.just_pressed.set_lock_on(true);
        let mut lock = LockOn::new(3);
        // Keyboard: the system is not usable, nothing is enabled.
        lock.update(&tp, &state, &m);
        assert!(!lock.enabled());
        state.input_mode = InputMode::XBoxGamepad;
        // Gamepad: the press enables; the hit test passes, so the lock can be applied.
        lock.update(&tp, &state, &m);
        assert!(lock.enabled());
        assert!(lock.can_lock_on());
        // Neither line of sight: no lock applied, unless the item ignores collision.
        let mut blocked = Mock::new(layout_row(), (400.0, 400.0));
        blocked.hit = false;
        blocked.hit_line = false;
        let mut lock2 = LockOn::new(3);
        tp.just_pressed.set_lock_on(false);
        tp.just_pressed.set_lock_on(true);
        lock2.update(&tp, &state, &blocked);
        assert!(lock2.enabled());
        assert!(!lock2.can_lock_on());
        // The press is still held in the triggers, so clear it before the next tick (a second press would switch off).
        tp.just_pressed.set_lock_on(false);
        blocked.ignores = true;
        lock2.update(&tp, &state, &blocked);
        assert!(lock2.can_lock_on());
        // NeverLocksOn: never.
        blocked.never = true;
        lock2.update(&tp, &state, &blocked);
        assert!(!lock2.can_lock_on());
    }

    #[test]
    fn predicted_position_plain_centre() {
        let m = Mock::new(layout_row(), (400.0, 400.0));
        let mut lock = LockOn::new(3);
        lock.targets = vec![0];
        lock.picked_target = 0;
        assert_eq!(lock.predicted_position(&m), (500.0, 300.0));
    }

    #[test]
    fn predicted_position_aim_above_two_tiles() {
        // LockOnAimAbove 2: the point moves up 16 units twice (y 300 -> 284 -> 268); the tiles are open.
        let mut m = Mock::new(vec![npc((500.0, 300.0))], (400.0, 400.0));
        m.aim_above = 2;
        let mut lock = LockOn::new(1);
        lock.targets = vec![0];
        lock.picked_target = 0;
        assert_eq!(lock.predicted_position(&m), (500.0, 268.0));
        // A solid tile stops the climb at once.
        m.solid = true;
        assert_eq!(lock.predicted_position(&m), (500.0, 300.0));
    }

    #[test]
    fn predicted_position_compensation_by_hand() {
        // Target (500,300), 20 high: y -= 20/2 -> (500,290). v = (100,-110), |v| = 148.66, unit (0.67267,-0.73994),
        // unit.y -= 1 -> -1.73994. num3 = (148.66/700)^2 * 700 = 31.5715. y += -1.73994 * 31.5715 = -54.93 -> 235.07;
        // x += -0.67267 * 31.5715 = -21.24 -> 478.76.
        let mut m = Mock::new(vec![npc((500.0, 300.0))], (400.0, 400.0));
        m.comp = Some(1.0);
        let mut lock = LockOn::new(1);
        lock.targets = vec![0];
        lock.picked_target = 0;
        let p = lock.predicted_position(&m);
        assert!((p.0 - 478.76).abs() < 0.05, "x {}", p.0);
        assert!((p.1 - 235.07).abs() < 0.05, "y {}", p.1);
    }

    #[test]
    fn predicted_position_seek_head_with_velocity() {
        // The segment at (500,300) with velocity (0,10); distance to the player centre (400,400) is 141.42.
        // y += 10 * (141.42 / 2000) * 45 = 31.82 -> (500, 331.82).
        let mut n = npc((500.0, 300.0));
        n.velocity = (0.0, 10.0);
        let mut m = Mock::new(vec![n], (400.0, 400.0));
        m.loc = vec![Some((0, (500.0, 300.0)))];
        let mut lock = LockOn::new(1);
        lock.targets = vec![0];
        lock.picked_target = 0;
        let p = lock.predicted_position(&m);
        assert!((p.0 - 500.0).abs() < 1e-4);
        assert!((p.1 - 331.82).abs() < 0.01, "y {}", p.1);
    }

    #[test]
    fn set_up_and_set_down_move_and_restore_the_mouse() {
        let m = Mock {
            screen: (100.0, 50.0),
            ..Mock::new(layout_row(), (400.0, 400.0))
        };
        let mut state = InputState::new();
        state.input_mode = InputMode::XBoxGamepad;
        state.mouse_x = 123;
        state.mouse_y = 77;
        let mut tp = TriggersPack::new();
        tp.initialize();
        tp.just_pressed.set_lock_on(true);
        let mut lock = LockOn::new(3);
        lock.use_mode = LockOnMode::ThreeDS;
        lock.update(&tp, &state, &m);
        assert!(lock.can_lock_on());
        // Aim at the best target b (centre (720,300)); the screen position (100,50) is taken off: (620,250).
        assert_eq!(lock.set_up(&mut state, &m), Some((620, 250)));
        assert_eq!((state.mouse_x, state.mouse_y), (620, 250));
        assert_eq!(lock.set_down(&mut state), Some((123, 77)));
        assert_eq!((state.mouse_x, state.mouse_y), (123, 77));
        // Without a lock, neither touches the mouse.
        let mut idle = LockOn::new(3);
        assert_eq!(idle.set_up(&mut state, &m), None);
        assert_eq!(idle.set_down(&mut state), None);
    }

    #[test]
    fn set_up_flips_y_when_gravity_is_reversed() {
        let mut m = Mock::new(layout_row(), (400.0, 400.0));
        m.player.grav_dir = -1.0;
        m.screen = (0.0, 0.0);
        let mut lock = LockOn::new(3);
        lock.targets = vec![1];
        lock.picked_target = 0;
        lock.can_lock_on = true;
        let mut state = InputState::new();
        // Predicted (720,300) -> y = 600 - 300 = 300 (screenHeight 600).
        assert_eq!(lock.set_up(&mut state, &m), Some((720, 300)));
    }

    #[test]
    fn draw_one_target_values() {
        // One NPC at (500,300), 20x20, the picked target, the plate progress 0, the cursor progress 0.1.
        // num8 = 2 -> progress[1] = 0.1, progress[0] stays 0: no plate, three rings of two draws each.
        // Texture width 40: source (0,0,40,12) and (0,16,40,12), origin (20,6).
        // Colours: fav (100,150,200), x0.75 -> (74,112,149) (A 220); x0.94 -> swapped to t = (94,141,188,206);
        // MultiplyRGBA 0.8 -> (75,112,150,164); x0.1 -> (9,14,18,20) for the ring rect.
        // num5 = 40/70 = 0.5714; scale = (0.58 * 0.5714 * 1.1 / 2, 0.5714 * 1.1 / 2) = (0.18229, 0.31429).
        // Ring j = 0: angle 0, vector2 (0,20) -> position (500,320), rotation pi.
        // Ring j = 1: angle 2pi/3, vector2 (-17.32,-10) -> (482.68,290), rotation 2pi/3 + pi.
        // Ring j = 2: angle 4pi/3, vector2 (17.32,-10) -> (517.32,290), rotation 4pi/3 + pi.
        let m = Mock::new(vec![npc((500.0, 300.0))], (400.0, 400.0));
        let mut lock = LockOn::new(1);
        lock.targets = vec![0];
        lock.picked_target = 0;
        lock.enabled = true;
        let out = lock.draw(&m);
        assert_eq!(out.len(), 6);
        let first = out[0];
        assert_eq!(first.source, Rect { x: 0, y: 0, w: 40, h: 12 });
        assert_eq!(out[1].source, Rect { x: 0, y: 16, w: 40, h: 12 });
        assert_eq!(first.color, [9, 14, 18, 20]);
        assert_eq!(first.origin, (20.0, 6.0));
        assert!((first.position.0 - 500.0).abs() < 1e-3 && (first.position.1 - 320.0).abs() < 1e-3);
        assert!((first.rotation - std::f32::consts::PI).abs() < 1e-5);
        assert!((first.scale.0 - 0.18229).abs() < 1e-4, "sx {}", first.scale.0);
        assert!((first.scale.1 - 0.31429).abs() < 1e-4, "sy {}", first.scale.1);
        let second = out[2];
        assert!((second.position.0 - 482.6795).abs() < 1e-2 && (second.position.1 - 290.0).abs() < 1e-2);
        let third = out[4];
        assert!((third.position.0 - 517.3205).abs() < 1e-2 && (third.position.1 - 290.0).abs() < 1e-2);
        assert!((third.rotation - (4.0 * std::f32::consts::PI / 3.0 + std::f32::consts::PI)).abs() < 1e-4);
        // The progress moved up by 0.1 for the picked target and nowhere else.
        assert!((lock.draw_progress[0][1] - 0.1).abs() < 1e-6);
        assert_eq!(lock.draw_progress[0][0], 0.0);
    }

    #[test]
    fn draw_nothing_in_a_menu() {
        let mut m = Mock::new(vec![npc((500.0, 300.0))], (400.0, 400.0));
        m.menu = true;
        let mut lock = LockOn::new(1);
        lock.targets = vec![0];
        lock.picked_target = 0;
        assert!(lock.draw(&m).is_empty());
    }

}
