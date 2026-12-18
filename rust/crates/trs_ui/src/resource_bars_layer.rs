//! Plan 72, 10a.5 (part 2): the resource bars layer as the client draws it (`Main.DrawInterface_25_ResourceBars`, which runs
//! `GUIBarsDraw`): the active set's draw in the layer's batch (Linear), then the breath bubbles and the buff row, each in its own
//! Point-sampled batch, all under the UI matrix. The sections are the ones `tests/bars.rs` compares per call with vanilla.
//!
//! Not in this layer yet (named in `inworld.rs`): the golf power draw (`DrawInterface_Resources_GolfPower`, a hook), the hover
//! texts of the bars and buffs (8e1 mouse text), the buff removal request (no command) and the buff text handlers (their input).

use trs_render::ui::{UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};

use crate::draw::Assets;
use crate::inworld::{breath_bubbles, buffs, buffs_run, resource_set_draw, BarHover, BarLabels, BarPlayer, BarsUi, BuffsOut, ResourceSet};
use crate::layer_driver::ui_matrix;
use crate::textdraw::TextFonts;

/// What the layer reports back: the set's hover flags and the buff row's output (`None` when the buff row does not run).
#[derive(Debug, Default)]
pub struct BarsLayerOut {
    pub hover: BarHover,
    pub buffs: Option<BuffsOut>,
}

/// `GUIBarsDraw` for the layer: the set, the breath and the buffs. `alpha` is `Main.buffAlpha` (the client's, kept between frames).
/// The caller checks `bars_layer_runs` (not spectating) before the call. `batch` must be closed (no `begin` open).
#[allow(clippy::too_many_arguments)]
pub fn resource_bars_layer(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    set: ResourceSet,
    p: &BarPlayer,
    ui: &BarsUi,
    labels: &BarLabels,
    alpha: &mut [f32; 44],
    handler_text: &dyn Fn(i32) -> Option<String>,
) -> Result<BarsLayerOut, UiError> {
    let matrix = Some(ui_matrix(ui.ui_scale));
    batch.begin(Blend::Alpha, SpriteSampler::Linear, matrix)?;
    let hover = resource_set_draw(batch, assets, fonts, set, p, ui, labels)?;
    batch.end()?;
    batch.begin(Blend::Alpha, SpriteSampler::Point, matrix)?;
    breath_bubbles(batch, assets, p, ui)?;
    batch.end()?;
    let buffs_out = if buffs_run(ui) {
        batch.begin(Blend::Alpha, SpriteSampler::Point, matrix)?;
        let out = buffs(batch, assets, fonts, p, ui, alpha, handler_text, labels)?;
        batch.end()?;
        Some(out)
    } else {
        None
    };
    Ok(BarsLayerOut { hover, buffs: buffs_out })
}
