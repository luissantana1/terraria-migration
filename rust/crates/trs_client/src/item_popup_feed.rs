//! Plan 72, 10a.7 item 2 (popups): replays the host's popup feed (down-frame kind 0x86, `host_link::HostPopupFeed`) into the
//! client's static `PopupText` manager ([`trs_ui::item_popup::ItemPopupManager`]) and draws its `DrawItemTextPopups` calls.
//! The host records each `PopupText.NewText` argument list (`csharp/common/PortDiag/PopupFeed.cs`); the client measures the text
//! with its fonts. The per-tick caller values are set in `main.rs` (see [`frame_values`]).

use trs_render::ui::{UiBatch, UiError};
use trs_ui::item_popup::{Context, EffectStyle, ItemArgs, ItemPopupDraw, ItemPopupManager, PopupFrame};
use trs_ui::textdraw::{draw_string, draw_string_per_char, FontId, TextFonts};

use crate::host_link::{HostPopupFeed, HostPopupRecord};

/// The host's visual values the popups read (plan 72, 10a.7 follow-up item 3f): the disco colour and the master colour from the
/// visual state (kind 0x8B), and the global time from the snapshot (`Main.GlobalTimeWrappedHourly`, the same value the sim holds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisualValues {
    pub disco: [u8; 3],
    pub master_color: f32,
    pub global_time_hourly: f32,
}

/// The per-frame caller values of the popup manager. `target_scale` is `UIScale / RenderZoom` (`zoom` is the world's render
/// zoom); `bottom_world` is `Main.bottomWorld` (the world's height in pixels), the draw origin the camera's top-left, and
/// the disco colour and the master colour come from the host's visual state, and the global time from the snapshot (`visual`).
pub fn frame_values(zoom: f32, bottom_world: f64, screen_position: [f32; 2], screen_height: f32, grav_dir_negative: bool, mouse_text_alpha: u8, visual: &VisualValues) -> PopupFrame {
    PopupFrame {
        bottom_world,
        show_item_text: crate::look_settings::now().item_text,
        target_scale: 1.0 / zoom,
        disco: visual.disco,
        mouse_text_alpha,
        master_color: visual.master_color,
        global_time_hourly: visual.global_time_hourly,
        screen_position,
        screen_height,
        grav_dir_negative,
        // `TextureAssets.Extra[98]` is not in the client's asset table yet: the glow sprites are formed, not drawn (owed).
        glow_size: [1.0, 1.0],
    }
}

/// Replays the feed's records in call order (the vanilla `NewText` of each). Returns how many records were replayed; an
/// unknown context is skipped (the host only sends the values of the enum).
pub fn apply_feed(mgr: &mut ItemPopupManager, feed: &HostPopupFeed, f: &PopupFrame, measure: &dyn Fn(&str) -> [f32; 2]) -> usize {
    let mut applied = 0;
    for rec in &feed.records {
        match rec {
            // Achievements are not item texts: the client's achievement card takes them (main.rs).
            HostPopupRecord::Achievement { .. } => {}
            HostPopupRecord::Advanced { position, text, velocity, color, duration } => {
                mgr.new_text_advanced(text, *velocity, *color, *duration, *position, f, measure);
            }
            HostPopupRecord::Npc { position, context, npc_net_id, stay5, name } => {
                let Some(c) = Context::from_i32(*context) else { continue };
                mgr.new_text_npc(c, *npc_net_id, name, *position, *stay5, f, measure);
            }
            HostPopupRecord::Item { position, context, stack, no_stack, long_text, item_type, rare, expert, width, height, name, affix_name, color, effect_style, effect_intensity } => {
                let Some(c) = Context::from_i32(*context) else { continue };
                let args = ItemArgs {
                    item_type: *item_type,
                    rare: *rare,
                    expert: *expert,
                    width: *width,
                    height: *height,
                    name: name.clone(),
                    affix_name: affix_name.clone(),
                    color: *color,
                    effect_style: EffectStyle::from_u8(*effect_style).unwrap_or_default(),
                    effect_intensity: *effect_intensity,
                };
                mgr.new_text_item(c, &args, *position, *stack, *no_stack, *long_text, f, measure);
            }
        }
        applied += 1;
    }
    applied
}

/// Puts the `DrawString` calls of the popups on the batch, in call order (the five passes of each popup). The per-character
/// offsets and colours of the effect styles are not drawn yet (the whole string is); the glow sprites are not drawn (owed).
///
/// The glow sprites (`TextureAssets.Extra[98]`, `glow`: the texture and its size, `None` until it is loaded) are drawn before each
/// popup's text, as vanilla's `DrawItemTextPopups` makes them. A text with per-character arrays is drawn character by character.
pub fn draw_popups(batch: &mut UiBatch, fonts: &TextFonts, draws: &[ItemPopupDraw], glow: Option<(trs_render::TextureId, [u32; 2])>) -> Result<(), UiError> {
    for d in draws {
        if let Some((tex, size)) = glow {
            for g in &d.sprites {
                batch.draw_at(tex, size, None, g.position, g.color, g.rotation, g.origin, g.scale, 0, 0.0)?;
            }
        }
        for t in &d.texts {
            let units: Vec<u16> = t.text.encode_utf16().collect();
            if t.char_offsets.is_empty() && t.char_colors.is_empty() {
                draw_string(batch, fonts, FontId::MouseText, &units, t.position, t.color, t.origin, [t.scale, t.scale])?;
            } else {
                draw_string_per_char(batch, fonts, FontId::MouseText, &units, t.position, t.color, &t.char_colors, &t.char_offsets, t.origin, [t.scale, t.scale])?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_link::HostPopupRecord;

    fn measure(s: &str) -> [f32; 2] {
        [s.chars().count() as f32 * 6.0, 10.0]
    }

    #[test]
    fn a_feed_is_replayed_in_call_order_into_the_slots() {
        let feed = HostPopupFeed {
            dropped: 0,
            records: vec![
                HostPopupRecord::Advanced { position: [100.0, 200.0], text: "Hi".into(), velocity: [1.0, -2.0], color: [9, 8, 7, 255], duration: 90 },
                HostPopupRecord::Npc { position: [50.0, 50.0], context: 0, npc_net_id: 13, stay5: false, name: "Eye".into() },
                HostPopupRecord::Npc { position: [50.0, 50.0], context: 0, npc_net_id: 0, stay5: false, name: String::new() },
                HostPopupRecord::Item {
                    position: [0.0, 0.0],
                    context: 4,
                    stack: 1,
                    no_stack: false,
                    long_text: false,
                    item_type: 4,
                    rare: 0,
                    expert: false,
                    width: 10,
                    height: 10,
                    name: Some("Sword".into()),
                    affix_name: "Sword".into(),
                    color: [255, 255, 255, 255],
                    effect_style: 1,
                    effect_intensity: 2,
                },
            ],
        };
        let f = frame_values(1.0, 1e9, [0.0, 0.0], 1080.0, false, 255, &VisualValues { disco: [0; 3], master_color: 0.0, global_time_hourly: 0.0 });
        let mut mgr = ItemPopupManager::default();
        // Four records: the NPC with id 0 is refused by its own gate, so three slots are used.
        assert_eq!(apply_feed(&mut mgr, &feed, &f, &measure), 4);
        assert_eq!(mgr.slots[0].display_text, "Hi");
        assert_eq!(mgr.slots[0].position.x, 94.0);
        assert_eq!(mgr.slots[1].display_text, "Eye");
        // The NPC with id 0 takes no slot, so the item (the craft context) is slot 2, and the slot after it is free.
        assert_eq!(mgr.slots[2].display_text, "Sword");
        assert!(!mgr.slots[3].active);
        assert_eq!(mgr.num_active, 0, "the count is set by update_item_text, not by the replay");
        assert_eq!(mgr.slots[2].effect_style, EffectStyle::Metal);
        assert_eq!(mgr.slots[2].effect_intensity, 2);
    }

    #[test]
    fn the_target_scale_is_the_inverse_zoom_and_the_gate_is_the_callers() {
        let v = VisualValues { disco: [0; 3], master_color: 0.0, global_time_hourly: 0.0 };
        let f = frame_values(2.0, 1e9, [5.0, 6.0], 900.0, true, 200, &v);
        assert_eq!(f.target_scale, 0.5);
        assert!(f.grav_dir_negative);
        assert_eq!(f.mouse_text_alpha, 200);
    }

    /// The disco colour, the master colour and the global time come from the host's values (plan 72, 10a.7 follow-up item 3f).
    #[test]
    fn the_visual_values_reach_the_popup_frame() {
        let v = VisualValues { disco: [255, 0, 128], master_color: 0.5, global_time_hourly: 12.5 };
        let f = frame_values(1.0, 1e9, [0.0, 0.0], 1080.0, false, 255, &v);
        assert_eq!((f.disco, f.master_color, f.global_time_hourly), ([255, 0, 128], 0.5, 12.5));
        // The popup's master-colour text (`PopupText.cs` 676: `(byte)(masterColor * 200)`) at 0.5 is 100.
        assert_eq!((f.master_color * 200.0) as u8, 100);
    }
}
