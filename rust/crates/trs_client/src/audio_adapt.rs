//! `SoundRequest` adaptors (plan 70, 8h9; decision b option 1): every shape in which the port asks for a sound becomes
//! `trs_audio::SoundRequest`, the arguments of `Main.PlaySound(type, x, y, Style, volumeScale, pitchOffset)`.
//! Pure functions, no audio.
//!
//! The home is `trs_client` because it is the one crate that depends on `trs_ui`, `trs_present` (through
//! `NativeWorld`) and `trs_audio`.
//!
//! - UI sounds are `SoundEngine.PlaySound(id)`: C# defaults x = y = -1, Style = 1, volumeScale = 1, pitchOffset = 0
//!   ([`SoundRequest::new`]). Shapes: `ElementTree::sounds` (`Vec<i32>`, drained by the host), the `sounds: Vec<u16>` of the
//!   map and minimap out structs, `MenuEvent::PlaySound(i32)`, and the `PlaySound(u16)` events of the chat input, the chat
//!   helper and the in-game options.
//! - World sounds are `Presentation::Sound { sound, x, y, style }` (the `GoreWorld::play_sound` call that
//!   `NativeWorld` records): `PlaySound(sound, x, y, style)` with the same defaults for the last two arguments.

use trs_audio::legacy_player::SoundRequest;
use trs_ui::chat_helper::ChatHelperEvent;
use trs_ui::chat_input::ChatInputEvent;
use trs_ui::ingame_options::IngameOptionsEvent;
use trs_ui::menu::MenuEvent;
use trs_ui::tree::ElementTree;

use crate::native_world::Presentation;

/// `SoundEngine.PlaySound(id)`.
pub fn ui_sound(id: i32) -> SoundRequest {
    SoundRequest::new(id)
}

/// Drains `ElementTree::sounds` (the host's job) into requests, in order.
pub fn drain_tree_sounds(tree: &mut ElementTree, out: &mut Vec<SoundRequest>) {
    drain_ids(&mut tree.sounds, out);
}

/// Drains any `Vec<i32>` of sound ids.
pub fn drain_ids(ids: &mut Vec<i32>, out: &mut Vec<SoundRequest>) {
    out.extend(ids.drain(..).map(ui_sound));
}

/// The `sounds: Vec<u16>` of the map, minimap and pylon out structs (the caller clears or drops the struct).
pub fn from_u16s(ids: &[u16], out: &mut Vec<SoundRequest>) {
    out.extend(ids.iter().map(|&id| ui_sound(id as i32)));
}

/// `MenuEvent::PlaySound(id)` is a sound; every other menu event is not.
pub fn menu_event(e: &MenuEvent) -> Option<SoundRequest> {
    match e {
        MenuEvent::PlaySound(id) => Some(ui_sound(*id)),
        _ => None,
    }
}

pub fn ingame_options_event(e: &IngameOptionsEvent) -> Option<SoundRequest> {
    match e {
        IngameOptionsEvent::PlaySound(id) => Some(ui_sound(*id as i32)),
        _ => None,
    }
}

pub fn chat_input_event(e: &ChatInputEvent) -> Option<SoundRequest> {
    match e {
        ChatInputEvent::PlaySound(id) => Some(ui_sound(*id as i32)),
        _ => None,
    }
}

pub fn chat_helper_event(e: &ChatHelperEvent) -> Option<SoundRequest> {
    match e {
        ChatHelperEvent::PlaySound(id) => Some(ui_sound(*id as i32)),
        _ => None,
    }
}

/// Appends the sound of every event that is one, keeping order.
pub fn drain_menu_events(events: &[MenuEvent], out: &mut Vec<SoundRequest>) {
    out.extend(events.iter().filter_map(menu_event));
}

pub fn drain_ingame_options_events(events: &[IngameOptionsEvent], out: &mut Vec<SoundRequest>) {
    out.extend(events.iter().filter_map(ingame_options_event));
}

pub fn drain_chat_input_events(events: &[ChatInputEvent], out: &mut Vec<SoundRequest>) {
    out.extend(events.iter().filter_map(chat_input_event));
}

pub fn drain_chat_helper_events(events: &[ChatHelperEvent], out: &mut Vec<SoundRequest>) {
    out.extend(events.iter().filter_map(chat_helper_event));
}

/// `GoreWorld::play_sound(sound, x, y, style)` as a request (volumeScale 1, pitchOffset 0).
pub fn world_sound(sound: i32, x: i32, y: i32, style: i32) -> SoundRequest {
    SoundRequest { style_id: sound, x, y, style, volume_scale: 1.0, pitch_offset: 0.0 }
}

/// A recorded presentation call as a request; a ripple is not a sound.
pub fn presentation(p: &Presentation) -> Option<SoundRequest> {
    match *p {
        Presentation::Sound { sound, x, y, style } => Some(world_sound(sound, x, y, style)),
        Presentation::Ripple { .. } => None,
    }
}

/// Takes the sounds out of `NativeWorld::presentation` (in call order) and leaves the ripples where they were, in
/// order, for whoever drains those.
pub fn take_presentation_sounds(calls: &mut Vec<Presentation>, out: &mut Vec<SoundRequest>) {
    let mut rest = Vec::with_capacity(calls.len());
    for c in calls.drain(..) {
        match presentation(&c) {
            Some(r) => out.push(r),
            None => rest.push(c),
        }
    }
    *calls = rest;
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_present::dust::Vec2;

    #[test]
    fn ui_sounds_use_the_csharp_defaults() {
        let r = ui_sound(12);
        assert_eq!(r, SoundRequest { style_id: 12, x: -1, y: -1, style: 1, volume_scale: 1.0, pitch_offset: 0.0 });
    }

    #[test]
    fn tree_sounds_drain_in_order_and_empty_the_list() {
        let mut ids = vec![12, 10, 11, 12];
        let mut out = Vec::new();
        drain_ids(&mut ids, &mut out);
        assert!(ids.is_empty());
        assert_eq!(out.iter().map(|r| r.style_id).collect::<Vec<_>>(), [12, 10, 11, 12]);
        let mut tree = ElementTree::new([1920.0, 1080.0], 1.0);
        tree.sounds.push(11);
        let mut out = Vec::new();
        drain_tree_sounds(&mut tree, &mut out);
        assert!(tree.sounds.is_empty());
        assert_eq!(out, vec![ui_sound(11)]);
    }

    #[test]
    fn u16_lists_and_events() {
        let mut out = Vec::new();
        from_u16s(&[11, 12], &mut out);
        assert_eq!(out, vec![ui_sound(11), ui_sound(12)]);
        let events = [MenuEvent::SetMenuMode(3), MenuEvent::PlaySound(10), MenuEvent::SaveSettings, MenuEvent::PlaySound(11)];
        let mut out = Vec::new();
        drain_menu_events(&events, &mut out);
        assert_eq!(out, vec![ui_sound(10), ui_sound(11)]);
        let mut out = Vec::new();
        drain_ingame_options_events(&[IngameOptionsEvent::PlaySound(12), IngameOptionsEvent::SetWindowOpen(true)], &mut out);
        assert_eq!(out, vec![ui_sound(12)]);
        let mut out = Vec::new();
        drain_chat_input_events(&[ChatInputEvent::PlaySound(10)], &mut out);
        drain_chat_helper_events(&[ChatHelperEvent::PlaySound(12)], &mut out);
        assert_eq!(out, vec![ui_sound(10), ui_sound(12)]);
    }

    #[test]
    fn presentation_sounds_keep_their_arguments_and_ripples_stay() {
        let mut calls = vec![
            Presentation::Sound { sound: 39, x: 100, y: 200, style: 2 },
            Presentation::Ripple { position: Vec2::new(1.0, 2.0) },
            Presentation::Sound { sound: 42, x: -5, y: 7, style: 1 },
            Presentation::Ripple { position: Vec2::new(3.0, 4.0) },
        ];
        let mut out = Vec::new();
        take_presentation_sounds(&mut calls, &mut out);
        assert_eq!(out, vec![world_sound(39, 100, 200, 2), world_sound(42, -5, 7, 1)]);
        assert_eq!(calls, vec![Presentation::Ripple { position: Vec2::new(1.0, 2.0) }, Presentation::Ripple { position: Vec2::new(3.0, 4.0) }]);
        assert_eq!(out[0].volume_scale, 1.0);
        assert_eq!(out[0].pitch_offset, 0.0);
    }
}
