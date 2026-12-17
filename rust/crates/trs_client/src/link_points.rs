//! Plan 71, 9c4c2: the caller's conversion of the UI draws' link-point records into the navigator's `SetPosition`.
//!
//! The draws (trs_ui `link_points::LinkPointOut`, the producers of 9c4c) return `SetPosition(id, position)` as out values: trs_ui
//! does not depend on trs_input, so the navigator's record is made here. `UiLinkNavigator::set_position` records
//! `position * UIScale` (trs_input `link_navigator.rs`, cs 477-480), and `apply_positions` writes `Points[id].Position` when the
//! caller decides (the draw's own call site in vanilla). The records are applied in call order, as vanilla calls them.
//!
//! The navigator's `set_position` panics on an id with no registered point (vanilla throws `KeyNotFoundException`), so the
//! caller registers the pages (`register_page`) before it converts the records.

use trs_input::link_navigator::{NavigatorOut, UiLinkNavigator};
use trs_ui::link_points::LinkPointOut as DrawPoint;

/// Converts the draws' records and writes them to the navigator's points.
pub fn link_points_to_navigator(out: &[DrawPoint], nav: &mut UiLinkNavigator, ui_scale: f32) {
    let mut navigator_out = NavigatorOut::default();
    for p in out {
        nav.set_position(&mut navigator_out, p.id, (p.position[0], p.position[1]), ui_scale);
    }
    nav.apply_positions(&navigator_out.positions);
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_input::ui_link::{UILinkPage, UILinkPoint};

    fn nav_with_points() -> UiLinkNavigator {
        let mut nav = UiLinkNavigator::new();
        let mut page = UILinkPage::with_id(1000);
        page.link_map.add(1558, UILinkPoint::new(1558, true, -1, -1, -1, -1));
        page.link_map.add(6000, UILinkPoint::new(6000, true, -1, -1, -1, -1));
        nav.register_page(page, 1000, true);
        nav
    }

    /// The info icon record of 9c4c2 (882.5, 365.5) at UI scale 1.5 is written as (1323.75, 548.25) (`position * UIScale`).
    /// Records are applied in call order: a later record for the same id wins, as the later `SetPosition` in vanilla does.
    #[test]
    fn records_are_converted_scaled_and_applied_in_order() {
        let mut nav = nav_with_points();
        let out = [
            DrawPoint { id: 1558, position: [882.5, 365.5] },
            DrawPoint { id: 6000, position: [15.6, 37.3] },
            DrawPoint { id: 1558, position: [10.0, 20.0] },
        ];
        link_points_to_navigator(&out, &mut nav, 1.5);
        let p = nav.point(1558).unwrap().position;
        assert!((p.0 - 15.0).abs() < 1e-3 && (p.1 - 30.0).abs() < 1e-3, "{p:?}");
        let q = nav.point(6000).unwrap().position;
        assert!((q.0 - 23.4).abs() < 1e-3 && (q.1 - 55.95).abs() < 1e-3, "{q:?}");
    }

    /// No records: nothing is written (the points keep their values).
    #[test]
    fn no_records_writes_nothing() {
        let mut nav = nav_with_points();
        link_points_to_navigator(&[], &mut nav, 2.0);
        assert_eq!(nav.point(1558).unwrap().position, (0.0, 0.0));
    }
}
