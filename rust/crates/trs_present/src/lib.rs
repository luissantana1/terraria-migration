//! The presentation side (`PLATFORM_ARCHITECTURE.md` §6.3 and §10; `plans/69-entities-dust-backgrounds-shaders.md`,
//! step 7a). A plain library: no window, no Vulkan, so its checks run headless, as `trs_world`'s do.
//!
//! - [`draw_list`]: ordered draw commands, sorted by a layer and an order key before they reach the renderer.
//! - [`interp`]: the blend between the previous and the current tick, `mix(prev, cur, alpha)` (the user's decision,
//!   2026-12-06).
//! - [`dispatch`]: one table per entity kind, by type id, with `pre`, `instead` and `post` hooks (§10).
//! - [`entity`]: an entity as presentation reads it, and the stand-in draw used until the real draw code is ported.

pub mod dispatch;
pub mod dust;
pub mod dust_draw;
pub mod dye_table;
pub mod emote;
pub mod emote_pick;
pub mod gore;
pub mod gore_draw;
pub mod draw_list;
pub mod entity;
pub mod interp;
pub mod bg_cloud;
pub mod shader_ref; // plan 69, 7g1 c: the check harness reference (vanilla ps_2_0 run on the CPU)
pub mod bg_draw;
pub mod bg_layers;
pub mod bg_offsets_table;
pub mod bg_state;
pub mod bg_sky;
pub mod bg_surface;
pub mod bg_weather;
pub mod bg_world;
pub mod sky_ambience;
pub mod sky_ambient;
pub mod sky_registry;
pub mod sky_events;
pub mod sky_events_drift;
pub mod cantalk;
pub mod npc_cantalk;
pub mod npc_draw;
pub mod npc_draw_echo;
pub mod npc_draw_boss;
pub mod npc_frame;
pub mod npc_frame_singles;
pub mod npc_frame_count;
pub mod npc_town_sets;
pub mod npc_trail_readers;
pub mod proj_draw;
pub mod proj_draw_afterimage;
pub mod proj_draw_cases_a;
pub mod proj_draw_cases_b;
pub mod proj_draw_cases_c;
pub mod proj_draw_early;
pub mod proj_draw_tables;
pub mod proj_draw_whips;
pub mod proj_draw_methods;
pub mod proj_trail_readers;
pub mod armor_framing;
pub mod player_body;
pub mod player_head;
pub mod player_head_only;
pub mod player_wings;
pub mod player_back;
pub mod player_balloon;
pub mod player_shield;
pub mod player_acc;
pub mod player_glove;
pub mod player_debuff;
pub mod player_mount;
pub mod player_overlay;
pub mod player_shampoo;
pub mod mount_data;
pub mod player_held;
pub mod player_held_alpha;
pub mod player_held_table;
pub mod player_body_feed;
pub mod player_colour;
pub mod player_composite;
pub mod player_drawset;
pub mod player_feed;
pub mod player_layer_table;
pub mod player_quad;
pub mod player_layers;
pub mod player_transform;

pub use draw_list::{DrawList, SortKey};
