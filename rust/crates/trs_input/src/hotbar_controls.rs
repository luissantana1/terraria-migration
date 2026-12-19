//! The hotbar keys, the plus/minus and wheel steps, and the hotbar interrupt of item use (plan 71, 9a8).
//!
//! Vanilla sources (pristine Terraria):
//! - `Player.UpdateInput`-side key block, Player.cs 25280-25369: the keys 1-0 (`Triggers.Current.Hotbar1..10`), the
//!   dpad radial (`DpadRadial`), the circular radial (`CircularRadial`, its fallback to the last non-overridden selection)
//!   and the quick radial actions (`QuicksRadial`), then `selectedItemState.Select(num7)`. The block runs only when no
//!   chat, sign or chest is open (25281).
//! - `Player.cs` 25370-25404: the map zoom, the inventory scroll, or `HandleHotbarControls` (32072-32102) when none of
//!   them applies (`!mapFullscreen && !CaptureManager.Active && !hairWindow-hover && !playerInventory`).
//! - `HandleHotbarControls` (32072-32102): plus/minus with the radial hold time, the scroll cooldown and the wheel.
//! - `TryInterruptingItemUsage` (24351-24436): whether a hotbar key, plus/minus or the wheel interrupts the held
//!   projectile's use.
//! - `ClampHotbarOffset` (32201-32212): wraps to 0..9.
//!
//! The functions return the `selectedItemState.Select(item)` calls the caller must make (in order) and the quick action.
//! `SelectedItemState` itself (Player.cs 399-552: buffered change, override, the item-use interaction) is NOT ported here;
//! the caller applies the `Select` calls to it. Its values that these rules read come in `SelectedItemFacts`.

use crate::profile::PlayerInputProfile;
use crate::selection_radial::{PlayerRadials, Thumbsticks};
use crate::triggers::{TriggersPack, TriggersSet};

/// The `Main` and `PlayerInput` values the hotbar rules read (each names its C# read).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HotbarEnv {
    /// `Main.inFancyUI` (the wheel is ignored in the fancy UI and in the in-game options).
    pub in_fancy_ui: bool,
    /// `Main.ingameOptionsWindow`.
    pub ingame_options_window: bool,
    /// `Main.playerInventory` (the inventory scrolls instead of the hotbar).
    pub player_inventory: bool,
    /// `Main.mapFullscreen`.
    pub map_fullscreen: bool,
    /// `CaptureManager.Instance.Active`.
    pub capture_active: bool,
    /// The hair window test of Player.cs 25298-25300 and 24352-24360: `Main.hairWindow && rectangle.Contains(MouseScreen)`.
    /// The caller computes it (it needs the texture size), so the result is the same flag vanilla uses.
    pub hair_window_hover: bool,
    /// `Main.drawingPlayerChat`, `Main.editSign`, `Main.editChest` (the key block is skipped while one is open).
    pub drawing_player_chat: bool,
    pub edit_sign: bool,
    pub edit_chest: bool,
    /// `PlayerInput.ScrollWheelDelta` (120 per notch; `/ -120` in the rules).
    pub scroll_wheel_delta: i32,
}

/// The `Player.selectedItemState` values the rules read. `hotbar` is `SelectedItemState.Hotbar`,
/// `selected_item` is `Player.selectedItem` (`Selected`), `has_active_override` is `HasActiveOverride`, and
/// `last_non_overridden_selection` is `LastNonOverridenSelection` (Player.cs 399-552).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectedItemFacts {
    pub selected_item: i32,
    pub hotbar: i32,
    pub has_active_override: bool,
    pub last_non_overridden_selection: i32,
}

/// The quick action of `QuicksRadial` when its selection is released (Player.cs 25344-25360).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickRadialAction {
    /// Binding 0: `QuickMount()`.
    Mount,
    /// Binding 1: `QuickHeal()`.
    Heal,
    /// Binding 2: `QuickBuff()`.
    Buff,
    /// Binding 3: `QuickMana()`.
    Mana,
}

/// The result of the key block (Player.cs 25280-25369).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HotbarKeysOut {
    /// The `selectedItemState.Select(num7)` call, when `num7 >= 0`.
    pub select: Option<i32>,
    /// The quick action, when the quick radial is released with a selection (and no radial hotbar is in use).
    pub quick_action: Option<QuickRadialAction>,
}

/// `ClampHotbarOffset(Offset)` (Player.cs 32201-32212): wraps into 0..9 by repeated subtraction or addition of 10.
pub fn clamp_hotbar_offset(offset: i32) -> i32 {
    let mut o = offset;
    while o > 9 {
        o -= 10;
    }
    while o < 0 {
        o += 10;
    }
    o
}

/// `Triggers.Current.Hotbar1..10` as a list: index 0 is Hotbar1.
pub fn hotbar_keys(t: &TriggersSet) -> [bool; 10] {
    [
        t.hotbar1(),
        t.hotbar2(),
        t.hotbar3(),
        t.hotbar4(),
        t.hotbar5(),
        t.hotbar6(),
        t.hotbar7(),
        t.hotbar8(),
        t.hotbar9(),
        t.hotbar10(),
    ]
}

/// The key block (Player.cs 25280-25369), in vanilla's order. `radial_should_be_used` is
/// `PlayerInput.MiscSettingsTEMP.HotbarRadialShouldBeUsed` (the value at this point in the tick).
pub fn hotbar_keys_and_radials(
    triggers: &TriggersPack,
    radials: &mut PlayerRadials,
    facts: &SelectedItemFacts,
    env: &HotbarEnv,
    radial_should_be_used: bool,
    sticks: Thumbsticks,
) -> HotbarKeysOut {
    let mut out = HotbarKeysOut::default();
    // 25281: skipped while a chat, a sign or a chest is open.
    if env.drawing_player_chat || env.edit_sign || env.edit_chest {
        return out;
    }
    // 25287-25298: the keys; the last one pressed in the order Hotbar1..10 wins.
    let mut num7: i32 = -1;
    for (i, pressed) in hotbar_keys(&triggers.current).iter().enumerate() {
        if *pressed {
            num7 = i as i32;
        }
    }
    // 25299-25305: the dpad radial. ChangeSelection(-1) first, then Update; a bound slot (even -1) replaces num7.
    radials.dpad4.change_selection(-1);
    radials.dpad4.update(triggers, sticks);
    if radials.dpad4.selected_binding() >= 0 {
        num7 = radials.dpad4.selected_item();
    }
    // 25306-25317: the circular radial, with the fallback to the last non-overridden selection.
    radials.circular.change_selection(-1);
    radials.circular.update(triggers, sticks);
    if radials.circular.selected_binding() >= 0 {
        num7 = radials.circular.selected_item();
    } else if facts.last_non_overridden_selection < 10 {
        radials.circular.change_selection(facts.last_non_overridden_selection);
    }
    // 25318-25360: the quick radial and its actions (not while the radial hotbar is in use).
    radials.quicks.update(triggers, sticks);
    if radials.quicks.selected_binding() != -1 && triggers.just_released.radial_quickbar() && !radial_should_be_used {
        out.quick_action = match radials.quicks.selected_binding() {
            0 => Some(QuickRadialAction::Mount),
            1 => Some(QuickRadialAction::Heal),
            2 => Some(QuickRadialAction::Buff),
            3 => Some(QuickRadialAction::Mana),
            _ => None,
        };
    }
    // 25362-25368: re-selecting the same item slot (10 or more) with no override goes to the hotbar slot.
    if num7 == facts.selected_item && num7 >= 10 && !facts.has_active_override {
        num7 = facts.hotbar;
    }
    if num7 >= 0 {
        out.select = Some(num7);
    }
    out
}

/// The gate of the scroll branch (Player.cs 25370-25404): `HandleHotbarControls` runs only when the map is not fullscreen,
/// no capture is active, the hair window is not hovered, and the inventory is closed.
pub fn hotbar_controls_run(env: &HotbarEnv) -> bool {
    !env.map_fullscreen && !env.capture_active && !env.hair_window_hover && !env.player_inventory
}

/// `HandleHotbarControls` (Player.cs 32072-32102). Returns the `selectedItemState.Select(...)` argument, when there is one.
///
/// The caller must pass `facts.hotbar` as it is after the key block's `Select` (the Select of the keys sets the hotbar slot
/// for items below 10). `triggers.current.hotbar_scroll_cd` is written (2 and 8), as vanilla writes `Triggers.Current`.
/// `radial_should_be_used` is `PlayerInput.MiscSettingsTEMP.HotbarRadialShouldBeUsed` and is written when the radial hold
/// time is passed. Only call this when `hotbar_controls_run` is true.
pub fn handle_hotbar_controls(
    triggers: &mut TriggersPack,
    profile: &PlayerInputProfile,
    facts: &SelectedItemFacts,
    env: &HotbarEnv,
    radial_should_be_used: &mut bool,
) -> Option<i32> {
    let mut num: i32 = 0;
    let mut num2 = triggers.current.hotbar_plus() as i32 - triggers.current.hotbar_minus() as i32;
    // 32076-32080: holding plus or minus past the radial hold time shows the radial and sets the scroll cooldown to 2.
    if profile.hotbar_allows_radial()
        && num2 != 0
        && triggers.current.hotbar_hold_time > profile.hotbar_radial_hold_time_required
        && profile.hotbar_radial_hold_time_required != -1
    {
        *radial_should_be_used = true;
        triggers.current.hotbar_scroll_cd = 2;
    }
    // 32081-32088: with a radial hold time, the step is taken on release, and not while the cooldown is 1.
    if profile.hotbar_radial_hold_time_required != -1 {
        num2 = triggers.just_released.hotbar_plus() as i32 - triggers.just_released.hotbar_minus() as i32;
        if triggers.current.hotbar_scroll_cd == 1 && num2 != 0 {
            num2 = 0;
        }
    }
    // 32089-32093: a step when the cooldown is 0, which then becomes 8.
    if triggers.current.hotbar_scroll_cd == 0 && num2 != 0 {
        num += num2;
        triggers.current.hotbar_scroll_cd = 8;
    }
    // 32094-32097: the wheel, 120 per notch, upward is the previous slot.
    if !env.in_fancy_ui && !env.ingame_options_window {
        num += env.scroll_wheel_delta / -120;
    }
    if num != 0 {
        return Some(clamp_hotbar_offset(facts.hotbar + num));
    }
    None
}

/// `TryInterruptingItemUsage` (Player.cs 24351-24436): true when a hotbar key, a plus/minus step or a wheel step interrupts
/// the held projectile. `held_projectile_interruptible` is `heldProj > -1 && Main.projectile[heldProj].IsInterruptible(this)`.
/// Reads only; the caller calls `Interrupt` on the projectile when this returns true.
pub fn try_interrupting_item_usage(
    triggers: &TriggersPack,
    profile: &PlayerInputProfile,
    env: &HotbarEnv,
    held_projectile_interruptible: bool,
) -> bool {
    if !held_projectile_interruptible {
        return false;
    }
    // 24363-24406: any hotbar key (Current) interrupts, whatever the screen.
    let mut flag2 = hotbar_keys(&triggers.current).iter().any(|&k| k);
    // 24408-24422: the plus/minus and the wheel, only when the map, capture, hair window and inventory are closed.
    if !env.map_fullscreen && !env.capture_active && !env.hair_window_hover && !env.player_inventory {
        let mut num = triggers.current.hotbar_plus() as i32 - triggers.current.hotbar_minus() as i32;
        if profile.hotbar_radial_hold_time_required != -1 {
            num = triggers.just_released.hotbar_plus() as i32 - triggers.just_released.hotbar_minus() as i32;
        }
        if triggers.current.hotbar_scroll_cd != 0 {
            num = 0;
        }
        if !env.in_fancy_ui && !env.ingame_options_window {
            num += env.scroll_wheel_delta / -120;
        }
        // 24424-24430: any non-zero step interrupts (the clamp does not change the test).
        if num != 0 {
            flag2 = true;
        }
    }
    flag2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack() -> TriggersPack {
        let mut p = TriggersPack::new();
        p.initialize();
        p
    }

    fn profile() -> PlayerInputProfile {
        PlayerInputProfile::new("test")
    }

    fn facts(selected: i32, hotbar: i32) -> SelectedItemFacts {
        SelectedItemFacts { selected_item: selected, hotbar, has_active_override: false, last_non_overridden_selection: selected }
    }

    fn keys(p: &mut TriggersPack, name: &str) {
        p.current.set_key_bool(name, true);
    }

    fn released(p: &mut TriggersPack, name: &str) {
        p.just_released.set_key_bool(name, true);
    }

    fn run_keys(p: &TriggersPack, r: &mut PlayerRadials, f: &SelectedItemFacts) -> HotbarKeysOut {
        hotbar_keys_and_radials(p, r, f, &HotbarEnv::default(), true, Thumbsticks::default())
    }

    fn controls(p: &mut TriggersPack, prof: &PlayerInputProfile, f: &SelectedItemFacts, env: &HotbarEnv) -> (Option<i32>, bool) {
        let mut radial = false;
        let sel = handle_hotbar_controls(p, prof, f, env, &mut radial);
        (sel, radial)
    }

    #[test]
    fn clamp_wraps_into_0_to_9() {
        assert_eq!(clamp_hotbar_offset(10), 0);
        assert_eq!(clamp_hotbar_offset(-1), 9);
        assert_eq!(clamp_hotbar_offset(-11), 9);
        assert_eq!(clamp_hotbar_offset(25), 5);
        assert_eq!(clamp_hotbar_offset(4), 4);
    }

    #[test]
    fn keys_1_to_0_select_slots_0_to_9() {
        let r = &mut PlayerRadials::new();
        let f = facts(0, 0);
        for (name, slot) in [("Hotbar1", 0), ("Hotbar3", 2), ("Hotbar10", 9)] {
            let mut p = pack();
            keys(&mut p, name);
            assert_eq!(run_keys(&p, r, &f).select, Some(slot), "{name}");
        }
        let p = pack();
        assert_eq!(run_keys(&p, r, &f).select, None);
    }

    #[test]
    fn the_last_hotbar_key_in_order_wins() {
        let mut p = pack();
        keys(&mut p, "Hotbar1");
        keys(&mut p, "Hotbar5");
        assert_eq!(run_keys(&p, &mut PlayerRadials::new(), &facts(0, 0)).select, Some(4));
    }

    #[test]
    fn keys_are_ignored_while_chat_sign_or_chest_is_open() {
        let mut p = pack();
        keys(&mut p, "Hotbar3");
        let env = HotbarEnv { edit_chest: true, ..HotbarEnv::default() };
        let out = hotbar_keys_and_radials(&p, &mut PlayerRadials::new(), &facts(0, 0), &env, true, Thumbsticks::default());
        assert_eq!(out, HotbarKeysOut::default());
    }

    #[test]
    fn an_unbound_dpad_radial_selection_replaces_the_key_with_minus_one() {
        // Player.cs 25299-25305: DpadRadial.SelectedItem is Bindings[sel] = -1, and num7 = -1 overrides the key.
        let mut r = PlayerRadials::new();
        let mut p = pack();
        p.just_pressed.set_key_bool("DpadRadial1", true);
        keys(&mut p, "Hotbar5");
        assert_eq!(run_keys(&p, &mut r, &facts(0, 0)).select, None);
    }

    #[test]
    fn a_bound_dpad_radial_selects_its_item_and_an_item_of_10_or_more_goes_to_the_hotbar() {
        // num7 = 55 = selected_item and 55 >= 10 and no override: num7 = hotbar (3) (Player.cs 25362-25364)
        let mut r = PlayerRadials::new();
        r.dpad4.bindings[0] = 55;
        let mut p = pack();
        p.just_pressed.set_key_bool("DpadRadial1", true);
        assert_eq!(run_keys(&p, &mut r, &facts(55, 3)).select, Some(3));
        // not the selected item: the bound item is selected itself
        let mut r = PlayerRadials::new();
        r.dpad4.bindings[0] = 55;
        let mut p = pack();
        p.just_pressed.set_key_bool("DpadRadial1", true);
        assert_eq!(run_keys(&p, &mut r, &facts(2, 3)).select, Some(55));
    }

    #[test]
    fn circular_fallback_sets_its_selection_to_the_last_non_overridden_slot() {
        // Player.cs 25312-25316: no circular selection, LastNonOverridenSelection 6 < 10: CircularRadial.ChangeSelection(6)
        let mut r = PlayerRadials::new();
        let f = SelectedItemFacts { selected_item: 0, hotbar: 0, has_active_override: false, last_non_overridden_selection: 6 };
        let out = run_keys(&pack(), &mut r, &f);
        assert_eq!(out.select, None);
        assert_eq!(r.circular.selected_binding(), 6);
    }

    #[test]
    fn release_of_a_quick_radial_selection_runs_its_action_unless_the_hotbar_radial_is_in_use() {
        let mut r = PlayerRadials::new();
        r.quicks.change_selection(1);
        let mut p = pack();
        released(&mut p, "RadialQuickbar");
        let f = facts(0, 0);
        let out = hotbar_keys_and_radials(&p, &mut r, &f, &HotbarEnv::default(), false, Thumbsticks::default());
        assert_eq!(out.quick_action, Some(QuickRadialAction::Heal));
        let mut r = PlayerRadials::new();
        r.quicks.change_selection(1);
        let out = hotbar_keys_and_radials(&p, &mut r, &f, &HotbarEnv::default(), true, Thumbsticks::default());
        assert_eq!(out.quick_action, None);
    }

    #[test]
    fn quick_radial_slots_map_to_mount_heal_buff_mana() {
        let f = facts(0, 0);
        let p = {
            let mut p = pack();
            released(&mut p, "RadialQuickbar");
            p
        };
        for (slot, action) in [(0, QuickRadialAction::Mount), (2, QuickRadialAction::Buff), (3, QuickRadialAction::Mana)] {
            let mut r = PlayerRadials::new();
            r.quicks.change_selection(slot);
            let out = hotbar_keys_and_radials(&p, &mut r, &f, &HotbarEnv::default(), false, Thumbsticks::default());
            assert_eq!(out.quick_action, Some(action));
        }
    }

    #[test]
    fn wheel_steps_of_120_move_one_slot_up_with_wraparound() {
        let prof = profile();
        assert_eq!(prof.hotbar_radial_hold_time_required, 16);
        let up = HotbarEnv { scroll_wheel_delta: 120, ..HotbarEnv::default() };
        let mut p = pack();
        assert_eq!(controls(&mut p, &prof, &facts(4, 4), &up).0, Some(3));
        let down = HotbarEnv { scroll_wheel_delta: -120, ..HotbarEnv::default() };
        assert_eq!(controls(&mut pack(), &prof, &facts(4, 4), &down).0, Some(5));
        assert_eq!(controls(&mut pack(), &prof, &facts(0, 0), &up).0, Some(9));
        let two = HotbarEnv { scroll_wheel_delta: 240, ..HotbarEnv::default() };
        assert_eq!(controls(&mut pack(), &prof, &facts(4, 4), &two).0, Some(2));
        assert_eq!(controls(&mut pack(), &prof, &facts(4, 4), &HotbarEnv::default()).0, None);
    }

    #[test]
    fn wheel_is_ignored_in_fancy_ui_and_in_game_options() {
        let prof = profile();
        let env = HotbarEnv { scroll_wheel_delta: 120, in_fancy_ui: true, ..HotbarEnv::default() };
        assert_eq!(controls(&mut pack(), &prof, &facts(4, 4), &env).0, None);
        let env = HotbarEnv { scroll_wheel_delta: 120, ingame_options_window: true, ..HotbarEnv::default() };
        assert_eq!(controls(&mut pack(), &prof, &facts(4, 4), &env).0, None);
    }

    #[test]
    fn plus_tap_steps_on_release_when_a_radial_hold_time_is_set() {
        let prof = profile();
        // released with cooldown 0: step +1 and the cooldown becomes 8 (Player.cs 32081-32093)
        let mut p = pack();
        released(&mut p, "HotbarPlus");
        let env = HotbarEnv::default();
        assert_eq!(controls(&mut p, &prof, &facts(4, 4), &env).0, Some(5));
        assert_eq!(p.current.hotbar_scroll_cd, 8);
        // the same release with cooldown 1: no step (32084-32086)
        let mut p = pack();
        released(&mut p, "HotbarPlus");
        p.current.hotbar_scroll_cd = 1;
        assert_eq!(controls(&mut p, &prof, &facts(4, 4), &env).0, None);
        assert_eq!(p.current.hotbar_scroll_cd, 1);
        // a press without release does nothing when the hold time is set
        let mut p = pack();
        keys(&mut p, "HotbarPlus");
        assert_eq!(controls(&mut p, &prof, &facts(4, 4), &env).0, None);
    }

    #[test]
    fn holding_plus_past_the_radial_hold_time_shows_the_radial_and_sets_cooldown_2() {
        // hold time 20 > 16: radial flag set, cooldown 2 (Player.cs 32076-32080); the release values are empty: no step
        let prof = profile();
        let mut p = pack();
        keys(&mut p, "HotbarPlus");
        p.current.hotbar_hold_time = 20;
        let (sel, radial) = controls(&mut p, &prof, &facts(4, 4), &HotbarEnv::default());
        assert_eq!(sel, None);
        assert!(radial);
        assert_eq!(p.current.hotbar_scroll_cd, 2);
        // hold time 10 (not past 16): no radial, no cooldown change
        let mut p = pack();
        keys(&mut p, "HotbarPlus");
        p.current.hotbar_hold_time = 10;
        let (_, radial) = controls(&mut p, &prof, &facts(4, 4), &HotbarEnv::default());
        assert!(!radial);
        assert_eq!(p.current.hotbar_scroll_cd, 0);
    }

    #[test]
    fn without_a_hold_time_plus_and_minus_step_while_held_and_set_cooldown_8() {
        let mut prof = profile();
        prof.hotbar_radial_hold_time_required = -1;
        let mut p = pack();
        keys(&mut p, "HotbarPlus");
        let (sel, radial) = controls(&mut p, &prof, &facts(4, 4), &HotbarEnv::default());
        assert_eq!(sel, Some(5));
        assert!(!radial);
        assert_eq!(p.current.hotbar_scroll_cd, 8);
        let mut p = pack();
        keys(&mut p, "HotbarMinus");
        assert_eq!(controls(&mut p, &prof, &facts(4, 4), &HotbarEnv::default()).0, Some(3));
    }

    #[test]
    fn wheel_and_plus_add_up_in_the_same_tick() {
        // wheel -120 = +1 and a plus release = +1: total 2 (Player.cs 32089-32097)
        let prof = profile();
        let mut p = pack();
        released(&mut p, "HotbarPlus");
        let env = HotbarEnv { scroll_wheel_delta: -120, ..HotbarEnv::default() };
        assert_eq!(controls(&mut p, &prof, &facts(4, 4), &env).0, Some(6));
    }

    #[test]
    fn the_controls_gate_closes_for_map_capture_hair_window_and_inventory() {
        assert!(hotbar_controls_run(&HotbarEnv::default()));
        assert!(!hotbar_controls_run(&HotbarEnv { map_fullscreen: true, ..HotbarEnv::default() }));
        assert!(!hotbar_controls_run(&HotbarEnv { capture_active: true, ..HotbarEnv::default() }));
        assert!(!hotbar_controls_run(&HotbarEnv { hair_window_hover: true, ..HotbarEnv::default() }));
        assert!(!hotbar_controls_run(&HotbarEnv { player_inventory: true, ..HotbarEnv::default() }));
    }

    #[test]
    fn a_held_projectile_that_is_not_interruptible_is_never_interrupted() {
        let mut p = pack();
        keys(&mut p, "Hotbar1");
        assert!(!try_interrupting_item_usage(&p, &profile(), &HotbarEnv::default(), false));
    }

    #[test]
    fn hotbar_keys_interrupt_and_the_wheel_interrupts_outside_the_inventory() {
        let prof = profile();
        let env = HotbarEnv::default();
        assert!(!try_interrupting_item_usage(&pack(), &prof, &env, true));
        let mut p = pack();
        keys(&mut p, "Hotbar2");
        assert!(try_interrupting_item_usage(&p, &prof, &env, true));
        let wheel = HotbarEnv { scroll_wheel_delta: 120, ..HotbarEnv::default() };
        assert!(try_interrupting_item_usage(&pack(), &prof, &wheel, true));
    }

    #[test]
    fn with_the_inventory_open_the_wheel_does_not_interrupt_but_a_key_does() {
        let prof = profile();
        let env = HotbarEnv { player_inventory: true, scroll_wheel_delta: 120, ..HotbarEnv::default() };
        assert!(!try_interrupting_item_usage(&pack(), &prof, &env, true));
        let mut p = pack();
        keys(&mut p, "Hotbar2");
        assert!(try_interrupting_item_usage(&p, &prof, &env, true));
    }

    #[test]
    fn plus_interrupts_on_release_with_a_hold_time_and_on_hold_without_one() {
        let prof = profile();
        let env = HotbarEnv::default();
        let mut p = pack();
        keys(&mut p, "HotbarPlus");
        assert!(!try_interrupting_item_usage(&p, &prof, &env, true)); // Current only: the release value decides
        let mut p = pack();
        released(&mut p, "HotbarPlus");
        assert!(try_interrupting_item_usage(&p, &prof, &env, true));
        // with the cooldown non-zero the steps are zeroed (24413-24415)
        let mut p = pack();
        released(&mut p, "HotbarPlus");
        p.current.hotbar_scroll_cd = 3;
        assert!(!try_interrupting_item_usage(&p, &prof, &env, true));
        let mut noprof = profile();
        noprof.hotbar_radial_hold_time_required = -1;
        let mut p = pack();
        keys(&mut p, "HotbarPlus");
        assert!(try_interrupting_item_usage(&p, &noprof, &env, true));
    }

    #[test]
    fn the_map_blocks_the_wheel_interrupt() {
        let env = HotbarEnv { map_fullscreen: true, scroll_wheel_delta: 120, ..HotbarEnv::default() };
        assert!(!try_interrupting_item_usage(&pack(), &profile(), &env, true));
    }
}
