//! Plan 69 (7e3): the player's body layers (vanilla `DataStructures/PlayerDrawLayers.cs`, the body functions) as
//! literal ports. Each layer appends `DrawData` to `BodyDraw::cache` in vanilla's order, with vanilla's float operations,
//! so the quads equal the probe's `{"buf"}` records bit for bit (the checker, `examples/player_drawset_check.rs`).
//!
//! The set `BodyDraw` holds the fields of `PlayerDrawSet` the body layers read and write: the `BoringSetup` back half
//! (`playerEffect`, the vectors, the hide flags, the glow block: PlayerDrawSet.cs 440-812) and the `drawPlayer` inputs.
//! `Main.rand` (the draw-time jitter of `DrawCompositeArmorPiece`) is the environment's `UnifiedRandom`.
//!
//! Not ported here, and recorded as not comparable where a state reaches them (`BodyDraw::unported`):
//! chicken bones and the stealth glows (251, 259), and `DrawSittingLegs` (a sitting player; the sweep's sitting states are counted in the report).

use crate::armor_framing::HANDON_COUNT;
use crate::npc_draw_boss::random_int;
use crate::player_colour::{get_immune_alpha_pure, multiply, Rgba, TRANSPARENT, WHITE};
use crate::player_composite::CompositeData;
use crate::player_drawset::CopiedIds;
use crate::player_quad::{DrawData, Tex, FLIP_H, FLIP_V};
use terraria_rs::unified_random::UnifiedRandom;

/// `Main.OffsetsPlayerHeadgear` (vanilla Main.cs 530-551): the x is 0 in every row, the y is 2, 0 or 2 by row.
pub(crate) const OFFSETS_PLAYER_HEADGEAR_Y: [f32; 20] = [2., 2., 2., 2., 2., 2., 2., 0., 0., 0., 2., 2., 2., 2., 0., 0., 0., 2., 2., 2.];

/// The leg ids whose pants override the leg sheet (`ShouldOverrideLegs_CheckPants`).
const OVERRIDE_LEG_IDS: [i32; 11] = [55, 63, 67, 106, 138, 140, 143, 217, 222, 226, 228];

/// The environment of the body layers: the screen position (`Main.screenPosition`), the texture sizes by asset path (the
/// client's assets; the checker's record), and `Main.rand` (the client's own stream; the checker seeds it per state).
/// The inputs of `DrawPlayer_Head_GetTVScreen` (PlayerDrawLayers.cs 2516): the server's values (snapshot version 17).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TvInputs {
    pub stat_life: i32,
    pub stat_life_max: i32,
    pub wet: bool,
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub zone_graveyard: bool,
    pub town_npcs: i32,
    pub any_danger: bool,
    pub lantern_up: bool,
    pub party_up: bool,
}

pub struct BodyEnv<'a> {
    pub screen: [f32; 2],
    pub size: &'a dyn Fn(&str) -> (i32, i32),
    pub rand: &'a mut UnifiedRandom,
    /// `Main.GlobalTimeWrappedHourly` (the server's world clock, `WorldSnap`): the head 265 hats' flicker.
    pub global_time: f32,
    /// `Main.WindForVisuals` (= `Main.windSpeedCurrent`, the snapshot's `world.wind_speed`; a server world value).
    pub wind: f32,
    /// `Main.liquidAlpha` (the liquid colours of the mount 12's fishron, `Colors.CurrentLiquidColor`): the presentation's settled
    /// blend weights, 15 styles (the caller's light state; the probe's own values in the checker).
    pub liquid_alpha: [f32; 15],
    /// `Main.timeForVisualEffects` (a double; the server's `WorldSnap::time_for_visual_effects`): the glitter of the
    /// shimmer strips (`LiquidRenderer.GetShimmerGlitterColor`, front 12 and back 36).
    pub time_for_visual_effects: f64,
    /// `Main.mouseTextColor` (the server's `WorldSnap::mouse_text_color`, version 32): the CTG gems and the armour tints.
    pub mouse_text_color: i32,
    /// The dust slots of the shampoo layer (`Main.dust`, 7e8-s3); `None` where the caller keeps no pool.
    pub dust: Option<&'a mut (dyn crate::player_shampoo::BodyDust + 'a)>,
    /// The raw light vector at a tile (`ILightingEngine.GetColor`, before the brightness), the caller's light map: the
    /// sample of 38_EyebrellaCloud, the mount-54 eyelid and 21_Head babyBird (plan 69, 7e8-s4). `None`: those layers are
    /// not drawn and record why.
    pub light: Option<&'a dyn Fn(i32, i32) -> [f32; 3]>,
    /// The colours of `BoringSetup` take the light at the player's tiles (`Lighting.GetColorClamped`, PlayerDrawSet.cs 442-455): the
    /// live world draw. Off (the probe checks, the windows' figures): the samples are white, as the record has them.
    pub lit_colours: bool,
    pub extra: BodyExtra,
}

/// What the layers read beyond the player's row (plan 80, V-8).
#[derive(Clone, Copy, Debug, Default)]
pub struct BodyExtra {
    /// Updates of the shared item animations (`Main.itemAnimations`).
    pub item_ticks: u64,
    /// `DateTime.Now.Millisecond % 800 / 200`.
    pub balloon_frame: i32,
    /// `ai[1]` of the scythe (projectile 1040) in his hands.
    pub scythe: f32,
    /// `Player.shadowPos` (wings 38).
    pub shadow_pos: [[f32; 2]; 3],
    /// `BodyFrameIndex` of the advanced shadows (wings 45).
    pub shadow_frames: [u8; 31],
    /// `Player.beard`.
    pub beard: i32,
    /// What his buffs do to his colours.
    pub tint: Option<crate::player_buffs::BuffTint>,
    /// He plays in the credits (`socialIgnoreLight`): `opacityForAnimation`.
    pub on_stage: Option<f32>,
}

/// `drawinfo.drawPlayer.GetImmuneAlpha(LiquidRenderer.GetShimmerGlitterColor(top: true, i / 16, 0), shadow)`, then times
/// `colorArmorBody.A / 255`: one glitter quad's colour of the front 12 (PlayerDrawLayers.cs 3942, 3986) and back 36 (646).
pub(crate) fn glitter_strip_colour(b: &BodyDraw, env: &BodyEnv, i: i32) -> Rgba {
    let g = trs_world::draw::liquid::shimmer_glitter_color_at(true, i as f32 / 16f32, 0f32, env.time_for_visual_effects);
    let c = super::player_colour::get_immune_alpha(Rgba { r: g[0], g: g[1], b: g[2], a: g[3] }, b.immune_alpha, b.shimmer_transparency, b.shadow);
    super::player_colour::multiply(c, b.color_armor_body.a as f32 / 255f32)
}

/// `Color` packed as vanilla's `PackedValue` (R | G << 8 | B << 16 | A << 24).
pub fn packed(c: Rgba) -> u32 {
    c.r as u32 | (c.g as u32) << 8 | (c.b as u32) << 16 | (c.a as u32) << 24
}

/// `Color.A` as the glow block writes it (`new Color(v, v, v, 0)` etc.).
fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

/// The `CopiedIds` and colours the body layers read, plus the `PlayerDrawSet` fields of the body. See the module doc.
pub struct BodyDraw {
    /// `drawinfo.Position` (the front section's position; `torsoOffset` is added and taken back during the layers).
    pub position: [f32; 2],
    pub torso_offset: f32,
    pub shadow: f32,
    pub skin_var: i32,
    /// The player's ids (`drawPlayer.head`, `body`, `legs`, `coat`, `handoff`, `shoe`) and facing.
    pub head: i32,
    pub body: i32,
    pub legs: i32,
    pub coat: i32,
    pub handoff: i32,
    pub handon: i32,
    pub waist: i32,
    /// The bladed glove (7e5-s6c): its inputs, `ItemLocation`, `itemAnimation`, the held item's `holdStyle`.
    pub glove: super::player_drawset::GloveInput,
    /// The visual held item's `useStyle` and `holdStyle` (`PlayerDrawSet.heldItem`), and the layer's weapon draw order (7e6-a).
    pub held_use_style: i32,
    pub held_hold_style: i32,
    pub weapon_draw_order: super::player_drawset::WeaponDrawOrder,
    pub item_location: [f32; 2],
    pub item_animation: i32,
    pub hold_hold_style: i32,
    pub shoe: i32,
    pub balloon_front: i32,
    pub direction: i32,
    pub grav_dir: f32,
    pub male: bool,
    pub width: i32,
    pub height: i32,
    pub body_frame: [i32; 4],
    pub leg_frame: [i32; 4],
    /// `bodyPosition`, `legPosition` after BoringSetup's y rule.
    pub body_position: [f32; 2],
    pub leg_position: [f32; 2],
    pub body_rotation: f32,
    pub leg_rotation: f32,
    /// `playerEffect` (SpriteEffects bits: `FLIP_H` 1, `FLIP_V` 2).
    pub player_effect: u8,
    pub body_vect: [f32; 2],
    pub leg_vect: [f32; 2],
    pub invis: bool,
    pub dead: bool,
    pub has_floating_tube: bool,
    pub drawing_football: bool,
    pub misc_counter: i32,
    /// Version 20 (7e5-s2): `wings`, `wingFrame`, `ShouldDrawWingsThatAreAlwaysAnimated()`, `grappling[0]` and the velocity.
    pub wings: i32,
    pub wing_frame: i32,
    pub wings_always_animated: bool,
    pub grappling0: i32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    /// Version 27 (7e6-b): the carpet, stool, pulley and webbed/shimmering inputs of the layers in `player_debuff`.
    /// The overlay inputs (7e7-s1), copied from the input.
    pub overlay: crate::player_overlay::PlayerOverlay,
    /// `heldProj` (the selected drawn projectile is `Main.projectile[heldProj]`; -1 when none) and its `drawLayer` (7e7-m).
    pub held_proj: i32,
    pub held_proj_draw_layer: i32,
    /// `leinforsHair` (7e8-s3): the shampoo layer 07 spawns dust while it is set.
    pub leinfors_hair: bool,
    /// `drawinfo.DustCache`: the dust slots the body layers spawned (7e8-s3).
    pub dust_cache: Vec<usize>,
    /// The draw cache entries of the layers before the running one (the checker runs layers one by one; 0 in the client, which
    /// keeps one cache). `projectile_draw_position` is `layers_before + cache.len()` = vanilla `DrawDataCache.Count` at the call.
    pub layers_before: usize,
    /// `projectileDrawPosition` (-1 until `DrawPlayer_31_ProjectileOverArm` sets it).
    pub projectile_draw_position: i32,
    /// `HeightOffsetVisual` (the mount height offset, `PlayerDrawSet.mountOffSet`; 7e7-e, the CTG gems).
    pub height_offset_visual: f32,
    pub carpet_frame: i32,
    pub carpet_dye: i32,
    pub stool_dye: i32,
    pub stool_in_use: bool,
    pub pulley_dir: u8,
    pub pulley_frame: i32,
    pub webbed: bool,
    pub shimmering: bool,
    /// Version 21 (7e5-s3): `ownedProjectileCounts[902]`, `turtleArmor` (`mount.Active` is the draw input's `mount_active`).
    pub owned_902: i32,
    pub turtle_armor: bool,
    /// Version 22 (7e5-s3): the accessory ids (`back`, `backpack`, `tail`, `front`) and `heldItem.type`.
    pub back_id: i32,
    pub backpack_id: i32,
    pub tail_id: i32,
    pub front_id: i32,
    pub held_type: i32,
    /// Version 22 (7e5-s4): `balloon` id and the balloon animation frame (a stand-in of 0 until a server clock is carried).
    pub balloon_id: i32,
    pub balloon_frame: i32,
    /// Version 23 (7e5-s5): the shield, its raised and parry state, the solar shields, `solarShieldPos[0]` and the cart.
    pub shield_id: i32,
    pub shield_raised: bool,
    pub shield_parry: i32,
    pub solar_shields: i32,
    pub solar_pos0: [f32; 2],
    pub mount_cart: bool,
    pub wears_robe: bool,
    pub mount_active: bool,
    /// `drawPlayer.mount.Type` (54 draws its own arm through the mount, 7e6).
    pub mount_type: i32,
    /// `armorAdjust` (the front section's; the body armour's sheet is clipped by it).
    pub armor_adjust: i32,
    pub color_pants: Rgba,
    pub color_shoes: Rgba,
    pub is_sitting: bool,
    /// `sleeping.isSleeping`, `gfxOffY` and `mount.PlayerOffset` (`RotatedRelativePoint`; the meowcart trail, 7e6-e).
    pub is_sleeping: bool,
    pub gfx_off_y: f32,
    pub mount_playeroffset: i32,
    /// `seatYOffset` (the front section's seat offset).
    pub seat_y: f32,
    pub hides_top_skin: bool,
    pub hides_bottom_skin: bool,
    pub hide_entire_player: bool,
    pub hide_except_helmets: bool,
    pub missing_hand: bool,
    pub missing_arm: bool,
    pub copied: CopiedIds,
    pub composite: CompositeData,
    /// The head's and hair's inputs (7e4): the hair and face ids, the hair colour, and the head's physics (`headPosition`,
    /// `headRotation`; zero unless the player is dead, which the head layers do not port).
    pub hair: i32,
    pub face: i32,
    pub face_head: i32,
    pub color_hair: Rgba,
    /// `colorArmorHead` (7e4): the armour head's colour, the light stand-in applied in `PlayerColours`.
    pub color_armor_head: Rgba,
    pub head_position: [f32; 2],
    pub head_rotation: f32,
    /// `skinDyePacked` (a shader id; the quads do not depend on it).
    pub skin_dye: i32,
    /// `cMount` (the mount-54 eyelid's shader, 7g3 g).
    pub c_mount: i32,
    /// `cMinecart` (Mount.currentShader on a cart, plan 69 7g3 g item 3).
    pub c_minecart: i32,
    /// `colorBodySkin`, `colorLegs`, `colorShirt`, `colorUnderShirt`, `colorArmorBody`, `colorArmorLegs`, `floatingTubeColor`.
    pub color_body_skin: Rgba,
    /// `colorHead`, `colorEyeWhites`, `colorEyes` (7e4-a: the face draws).
    pub color_head: Rgba,
    pub color_eye_whites: Rgba,
    pub color_eyes: Rgba,
    /// The eye frame (`eyeHelper.EyeFrameToShow`) and `yoraiz0rDarkness` (version 15; the 7e4 head inputs).
    pub eye_frame: i32,
    pub yoraiz0r_darkness: bool,
    /// The version 16 inputs (7e4-d0) and `colorDisplayDollSkin`.
    pub eff_head_type: [i32; 2],
    pub eff_head_stack: [i32; 2],
    pub baby_bird: bool,
    pub rabbit_order_frame: i32,
    pub mount_frame: i32,
    pub display_doll: bool,
    /// `drawinfo.stealth`; and `Player.stealth`, what the glows are multiplied with (plan 80, V-8).
    pub stealth: f32,
    pub player_stealth: f32,
    pub glow_fade: f32,
    /// The mount draw's inputs (plan 69, 7e6-c3): `colorMount` (the body armour's colour), `fullRotation`, `itemAnimationMax`
    /// and the mount state the draw reads and advances (`player_mount.rs`).
    pub color_mount: Rgba,
    pub full_rotation: f32,
    pub item_animation_max: i32,
    pub mount: super::player_mount::MountState,
    /// `MountedCenter` (kept apart from `mount`, which the mount draws take out while they run: the 7e8-s4 light samples).
    pub mounted_center: [f32; 2],
    /// The TV screen's inputs (`DrawPlayer_Head_GetTVScreen`) and `itemFlamePos` (snapshot version 17).
    pub tv: TvInputs,
    pub item_flame_pos: [[f32; 2]; 7],
    /// Version 18 (7e4-e): the face accessory slots, the neck slot and the horn and halo flags.
    pub face_mask: i32,
    pub face_flower: i32,
    pub neck: i32,
    pub has_unicorn_horn: bool,
    pub has_angel_halo: bool,
    /// `drawPlayer.position` (the world position; the headband's angle reads it, not the draw position).
    pub player_position: [f32; 2],
    pub adv_shadow_count: i32,
    /// `GetAdvancedShadow(k).Position` for k < count (k up to 30 is read).
    pub adv_shadow_pos: [[f32; 2]; 31],
    pub c_head: i32,
    pub c_face: i32,
    pub c_face_head: i32,
    pub c_face_mask: i32,
    pub c_face_flower: i32,
    pub c_neck: i32,
    pub c_unicorn_horn: i32,
    pub c_angel_halo: i32,
    /// `hairDyePacked` (PlayerDrawSet: the hair dye, or 1 with no head and no dye; the hair quads' shader).
    pub hair_dye_packed: i32,
    pub color_display_doll_skin: Rgba,
    pub color_legs: Rgba,
    pub color_shirt: Rgba,
    pub color_under_shirt: Rgba,
    pub color_armor_body: Rgba,
    pub color_armor_legs: Rgba,
    pub floating_tube_color: Rgba,
    /// `legsOffset` (`Player.GetLegsDrawOffset`, only the leg id 226).
    pub legs_offset: [f32; 2],
    /// The glow masks (-1 when none) and colours of the body, the arms and the legs.
    pub body_glow_mask: i32,
    pub arm_glow_mask: i32,
    pub legs_glow_mask: i32,
    pub body_glow_color: Rgba,
    pub arm_glow_color: Rgba,
    pub legs_glow_color: Rgba,
    /// `Main.mouseTextColor`: a client-kept value (a stand-in in the client; the probe's value in the checker).
    pub mouse_text_color: i32,
    /// `ArkhalisColor`: `drawPlayer.underShirtColor` with alpha 180.
    pub arkhalis_color: Rgba,
    pub immune_alpha: i32,
    pub shimmer_transparency: f32,
    /// The quads the layers have added, in order; the caller takes it after each layer.
    pub cache: Vec<DrawData>,
    /// Set when a state reaches a path that is not ported (see the module doc). The checker counts those states.
    pub unported: Vec<&'static str>,
}

/// The asset path of `TextureAssets.Players[skin, k]`, as `PlayerDataInitializer.Load()` builds the table (pristine
/// Initializers/PlayerDataInitializer.cs): `LoadVariant` loads `Images/Player_<id>_<k>`, `CopyVariant(to, from)` copies the
/// whole row of `from` as it stands at that call, and the display dolls share one texture (`val`, the asset of `[10, 2]`).
/// `None` is an empty entry (`Asset<Texture2D>.Empty`: a null texture, which the draw skips).
pub fn player_sheet_name(skin: i32, k: i32) -> Option<&'static str> {
    use std::sync::OnceLock;
    static TABLE: OnceLock<Vec<Vec<Option<String>>>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t: Vec<Vec<Option<String>>> = vec![vec![None; 16]; 12];
        fn load(t: &mut [Vec<Option<String>>], id: usize, pieces: &[usize]) {
            for &k in pieces {
                t[id][k] = Some(format!("Images/Player_{id}_{k}"));
            }
        }
        fn copy(t: &mut [Vec<Option<String>>], to: usize, from: usize) {
            t[to] = t[from].clone();
        }
        // Load() order: StarterMale, StarterFemale, StickerMale, StickerFemale, GangsterMale, GangsterFemale, CoatMale,
        // DressFemale, DressMale, CoatFemale, DisplayDollMale, DisplayDollFemale.
        load(&mut t, 0, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15]);
        copy(&mut t, 4, 0);
        load(&mut t, 4, &[3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]);
        copy(&mut t, 1, 0);
        load(&mut t, 1, &[4, 6, 8, 11, 12, 13]);
        copy(&mut t, 5, 4);
        load(&mut t, 5, &[4, 6, 8, 11, 12, 13]);
        copy(&mut t, 2, 0);
        load(&mut t, 2, &[4, 6, 8, 11, 12, 13]);
        copy(&mut t, 6, 4);
        load(&mut t, 6, &[4, 6, 8, 11, 12, 13]);
        copy(&mut t, 3, 0);
        load(&mut t, 3, &[4, 6, 8, 11, 12, 13, 14]);
        copy(&mut t, 9, 4);
        load(&mut t, 9, &[4, 6, 8, 11, 12, 13]);
        copy(&mut t, 8, 0);
        load(&mut t, 8, &[4, 6, 8, 11, 12, 13, 14]);
        copy(&mut t, 7, 4);
        load(&mut t, 7, &[4, 6, 8, 11, 12, 13, 14]);
        copy(&mut t, 10, 0);
        load(&mut t, 10, &[0, 2, 3, 5, 7, 9, 10]);
        let val = t[10][2].clone();
        for k in [1, 2, 4, 6, 8, 11, 12, 13, 15] {
            t[10][k] = val.clone();
        }
        copy(&mut t, 11, 10);
        load(&mut t, 11, &[3, 5, 7, 9, 10]);
        for k in [1, 2, 4, 6, 8, 11, 12, 13, 15] {
            t[11][k] = val.clone();
        }
        t
    });
    let row = table.get(usize::try_from(skin).ok()?)?;
    row.get(usize::try_from(k).ok()?)?.as_deref()
}

/// One Texture2D of the player's sheets: `TextureAssets.Players[skin, k]`, by its asset path (`None` when empty).
pub(crate) fn players_tex(env: &BodyEnv, skin: i32, k: i32) -> Option<Tex> {
    named_tex(env, player_sheet_name(skin, k)?)
}

pub(crate) fn named_tex(env: &BodyEnv, name: &str) -> Option<Tex> {
    let (w, h) = (env.size)(name);
    Some(Tex { name: name.to_string(), w, h })
}

/// `TextureAssets.Extra[k]` (the loader's `Images\\Extra_k` path).
pub(crate) fn extra_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Extra_{k}"))
}

/// `TextureAssets.GlowMask[k]` (the loader's `Images\\Glow_k` path).
pub(crate) fn glow_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Glow_{k}"))
}

/// `TextureAssets.ArmorBodyComposite[k]` (`Images/Armor/Armor_k`).
fn armor_body_composite_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Armor/Armor_{k}"))
}

/// `TextureAssets.AccHandsOffComposite[k]` (`Images/Accessories/Acc_HandsOff_k`).
fn acc_hands_off_composite_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Accessories/Acc_HandsOff_{k}"))
}

/// `Vector2((int)(Position.X - screen.X - (bf.W / 2) + (width / 2)), (int)(Position.Y - screen.Y + height - bf.H + 4))`
/// plus `bodyPosition` and the frame's centre. The body and composite draws share it (`DrawPlayer_12_Skin`, 1184).
fn body_origin(b: &BodyDraw, env: &BodyEnv) -> [f32; 2] {
    let bw_half = b.body_frame[2] / 2;
    let x = (b.position[0] - env.screen[0] - bw_half as f32 + (b.width / 2) as f32) as i32 as f32;
    let y = (b.position[1] - env.screen[1] + b.height as f32 - b.body_frame[3] as f32 + 4f32) as i32 as f32;
    let p = [x + b.body_position[0], y + b.body_position[1]];
    [p[0] + (b.body_frame[2] / 2) as f32, p[1] + (b.body_frame[3] / 2) as f32]
}

/// `new Vector2(bf.W/2, bf.H/2)` is the frame centre; the composite offsets of the back arm and front arm
/// (`GetCompositeOffset_BackArm` and `_FrontArm`, PlayerDrawLayers.cs 4208-4216).
fn composite_offset_back_arm(b: &BodyDraw) -> [f32; 2] {
    let x = 6f32 * if b.player_effect & FLIP_H == 0 { 1f32 } else { -1f32 };
    let y = 2f32 * if b.player_effect & FLIP_V == 0 { 1f32 } else { -1f32 };
    [x, y]
}

fn composite_offset_front_arm(b: &BodyDraw) -> [f32; 2] {
    let x = -5f32 * if b.player_effect & FLIP_H == 0 { 1f32 } else { -1f32 };
    [x, 0f32]
}

/// `IsArmorDrawnWhenInvisible(torsoID)`: the vanity torsos 21 and 22 are hidden when invisible.
fn is_armor_drawn_when_invisible(torso: i32) -> bool {
    !(21..=22).contains(&torso)
}

/// `IsBottomOverridden`: the shoe 15 or one of the leg ids above.
fn is_bottom_overridden(b: &BodyDraw) -> bool {
    b.shoe == 15 || OVERRIDE_LEG_IDS.contains(&b.legs)
}

/// The sprite's copy with the sheet's lower half (`sourceRect.Y += 224`, the glow mask sheet).
fn glow_copy_source(source: Option<[i32; 4]>) -> Option<[i32; 4]> {
    source.map(|s| [s[0], s[1] + 224, s[2], s[3]])
}

/// `Vector2 vector` of the composite skin (`DrawPlayer_12_Skin_Composite`), and of `_BackArmShirt`: the base, the headgear
/// offset (`Main.OffsetsPlayerHeadgear[bodyFrame.Y / bodyFrame.Height]`) and the torso offset.
fn composite_torso_origin(b: &BodyDraw, env: &BodyEnv) -> [f32; 2] {
    let mut v = body_origin(b, env);
    let idx = (b.body_frame[1] / b.body_frame[3]) as usize;
    let headgear = [0f32, OFFSETS_PLAYER_HEADGEAR_Y[idx] - 2f32];
    // vector += vector2 * -(flipV ? 1 : -1): the multiplier is -1 when the sprite is flipped vertically, else 1.
    let sign = if b.player_effect & FLIP_V != 0 { -1f32 } else { 1f32 };
    let vv = [headgear[0] * sign, headgear[1] * sign];
    v[0] += vv[0];
    v[1] += vv[1];
    v[1] += b.torso_offset;
    v
}

impl BodyDraw {
    /// The `BoringSetup` back half for the body: the `playerEffect` and vectors (PlayerDrawSet.cs 1700-1760), the
    /// position rule (the y of the leg, body and head positions: 0, or 6 when gravity is reversed, unless dead), the
    /// hide flags, and the glow block (440-812). `rgb_colours` are the player's colours from [`crate::player_colour::colours`].
    #[allow(clippy::too_many_arguments)]
    pub fn from_setup(
        input: &crate::player_drawset::PlayerDrawInput,
        front: &crate::player_drawset::FrontDraw,
        colours: &crate::player_colour::PlayerColours,
        raw: &BodyRaw,
    ) -> BodyDraw {
        let grav = input.grav_dir;
        let direction = input.direction;
        let player_effect = if grav == 1f32 {
            if direction == 1 { 0 } else { FLIP_H }
        } else if direction == 1 {
            FLIP_V
        } else {
            FLIP_H | FLIP_V
        };
        let lf = raw.leg_frame;
        let leg_vect = [lf[2] as f32 * 0.5f32, lf[3] as f32 * 0.75f32];
        let body_vect = [lf[2] as f32 * 0.5f32, lf[3] as f32 * 0.5f32];
        let y_rule = if grav == 1f32 { 0f32 } else { 6f32 };
        let (leg_position, body_position) = if raw.dead {
            (raw.leg_position, raw.body_position)
        } else {
            ([raw.leg_position[0], y_rule], [raw.body_position[0], y_rule])
        };
        let body_frame = input.body_frame;
        let hides_top_skin = matches!(input.body, 82 | 83 | 93 | 21 | 22);
        let hides_bottom_skin = input.body == 93 || matches!(input.legs, 20 | 21 | 216 | 214 | 215);
        let legs_offset = if input.legs == 226 {
            [-6f32 * direction as f32, 0f32]
        } else {
            [0f32, 0f32]
        };
        let mut b = BodyDraw {
            position: front.position,
            torso_offset: front.torso_offset,
            shadow: front.shadow,
            skin_var: front.skin_var,
            head: input.head,
            body: input.body,
            legs: input.legs,
            coat: input.coat,
            handoff: input.handoff,
            handon: input.handon,
            waist: input.waist,
            glove: input.glove.clone(),
            held_use_style: input.held_use_style,
            held_hold_style: input.held_hold_style,
            weapon_draw_order: front.weapon_draw_order,
            item_location: front.item_location,
            item_animation: input.item_animation,
            hold_hold_style: input.hold_hold_style,
            shoe: raw.shoe,
            balloon_front: raw.balloon_front,
            direction,
            grav_dir: grav,
            male: input.male,
            width: input.width,
            height: input.height,
            body_frame,
            leg_frame: lf,
            body_position,
            leg_position,
            body_rotation: raw.body_rotation,
            leg_rotation: raw.leg_rotation,
            player_effect,
            body_vect,
            leg_vect,
            invis: raw.invis,
            dead: raw.dead,
            has_floating_tube: raw.has_floating_tube,
            drawing_football: raw.drawing_football,
            misc_counter: raw.misc_counter,
            wings: raw.wings,
            wing_frame: raw.wing_frame,
            wings_always_animated: raw.wings_always_animated,
            grappling0: raw.grappling0,
            velocity_x: raw.velocity_x,
            velocity_y: raw.velocity_y,
            is_sleeping: input.is_sleeping,
            gfx_off_y: input.gfx_off_y,
            mount_playeroffset: input.mount_playeroffset,
            overlay: input.overlay,
            held_proj: input.held_proj,
            held_proj_draw_layer: input.held_proj_draw_layer,
            leinfors_hair: input.leinfors_hair,
            dust_cache: Vec::new(),
            layers_before: 0,
            projectile_draw_position: -1,
            height_offset_visual: input.mount_player_offset,
            carpet_frame: input.carpet_frame,
            carpet_dye: input.copied.carpet,
            stool_dye: input.stool_dye,
            stool_in_use: input.stool_in_use,
            pulley_dir: input.pulley_dir,
            pulley_frame: input.pulley_frame,
            webbed: input.webbed,
            shimmering: input.shimmering,
            owned_902: raw.owned_902,
            turtle_armor: raw.turtle_armor,
            back_id: raw.back_id,
            backpack_id: raw.backpack_id,
            tail_id: raw.tail_id,
            front_id: raw.front_id,
            held_type: raw.held_type,
            balloon_id: raw.balloon_id,
            balloon_frame: raw.balloon_frame,
            shield_id: raw.shield_id,
            shield_raised: raw.shield_raised,
            shield_parry: raw.shield_parry,
            solar_shields: raw.solar_shields,
            solar_pos0: raw.solar_pos0,
            mount_cart: raw.mount_cart,
            wears_robe: input.wears_robe,
            armor_adjust: front.armor_adjust,
            mount_active: input.mount_active,
            mount_type: input.mount_type,
            color_pants: colours.pants,
            color_shoes: colours.shoes,
            is_sitting: front.is_sitting,
            seat_y: front.seat_y,
            hides_top_skin,
            hides_bottom_skin,
            hide_entire_player: front.hide_entire_player,
            hide_except_helmets: front.hide_except_helmets,
            missing_hand: front.missing_hand,
            missing_arm: front.missing_arm,
            copied: input.copied.clone(),
            hair: input.hair,
            face: input.face,
            face_head: input.face_head,
            color_hair: colours.hair,
            color_armor_head: colours.armor_head,
            head_position: raw.head_position,
            head_rotation: raw.head_rotation,
            composite: front.composite.clone(),
            skin_dye: front.skin_dye_packed,
            c_mount: front.c_mount,
            c_minecart: front.c_minecart,
            color_body_skin: colours.body_skin,
            color_head: colours.head,
            color_eye_whites: colours.eye_whites,
            color_eyes: colours.eyes,
            eye_frame: raw.eye_frame,
            yoraiz0r_darkness: raw.yoraiz0r_darkness,
            eff_head_type: raw.eff_head_type,
            eff_head_stack: raw.eff_head_stack,
            baby_bird: raw.baby_bird,
            rabbit_order_frame: raw.rabbit_order_frame,
            mount_frame: raw.mount_frame,
            display_doll: raw.display_doll,
            stealth: 1f32,
            player_stealth: raw.stealth,
            glow_fade: 1f32,
            color_mount: colours.mount,
            full_rotation: input.rotation,
            item_animation_max: input.item_animation_max,
            mount: input.mount.clone(),
            mounted_center: input.mount.mounted_center,
            tv: raw.tv,
            item_flame_pos: raw.item_flame_pos,
            face_mask: raw.face_mask,
            face_flower: raw.face_flower,
            neck: raw.neck,
            has_unicorn_horn: raw.has_unicorn_horn,
            has_angel_halo: raw.has_angel_halo,
            player_position: raw.player_position,
            adv_shadow_count: raw.adv_shadow_count,
            adv_shadow_pos: raw.adv_shadow_pos,
            c_head: raw.c_head,
            c_face: raw.c_face,
            c_face_head: raw.c_face_head,
            c_face_mask: raw.c_face_mask,
            c_face_flower: raw.c_face_flower,
            c_neck: raw.c_neck,
            c_unicorn_horn: raw.c_unicorn_horn,
            c_angel_halo: raw.c_angel_halo,
            hair_dye_packed: raw.hair_dye_packed,
            color_display_doll_skin: colours.display_doll_skin,
            color_legs: colours.legs,
            color_shirt: colours.shirt,
            color_under_shirt: colours.under_shirt,
            color_armor_body: colours.armor_body,
            color_armor_legs: colours.armor_legs,
            floating_tube_color: colours.floating_tube,
            legs_offset,
            body_glow_mask: -1,
            arm_glow_mask: -1,
            legs_glow_mask: -1,
            body_glow_color: TRANSPARENT,
            arm_glow_color: TRANSPARENT,
            legs_glow_color: TRANSPARENT,
            mouse_text_color: raw.mouse_text_color,
            arkhalis_color: raw.arkhalis_color,
            immune_alpha: raw.immune_alpha,
            shimmer_transparency: raw.shimmer_transparency,
            cache: Vec::new(),
            unported: Vec::new(),
        };
        b.glow_block();
        b
    }

    /// `GetImmuneAlphaPure(c, alphaReduction)` of the player.
    fn immune_pure(&self, c: Rgba, alpha_reduction: f32) -> Rgba {
        get_immune_alpha_pure(c, self.immune_alpha, self.shimmer_transparency, alpha_reduction)
    }

    /// The body, arm and leg glow block (PlayerDrawSet.cs 640-812). The timers `num2`..`num5` are 3 in vanilla (440-452).
    fn glow_block(&mut self) {
        const NUM: u32 = 3;
        // byte b = (byte)(62.5f * (1 + num)) with num = 3: 250; (byte)(127 * (1 + num)) = 508 wraps to 252.
        let g250 = (62.5f32 * (1 + NUM) as f32) as u8;
        let g252 = (127 * (1 + NUM as i32)) as u8;
        let ark = self.arkhalis_color;
        let body = self.body;
        let legs = self.legs;
        let male = self.male;
        let shadow = self.shadow;
        if body == 175 {
            self.body_glow_mask = if male { 13 } else { 18 };
            self.body_glow_color = rgba(g250, g250, g250, 0);
        } else if body == 208 {
            self.body_glow_mask = if male { 246 } else { 247 };
            self.arm_glow_mask = 248;
            self.body_glow_color = ark;
            self.arm_glow_color = ark;
        } else if body == 227 {
            self.body_glow_color = rgba(230, 230, 230, 60);
            self.arm_glow_color = rgba(230, 230, 230, 60);
        } else if body == 237 {
            let t = self.mouse_text_color as f32 / 255f32;
            let num8 = t * t;
            self.body_glow_color = multiply(rgba(255, 255, 255, 255), num8);
        } else if body == 238 || body == 260 {
            self.body_glow_color = rgba(255, 255, 255, 255);
            self.arm_glow_color = rgba(255, 255, 255, 255);
        } else if body == 239 {
            self.body_glow_color = rgba(200, 200, 200, 150);
            self.arm_glow_color = rgba(200, 200, 200, 150);
        } else if body == 190 {
            self.body_glow_mask = if male { 185 } else { 186 };
            self.arm_glow_mask = 188;
            self.body_glow_color = rgba(g250, g250, g250, 0);
            self.arm_glow_color = rgba(g250, g250, g250, 0);
            self.color_armor_body = self.immune_pure(rgba(g250, g250, g250, 255), shadow);
        } else if body == 176 {
            self.body_glow_mask = if male { 14 } else { 19 };
            self.arm_glow_mask = 12;
            self.body_glow_color = rgba(g250, g250, g250, 0);
            self.arm_glow_color = rgba(g250, g250, g250, 0);
        } else if body == 194 {
            self.body_glow_mask = 210;
            self.arm_glow_mask = 211;
            self.body_glow_color = rgba(255, 255, 255, 127);
            self.arm_glow_color = rgba(255, 255, 255, 127);
        } else if body == 177 {
            self.color_armor_body = self.immune_pure(rgba(g250, g250, g250, 255), shadow);
        } else if body == 179 {
            self.body_glow_mask = if male { 42 } else { 43 };
            self.arm_glow_mask = 44;
            self.body_glow_color = rgba(255, 255, 255, 0);
            self.arm_glow_color = rgba(255, 255, 255, 0);
        }
        if legs == 111 {
            self.legs_glow_mask = 17;
            self.legs_glow_color = rgba(g250, g250, g250, 0);
        } else if legs == 157 {
            self.legs_glow_mask = 249;
            self.legs_glow_color = ark;
        } else if legs == 158 {
            self.legs_glow_mask = 250;
            self.legs_glow_color = ark;
        } else if legs == 210 {
            self.legs_glow_mask = 274;
            self.legs_glow_color = rgba(230, 230, 230, 60);
        } else if legs == 222 {
            self.legs_glow_mask = 303;
            let t = self.mouse_text_color as f32 / 255f32;
            let num9 = t * t;
            self.legs_glow_color = multiply(rgba(255, 255, 255, 255), num9);
        } else if legs == 225 {
            self.legs_glow_mask = 306;
            self.legs_glow_color = rgba(200, 200, 200, 150);
        } else if legs == 226 {
            self.legs_glow_mask = 307;
            self.legs_glow_color = rgba(200, 200, 200, 150);
        } else if legs == 110 {
            self.legs_glow_mask = 199;
            self.legs_glow_color = rgba(g250, g250, g250, 0);
        } else if legs == 112 {
            self.color_armor_legs = self.immune_pure(rgba(g250, g250, g250, 255), shadow);
        } else if legs == 134 {
            self.legs_glow_mask = 212;
            self.legs_glow_color = rgba(255, 255, 255, 127);
        } else if legs == 130 {
            self.legs_glow_mask = 187;
            self.legs_glow_color = rgba(g252, g252, g252, 0);
            self.color_armor_legs = self.immune_pure(rgba(g252, g252, g252, 255), shadow);
        }
        let alpha_reduction = shadow;
        self.body_glow_color = self.immune_pure(self.body_glow_color, alpha_reduction);
        self.arm_glow_color = self.immune_pure(self.arm_glow_color, alpha_reduction);
        self.legs_glow_color = self.immune_pure(self.legs_glow_color, alpha_reduction);
    }

    /// The stealth of `BoringSetup` for the layers, and the glow colours it fades (PlayerDrawSet.cs 1563-1680).
    pub(crate) fn hide(&mut self, (stealth, glow): (f32, f32)) {
        (self.stealth, self.glow_fade) = (stealth, glow);
        if glow != 1f32 {
            for c in [&mut self.body_glow_color, &mut self.arm_glow_color, &mut self.legs_glow_color] {
                *c = multiply(*c, glow);
            }
        }
    }

    pub(crate) fn push(&mut self, d: DrawData) {
        self.cache.push(d);
    }
}

/// The raw body inputs that are not in `PlayerDrawInput`/`FrontDraw`/`PlayerColours`: from the probe's `[draw-body]` line,
/// or from the snapshot (version 14) in the client.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodyRaw {
    pub leg_frame: [i32; 4],
    pub body_position: [f32; 2],
    pub leg_position: [f32; 2],
    pub body_rotation: f32,
    pub leg_rotation: f32,
    pub shoe: i32,
    pub balloon_front: i32,
    pub invis: bool,
    pub dead: bool,
    pub has_floating_tube: bool,
    pub drawing_football: bool,
    pub misc_counter: i32,
    /// Version 20 (7e5-s2): the wing inputs (see `BodyDraw`).
    pub wings: i32,
    pub wing_frame: i32,
    pub wings_always_animated: bool,
    pub grappling0: i32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub owned_902: i32,
    pub mount_active: bool,
    pub turtle_armor: bool,
    pub back_id: i32,
    pub backpack_id: i32,
    pub tail_id: i32,
    pub front_id: i32,
    pub held_type: i32,
    pub balloon_id: i32,
    pub balloon_frame: i32,
    pub shield_id: i32,
    pub shield_raised: bool,
    pub shield_parry: i32,
    pub solar_shields: i32,
    pub solar_pos0: [f32; 2],
    pub mount_cart: bool,
    pub mouse_text_color: i32,
    pub arkhalis_color: Rgba,
    pub immune_alpha: i32,
    pub shimmer_transparency: f32,
    /// `headPosition` and `headRotation` (7e4; zero unless the player is dead).
    pub head_position: [f32; 2],
    pub head_rotation: f32,
    /// `eyeHelper.EyeFrameToShow` and `yoraiz0rDarkness` (version 15).
    pub eye_frame: i32,
    pub yoraiz0r_darkness: bool,
    /// Version 16 (7e4-d0): `GetEffectiveArmor(0|10)` type and stack, `babyBird`, `rabbitOrderFrame.DisplayFrame`,
    /// `mount.Frame`, `isDisplayDollOrInanimate`.
    pub eff_head_type: [i32; 2],
    pub eff_head_stack: [i32; 2],
    pub baby_bird: bool,
    pub rabbit_order_frame: i32,
    pub mount_frame: i32,
    pub display_doll: bool,
    /// `drawinfo.stealth`; and `Player.stealth`, what the glows are multiplied with (plan 80, V-8).
    pub stealth: f32,
    /// The TV screen's inputs (`DrawPlayer_Head_GetTVScreen`) and `itemFlamePos` (snapshot version 17).
    pub tv: TvInputs,
    pub item_flame_pos: [[f32; 2]; 7],
    /// Version 18 (7e4-e): the face accessory slots, the neck slot and the horn and halo flags.
    pub face_mask: i32,
    pub face_flower: i32,
    pub neck: i32,
    pub has_unicorn_horn: bool,
    pub has_angel_halo: bool,
    /// `drawPlayer.position` (the world position; the headband's angle reads it, not the draw position).
    pub player_position: [f32; 2],
    pub adv_shadow_count: i32,
    /// `GetAdvancedShadow(k).Position` for k < count (k up to 30 is read).
    pub adv_shadow_pos: [[f32; 2]; 31],
    pub c_head: i32,
    pub c_face: i32,
    pub c_face_head: i32,
    pub c_face_mask: i32,
    pub c_face_flower: i32,
    pub c_neck: i32,
    pub c_unicorn_horn: i32,
    pub c_angel_halo: i32,
    /// `hairDyePacked` (PlayerDrawSet: the hair dye, or 1 with no head and no dye; the hair quads' shader).
    pub hair_dye_packed: i32,
}

/// `DrawPlayer_12_1_BalloonFronts`: a balloon front (ids 1 to 19) is 7e5; the state is marked not comparable.
fn balloon_fronts(_b: &mut BodyDraw) {
    // 12_1_BalloonFronts is ported in player_balloon.rs and called from the body order.
}

/// `DrawCompositeArmorPiece` (PlayerDrawLayers.cs 40-152). The data is added first, then the glow copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositeContext {
    BackShoulder,
    BackArm,
    FrontArm,
    FrontShoulder,
    Torso,
    BackArmAccessory,
    FrontArmAccessory,
}

fn draw_composite_armor_piece(b: &mut BodyDraw, env: &mut BodyEnv, ctx: CompositeContext, data: DrawData, body_index: i32) {
    b.push(data.clone());
    if b.hide_entire_player || b.hide_except_helmets {
        return;
    }
    match ctx {
        CompositeContext::BackShoulder | CompositeContext::BackArm | CompositeContext::FrontArm | CompositeContext::FrontShoulder => {
            if packed(b.arm_glow_color) != 0 {
                let mut item2 = data.clone();
                item2.color = b.arm_glow_color;
                item2.source = glow_copy_source(item2.source);
                if body_index == 227 {
                    let position2 = item2.position;
                    for j in 0..2 {
                        let vx = env.rand.next_range(-10, 10).unwrap_or(0) as f32 * 0.125f32;
                        let vy = env.rand.next_range(-10, 10).unwrap_or(0) as f32 * 0.125f32;
                        item2.position = [position2[0] + vx, position2[1] + vy];
                        if j == 0 {
                            b.push(item2.clone());
                        }
                    }
                }
                b.push(item2);
            }
        }
        CompositeContext::Torso => {
            if packed(b.body_glow_color) != 0 {
                let mut item = data.clone();
                item.color = b.body_glow_color;
                item.source = glow_copy_source(item.source);
                if body_index == 227 {
                    let position = item.position;
                    for i in 0..2 {
                        let vx = env.rand.next_range(-10, 10).unwrap_or(0) as f32 * 0.125f32;
                        let vy = env.rand.next_range(-10, 10).unwrap_or(0) as f32 * 0.125f32;
                        item.position = [position[0] + vx, position[1] + vy];
                        if i == 0 {
                            b.push(item.clone());
                        }
                    }
                }
                b.push(item);
            }
        }
        CompositeContext::BackArmAccessory | CompositeContext::FrontArmAccessory => {}
    }
    if ctx == CompositeContext::FrontShoulder && b.head == 269 {
        crate::player_head::front_shoulder_head_269(b, env);
    }
    if ctx == CompositeContext::FrontArm && body_index == 205 {
        // Utils.RandomInt over a seed of miscCounter / 4 (not Main.rand): four copies with jitter.
        let immune_pure = b.immune_pure(rgba(100, 100, 100, 0), b.shadow);
        let mut seed = (b.misc_counter / 4) as u32 as u64;
        for _ in 0..4 {
            let nx = random_int(&mut seed, -10, 11) as f32 * 0.2f32;
            let ny = random_int(&mut seed, -10, 1) as f32 * 0.15f32;
            let mut item4 = data.clone();
            item4.source = glow_copy_source(item4.source);
            item4.position = [item4.position[0] + nx, item4.position[1] + ny];
            item4.color = immune_pure;
            b.push(item4);
        }
    }
    // The bodies' glows (PlayerDrawLayers.cs 137-160): the chicken bones (251) and the stealth glow (259). The stealth factor
    // is 1 here: BoringSetup changes it only for held item 3106 (`colours()` refuses that state).
    let scale = 1f32 - b.shadow;
    match body_index {
        251 => {
            let mut d = data.clone();
            d.texture = glow_tex(env, 364);
            d.color = multiply(chicken_bones_glow(b), scale);
            b.push(d);
        }
        259 => {
            let mut d = data.clone();
            d.texture = glow_tex(env, 376);
            d.color = multiply(get_immune_alpha_pure(WHITE, b.immune_alpha, b.shimmer_transparency, b.shadow), scale);
            b.push(d);
        }
        _ => {}
    }
}

/// `DrawPlayer_12_Skin` (PlayerDrawLayers.cs 1173).
pub fn draw_12_skin(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.composite.uses_composite_torso {
        draw_12_skin_composite(b, env);
        return;
    }
    if b.is_sitting {
        b.hides_bottom_skin = true;
    }
    if !b.hides_top_skin {
        b.position[1] += b.torso_offset;
        let pos = body_origin(b, env);
        let tex = players_tex(env, b.skin_var, 3);
        let d = DrawData::new8(tex, pos, Some(b.body_frame), b.color_body_skin, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
        b.position[1] -= b.torso_offset;
    }
    if !b.hides_bottom_skin && !is_bottom_overridden(b) {
        if b.is_sitting {
            let tex = players_tex(env, b.skin_var, 10);
            let color = b.color_legs;
            let leg = b.legs;
            draw_sitting_legs(b, env, tex, color, 0, leg, [0f32, 0f32], true);
            return;
        }
        let pos = body_origin(b, env);
        let tex = players_tex(env, b.skin_var, 10);
        let d = DrawData::new8(tex, pos, Some(b.leg_frame), b.color_legs, b.leg_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
    }
}

/// `DrawPlayer_12_Skin_Composite` (PlayerDrawLayers.cs 1253).
fn draw_12_skin_composite(b: &mut BodyDraw, env: &mut BodyEnv) {
    if !b.hides_top_skin && !b.invis {
        let vector = composite_torso_origin(b, env);
        let body_rotation = b.body_rotation;
        if b.has_floating_tube {
            // TextureAssets.Extra[105] (40 x 56 at the frame's origin); the tube colour is the player's.
            let tex = extra_tex(env, 105);
            let d = DrawData::new8(tex, vector, Some([0, 0, 40, 56]), b.floating_tube_color, body_rotation, b.body_vect, 1f32, b.player_effect);
            b.push(d);
        }
        let tex = players_tex(env, b.skin_var, 3);
        let d = DrawData::new8(tex, vector, Some(b.composite.comp_torso_frame), b.color_body_skin, body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
    }
    if !b.hides_bottom_skin && !b.invis && !is_bottom_overridden(b) {
        if b.is_sitting {
            let tex = players_tex(env, b.skin_var, 10);
            let color = b.color_legs;
            let leg = b.legs;
            draw_sitting_legs(b, env, tex, color, b.skin_dye, leg, [0f32, 0f32], true);
        } else {
            let pos = body_origin(b, env);
            let tex = players_tex(env, b.skin_var, 10);
            let d = DrawData::new8(tex, pos, Some(b.leg_frame), b.color_legs, b.leg_rotation, b.body_vect, 1f32, b.player_effect);
            b.push(d);
        }
    }
    draw_12_skin_composite_back_arm_shirt(b, env);
}

/// `DrawPlayer_12_SkinComposite_BackArmShirt` (PlayerDrawLayers.cs 1302). The back arm, the shirt and the back shoulder
/// armour, with the composite frames and offsets.
fn draw_12_skin_composite_back_arm_shirt(b: &mut BodyDraw, env: &mut BodyEnv) {
    let vector = composite_torso_origin(b, env);
    let mut vector3 = vector;
    let mut position = vector;
    let mut body_vect = b.body_vect;
    let comp_back_arm = composite_offset_back_arm(b);
    vector3[0] += comp_back_arm[0];
    vector3[1] += comp_back_arm[1];
    position[0] += b.composite.back_shoulder_offset[0];
    position[1] += b.composite.back_shoulder_offset[1];
    body_vect[0] += comp_back_arm[0];
    body_vect[1] += comp_back_arm[1];
    let body_rotation = b.body_rotation;
    let rotation = body_rotation + b.composite.composite_back_arm_rotation;
    let mut flag = !b.invis;
    let mut flag2 = !b.invis;
    let flag3 = b.body > 0 && b.body < 262;
    let flag4 = b.coat > 0 && b.coat < 262;
    let flag5 = !b.hides_top_skin;
    let mut flag6 = false;
    let body_frame_back = b.composite.comp_back_arm_frame;
    let back_shoulder_frame = b.composite.comp_back_shoulder_frame;
    let skin_var = b.skin_var;
    let skin_tex = |env: &BodyEnv, k: i32| players_tex(env, skin_var, k);
    if flag3 {
        flag &= b.missing_hand;
        if flag2 && b.missing_arm {
            if flag5 {
                let t = skin_tex(env, 7);
                let d = DrawData::new8(t, vector3, Some(body_frame_back), b.color_body_skin, rotation, body_vect, 1f32, b.player_effect);
                b.push(d);
            }
            if !flag6 & flag5 {
                let t = skin_tex(env, 5);
                let d = DrawData::new8(t, vector3, Some(body_frame_back), b.color_body_skin, rotation, body_vect, 1f32, b.player_effect);
                b.push(d);
                flag6 = true;
            }
            flag2 = false;
        }
        if !b.invis || is_armor_drawn_when_invisible(b.body) {
            let value = armor_body_composite_tex(env, b.body);
            if !b.composite.hide_composite_shoulders {
                // vanilla DrawPlayer_12_SkinComposite_BackArmShirt: shader = cBody (7g3 f)
                let d = DrawData { shader: b.copied.body, ..DrawData::new8(value.clone(), position, Some(back_shoulder_frame), b.color_armor_body, body_rotation, b.body_vect, 1f32, b.player_effect) };
                draw_composite_armor_piece(b, env, CompositeContext::BackShoulder, d, b.body);
                if b.body == 71 {
                    let value2 = extra_tex(env, 277);
                    let d = DrawData::new8(value2, position, Some(back_shoulder_frame), b.color_armor_body, body_rotation, b.body_vect, 1f32, b.player_effect);
                    draw_composite_armor_piece(b, env, CompositeContext::BackShoulder, d, b.body);
                }
            }
            balloon_fronts(b);
            let d = DrawData { shader: b.copied.body, ..DrawData::new8(value.clone(), vector3, Some(body_frame_back), b.color_armor_body, rotation, body_vect, 1f32, b.player_effect) };
            draw_composite_armor_piece(b, env, CompositeContext::BackArm, d, b.body);
            if b.body == 71 {
                let value3 = extra_tex(env, 277);
                let d = DrawData::new8(value3, vector3, Some(body_frame_back), b.color_armor_body, rotation, body_vect, 1f32, b.player_effect);
                draw_composite_armor_piece(b, env, CompositeContext::BackArm, d, b.body);
            }
        }
    }
    if flag {
        if flag5 {
            if flag2 {
                let t = skin_tex(env, 7);
                let d = DrawData::new8(t, vector3, Some(body_frame_back), b.color_body_skin, rotation, body_vect, 1f32, b.player_effect);
                b.push(d);
            }
            if !flag6 & flag5 {
                let t = skin_tex(env, 5);
                let d = DrawData::new8(t, vector3, Some(body_frame_back), b.color_body_skin, rotation, body_vect, 1f32, b.player_effect);
                b.push(d);
                flag6 = true;
            }
        }
        if !flag3 {
            let t = skin_tex(env, 8);
            let d = DrawData::new8(t, vector3, Some(body_frame_back), b.color_under_shirt, rotation, body_vect, 1f32, b.player_effect);
            b.push(d);
            balloon_fronts(b);
            let t = skin_tex(env, 13);
            let d = DrawData::new8(t, vector3, Some(body_frame_back), b.color_shirt, rotation, body_vect, 1f32, b.player_effect);
            b.push(d);
        }
    }
    let _ = flag6;
    if flag4 && (!b.invis || is_armor_drawn_when_invisible(b.coat)) {
        let value4 = armor_body_composite_tex(env, b.coat);
        if !b.composite.hide_composite_shoulders {
            // vanilla: shader = cCoat (7g3 f)
            let d = DrawData { shader: b.copied.coat, ..DrawData::new8(value4.clone(), position, Some(back_shoulder_frame), b.color_armor_body, body_rotation, b.body_vect, 1f32, b.player_effect) };
            draw_composite_armor_piece(b, env, CompositeContext::BackShoulder, d, b.coat);
        }
        let d = DrawData { shader: b.copied.coat, ..DrawData::new8(value4, vector3, Some(body_frame_back), b.color_armor_body, rotation, body_vect, 1f32, b.player_effect) };
        draw_composite_armor_piece(b, env, CompositeContext::BackArm, d, b.coat);
    }
    if b.handoff > 0 && b.handoff < 19 {
        let value5 = acc_hands_off_composite_tex(env, b.handoff);
        let d = DrawData::new8(value5, vector3, Some(body_frame_back), b.color_armor_body, rotation, body_vect, 1f32, b.player_effect);
        draw_composite_armor_piece(b, env, CompositeContext::BackArmAccessory, d, -1);
    }
    if b.drawing_football {
        if let Some(t) = named_tex(env, "Images/Projectile_861") {
            let src = [0, 0, t.w, t.h / 4];
            let at = [vector3[0] + (b.direction * -2) as f32, vector3[1] + b.grav_dir * 4f32];
            let turn = body_rotation + std::f32::consts::FRAC_PI_4 * b.direction as f32;
            b.push(DrawData::new8(Some(t), at, Some(src), b.color_armor_body, turn, [src[2] as f32 / 2f32, src[3] as f32 / 2f32], 0.8f32, b.player_effect));
        }
    }
}

/// `DrawSittingLegs` (PlayerDrawLayers.cs 1585-1757): the seated legs in segments, with the leg id's offsets. `skin` is the
/// skin's call (`legIndex == 169` takes the switch even then). The long-coat branch (`flag`) is 7e3's later part.
#[allow(clippy::too_many_arguments)]
pub fn draw_sitting_legs(b: &mut BodyDraw, env: &BodyEnv, tex: Option<Tex>, color: Rgba, shader: i32, leg_index: i32, offset: [f32; 2], skin: bool) {
    let dirs = [b.direction as f32, b.grav_dir];
    let legs_offset = b.legs_offset;
    let leg_frame_wh = [b.leg_frame[2], b.leg_frame[3]];
    let bw_half = leg_frame_wh[0] / 2;
    let mut vector = [
        (b.position[0] - env.screen[0] - bw_half as f32 + (b.width / 2) as f32) as i32 as f32,
        (b.position[1] - env.screen[1] + b.height as f32 - b.leg_frame[3] as f32 + 4f32) as i32 as f32,
    ];
    // `+ drawinfo.drawPlayer.legPosition + drawinfo.legVect`, in that order.
    vector[0] += b.leg_position[0];
    vector[1] += b.leg_position[1];
    vector[0] += b.leg_vect[0];
    vector[1] += b.leg_vect[1];
    let mut leg_frame = b.leg_frame;
    vector[1] -= 2f32;
    vector[1] += b.seat_y;
    vector[0] += legs_offset[0];
    vector[1] += legs_offset[1];
    vector[0] += offset[0];
    vector[1] += offset[1];
    let mut num: i32 = 2;
    let mut num2: i32 = 42;
    let mut num3: i32 = 2;
    let mut num4: i32 = 2;
    let mut num5: i32 = 0;
    let mut num6: i32 = 0;
    let mut num7: i32 = 0;
    let mut num8: i32 = 0;
    let mut num9: i32 = 0;
    let mut flag = false;
    let mut flag3 = false;
    if leg_index == 169 || !skin {
        match leg_index {
            217 => {
                num = 0;
                num4 = 0;
                num5 = 0;
                num3 = 1;
                num2 = 0;
                leg_frame = b.leg_frame;
                flag3 = true;
            }
            149 | 171 | 172 => {
                num = -6;
                num4 = 2;
                num5 = 2;
                num3 = 4;
                num2 = 6;
                leg_frame = b.leg_frame;
                vector[1] += 6f32;
                vector[1] -= b.seat_y;
            }
            169 => {
                if skin {
                    num = -6;
                    num4 = 2;
                    num5 = 2;
                    num3 = 4;
                    num2 = 6;
                    leg_frame = b.leg_frame;
                    vector[1] += 6f32;
                } else {
                    num = 0;
                    num4 = 0;
                    num5 = 0;
                    num3 = 1;
                    num2 = 0;
                    leg_frame = b.leg_frame;
                    vector[1] -= b.seat_y;
                    flag = true;
                }
            }
            238 | 239 => {
                num = 2;
                num4 = 2;
                num5 = -2;
                num2 = 42;
                vector[1] -= b.seat_y;
                flag = true;
            }
            214..=216 => {
                num = -6;
                num4 = 2;
                num5 = 2;
                num3 = 4;
                num2 = 6;
                leg_frame = b.leg_frame;
                vector[1] += 6f32;
            }
            106 | 143 | 226 => {
                num = 0;
                num4 = 0;
                num2 = 6;
                vector[1] += 4f32;
                leg_frame[1] = leg_frame[3] * 5;
            }
            222 => {
                vector[0] -= 2f32 * dirs[0];
            }
            223 => {
                vector[0] -= 2f32 * dirs[0];
                vector[1] -= b.seat_y;
            }
            132 => {
                num = -2;
                num7 = 2;
            }
            193 | 194 => {
                if b.body == 218 {
                    num = -2;
                    num7 = 2;
                    vector[1] += 2f32;
                }
            }
            177 | 178 | 181 | 182 | 200 | 201 | 206 => {
                num = 0;
                num4 = 0;
                num5 = 0;
                num3 = 1;
                num2 = 0;
                leg_frame = b.leg_frame;
                num8 = 4;
                num9 = 6;
            }
            _ => {}
        }
    }
    let dir = b.direction;
    let mut num10 = num3;
    while num10 >= 0 {
        // `new Vector2(num, 2f) * new Vector2(direction, 1f)`: the y factor is 1, not gravDir.
        let mut position = [vector[0] + (num as f32) * dirs[0], vector[1] + 2f32];
        let mut value = leg_frame;
        if !flag3 {
            value[1] += num10 * 2;
            value[1] += num2;
            value[3] -= num2;
            value[3] -= num10 * 2;
            if num10 != num3 {
                value[3] = 2;
            }
        }
        position[0] += (dir * num4 * num10 + num6 * dir) as f32;
        if num10 != 0 {
            position[0] += (num7 * dir) as f32;
        }
        position[1] += num2 as f32;
        position[1] += num5 as f32;
        position[0] += (num8 * dir) as f32;
        position[1] += num9 as f32;
        let d = DrawData { shader, ..DrawData::new8(tex.clone(), position, Some(value), color, b.leg_rotation, b.leg_vect, 1f32, b.player_effect) };
        if flag {
            draw_long_coat(b, env, d, leg_index);
        } else {
            b.push(d);
        }
        num10 -= 1;
    }
}

fn armor_leg_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Armor_Legs_{k}"))
}

impl BodyDraw {
    /// `ShouldOverrideLegs_CheckShoes`: the shoe 15.
    fn shoes_override(&self) -> bool {
        self.shoe == 15
    }

    /// The base of the leg draws, `new Vector2((int)(Position.X - screen.X - (legFrame.W / 2) + (width / 2)), (int)(Position.Y -
    /// screen.Y + height - legFrame.H + 4))`, before `legPosition` and `legVect` (which the callers add in vanilla's order).
    fn leg_base(&self, env: &BodyEnv) -> [f32; 2] {
        let lw_half = self.leg_frame[2] / 2;
        let x = (self.position[0] - env.screen[0] - lw_half as f32 + (self.width / 2) as f32) as i32 as f32;
        let y = (self.position[1] - env.screen[1] + self.height as f32 - self.leg_frame[3] as f32 + 4f32) as i32 as f32;
        [x, y]
    }

    /// `base + legPosition + legVect` (the leg sheets' position).
    fn leg_pos(&self, env: &BodyEnv) -> [f32; 2] {
        let b = self.leg_base(env);
        let p = [b[0] + self.leg_position[0], b[1] + self.leg_position[1]];
        [p[0] + self.leg_vect[0], p[1] + self.leg_vect[1]]
    }
}

/// `legsOffset + base + legPosition + legVect`, left to right (`legsOffset` first).
fn leg_pos_with_offset(b: &BodyDraw, env: &BodyEnv, offset: [f32; 2]) -> [f32; 2] {
    let base = b.leg_base(env);
    let p = [offset[0] + base[0], offset[1] + base[1]];
    let p = [p[0] + b.leg_position[0], p[1] + b.leg_position[1]];
    [p[0] + b.leg_vect[0], p[1] + b.leg_vect[1]]
}

/// `DrawPlayer_13_Leggings` (PlayerDrawLayers.cs 1457-1584): the leg armour, the leg glow and the skin's legs of a player
/// without it (`Players[skin, 11]` pants and `[skin, 12]` shoes). Sitting, the leg-armour segments of `DrawSittingLegs`.
pub fn draw_13_leggings(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.legs == 169 {
        return;
    }
    let leg = b.legs;
    if b.is_sitting && leg != 140 {
        if leg > 0 && leg < 254 && (!b.shoes_override() || b.wears_robe) {
            if b.invis {
                return;
            }
            let tex = armor_leg_tex(env, leg);
            let color = b.color_armor_legs;
            draw_sitting_legs(b, env, tex, color, b.copied.legs, leg, [0f32, 0f32], false);
            if leg == 60 {
                let t = extra_tex(env, 278);
                draw_sitting_legs(b, env, t, color, 0, leg, [0f32, 0f32], false);
            }
            if b.legs_glow_mask == -1 {
                return;
            }
            let glow_color = b.legs_glow_color;
            if b.legs_glow_mask == 274 {
                let saved = b.legs_offset;
                for _ in 0..2 {
                    let jx = env.rand.next_range(-10, 10).unwrap_or(0) as f32 * 0.125f32;
                    let jy = env.rand.next_range(-10, 10).unwrap_or(0) as f32 * 0.125f32;
                    b.legs_offset = [b.legs_offset[0] + jx, b.legs_offset[1] + jy];
                    let t = glow_tex(env, 274);
                    draw_sitting_legs(b, env, t, glow_color, b.copied.legs, leg, [0f32, 0f32], false);
                    b.legs_offset = saved;
                }
            } else {
                let t = glow_tex(env, b.legs_glow_mask);
                draw_sitting_legs(b, env, t, glow_color, b.copied.legs, leg, [0f32, 0f32], false);
            }
        } else if !b.invis && !b.shoes_override() {
            let pants = players_tex(env, b.skin_var, 11);
            let shoes = players_tex(env, b.skin_var, 12);
            let (pc, sc) = (b.color_pants, b.color_shoes);
            draw_sitting_legs(b, env, pants, pc, 0, leg, [0f32, 0f32], true);
            draw_sitting_legs(b, env, shoes, sc, 0, leg, [0f32, 0f32], true);
        }
    } else if leg == 140 {
        if !b.invis && !b.mount_active {
            let tex = extra_tex(env, 73);
            let flag = b.leg_frame[1] != b.leg_frame[3];
            let mut num = b.misc_counter / 3 % 8;
            if flag {
                num = b.misc_counter / 4 % 8;
            }
            let rect = [18 * flag as i32, num * 26, 16, 24];
            let mut num2 = 12f32;
            if b.body_frame[3] != 0 {
                num2 = 12f32 - OFFSETS_PLAYER_HEADGEAR_Y[(b.body_frame[1] / b.body_frame[3]) as usize];
            }
            if b.grav_dir == -1f32 {
                num2 -= 6f32;
            }
            let g = b.grav_dir;
            let vector2 = [
                b.position[0] + b.width as f32 * 0.5f32,
                b.position[1] + b.height as f32 * (0.5f32 + 0.5f32 * g),
            ];
            let mut vec = [vector2[0] + 0f32, vector2[1] + (0f32 - num2) * g];
            vec = [vec[0] - env.screen[0], vec[1] - env.screen[1]];
            vec = [vec[0] + b.leg_position[0], vec[1] + b.leg_position[1]];
            if b.is_sitting {
                vec[1] += b.seat_y;
            }
            vec = [vec[0] + b.legs_offset[0], vec[1] + b.legs_offset[1]];
            vec = [vec[0].trunc(), vec[1].trunc()];
            let origin = [rect[2] as f32 * 0.5f32, rect[3] as f32 * (0.5f32 - g * 0.5f32)];
            let d = DrawData::new_v(tex, vec, Some(rect), b.color_armor_legs, b.leg_rotation, origin, [1f32, 1f32], b.player_effect);
            b.push(d);
        }
    } else if leg > 0 && leg < 254 && (!b.shoes_override() || b.wears_robe) {
        if b.invis {
            return;
        }
        let lo = b.legs_offset;
        let color = b.color_armor_legs;
        let pos = leg_pos_with_offset(b, env, lo);
        // vanilla DrawPlayer_13_Leggings: the ArmorLeg quad takes cLegs (7g3 f)
        let d = DrawData { shader: b.copied.legs, ..DrawData::new8(armor_leg_tex(env, leg), pos, Some(b.leg_frame), color, b.leg_rotation, b.leg_vect, 1f32, b.player_effect) };
        b.push(d);
        if leg == 60 {
            let pos = leg_pos_with_offset(b, env, lo);
            let d = DrawData::new8(extra_tex(env, 278), pos, Some(b.leg_frame), color, b.leg_rotation, b.leg_vect, 1f32, b.player_effect);
            b.push(d);
        }
        if b.legs_glow_mask == -1 {
            return;
        }
        let glow_color = b.legs_glow_color;
        if b.legs_glow_mask == 274 {
            for _ in 0..2 {
                let jx = env.rand.next_range(-10, 10).unwrap_or(0) as f32 * 0.125f32;
                let jy = env.rand.next_range(-10, 10).unwrap_or(0) as f32 * 0.125f32;
                let off = [lo[0] + jx, lo[1] + jy];
                let pos = leg_pos_with_offset(b, env, off);
                let d = DrawData::new8(glow_tex(env, 274), pos, Some(b.leg_frame), glow_color, b.leg_rotation, b.leg_vect, 1f32, b.player_effect);
                b.push(d);
            }
        } else {
            let pos = leg_pos_with_offset(b, env, lo);
            let d = DrawData::new8(glow_tex(env, b.legs_glow_mask), pos, Some(b.leg_frame), glow_color, b.leg_rotation, b.leg_vect, 1f32, b.player_effect);
            b.push(d);
        }
    } else if !b.invis && !b.shoes_override() {
        let pos = b.leg_pos(env);
        let d = DrawData::new8(players_tex(env, b.skin_var, 11), pos, Some(b.leg_frame), b.color_pants, b.leg_rotation, b.leg_vect, 1f32, b.player_effect);
        b.push(d);
        let pos = b.leg_pos(env);
        let d = DrawData::new8(players_tex(env, b.skin_var, 12), pos, Some(b.leg_frame), b.color_shoes, b.leg_rotation, b.leg_vect, 1f32, b.player_effect);
        b.push(d);
    }
}

/// `DrawPlayer_14_Shoes` (PlayerDrawLayers.cs 1758): the shoes, with `GetShoeDrawOffset` (shoes 27-30 lower by 2 with the
/// gravity), the shoe's copied id (the Flame Waker's for 22 and 23), and the seated shoes through `DrawSittingLegs`.
pub fn draw_14_shoes(b: &mut BodyDraw, env: &mut BodyEnv) {
    let shoe = b.shoe;
    let check_pants = !b.shoes_override() && OVERRIDE_LEG_IDS.contains(&b.legs);
    if !(shoe > 0 && shoe < 31 && !check_pants) {
        return;
    }
    let offset = if (27..=30).contains(&shoe) {
        [0f32 * b.direction as f32, 2f32 * b.grav_dir]
    } else {
        [0f32, 0f32]
    };
    let num = if shoe == 22 || shoe == 23 { b.copied.flame_waker } else { b.copied.shoe };
    let tex = named_tex(env, &format!("Images/Acc_Shoes_{shoe}"));
    let color = b.color_armor_legs;
    if b.is_sitting {
        let leg = b.legs;
        draw_sitting_legs(b, env, tex, color, b.copied.coat, leg, offset, false);
        let _ = num;
        return;
    }
    let pos = leg_pos_with_offset(b, env, offset);
    let d = DrawData::new8(tex, pos, Some(b.leg_frame), color, b.leg_rotation, b.leg_vect, 1f32, b.player_effect);
    b.push(d);
}

fn armor_body_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Armor_Body_{k}"))
}

fn female_body_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Female_Body_{k}"))
}

/// `composite_torso_origin` without the torso offset (the torso composite does not add it, PlayerDrawLayers.cs 1989).
fn composite_headgear_origin(b: &BodyDraw, env: &BodyEnv) -> [f32; 2] {
    let mut v = body_origin(b, env);
    let idx = (b.body_frame[1] / b.body_frame[3]) as usize;
    let headgear = [0f32, OFFSETS_PLAYER_HEADGEAR_Y[idx] - 2f32];
    let sign = if b.player_effect & FLIP_V != 0 { -1f32 } else { 1f32 };
    v[0] += headgear[0] * sign;
    v[1] += headgear[1] * sign;
    v
}

/// `DrawPlayer_17_Torso` (PlayerDrawLayers.cs 1928): the body armour with its glow (its sheet clipped by `armorAdjust`), the
/// hand, or the bare torso (underShirt, shirt, hand) when no body is worn.
pub fn draw_17_torso(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.composite.uses_composite_torso {
        draw_17_torso_composite(b, env);
        return;
    }
    if b.body > 0 && b.body < 262 {
        let mut frame = b.body_frame;
        let num = b.armor_adjust;
        frame[0] += num;
        frame[2] -= num;
        let num2 = if b.direction == -1 { 0 } else { num };
        if !b.invis || (b.body != 21 && b.body != 22) {
            let tex = if b.male { armor_body_tex(env, b.body) } else { female_body_tex(env, b.body) };
            let pos = torso_origin_offset(b, env, num2);
            // vanilla DrawPlayer_17_Torso: the ArmorBody / FemaleBody quad takes cBody (7g3 f)
            let d = DrawData { shader: b.copied.body, ..DrawData::new8(tex, pos, Some(frame), b.color_armor_body, b.body_rotation, b.body_vect, 1f32, b.player_effect) };
            b.push(d);
            if b.body_glow_mask != -1 {
                let pos = torso_origin_offset(b, env, num2);
                let d = DrawData::new8(glow_tex(env, b.body_glow_mask), pos, Some(frame), b.body_glow_color, b.body_rotation, b.body_vect, 1f32, b.player_effect);
                b.push(d);
            }
        }
        if b.missing_hand && !b.invis {
            let pos = body_origin(b, env);
            let d = DrawData::new8(players_tex(env, b.skin_var, 5), pos, Some(b.body_frame), b.color_body_skin, b.body_rotation, b.body_vect, 1f32, b.player_effect);
            b.push(d);
        }
    } else if !b.invis {
        let pos = body_origin(b, env);
        let frame = b.body_frame;
        let d = DrawData::new8(players_tex(env, b.skin_var, 4), pos, Some(frame), b.color_under_shirt, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
        let pos = body_origin(b, env);
        let d = DrawData::new8(players_tex(env, b.skin_var, 6), pos, Some(frame), b.color_shirt, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
        let pos = body_origin(b, env);
        let d = DrawData::new8(players_tex(env, b.skin_var, 5), pos, Some(frame), b.color_body_skin, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
    }
}

/// `new Vector2((int)(...) + num, (int)(...)) + bodyPosition + centre`: the body armour's origin with `num` added to x.
fn torso_origin_offset(b: &BodyDraw, env: &BodyEnv, num: i32) -> [f32; 2] {
    let mut v = body_origin(b, env);
    let bw_half = b.body_frame[2] / 2;
    // body_origin added the centre last; recompute the x through the int cast so `+ num` is an int addition.
    let x_int = (b.position[0] - env.screen[0] - bw_half as f32 + (b.width / 2) as f32) as i32;
    let centre_x = (b.body_frame[2] / 2) as f32;
    v[0] = (x_int + num) as f32 + b.body_position[0] + centre_x;
    v
}

/// `DrawPlayer_17_TorsoComposite` (PlayerDrawLayers.cs 1989): the composite torso (no torso offset in its origin).
fn draw_17_torso_composite(b: &mut BodyDraw, env: &mut BodyEnv) {
    let vector = composite_headgear_origin(b, env);
    let body_rotation = b.body_rotation;
    let mut flag = false;
    if b.body > 0 && b.body < 262 {
        flag = true;
        if !b.invis || is_armor_drawn_when_invisible(b.body) {
            let value = armor_body_composite_tex(env, b.body);
            // vanilla DrawPlayer_17_TorsoComposite: shader = cBody (7g3 f)
            let d = DrawData { shader: b.copied.body, ..DrawData::new8(value, vector, Some(b.composite.comp_torso_frame), b.color_armor_body, body_rotation, b.body_vect, 1f32, b.player_effect) };
            draw_composite_armor_piece(b, env, CompositeContext::Torso, d, b.body);
            if b.body == 71 {
                let value2 = extra_tex(env, 277);
                let d = DrawData::new8(value2, vector, Some(b.composite.comp_torso_frame), b.color_armor_body, body_rotation, b.body_vect, 1f32, b.player_effect);
                draw_composite_armor_piece(b, env, CompositeContext::Torso, d, b.body);
            }
        }
    }
    if !flag && !b.invis {
        let back = b.composite.comp_back_shoulder_frame;
        let torso = b.composite.comp_torso_frame;
        let d = DrawData::new8(players_tex(env, b.skin_var, 4), vector, Some(back), b.color_under_shirt, body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
        let d = DrawData::new8(players_tex(env, b.skin_var, 6), vector, Some(back), b.color_shirt, body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
        let d = DrawData::new8(players_tex(env, b.skin_var, 4), vector, Some(torso), b.color_under_shirt, body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
        let d = DrawData::new8(players_tex(env, b.skin_var, 6), vector, Some(torso), b.color_shirt, body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
    }
    if b.coat > 0 && b.coat < 262 && (!b.invis || is_armor_drawn_when_invisible(b.coat)) {
        let value3 = armor_body_composite_tex(env, b.coat);
        // vanilla DrawPlayer_17_TorsoComposite: shader = cCoat (7g3 f)
        let d = DrawData { shader: b.copied.coat, ..DrawData::new8(value3, vector, Some(b.composite.comp_torso_frame), b.color_armor_body, body_rotation, b.body_vect, 1f32, b.player_effect) };
        draw_composite_armor_piece(b, env, CompositeContext::Torso, d, b.coat);
    }
    if b.has_floating_tube {
        let d = DrawData::new8(extra_tex(env, 105), vector, Some([0, 56, 40, 56]), b.floating_tube_color, body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
    }
}

/// `extra_TorsoPlus` / `extra_TorsoMinus` (PlayerDrawLayers.cs 18-28): the torso offset moves `Position` for the layers
/// between the brackets (the torso's layers, and the item location, which the body does not draw).
pub fn torso_plus(b: &mut BodyDraw, _env: &mut BodyEnv) {
    b.position[1] += b.torso_offset;
}

pub fn torso_minus(b: &mut BodyDraw, _env: &mut BodyEnv) {
    b.position[1] -= b.torso_offset;
}

/// `DrawPlayer_extra_MountPlus` (PlayerDrawLayers.cs 30): `Position.Y += (int)mountOffSet / 2` (7e7-l).
pub fn mount_plus(b: &mut BodyDraw, _env: &mut BodyEnv) {
    b.position[1] += ((b.height_offset_visual as i32) / 2) as f32;
}

/// `DrawPlayer_extra_MountMinus` (PlayerDrawLayers.cs 35): the inverse of `mount_plus`.
pub fn mount_minus(b: &mut BodyDraw, _env: &mut BodyEnv) {
    b.position[1] -= ((b.height_offset_visual as i32) / 2) as f32;
}

/// The body calls of `DrawPlayer_UseNormalLayers` in vanilla's order (`player_layer_table.rs`), for the state's `wearsRobe`
/// and body. The leggings and the shoes are each called twice with complementary conditions (the table's lines 40-43): the
/// `wearsRobe && body != 166` pair first when it holds, the other pair otherwise. Brackets are listed as their call names.
/// Layers that are not ported are not listed (the checker reports a state that has their quads as not comparable).
pub fn body_call_order(wears_robe: bool, body: i32) -> Vec<&'static str> {
    let robe = wears_robe && body != 166;
    // Carpet and stool (03) after 01_2 (net offset 0 there); the webbed back (06) inside a TorsoPlus pair (6 and 12).
    let mut v = vec!["DrawPlayer_01_2_JimsCloak", "DrawPlayer_02_MountBehindPlayer", "DrawPlayer_03_Carpet", "DrawPlayer_03_PortableStool", "bracket:TorsoPlus", "DrawPlayer_04_ElectrifiedDebuffBack", "DrawPlayer_05_ForbiddenSetRing", "DrawPlayer_05_2_SafemanSun", "DrawPlayer_06_WebbedDebuffBack", "DrawPlayer_07_LeinforsHairShampoo", "bracket:TorsoMinus", "DrawPlayer_08_Backpacks", "DrawPlayer_08_1_Tails", "DrawPlayer_09_Wings", "DrawPlayer_01_BackHair", "DrawPlayer_10_BackAcc", "DrawPlayer_01_3_BackHead", "DrawPlayer_11_Balloons", "DrawPlayer_27_HeldItem#1", "DrawPlayer_13_ArmorBackCoat", "DrawPlayer_12_1_BalloonFronts", "DrawPlayer_12_Skin"];
    if robe {
        v.push("DrawPlayer_14_Shoes");
        v.push("DrawPlayer_13_Leggings");
    } else {
        v.push("DrawPlayer_13_Leggings");
        v.push("DrawPlayer_14_Shoes");
    }
    v.push("bracket:TorsoPlus");
    v.push("DrawPlayer_15_SkinLongCoat");
    v.push("DrawPlayer_16_ArmorLongCoat");
    v.push("DrawPlayer_17_Torso");
    // Renderer lines 209-210: 18_OffhandAcc and 19_WaistAcc, after 17 and before 20 (7e5-s6).
    v.push("DrawPlayer_18_OffhandAcc");
    v.push("DrawPlayer_19_WaistAcc");
    // Table line 50: the neck accessory (7e4-e2), before 21_Head.
    v.push("DrawPlayer_20_NeckAcc");
    // 21_Head (table line 51, after 20_NeckAcc): its face sub-draw only (7e4-a); the rest of the layer is not ported.
    v.push("DrawPlayer_21_Head");
    // Table lines 52 and 53: Magiluminescence, then 22_FaceAcc (the mount-54 case is excluded by its own condition).
    v.push("DrawPlayer_21_1_Magiluminescence");
    v.push("DrawPlayer_22_FaceAcc");
    // 23_MountFront: after 22_FaceAcc and before 24_Pulley, as in vanilla's layer order (7e6-c4).
    v.push("DrawPlayer_23_MountFront");
    // Vanilla 25_Shield and 26_SolarShield (renderer lines 231-233) come after 22 and before 28 (7e5-s5).
    // Renderer 230: the back part of the front accessory, before 25_Shield (7e5-s6).
    // Table line 45 (24_Pulley, after the TorsoPlus at 43): before 32_FrontAcc_BackPart.
    v.push("DrawPlayer_24_Pulley");
    // JimsDroneRadio: after 24_Pulley and before 32_FrontAcc_BackPart (7e7-h).
    v.push("DrawPlayer_JimsDroneRadio");
    v.push("DrawPlayer_32_FrontAcc_BackPart");
    v.push("DrawPlayer_25_Shield");
    v.push("bracket:MountPlus");
    v.push("DrawPlayer_26_SolarShield");
    v.push("bracket:MountMinus");
    // Table lines 54/56 (their TorsoMinus/TorsoPlus pair nets to plus) keep the offset applied up to 28 (line 66); 70 ends it.
    v.push("DrawPlayer_27_HeldItem#2");
    v.push("DrawPlayer_28_ArmOverItem");
    // Renderer line 240: 29_OnhandAcc after 28 (7e5-s6).
    v.push("DrawPlayer_29_OnhandAcc");
    // Renderer 241: 30_BladedGlove, before the late front part (7e5-s6c).
    v.push("DrawPlayer_30_BladedGlove");
    // Renderer 244 (when not drawFrontAccInNeckAccLayer): the front part after the bladed glove (7e5-s6). The neck-layer
    // position (renderer 223) is not ported: those states are recorded as unported in player_acc.rs.
    v.push("DrawPlayer_32_FrontAcc_FrontPart");
    v.push("bracket:TorsoMinus");
    // Table line 42 (OverFrontArm): the held item after the late front part and its TorsoMinus (7e6-a).
    v.push("DrawPlayer_27_HeldItem#3");
    // 31_ProjectileOverArm (7e7-m): the held projectile index, after 27#3 and before 33 (vanilla table order).
    v.push("DrawPlayer_31_ProjectileOverArm");
    // Table line 60 (33_FrozenOrWebbedDebuff, after 31_ProjectileOverArm; the offset is back to 0 here).
    v.push("DrawPlayer_33_FrozenOrWebbedDebuff");
    // After 33 (7e7-a, 7e7-b): 34_ElectrifiedDebuffFront, then 35_IceBarrier.
    v.push("DrawPlayer_34_ElectrifiedDebuffFront");
    v.push("DrawPlayer_35_IceBarrier");
    // 36_CTG and 37_BeetleBuff (7e7-e, 7e7-f).
    v.push("DrawPlayer_36_CTG");
    v.push("DrawPlayer_37_BeetleBuff");
    // 38_EyebrellaCloud (7e8-s4): the light sample at Top + (0, -30) comes from `BodyEnv::light`.
    v.push("DrawPlayer_38_EyebrellaCloud");
    v
}

/// The layers of the body that are ported, by call name, with the function that draws each.
pub type BodyFn = fn(&mut BodyDraw, &mut BodyEnv<'_>);

pub fn body_fn(name: &str) -> Option<BodyFn> {
    Some(match name {
        "DrawPlayer_12_Skin" => draw_12_skin,
        "DrawPlayer_13_Leggings" => draw_13_leggings,
        "DrawPlayer_14_Shoes" => draw_14_shoes,
        "DrawPlayer_01_BackHair" => draw_01_back_hair,
        "DrawPlayer_01_3_BackHead" => crate::player_head::draw_01_3_back_head,
        "DrawPlayer_21_Head" => crate::player_head::draw_21_head,
        "DrawPlayer_20_NeckAcc" => crate::player_head::draw_20_neck_acc,
        "DrawPlayer_21_1_Magiluminescence" => crate::player_head::draw_21_1_magiluminescence,
        "DrawPlayer_22_FaceAcc" => crate::player_head::draw_22_face_acc,
        "DrawPlayer_09_Wings" => crate::player_wings::draw_09_wings,
        "DrawPlayer_08_Backpacks" => crate::player_back::draw_08_backpacks,
        "DrawPlayer_08_1_Tails" => crate::player_back::draw_08_1_tails,
        "DrawPlayer_10_BackAcc" => crate::player_back::draw_10_back_acc,
        "DrawPlayer_11_Balloons" => crate::player_balloon::draw_11_balloons,
        "DrawPlayer_01_2_JimsCloak" => crate::player_shield::draw_01_2_jims_cloak,
        "DrawPlayer_25_Shield" => crate::player_shield::draw_25_shield,
        "DrawPlayer_26_SolarShield" => crate::player_shield::draw_26_solar_shield,
        "DrawPlayer_18_OffhandAcc" => crate::player_acc::draw_18_offhand_acc,
        "DrawPlayer_19_WaistAcc" => crate::player_acc::draw_19_waist_acc,
        "DrawPlayer_29_OnhandAcc" => crate::player_acc::draw_29_onhand_acc,
        "DrawPlayer_30_BladedGlove" => crate::player_glove::draw_30_bladed_glove,
        "DrawPlayer_27_HeldItem#1" => crate::player_held::draw_27_behind_back_arm,
        "DrawPlayer_27_HeldItem#2" => crate::player_held::draw_27_behind_front_arm,
        "DrawPlayer_27_HeldItem#3" => crate::player_held::draw_27_over_front_arm,
        "DrawPlayer_32_FrontAcc_BackPart" => crate::player_acc::draw_32_front_acc_back_part,
        "DrawPlayer_32_FrontAcc_FrontPart" => crate::player_acc::draw_32_front_acc_front_part,
        "DrawPlayer_12_1_BalloonFronts" => crate::player_balloon::draw_12_1_balloon_fronts,
        "DrawPlayer_13_ArmorBackCoat" => draw_13_armor_back_coat,
        "DrawPlayer_15_SkinLongCoat" => draw_15_skin_long_coat,
        "DrawPlayer_16_ArmorLongCoat" => draw_16_armor_long_coat,
        "DrawPlayer_17_Torso" => draw_17_torso,
        "DrawPlayer_28_ArmOverItem" => draw_28_arm_over_item,
        "DrawPlayer_02_MountBehindPlayer" => crate::player_mount::draw_02_mount_behind_player,
        "DrawPlayer_23_MountFront" => crate::player_mount::draw_23_mount_front,
        "DrawPlayer_03_Carpet" => crate::player_debuff::draw_03_carpet,
        "DrawPlayer_03_PortableStool" => crate::player_debuff::draw_03_portable_stool,
        "DrawPlayer_06_WebbedDebuffBack" => crate::player_debuff::draw_06_webbed_back,
        "DrawPlayer_07_LeinforsHairShampoo" => crate::player_shampoo::draw_07_leinfors_hair_shampoo,
        "DrawPlayer_24_Pulley" => crate::player_debuff::draw_24_pulley,
        "DrawPlayer_33_FrozenOrWebbedDebuff" => crate::player_debuff::draw_33_frozen_or_webbed,
        "DrawPlayer_04_ElectrifiedDebuffBack" => crate::player_overlay::draw_04_electrified_back,
        "DrawPlayer_34_ElectrifiedDebuffFront" => crate::player_overlay::draw_34_electrified_front,
        "DrawPlayer_35_IceBarrier" => crate::player_overlay::draw_35_ice_barrier,
        "DrawPlayer_05_ForbiddenSetRing" => crate::player_overlay::draw_05_forbidden_ring,
        "DrawPlayer_05_2_SafemanSun" => crate::player_overlay::draw_05_2_safeman_sun,
        "DrawPlayer_JimsDroneRadio" => crate::player_overlay::draw_jims_drone_radio,
        "DrawPlayer_36_CTG" => crate::player_overlay::draw_36_ctg,
        "DrawPlayer_37_BeetleBuff" => crate::player_overlay::draw_37_beetle_buff,
        "DrawPlayer_38_EyebrellaCloud" => crate::player_overlay::draw_38_eyebrella_cloud,
        "DrawPlayer_31_ProjectileOverArm" => crate::player_overlay::draw_31_projectile_over_arm,
        "bracket:TorsoPlus" => torso_plus,
        "bracket:TorsoMinus" => torso_minus,
        "bracket:MountPlus" => mount_plus,
        "bracket:MountMinus" => mount_minus,
        _ => return None,
    })
}

/// The body layers the port does not draw yet (their quads make a state not comparable).
pub const BODY_LAYERS_NOT_PORTED: &[&str] = &[];

/// Record layers ported only in part: a state is comparable only when the record's quads of the layer that are outside the
/// ported sub-draw are absent (the checker reports the rest as not comparable).
pub const PARTIAL_LAYERS: &[&str] = &["DrawPlayer_21_Head"];

/// `GetMatchingBodyExtensionBack` (PlayerDrawLayers.cs 1446): the back extension of a body (251's 239).
pub fn matching_body_extension_back(body: i32) -> i32 {
    if body == 251 { 239 } else { -1 }
}

/// `GetMatchingBodyExtension` (PlayerDrawLayers.cs 1849): the leg sheet a long coat's body extends into (-1 for none).
pub fn matching_body_extension(body: i32, male: bool) -> i32 {
    match body {
        200 => 149,
        202 => 151,
        201 => 150,
        209 => 160,
        207 => 161,
        198 => 162,
        182 => 163,
        168 => 164,
        73 => 170,
        52 => if male { 171 } else { 172 },
        187 => 173,
        205 => 174,
        53 => if male { 175 } else { 176 },
        210 => if male { 178 } else { 177 },
        211 => if male { 182 } else { 181 },
        218 => 195,
        222 => if male { 201 } else { 200 },
        225 => 206,
        236 => 221,
        237 => 223,
        89 => 186,
        81 => 169,
        251 => 238,
        _ => -1,
    }
}

/// `DrawLongCoat` (PlayerDrawLayers.cs 1825): the coat's leg quad, and for special coat 238 its chicken-bones glow (not
/// ported: the glow colour reads the wrapped lerp of the misc counter and the stealth, recorded as unported).
fn draw_long_coat(b: &mut BodyDraw, env: &BodyEnv, cdd: DrawData, special_leg_coat: i32) {
    b.push(cdd.clone());
    if special_leg_coat == 238 {
        let mut item = cdd;
        item.texture = glow_tex(env, 363);
        item.color = multiply(chicken_bones_glow(b), 1f32 - b.shadow);
        b.push(item);
    }
}

/// `DrawPlayer_15_SkinLongCoat` (PlayerDrawLayers.cs 1779): the skin's legs under a long coat, for skins 3, 7 and 8 with no
/// body armour.
pub fn draw_15_skin_long_coat(b: &mut BodyDraw, env: &mut BodyEnv) {
    let skin = b.skin_var;
    if (skin == 3 || skin == 8 || skin == 7) && (b.body <= 0 || b.body >= 262) && !b.invis {
        if b.is_sitting {
            let tex = players_tex(env, skin, 14);
            let color = b.color_shirt;
            let leg = b.legs;
            draw_sitting_legs(b, env, tex, color, 0, leg, [0f32, 0f32], true);
            return;
        }
        let pos = b.leg_pos(env);
        let d = DrawData::new8(players_tex(env, skin, 14), pos, Some(b.leg_frame), b.color_shirt, b.leg_rotation, b.leg_vect, 1f32, b.player_effect);
        b.push(d);
    }
}

/// `DrawPlayer_16_ArmorLongCoat` (PlayerDrawLayers.cs 1793): the body's and the coat's leg sheets under the long coat.
/// The seated coat draws through `DrawSittingLegs` (and returns, for the coat); leg 195 has no seated draw.
pub fn draw_16_armor_long_coat(b: &mut BodyDraw, env: &mut BodyEnv) {
    let ext = matching_body_extension(b.body, b.male);
    if ext != -1 {
        let sit = b.is_sitting && ext != 195;
        if sit {
            let tex = armor_leg_tex(env, ext);
            let color = b.color_armor_body;
            draw_sitting_legs(b, env, tex, color, b.copied.body, ext, [0f32, 0f32], false);
        } else {
            let pos = b.leg_pos(env);
            let cdd = DrawData { shader: b.copied.body, ..DrawData::new8(armor_leg_tex(env, ext), pos, Some(b.leg_frame), b.color_armor_body, b.leg_rotation, b.leg_vect, 1f32, b.player_effect) };
            draw_long_coat(b, env, cdd, ext);
        }
    }
    let ext2 = matching_body_extension(b.coat, b.male);
    if ext2 != -1 {
        if b.is_sitting && ext2 != 195 {
            let tex = armor_leg_tex(env, ext2);
            let color = b.color_armor_body;
            draw_sitting_legs(b, env, tex, color, b.copied.coat, ext2, [0f32, 0f32], false);
            return;
        }
        let pos = b.leg_pos(env);
        let cdd = DrawData { shader: b.copied.coat, ..DrawData::new8(armor_leg_tex(env, ext2), pos, Some(b.leg_frame), b.color_armor_body, b.leg_rotation, b.leg_vect, 1f32, b.player_effect) };
        draw_long_coat(b, env, cdd, ext2);
    }
}

/// `TextureAssets.ArmorArm[k]` (`Images/Armor_Arm_k`).
fn armor_arm_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Armor_Arm_{k}"))
}

/// `TextureAssets.AccHandsOnComposite[k]` (`Images/Accessories/Acc_HandsOn_k`).
fn acc_hands_on_composite_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Accessories/Acc_HandsOn_{k}"))
}

/// `DrawPlayer_28_ArmOverItem` (PlayerDrawLayers.cs 3615): the arm over the held item. Mount 54's arm is the mount's
/// own draw (drawType 3, `Mount.Draw` from this layer; 7e6-d).
pub fn draw_28_arm_over_item(b: &mut BodyDraw, env: &mut BodyEnv) {
    if b.mount_active && b.mount_type == 54 {
        let mut st = std::mem::take(&mut b.mount);
        crate::player_mount::draw(b, env, 3, &mut st);
        b.mount = st;
        return;
    }
    if b.composite.uses_composite_torso {
        draw_28_arm_over_item_composite(b, env);
        return;
    }
    if b.body > 0 && b.body < 262 {
        let frame = b.body_frame;
        let mut num = b.armor_adjust;
        let mut clipped = frame;
        clipped[0] += num;
        clipped[2] -= num;
        if b.direction == -1 {
            num = 0;
        }
        if b.invis && (b.body == 21 || b.body == 22) {
            return;
        }
        if b.missing_hand && !b.invis {
            if b.missing_arm {
                let pos = body_origin(b, env);
                let d = DrawData::new8(players_tex(env, b.skin_var, 7), pos, Some(frame), b.color_body_skin, b.body_rotation, b.body_vect, 1f32, b.player_effect);
                b.push(d);
            }
            let pos = body_origin(b, env);
            let d = DrawData::new8(players_tex(env, b.skin_var, 9), pos, Some(frame), b.color_body_skin, b.body_rotation, b.body_vect, 1f32, b.player_effect);
            b.push(d);
        }
        let pos = torso_origin_offset(b, env, num);
        let d = DrawData::new8(armor_arm_tex(env, b.body), pos, Some(clipped), b.color_armor_body, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
        if b.arm_glow_mask != -1 {
            let pos = torso_origin_offset(b, env, num);
            let d = DrawData::new8(glow_tex(env, b.arm_glow_mask), pos, Some(clipped), b.arm_glow_color, b.body_rotation, b.body_vect, 1f32, b.player_effect);
            b.push(d);
        }
        if b.body == 205 {
            let color = rgba(100, 100, 100, 0);
            let mut seed = (b.misc_counter / 4) as u64;
            for _ in 0..4 {
                let x = random_int(&mut seed, -10, 11) as f32 * 0.2f32;
                let y = random_int(&mut seed, -10, 1) as f32 * 0.15f32;
                let base = torso_origin_offset(b, env, num);
                let pos = [base[0] + x, base[1] + y];
                let d = DrawData::new8(glow_tex(env, 240), pos, Some(clipped), color, b.body_rotation, b.body_vect, 1f32, b.player_effect);
                b.push(d);
            }
        }
    } else if !b.invis {
        let pos = body_origin(b, env);
        let d = DrawData::new8(players_tex(env, b.skin_var, 7), pos, Some(b.body_frame), b.color_body_skin, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
        let pos = body_origin(b, env);
        let d = DrawData::new8(players_tex(env, b.skin_var, 8), pos, Some(b.body_frame), b.color_under_shirt, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
        let pos = body_origin(b, env);
        let d = DrawData::new8(players_tex(env, b.skin_var, 13), pos, Some(b.body_frame), b.color_shirt, b.body_rotation, b.body_vect, 1f32, b.player_effect);
        b.push(d);
    }
}

/// `DrawPlayer_28_ArmOverItemComposite` (PlayerDrawLayers.cs 3693): the composite front arm and shoulder, the coat's, and
/// the hands-on accessory.
fn draw_28_arm_over_item_composite(b: &mut BodyDraw, env: &mut BodyEnv) {
    let body_rotation = b.body_rotation;
    let front_arm_rot = b.composite.composite_front_arm_rotation;
    let front_shoulder_off = b.composite.front_shoulder_offset;
    let arm_frame = b.composite.comp_front_arm_frame;
    let shoulder_frame = b.composite.comp_front_shoulder_frame;
    let shoulder_over = b.composite.comp_shoulder_over_front_arm;
    let hide_shoulders = b.composite.hide_composite_shoulders;
    let hides_top = b.hides_top_skin;
    let rotation = body_rotation + front_arm_rot;
    let off = composite_offset_front_arm(b);
    let mut vector = composite_headgear_origin(b, env);
    let mut body_vect = b.body_vect;
    body_vect = [body_vect[0] + off[0], body_vect[1] + off[1]];
    vector = [vector[0] + off[0], vector[1] + off[1]];
    let position = [vector[0] + front_shoulder_off[0], vector[1] + front_shoulder_off[1]];
    if arm_frame[0] / arm_frame[2] >= 7 {
        vector[0] += if b.player_effect & FLIP_H == 0 { 1f32 } else { -1f32 };
        vector[1] += if b.player_effect & FLIP_V == 0 { 1f32 } else { -1f32 };
    }
    let body_ok = b.body > 0 && b.body < 262;
    let coat_ok = b.coat > 0 && b.coat < 262;
    let (num2, num3) = if shoulder_over { (1, 0) } else { (0, 1) };
    if body_ok {
        if !b.invis || is_armor_drawn_when_invisible(b.body) {
            for i in 0..2 {
                if !b.invis && i == num3 && !hides_top {
                    if b.missing_arm {
                        let d = DrawData::new8(players_tex(env, b.skin_var, 7), vector, Some(arm_frame), b.color_body_skin, rotation, body_vect, 1f32, b.player_effect);
                        b.push(d);
                    }
                    if b.missing_hand {
                        let d = DrawData::new8(players_tex(env, b.skin_var, 9), vector, Some(arm_frame), b.color_body_skin, rotation, body_vect, 1f32, b.player_effect);
                        b.push(d);
                    }
                }
                if i == num2 && !hide_shoulders {
                    // vanilla DrawPlayer_28_ArmOverItemComposite: shader = cBody (7g3 f)
                    let d = DrawData { shader: b.copied.body, ..DrawData::new8(armor_body_composite_tex(env, b.body), position, Some(shoulder_frame), b.color_armor_body, body_rotation, body_vect, 1f32, b.player_effect) };
                    draw_composite_armor_piece(b, env, CompositeContext::FrontShoulder, d, b.body);
                    if b.body == 71 {
                        let d = DrawData::new8(extra_tex(env, 277), position, Some(shoulder_frame), b.color_armor_body, body_rotation, body_vect, 1f32, b.player_effect);
                        draw_composite_armor_piece(b, env, CompositeContext::FrontShoulder, d, b.body);
                        if b.legs == 60 {
                            // vanilla: shader = cLegs for the legs-60 extra piece (7g3 f)
                            let d = DrawData { shader: b.copied.legs, ..DrawData::new8(extra_tex(env, 275), position, Some(shoulder_frame), b.color_armor_body, body_rotation, body_vect, 1f32, b.player_effect) };
                            draw_composite_armor_piece(b, env, CompositeContext::FrontShoulder, d, b.body);
                        }
                    }
                }
                if i == num3 {
                    // vanilla DrawPlayer_28_ArmOverItemComposite: shader = cBody (7g3 f)
                    let d = DrawData { shader: b.copied.body, ..DrawData::new8(armor_body_composite_tex(env, b.body), vector, Some(arm_frame), b.color_armor_body, rotation, body_vect, 1f32, b.player_effect) };
                    draw_composite_armor_piece(b, env, CompositeContext::FrontArm, d, b.body);
                    if b.body == 71 {
                        let d = DrawData::new8(extra_tex(env, 277), vector, Some(arm_frame), b.color_armor_body, rotation, body_vect, 1f32, b.player_effect);
                        draw_composite_armor_piece(b, env, CompositeContext::FrontArm, d, b.body);
                    }
                }
            }
        }
    } else if !b.invis {
        for j in 0..2 {
            if j == num2 {
                if !hides_top {
                    let d = DrawData::new8(players_tex(env, b.skin_var, 7), position, Some(shoulder_frame), b.color_body_skin, body_rotation, body_vect, 1f32, b.player_effect);
                    b.push(d);
                }
                if !hide_shoulders {
                    let d = DrawData::new8(players_tex(env, b.skin_var, 8), position, Some(shoulder_frame), b.color_under_shirt, body_rotation, body_vect, 1f32, b.player_effect);
                    b.push(d);
                    let d = DrawData::new8(players_tex(env, b.skin_var, 13), position, Some(shoulder_frame), b.color_shirt, body_rotation, body_vect, 1f32, b.player_effect);
                    b.push(d);
                    let d = DrawData::new8(players_tex(env, b.skin_var, 6), position, Some(shoulder_frame), b.color_shirt, body_rotation, body_vect, 1f32, b.player_effect);
                    b.push(d);
                    // DrawPlayer_28_ArmOverItemComposite (PlayerDrawLayers.cs 3800): head 269's front shoulder (7e4-f).
                    if b.head == 269 {
                        crate::player_head::front_shoulder_head_269(b, env);
                    }
                }
            }
            if j == num3 {
                if !hides_top {
                    let d = DrawData::new8(players_tex(env, b.skin_var, 7), vector, Some(arm_frame), b.color_body_skin, rotation, body_vect, 1f32, b.player_effect);
                    b.push(d);
                }
                let d = DrawData::new8(players_tex(env, b.skin_var, 8), vector, Some(arm_frame), b.color_under_shirt, rotation, body_vect, 1f32, b.player_effect);
                b.push(d);
                let d = DrawData::new8(players_tex(env, b.skin_var, 13), vector, Some(arm_frame), b.color_shirt, rotation, body_vect, 1f32, b.player_effect);
                b.push(d);
                let d = DrawData::new8(players_tex(env, b.skin_var, 6), vector, Some(arm_frame), b.color_shirt, rotation, body_vect, 1f32, b.player_effect);
                b.push(d);
            }
        }
    }
    if coat_ok && (!b.invis || is_armor_drawn_when_invisible(b.coat)) {
        for k in 0..2 {
            if k == num2 && !hide_shoulders {
                // vanilla DrawPlayer_28_ArmOverItemComposite: shader = cCoat (7g3 f)
                let d = DrawData { shader: b.copied.coat, ..DrawData::new8(armor_body_composite_tex(env, b.coat), position, Some(shoulder_frame), b.color_armor_body, body_rotation, body_vect, 1f32, b.player_effect) };
                draw_composite_armor_piece(b, env, CompositeContext::FrontShoulder, d, b.coat);
            }
            if k == num3 {
                let d = DrawData { shader: b.copied.coat, ..DrawData::new8(armor_body_composite_tex(env, b.coat), vector, Some(arm_frame), b.color_armor_body, rotation, body_vect, 1f32, b.player_effect) };
                draw_composite_armor_piece(b, env, CompositeContext::FrontArm, d, b.coat);
            }
        }
    }
    if b.handon > 0 && b.handon < HANDON_COUNT {
        let d = DrawData::new8(acc_hands_on_composite_tex(env, b.handon), vector, Some(arm_frame), b.color_armor_body, rotation, body_vect, 1f32, b.player_effect);
        draw_composite_armor_piece(b, env, CompositeContext::FrontArmAccessory, d, -1);
    }
}

/// `DrawPlayer_13_ArmorBackCoat` (PlayerDrawLayers.cs 1440): the back coat's leg sheet (body 251's 239). Its leg origin
/// is the plain leg origin; the seated draw adds `seatYOffset`. No state of the sweep has the back coat (0 of 0 quads).
pub fn draw_13_armor_back_coat(b: &mut BodyDraw, env: &mut BodyEnv) {
    let ext = matching_body_extension_back(b.coat);
    if ext == -1 {
        return;
    }
    if b.is_sitting && ext != 195 {
        let tex = armor_leg_tex(env, ext);
        let color = b.color_armor_body;
        draw_sitting_legs(b, env, tex, color, b.copied.coat, ext, [0f32, b.seat_y], false);
        return;
    }
    let pos = b.leg_pos(env);
    let cdd = DrawData { shader: b.copied.coat, ..DrawData::new8(armor_leg_tex(env, ext), pos, Some(b.leg_frame), b.color_armor_body, b.leg_rotation, b.leg_vect, 1f32, b.player_effect) };
    draw_long_coat(b, env, cdd, ext);
}

/// `GetChickenBonesGlowColor(scaleByShadow: true)` (PlayerDrawLayers.cs 164): white at alpha 0, scaled by the pulse of the
/// misc counter (`WrappedLerp` of `(miscCounter % 100) / 100`, remapped to 0.8..1), then the immune alpha of the shadow.
/// Transparent while the player is hidden.
fn chicken_bones_glow(b: &BodyDraw) -> Rgba {
    if b.hide_entire_player || b.hide_except_helmets {
        return TRANSPARENT;
    }
    let t = (b.misc_counter % 100) as f32 / 100f32;
    let mut w = t * 2f32;
    if w > 1f32 {
        w = 2f32 - w;
    }
    let pulse = 0.8f32 + (1f32 - 0.8f32) * w.clamp(0f32, 1f32);
    let base = multiply(Rgba { r: 255, g: 255, b: 255, a: 0 }, pulse);
    get_immune_alpha_pure(base, b.immune_alpha, b.shimmer_transparency, b.shadow)
}

/// `Player.GetHairSettings` (Player.cs 16902-17033): the head's and the hair's flags. `head` and `face` are the ids (-1 for
/// none), `face_head` the face-head id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HairSettings {
    pub full_hair: bool,
    pub hat_hair: bool,
    pub hide_hair: bool,
    pub back_hair_draw: bool,
    pub draws_back_hair_without_headgear: bool,
}

const FULL_HAIR_HEADS: &[i32] = &[
    10, 12, 28, 42, 62, 97, 106, 113, 116, 119, 133, 138, 139, 163, 178, 181, 191, 198, 217, 218, 220, 222, 224, 225, 228, 229,
    230, 232, 235, 238, 242, 243, 244, 245, 272, 273, 274, 277, 284, 290,
];

const HAT_HAIR_HEADS: &[i32] = &[
    13, 14, 15, 16, 18, 21, 24, 25, 26, 29, 40, 44, 51, 56, 59, 60, 63, 64, 65, 67, 68, 69, 81, 92, 94, 95, 100, 114, 121, 126,
    130, 136, 140, 143, 145, 158, 159, 161, 182, 184, 190, 195, 215, 216, 219, 223, 226, 227, 231, 233, 234, 262, 263, 264, 265,
    267, 275, 279, 280, 281, 286, 289, 292,
];

/// `ArmorIDs.Face.Sets.PreventHairDraw` (ArmorIDs.cs 2180): faces 2, 3, 4 and 19.
const FACE_PREVENTS_HAIR: &[i32] = &[2, 3, 4, 19];

pub fn hair_settings(head: i32, hair: i32, face: i32, face_head: i32) -> HairSettings {
    let mut s = HairSettings::default();
    if head == 0 || head == 259 {
        s.draws_back_hair_without_headgear = true;
    } else if FULL_HAIR_HEADS.contains(&head) {
        s.full_hair = true;
    } else if HAT_HAIR_HEADS.contains(&head) {
        s.hat_hair = true;
    }
    if face > -1 && FACE_PREVENTS_HAIR.contains(&face) {
        s.hide_hair = true;
    }
    if face_head > -1 && head != 0 {
        s.hide_hair = true;
    }
    let n = hair;
    s.back_hair_draw = n > 50 && (n < 56 || n > 63) && (n < 74 || n > 77) && (n < 88 || n > 89) && n != 94 && n != 100 && n != 104 && n != 112 && n < 116;
    if matches!(n, 133 | 134 | 146 | 162 | 6) {
        s.back_hair_draw = true;
    }
    s
}

/// `Player.GetHairDrawOffset` (Player.cs 4535): hair 163 (not a hat) and 164 move with `Directions` = (direction, gravDir).
pub fn hair_draw_offset(hair: i32, hat: bool, direction: f32, grav_dir: f32) -> [f32; 2] {
    if !hat && hair == 163 {
        return [0f32 * direction, -2f32 * grav_dir];
    }
    if hair == 164 {
        return [-2f32 * direction, 0f32 * grav_dir];
    }
    [0f32, 0f32]
}

/// `DrawPlayer_01_BackHair` (PlayerDrawLayers.cs 199): the hair behind the head, for hair that draws behind (the back hair
/// sheet when the head is none or the hair is full, the alternate sheet under a hat). Its origin is the head vector.
pub fn draw_01_back_hair(b: &mut BodyDraw, env: &mut BodyEnv) {
    let st = hair_settings(b.head, b.hair, b.face, b.face_head);
    if st.hide_hair || !st.back_hair_draw {
        return;
    }
    // Position: the body's origin without the body position and the frame centre, plus the head position, the head vector
    // and the hair's offset.
    let bf = b.body_frame;
    let x = (b.position[0] - env.screen[0] - (bf[2] / 2) as f32 + (b.width / 2) as f32) as i32;
    let y = (b.position[1] - env.screen[1] + b.height as f32 - bf[3] as f32 + 4f32) as i32;
    let head_vect = [b.leg_frame[2] as f32 * 0.5f32, b.leg_frame[3] as f32 * 0.4f32];
    let offset = hair_draw_offset(b.hair, st.hat_hair, b.direction as f32, b.grav_dir);
    let pos = [
        x as f32 + b.head_position[0] + head_vect[0] + offset[0],
        y as f32 + b.head_position[1] + head_vect[1] + offset[1],
    ];
    // hairBackFrame: the body frame less two rows, moved up by 336 (not below 0).
    let mut frame = bf;
    frame[3] -= 2;
    frame[1] -= 336;
    if frame[1] < 0 {
        frame[1] = 0;
    }
    if st.draws_back_hair_without_headgear || b.head == -1 || st.full_hair {
        let mut d = DrawData::new8(players_hair_tex(env, b.hair), pos, Some(frame), b.color_hair, b.head_rotation, head_vect, 1f32, b.player_effect);
        d.shader = b.hair_dye_packed;
        b.push(d);
    } else if st.hat_hair {
        let mut d = DrawData::new8(players_hair_alt_tex(env, b.hair), pos, Some(frame), b.color_hair, b.head_rotation, head_vect, 1f32, b.player_effect);
        d.shader = b.hair_dye_packed;
        b.push(d);
    }
}

/// `TextureAssets.PlayerHair[k]` is `Images/Player_Hair_{k+1}` (the loader's index is one past the hair id).
pub(crate) fn players_hair_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &hair_sheet(k))
}

pub fn hair_sheet(hair: i32) -> String {
    format!("Images/Player_Hair_{}", hair + 1)
}

/// `TextureAssets.PlayerHairAlt[k]` is `Images/Player_HairAlt_{k+1}` (AssetInitializer.cs 460).
pub(crate) fn players_hair_alt_tex(env: &BodyEnv, k: i32) -> Option<Tex> {
    named_tex(env, &format!("Images/Player_HairAlt_{}", k + 1))
}
