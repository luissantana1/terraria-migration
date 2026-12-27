//! The panels of vanilla's windows for the pages that draw from records: `UIPanel` and the body of `GroupOptionButton`.

use trs_render::ui::{Margins, UiBatch, UiError};
use trs_ui::draw::Assets;
use trs_ui::group_option::{GroupOptionDraw, Splice, BASE_PANEL, HOVERED_BORDER, SELECTED_BORDER};
use trs_ui::style::Rect;

/// `UIPanel.DrawSelf`: the background, then the border.
pub fn panel(batch: &mut UiBatch, assets: &Assets, r: Rect, background: [u8; 4], border: [u8; 4]) -> Result<(), UiError> {
    let m = Margins { left: 12, right: 12, top: 12, bottom: 12 };
    for (name, color) in [("Images/UI/PanelBackground", background), ("Images/UI/PanelBorder", border)] {
        let t = assets.get(name);
        batch.nine_slice(t.id, t.size, [r.x, r.y, r.width, r.height], m, color)?;
    }
    Ok(())
}

/// The three layers of a group button's body.
pub fn group_button(batch: &mut UiBatch, assets: &Assets, d: &GroupOptionDraw) -> Result<(), UiError> {
    let mut put = |name: &str, s: &Splice| {
        let t = assets.get(name);
        let m = Margins { left: s.slice, right: s.slice, top: s.slice, bottom: s.slice };
        batch.nine_slice(t.id, t.size, [s.rect.x, s.rect.y, s.rect.width, s.rect.height], m, s.color)
    };
    put(BASE_PANEL, &d.panel)?;
    if let Some(h) = &d.highlight {
        put(SELECTED_BORDER, h)?;
    }
    if let Some(b) = &d.hover_border {
        put(HOVERED_BORDER, b)?;
    }
    Ok(())
}
