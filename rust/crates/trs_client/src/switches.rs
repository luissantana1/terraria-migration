//! Plan 72, 10a.4 side block (user decision 2026-12-18): the defaults of the plan 69 layer switches.
//!
//! A linked client (a host link on, `TRS_HOST_PORT` or `TRS_HOST_CMD`) turns the layers on by default: the world, the
//! entities and the draw layers read the live feed then. The file path (no link) keeps the switches off unless the env var
//! says otherwise. An env var that is set always wins (`"0"` turns a layer off on a linked client, `"1"` on the file path).
//! `main.rs` sets the flag once, before the layers are built.

use std::sync::atomic::{AtomicBool, Ordering};

static LINKED: AtomicBool = AtomicBool::new(false);

/// Records whether the client is linked to a host (called once from `main`).
pub fn set_linked(linked: bool) {
    LINKED.store(linked, Ordering::Relaxed);
}

/// Whether the client is linked to a host.
pub fn linked() -> bool {
    LINKED.load(Ordering::Relaxed)
}

/// Plan 72, 10a.11 follow-up 0: `TRS_DEBUG_SHEETS=1` shows the loading contact sheet and its "Sheets n / m" counter. Off by default.
pub fn debug_sheets_on(value: Option<&str>) -> bool {
    value == Some("1")
}

/// A layer switch: the env var `name` when it is set (on when its value is one of `accept`), else the linked default.
pub fn layer_on(name: &str, accept: &[&str]) -> bool {
    resolve(std::env::var(name).ok().as_deref(), accept, linked())
}

/// The rule of [`layer_on`] with its inputs given: a set value is on when it is one of `accept`; an unset one takes `linked`.
pub fn resolve(value: Option<&str>, accept: &[&str], linked: bool) -> bool {
    match value {
        Some(v) => accept.contains(&v),
        None => linked,
    }
}

#[cfg(test)]
mod tests {
    use super::{debug_sheets_on, resolve};

    #[test]
    fn the_debug_sheets_overlay_is_off_unless_asked_for() {
        assert!(!debug_sheets_on(None));
        assert!(!debug_sheets_on(Some("")));
        assert!(!debug_sheets_on(Some("0")));
        assert!(debug_sheets_on(Some("1")));
    }

    #[test]
    fn unset_takes_the_link_default_and_a_set_value_wins() {
        // The file path (not linked): off unless the variable says otherwise, as before.
        assert!(!resolve(None, &["1"], false));
        assert!(resolve(Some("1"), &["1"], false));
        assert!(!resolve(Some("0"), &["1"], false));
        // Linked: on by default; `0` still turns a layer off.
        assert!(resolve(None, &["1"], true));
        assert!(!resolve(Some("0"), &["1"], true));
        // Filters accept "true" as well.
        assert!(resolve(Some("true"), &["1", "true"], false));
        assert!(!resolve(Some("true"), &["1"], false));
    }
}
