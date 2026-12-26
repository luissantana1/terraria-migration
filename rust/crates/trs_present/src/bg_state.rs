//! Plan 69 (7f1b): vanilla's background state machine, the state the background sweep records (`[bg-state]` lines of
//! `ProbeBgSweepAll`, Main.cs as pristine). Each function follows vanilla's float order and branch order.
//!
//! Ported (state only; the draws are not here):
//! * `DoUpdate_AnimateBackgrounds` and `_UpdateForest` (Main.cs 19852-19935): the forest sets' animation.
//! * `DrawBG` (65360): the colour copy, the style transition (`DrawBG_HandleBackgroundTransition`, 65452), the instant
//!   transition, and the two `UpdateBGVisibility_*` calls (65479, 65537, with `DrawBG_ModifyBGFarBackLayerAlpha`, 65683).
//! * `GetPreferredBGStyleForPlayer` (65603).
//! * `DrawBackground` (53912): the underground style pick (`DrawBackground_PickUndergroundBackgroundStyle`, 55149), the
//!   underground transition, the back-texture tables (`DrawBackground_UpdateBackgroundStyles`, 54916), and the brightness
//!   vanilla writes at the end of the call (53966).
//!
//! NOT ported here (they write recorded geometry and sit in the draws; the next sub-step of 7f1b):
//! * `DrawSurfaceBG` and its helpers (Main.cs 60628-62300): `bgTopY`, `bgStartX`, `bgStartY`, `bgScale`, `bgParallax`,
//!   `bgWidthScaled`, `ColorOfSurfaceBackgroundsModified`, and the cloud background's own state (`cloudBGAlpha`, `cloudBGX`).
//! * `SetBackgroundOffsets` (61729), which the surface branches call.
//! * the `DrawBackground_*` layers (53971-56200), which write `bgTopY`, `bgStartX`, `bgStartY`, `bgLoopsY` in their loops.
//! * `OldDrawBackground` (used when `BackgroundEnabled` is false; the sweep runs with it on, and `background_enabled` must be true).
//! * the `gameMenu` branches (the menu's own style) and the `Capture` overrides of the visibility functions.
//!
//! The inputs the client lacks (the zone flags and tile counts, the world's background ids, the cave and forest columns,
//! the desert variant sets, the camera) are explicit: [`Scene`], [`BgWorld`], [`Screen`]. The state is [`BgState`].

/// The forest styles of `SurfaceBackgroundID.Sets.IsForest` (0, 10, 11, 12).
pub fn is_forest(style: i32) -> bool {
    matches!(style, 0 | 10 | 11 | 12)
}

/// `SurfaceBackgroundID.Sets.IsDesertVariant` (2, 5, 13, 14).
pub fn is_desert_variant(style: i32) -> bool {
    matches!(style, 2 | 5 | 13 | 14)
}

/// `Main.PlayerSceneMetrics` as the background code reads it: the zone flags, the tile counts, and the two thresholds
/// that `SceneMetrics.SnowTileThreshold` and `JungleTileThreshold` give (the normal world: `SnowTileNormalThreshold` 1500,
/// `JungleTileThreshold` 140).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scene {
    pub zone_beach: bool,
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub zone_hallow: bool,
    pub zone_jungle: bool,
    pub zone_snow: bool,
    pub zone_desert: bool,
    pub zone_glowshroom: bool,
    pub evil_tile_count: i32,
    pub blood_tile_count: i32,
    pub holy_tile_count: i32,
    pub honey_block_count: i32,
    pub snow_tile_count: i32,
    pub jungle_tile_count: i32,
    pub snow_tile_threshold: i32,
    pub jungle_tile_threshold: i32,
}

/// Which desert variant sets have a background (`BackgroundVariant.HasAny` of `Main.desertBackgroundSet`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DesertSets {
    pub pure: bool,
    pub corrupt: bool,
    pub hallow: bool,
    pub crimson: bool,
}

/// The world's fixed inputs to the background state: the world header rows, the cave and forest columns, the style
/// variants, the world's background ids (the forest ones are `WorldGen.treeBG1..4`, read by `GetCurrentBackgroundOfStyle`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BgWorld {
    /// Behind the title screen: `Main.dayTime`, which picks the style there.
    pub menu_day: Option<bool>,
    pub world_surface: f64,
    pub rock_layer: f64,
    pub max_tiles_y: i32,
    pub cave_back_x: [i32; 4],
    pub cave_back_style: [i32; 4],
    pub tree_x: [i32; 4],
    pub ice_back_style: i32,
    pub jungle_back_style: i32,
    pub hell_back_style: i32,
    pub world_id: i32,
    pub jungle_bg: i32,
    pub hallow_bg: i32,
    /// `WorldGen.treeBG1`, `treeBG2`, `treeBG3`, `treeBG4` (the styles 0, 10, 11, 12).
    pub tree_bg: [i32; 4],
    pub desert: DesertSets,
    /// `Main.BackgroundEnabled`. The port covers the enabled path only (`DrawBackground` otherwise runs `OldDrawBackground`).
    pub background_enabled: bool,
}

/// The camera: `Main.screenPosition` and the screen size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
}

/// The background state the sweep records (the fields of `BgFields` that the state machine writes), plus the
/// animation counters vanilla keeps per forest index.
#[derive(Clone, Debug, PartialEq)]
pub struct BgState {
    pub bg_style: i32,
    pub bg_delay: i32,
    pub instant_bg_transition_counter: i32,
    pub background_layer_transition_speed: f32,
    pub underground_background: i32,
    pub old_underground_background: i32,
    pub ug_back_transition: f32,
    pub alpha_front_layer: [f32; 16],
    pub alpha_far_back_layer: [f32; 16],
    /// `Main.bgScroll` (written only by the scroll code outside these paths; the sweep keeps it at 0).
    pub bg_scroll: i32,
    /// `treeMntBGSet1..4` as `[far, near]` pairs (the forest animation rewrites the second entry, and the first one).
    pub tree_mnt_bg_set: [[i32; 2]; 4],
    /// `Main.bgFrameCounter` and `Main.bgFrame`, indexed by the forest index (0, 10, 11, 12) as vanilla does.
    pub bg_frame_counter: [i32; 16],
    pub bg_frame: [i32; 16],
    /// `_drawBackground_backTexture` and `_drawBackground_oldBackTexture`.
    pub draw_background_back_texture: [i32; 7],
    pub draw_background_old_back_texture: [i32; 7],
    /// `Main.ColorOfTheSkies` and `ColorOfSurfaceBackgroundsBase`, as the packed colour (`Color.PackedValue`).
    pub color_of_the_skies: u32,
    pub color_of_surface_backgrounds_base: u32,
    /// `Lighting.GlobalBrightness` as `DrawBackground` leaves it.
    pub global_brightness: f32,
}

impl Default for BgState {
    fn default() -> Self {
        BgState {
            bg_style: 0,
            bg_delay: 0,
            instant_bg_transition_counter: 2,
            background_layer_transition_speed: 0.0,
            underground_background: 0,
            old_underground_background: 0,
            ug_back_transition: 0.0,
            alpha_front_layer: [0.0; 16],
            alpha_far_back_layer: [0.0; 16],
            bg_scroll: 0,
            tree_mnt_bg_set: [[0, 0]; 4],
            bg_frame_counter: [0; 16],
            bg_frame: [0; 16],
            draw_background_back_texture: [0; 7],
            draw_background_old_back_texture: [0; 7],
            color_of_the_skies: 0,
            color_of_surface_backgrounds_base: 0,
            global_brightness: 1.0,
        }
    }
}

/// `MathHelper.Clamp` for floats: `value < min ? min : value > max ? max : value`.
fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// `DoUpdate_AnimateBackgrounds` (Main.cs 19852): the four forest sets, in vanilla's order (bgIndex 0, 10, 11, 12).
pub fn animate_backgrounds(st: &mut BgState) {
    update_forest(st, 0, 0);
    update_forest(st, 10, 1);
    update_forest(st, 11, 2);
    update_forest(st, 12, 3);
}

/// `DoUpdate_AnimateBackgrounds_UpdateForest` (Main.cs 19860-19935). `set` is the index into `tree_mnt_bg_set`.
fn update_forest(st: &mut BgState, bg_index: usize, set: usize) {
    let mut s = st.tree_mnt_bg_set[set];
    if s[1] == 94 || (114..=116).contains(&s[1]) {
        st.bg_frame_counter[bg_index] += 1;
        if st.bg_frame_counter[bg_index] >= 6 {
            st.bg_frame_counter[bg_index] = 0;
            st.bg_frame[bg_index] += 1;
            if st.bg_frame[bg_index] >= 4 {
                st.bg_frame[bg_index] = 0;
            }
        }
        s[1] = match st.bg_frame[bg_index] {
            0 => 94,
            1 => 114,
            2 => 115,
            _ => 116,
        };
        s[0] = match st.bg_frame[bg_index] {
            0 => 93,
            1 => 168,
            2 => 169,
            _ => 170,
        };
    }
    if s[1] < 180 || s[1] > 183 {
        st.tree_mnt_bg_set[set] = s;
        return;
    }
    st.bg_frame_counter[bg_index] += 1;
    if st.bg_frame_counter[bg_index] >= 6 {
        st.bg_frame_counter[bg_index] = 0;
        st.bg_frame[bg_index] += 1;
        if st.bg_frame[bg_index] >= 4 {
            st.bg_frame[bg_index] = 0;
        }
    }
    s[1] = match st.bg_frame[bg_index] {
        0 => 180,
        1 => 181,
        2 => 182,
        _ => 183,
    };
    st.tree_mnt_bg_set[set] = s;
}

/// `Main.GetPreferredBGStyleForPlayer` (Main.cs 65603). `screen.x` is `screenPosition.X`.
pub fn get_preferred_bg_style(st: &BgState, s: &Scene, w: &BgWorld, screen: &Screen) -> i32 {
    let mut num: i32;
    let num2 = ((screen.x + (screen.width / 2) as f32) / 16.0) as i32;
    if s.zone_beach {
        if s.zone_hallow {
            num = 6;
        } else if s.zone_corrupt {
            num = if s.blood_tile_count <= s.evil_tile_count { 1 } else { 8 };
        } else if s.zone_crimson {
            num = 8;
        } else {
            num = if s.honey_block_count <= 400 { 4 } else { 3 };
        }
    } else if s.zone_glowshroom {
        num = 9;
    } else if s.zone_desert {
        if s.zone_corrupt && s.evil_tile_count > s.blood_tile_count && s.evil_tile_count > s.holy_tile_count {
            num = 5;
        } else if s.zone_crimson && s.blood_tile_count > s.holy_tile_count {
            num = 14;
        } else {
            num = if !s.zone_hallow { 2 } else { 13 };
        }
    } else if s.zone_hallow {
        num = 6;
    } else if s.zone_corrupt {
        num = if s.blood_tile_count <= s.evil_tile_count { 1 } else { 8 };
    } else if s.zone_crimson {
        num = 8;
    } else if s.zone_jungle {
        num = 3;
    } else if s.zone_snow {
        num = 7;
    } else {
        num = 0;
        if num2 >= w.tree_x[0] {
            if num2 < w.tree_x[1] {
                num = 10;
            } else {
                num = if num2 >= w.tree_x[2] { 12 } else { 11 };
            }
        }
    }
    num
}

/// `DrawBG_HandleBackgroundTransition` (Main.cs 65452), with `gameMenu` false.
fn handle_transition(st: &mut BgState, w: &BgWorld, new_style: i32) {
    let flag = is_forest(st.bg_style);
    let flag2 = is_forest(new_style);
    if flag && flag2 {
        let current = current_bg_of_style(w, st.bg_style);
        let current2 = current_bg_of_style(w, new_style);
        if current == current2 {
            st.instant_bg_transition_counter = 1;
            return;
        }
    }
    let num = if flag2 { 60 } else { 30 };
    st.bg_delay += 1;
    if st.bg_delay > num {
        st.bg_delay = -60;
        st.bg_style = new_style;
        if flag2 {
            st.bg_delay = 0;
        }
    }
}

/// `WorldGen.GetCurrentBackgroundOfStyle` (WorldGen.cs 8057), for the forest styles (the only ones the transition reads).
fn current_bg_of_style(w: &BgWorld, style: i32) -> i32 {
    match style {
        0 => w.tree_bg[0],
        10 => w.tree_bg[1],
        11 => w.tree_bg[2],
        12 => w.tree_bg[3],
        _ => -1,
    }
}

/// `DrawBG_ModifyBGFarBackLayerAlpha` (Main.cs 65683) with the transition amount of `backgroundLayerTransitionSpeed`.
fn modify_far_back_layer_alpha(st: &mut BgState, w: &BgWorld, desired: i32, desired2: Option<i32>) {
    let value = st.background_layer_transition_speed;
    for i in 0..st.alpha_far_back_layer.len() {
        let i_i32 = i as i32;
        let flag = desired == i_i32 || desired2 == Some(i_i32);
        let d = desired as usize;
        if flag || (st.alpha_far_back_layer[i] != 0.0 && (!desert_swap(w, desired, i_i32) || !(st.alpha_far_back_layer[d] < 1.0))) {
            let delta = if flag { value } else { 0.0 - value };
            st.alpha_far_back_layer[i] = clamp_f32(st.alpha_far_back_layer[i] + delta, 0.0, 1.0);
        }
    }
}

/// `UpdateBGVisibility_BackLayer` (Main.cs 65537) with no override.
fn update_visibility_back_layer(st: &mut BgState, w: &BgWorld) {
    let value = st.bg_style;
    match value {
        2 => modify_far_back_layer_alpha(st, w, 1, None),
        3 => {
            if w.jungle_bg == 5 {
                modify_far_back_layer_alpha(st, w, 15, None)
            } else {
                modify_far_back_layer_alpha(st, w, 0, None)
            }
        }
        1 | 5 | 13 | 14 => modify_far_back_layer_alpha(st, w, 2, None),
        6 => {
            if w.hallow_bg == 3 {
                modify_far_back_layer_alpha(st, w, 6, None)
            } else {
                modify_far_back_layer_alpha(st, w, 2, None)
            }
        }
        4 => modify_far_back_layer_alpha(st, w, 3, None),
        7 => modify_far_back_layer_alpha(st, w, 4, None),
        8 => modify_far_back_layer_alpha(st, w, 5, None),
        9 => modify_far_back_layer_alpha(st, w, 0, Some(6)),
        10 | 11 | 12 => modify_far_back_layer_alpha(st, w, value, None),
        _ => modify_far_back_layer_alpha(st, w, 0, None),
    }
}

/// `UpdateBGVisibility_FrontLayer` (Main.cs 65479) with no override.
fn update_visibility_front_layer(st: &mut BgState, w: &BgWorld) {
    let value = st.bg_style;
    let value2 = st.background_layer_transition_speed;
    let v = value as usize;
    for i in 0..st.alpha_front_layer.len() {
        if value == i as i32 {
            st.alpha_front_layer[i] += value2;
            if st.alpha_front_layer[i] > 1.0 {
                st.alpha_front_layer[i] = 1.0;
            }
        } else if st.alpha_front_layer[i] != 0.0 && (!desert_swap(w, value, i as i32) || !(st.alpha_front_layer[v] < 1.0)) {
            st.alpha_front_layer[i] -= value2;
            if st.alpha_front_layer[i] < 0.0 {
                st.alpha_front_layer[i] = 0.0;
            }
        }
    }
}

/// `UpdateBGVisibility_FrontLayer_IsDesertVariantSwap` (Main.cs 65515), with `target` the wanted layer and `original`
/// the one tested.
fn desert_swap(w: &BgWorld, target: i32, original: i32) -> bool {
    if target == original {
        return false;
    }
    if !is_desert_variant(target) || !is_desert_variant(original) {
        return false;
    }
    let has = |bg: i32| match bg {
        2 => w.desert.pure,
        5 => w.desert.corrupt,
        13 => w.desert.hallow,
        14 => w.desert.crimson,
        _ => false,
    };
    if has(target) {
        has(original)
    } else {
        false
    }
}

/// `DrawBG` (Main.cs 65360), the state part: the colour copy, the style transition, the instant transition and the two
/// visibility updates. The surface draw that follows in vanilla (`DrawSurfaceBG`) is not here.
pub fn draw_bg_state(st: &mut BgState, w: &BgWorld, s: &Scene, screen: &Screen) {
    st.color_of_surface_backgrounds_base = st.color_of_the_skies;
    let preferred = get_preferred_bg_style(st, s, w, screen);
    st.background_layer_transition_speed = 0.05;
    if st.bg_delay < 0 {
        st.bg_delay += 1;
    } else if preferred != st.bg_style {
        handle_transition(st, w, preferred);
    } else if st.bg_delay > 0 {
        st.bg_delay -= 1;
    }
    let mut preferred = preferred;
    if let Some(day) = w.menu_day {
        st.background_layer_transition_speed = 0.02;
        st.bg_style = if day { 0 } else { 1 };
        preferred = st.bg_style;
    }
    if st.instant_bg_transition_counter > 0 {
        st.instant_bg_transition_counter -= 1;
        st.bg_style = preferred;
        st.background_layer_transition_speed = 1.0;
    }
    update_visibility_back_layer(st, w);
    update_visibility_front_layer(st, w);
}

/// `DrawBackground_PickUndergroundBackgroundStyle` (Main.cs 55149). `magma_layer` is the double `num2` of
/// `DrawBackground` (53920).
pub fn pick_underground_background_style(s: &Scene, w: &BgWorld, screen: &Screen, magma_layer: f64) -> i32 {
    let num = ((screen.x + (screen.width / 2) as f32) / 16.0) as i32;
    let mut num2: i32;
    if num <= w.cave_back_x[0] {
        num2 = w.cave_back_style[0];
    } else if num <= w.cave_back_x[1] {
        num2 = w.cave_back_style[1];
    } else {
        num2 = if num > w.cave_back_x[2] { w.cave_back_style[3] } else { w.cave_back_style[2] };
    }
    num2 += 3;
    if s.snow_tile_count > s.snow_tile_threshold && (screen.y + screen.height as f32 + 1200.0) / 16.0 < (w.max_tiles_y - 250) as f32 {
        num2 = 1;
    }
    if s.jungle_tile_count > s.jungle_tile_threshold {
        if num2 == 1 {
            if s.jungle_tile_count > s.snow_tile_count {
                num2 = 11;
            }
        } else {
            num2 = 11;
        }
    }
    if s.zone_beach {
        if s.zone_corrupt {
            num2 = 19;
        } else if s.zone_crimson {
            num2 = 21;
        } else {
            num2 = if !s.zone_hallow { 18 } else { 20 };
        }
    } else if (screen.y / 16.0) as f64 > w.rock_layer + 60.0 && ((screen.y / 16.0) as f64) < magma_layer - 60.0 {
        if s.zone_snow {
            if s.zone_corrupt {
                num2 = 15;
            } else if s.zone_crimson {
                num2 = 16;
            } else if s.zone_hallow {
                num2 = 17;
            }
        } else if s.zone_corrupt {
            num2 = 12;
        } else if s.zone_crimson {
            num2 = 13;
        } else if s.zone_hallow {
            num2 = 14;
        }
    }
    if s.zone_glowshroom {
        num2 = 2;
    }
    num2
}

/// `DrawBackground_UpdateBackgroundStyles` (Main.cs 54916): the back-texture ids of the underground and the old
/// underground style. The `LoadBackground` calls fill the sheet sizes, which are not state.
pub fn update_background_styles(st: &mut BgState, w: &BgWorld) {
    st.draw_background_back_texture = [0; 7];
    st.draw_background_old_back_texture = [0; 7];
    for i in 0..2 {
        let num = if i == 1 { st.old_underground_background } else { st.underground_background };
        let mut t = [0i32; 7];
        let hell = w.hell_back_style;
        match num {
            0 => {
                t[0] = 1;
                t[1] = 2;
                t[2] = 4;
                t[3] = 3;
                t[4] = 6;
                t[5] = 5;
            }
            1 => {
                match w.ice_back_style {
                    0 => {
                        t[1] = 33;
                        t[3] = 32;
                        t[0] = 40;
                        t[2] = 34;
                    }
                    1 => {
                        t[1] = 118;
                        t[3] = 117;
                        t[0] = 160;
                        t[2] = 161;
                    }
                    2 => {
                        t[1] = 165;
                        t[3] = 167;
                        t[0] = 164;
                        t[2] = 166;
                    }
                    _ => {
                        t[1] = 120;
                        t[3] = 119;
                        t[0] = 162;
                        t[2] = 163;
                    }
                }
                t[4] = 128 + hell;
            }
            2 => {
                t[0] = 62;
                t[1] = 63;
                t[2] = 64;
                t[3] = 65;
                t[4] = 143 + hell;
            }
            3 => {
                t[0] = 66;
                t[1] = 67;
                t[2] = 68;
                t[3] = 69;
                t[4] = 128 + hell;
            }
            4 => {
                t[0] = 70;
                t[1] = 71;
                t[2] = 68;
                t[3] = 72;
                t[4] = 128 + hell;
            }
            5 => {
                t[0] = 73;
                t[1] = 74;
                t[2] = 75;
                t[3] = 76;
                t[4] = 131 + hell;
            }
            6 => {
                t[0] = 77;
                t[1] = 78;
                t[2] = 79;
                t[3] = 80;
                t[4] = 134 + hell;
            }
            7 => {
                t[0] = 77;
                t[1] = 81;
                t[2] = 79;
                t[3] = 82;
                t[4] = 134 + hell;
            }
            8 => {
                t[0] = 83;
                t[1] = 84;
                t[2] = 85;
                t[3] = 86;
                t[4] = 137 + hell;
            }
            9 => {
                t[0] = 83;
                t[1] = 87;
                t[2] = 88;
                t[3] = 89;
                t[4] = 137 + hell;
            }
            10 => {
                t[0] = 121;
                t[1] = 122;
                t[2] = 123;
                t[3] = 124;
                t[4] = 140 + hell;
            }
            11 => {
                if w.jungle_back_style == 0 {
                    t[0] = 153;
                    t[1] = 147;
                    t[2] = 148;
                    t[3] = 149;
                    t[4] = 150 + hell;
                } else {
                    t[0] = 146;
                    t[1] = 154;
                    t[2] = 155;
                    t[3] = 156;
                    t[4] = 157 + hell;
                }
            }
            12..=14 => {
                t[0] = 66;
                t[1] = 67;
                t[2] = 68;
                t[4] = 128 + hell;
                match num {
                    12 => t[3] = 193 + w.world_id % 4,
                    13 => t[3] = 188 + w.world_id % 5,
                    _ => t[3] = 197 + w.world_id % 3,
                }
            }
            _ => {
                if (15..=17).contains(&num) {
                    t[0] = 40;
                    t[1] = 33;
                    t[2] = 34;
                    t[4] = 128 + hell;
                    match num {
                        15 => t[3] = 200,
                        16 => t[3] = 201 + w.world_id % 2,
                        _ => t[3] = 203 + w.world_id % 4,
                    }
                } else {
                    match num {
                        18 => {
                            t[0] = 290;
                            t[1] = 291;
                        }
                        19 => {
                            t[0] = 292;
                            t[1] = 293;
                        }
                        20 => {
                            t[0] = 294;
                            t[1] = 295;
                        }
                        21 => {
                            t[0] = 296;
                            t[1] = 297;
                        }
                        _ => {}
                    }
                }
            }
        }
        if hell == 0 {
            t[5] = 125;
        }
        if hell == 1 {
            t[5] = 126;
        }
        if hell == 2 {
            t[5] = 127;
        }
        t[6] = 185 + hell;
        if i == 0 {
            st.draw_background_back_texture = t;
        } else {
            st.draw_background_old_back_texture = t;
        }
    }
}

/// `DrawBackground` (Main.cs 53912), the state part, with `shimmer_alpha` = `shimmerAlpha` and the enabled path.
/// Vanilla's layer draws (and their `bgTopY` / `bgStartX` writes) are not here. The brightness the call leaves is the last
/// write of the call (53966), which depends only on the camera, so it is exact.
pub fn draw_background_state(st: &mut BgState, w: &BgWorld, s: &Scene, screen: &Screen, shimmer_alpha: f32) {
    if shimmer_alpha == 1.0 {
        st.ug_back_transition = 0.0;
        return;
    }
    assert!(w.background_enabled, "OldDrawBackground is not ported (BackgroundEnabled false)");
    let num2_base = (w.max_tiles_y - 330) as f64;
    let num3 = (((num2_base - w.world_surface) / 6.0) as i32 * 6) as f64;
    let magma_layer = w.world_surface + num3 - 5.0;
    let a: f32 = screen.y - ((screen.height / 2) as f32) + 200.0;
    let d = a as f64 - w.rock_layer * 16.0;
    let mut value = (d as f32) / 300.0;
    value = clamp_f32(value, 0.0, 1.0);
    let num5 = pick_underground_background_style(s, w, screen, magma_layer);
    if num5 != st.underground_background {
        st.old_underground_background = st.underground_background;
        st.underground_background = num5;
        st.ug_back_transition = 1.0;
    }
    if shimmer_alpha > 0.0 {
        st.ug_back_transition = 0.0;
    }
    if st.ug_back_transition > 0.0 {
        st.ug_back_transition -= 0.25;
    }
    if st.ug_back_transition < 0.0 {
        st.ug_back_transition = 0.0;
    }
    update_background_styles(st, w);
    let global_brightness = 1.2f32 - 0.2f32 * value;
    st.global_brightness = global_brightness;
}

/// One tick of the sweep, in vanilla's order: `DoUpdate_AnimateBackgrounds`, then `DrawBG` (the state part) and
/// `DrawBackground` (the state part). Returns `GetPreferredBGStyleForPlayer` at the end of the tick (the record's `pref`).
pub fn tick(st: &mut BgState, w: &BgWorld, s: &Scene, screen: &Screen, shimmer_alpha: f32) -> i32 {
    animate_backgrounds(st);
    draw_bg_state(st, w, s, screen);
    draw_background_state(st, w, s, screen, shimmer_alpha);
    get_preferred_bg_style(st, s, w, screen)
}
