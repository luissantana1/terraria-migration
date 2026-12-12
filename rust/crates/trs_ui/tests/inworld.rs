//! The in-world layers check (plan 70, 8c1 slices 1 and 2): the layers `ruler` (4), `laser_ruler` (3), `tile_grid` (6) and
//! `sign_bubble` (19) drawn with the port's `trs_ui::inworld` functions on the fixture of the vanilla probe
//! (`UI_RECORD=1 UI_STATE=inworld`, `csharp/spike/headless/DrawRecordProbe.cs`), and each layer's draw lines compared with the
//! vanilla record (`tests/data/inworld_vanilla.txt`, made by `tools/ui-inworld-check.py` from the run `reports/tmp-8/ui-inworld-g`,
//! equal to run `h`). The fixture values here are the probe's: screen 1152 x 864, screen position (5900, 4400), mouse (300, 200)
//! after the zoom setter, the player at (6000, 4500) with the 20 x 42 hitbox of `Player()`, velocity (3, 0), a sign at (6100, 4500).
//! The alpha of the tile grid starts at 0 (`MouseBuildingGridAlpha`). No game install is needed.

mod common;

use trs_render::ui::{Affine2, UiBatch};
use trs_render::{Blend, SpriteSampler};

use common::draw_lines;
use trs_ui::draw::Assets;
use trs_ui::inworld::{laser_ruler, ruler, sign_bubble, tile_grid, PlayerView, Screen};

fn assets() -> Assets {
    let mut a = Assets::new();
    a.add("Images/Extra_2", 16, 80);
    a.add("Images/Extra_68", 18, 36);
    a.add("Images/UI/Radial", 112, 112);
    a.add("Images/Chat2", 32, 28);
    a
}

fn screen() -> Screen {
    Screen { width: 1152, height: 864, position: [5900.0, 4400.0], mouse: [300, 200], grav_dir: 1.0 }
}

fn player() -> PlayerView {
    PlayerView {
        position: [6000.0, 4500.0],
        width: 20,
        height: 42,
        velocity: [3.0, 0.0],
        shadow_pos2: [5998.0, 4500.0],
        ruler_line: true,
        ruler_grid: true,
        builder_ruler: 0,
        builder_grid: 0,
        spectating: -1,
        dead: false,
    }
}

/// A layer's batch: one `Begin` (alpha, the sampler of the record, the identity matrix of the probe's zoom), the layer's draws, `End`.
fn layer_batch(sampler: SpriteSampler, f: impl FnOnce(&mut UiBatch)) -> UiBatch {
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, sampler, Some(Affine2::scale(1.0))).unwrap();
    f(&mut b);
    b.end().unwrap();
    b
}

#[test]
fn in_world_layers_equal_vanilla_per_call() {
    let a = assets();
    let (s, p) = (screen(), player());
    let mut lines: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();

    let b = layer_batch(SpriteSampler::Point, |b| {
        laser_ruler(b, &a, &s, &p).unwrap();
    });
    draw_lines(&b, &a, "DrawInterface_3_LaserRuler", &mut lines, &mut pending);

    let mut shown = None;
    let b = layer_batch(SpriteSampler::Point, |b| {
        shown = ruler(b, &a, &s, &p).unwrap();
    });
    assert_eq!(shown, Some([11, 4]), "rulerLineDisplayValues: 11 tiles right, 4 down (1 + 11 + 4 = the 16 vanilla ruler draws)");
    draw_lines(&b, &a, "DrawInterface_4_Ruler", &mut lines, &mut pending);

    let mut alpha = 0.0f32;
    let b = layer_batch(SpriteSampler::Point, |b| {
        alpha = tile_grid(b, &a, &s, &p, true, false, alpha).unwrap();
    });
    draw_lines(&b, &a, "DrawInterface_6_TileGridOption", &mut lines, &mut pending);

    let b = layer_batch(SpriteSampler::Linear, |b| {
        sign_bubble(b, &a, &s, &p, Some([6100, 4500]), 0).unwrap();
    });
    draw_lines(&b, &a, "DrawInterface_19_SignTileBubble", &mut lines, &mut pending);

    let expected: Vec<&str> = include_str!("data/inworld_vanilla.txt").lines().collect();
    let got: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
    assert_eq!(got.len(), expected.len(), "line count");
    for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
        assert_eq!(g, e, "line {}", i + 1);
    }
}

#[test]
fn ruler_is_off_when_spectating_or_toggled_off() {
    let a = assets();
    let s = screen();
    let mut p = player();
    p.spectating = 2;
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    assert_eq!(ruler(&mut b, &a, &s, &p).unwrap(), None);
    p = player();
    p.builder_ruler = 1;
    assert_eq!(ruler(&mut b, &a, &s, &p).unwrap(), None);
    b.end().unwrap();
    assert!(b.calls().is_empty(), "no ruler draw when off");
}

#[test]
fn tile_grid_fades_out_when_off() {
    let a = assets();
    let s = screen();
    let p = player();
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    let alpha = tile_grid(&mut b, &a, &s, &p, false, false, 0.5).unwrap();
    assert!((alpha - 0.45).abs() < 1e-6, "clamp(alpha - 0.05)");
    b.end().unwrap();
    assert!(b.calls().is_empty());
}

#[test]
fn sign_bubble_is_off_without_a_sign() {
    let a = assets();
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
    sign_bubble(&mut b, &a, &screen(), &player(), None, 0).unwrap();
    b.end().unwrap();
    assert!(b.calls().is_empty());
}
