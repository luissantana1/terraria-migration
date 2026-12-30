//! What the player holds down, as vanilla's keyboard and mouse bring it: into `PlayerInput.Triggers` and the mouse fields of `Main`.
//! `Player.Update_ReadInput` then copies it into the controls; at another player's computer the server is told the controls themselves (`told`).

use crate::game::Game;
use crate::state::{player, triggers_set};
use trs_worldgen::rt::{Ref, Str};
use trs_worldgen::vals::Vector2;

/// The buttons in the order of their bits.
pub const KEYS: [&str; 18] = [
    "Up", "Down", "Left", "Right", "Jump", "Grapple", "SmartSelect", "SmartCursor", "QuickMount", "QuickHeal", "QuickMana", "Dash", "ArmorSetAbility", "Inventory", "Throw", "QuickBuff", "MouseLeft",
    "MouseRight",
];

fn sets(g: &Game) -> [Ref<triggers_set::Object>; 4] {
    let t = g.player_input.triggers.get();
    [t.current.get(), t.old.get(), t.just_pressed.get(), t.just_released.get()]
}

/// `TriggersPack.Initialize`: every trigger there is, not pressed.
pub fn initialize(g: &Game) {
    for set in sets(g) {
        let keys = set.key_status.get();
        g.player_input.known_triggers.get().to_vec().into_iter().for_each(|k| keys.set(k, false));
    }
}

/// `TriggersPack.Reset`, the buttons held now, `TriggersPack.Update`, and both mouse buttons.
pub fn press(g: &Game, p: &Ref<player::Object>, held: &[&str]) {
    let [current, old, pressed, released] = sets(g).map(|s| s.key_status.get());
    let m = &g.main;
    m.mouse_left_release.set(!m.mouse_left.get());
    m.mouse_right_release.set(!m.mouse_right.get());
    let before = current.to_vec();
    for (k, v) in &before {
        old.set(k.clone(), *v);
        current.set(k.clone(), false);
    }
    held.iter().for_each(|k| current.set(Str::new(k), true));
    for (k, v) in &before {
        let now = current.get(k);
        pressed.set(k.clone(), now && !v);
        released.set(k.clone(), !now && *v);
    }
    m.mouse_left.set(held.contains(&"MouseLeft"));
    m.mouse_right.set(held.contains(&"MouseRight"));
    m.block_mouse.set(false);
    p.mouse_interface.set(false);
}

/// One that is down counts as up for the rest of this tick.
pub fn let_go(g: &Game, key: &str) {
    sets(g)[0].key_status.get().set(Str::new(key), false);
}

/// The buttons of `bits`, and the pointer: `x` and `y` from the middle of the view.
pub fn hold(g: &Game, p: &Ref<player::Object>, bits: u32, x: i32, y: i32) {
    if g.main.net_mode.get() == 2 {
        return told(g, p, bits, x);
    }
    let held: Vec<&str> = KEYS.iter().enumerate().filter(|(i, _)| bits >> i & 1 != 0).map(|(_, k)| *k).collect();
    press(g, p, &held);
    let m = &g.main;
    let (w, h) = (m.screen_width.get() / 2, m.screen_height.get() / 2);
    m.mouse_x.set(w + x);
    m.mouse_y.set(h + y);
    let c = player::entity_get_center(g, p);
    m.screen_position.set(Vector2 { x: (c.x as i32 - w) as f32, y: (c.y as i32 - h) as f32 });
}

/// `StatePlay.Told`: what a player's message 13 brings the server, as far as a hand makes it.
fn told(g: &Game, p: &Ref<player::Object>, bits: u32, x: i32) {
    let held = |key: &str| bits >> KEYS.iter().position(|k| *k == key).unwrap() & 1 != 0;
    p.release_dash.set(p.release_dash.get() | !p.control_dash.get());
    p.control_up.set(held("Up"));
    p.control_down.set(held("Down"));
    p.control_left.set(held("Left"));
    p.control_right.set(held("Right"));
    p.control_jump.set(held("Jump"));
    p.control_use_item.set(held("MouseLeft"));
    p.control_use_tile.set(held("MouseRight"));
    p.control_dash.set(held("Dash"));
    p.control_down_hold.set(held("Down"));
    p.direction.set(if held("Left") || !held("Right") && x < 0 { -1 } else { 1 });
    player::try_toggling_shield(g, p, held("MouseRight"));
}
