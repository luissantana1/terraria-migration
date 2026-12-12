//! The widget check (plan 70, 8b3a): the fixtures of `csharp/spike/headless/ui_widget_fixtures.tsv` (the file the vanilla widget
//! probe reads, `UiLayoutProbe.cs`, `UI_WIDGET_SPEC`), built with the port's widgets, driven through `UserInterface::update` at
//! the probe's steps, then (a) the layout of every element after each step and (b) the draw calls of the frame (the batch's
//! begins and the texture calls, in `tools/ui-widget-check.py`'s canonical form) are compared line for line with the vanilla
//! output stored in `tests/data/` (made by `tools/ui-widget-check.py` from two equal vanilla runs).

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use trs_render::ui::{Affine2, UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};

use common::draw_lines;
use trs_ui::draw::{draw_tree, Assets, DrawInput, Tex};
use trs_ui::misc::{Particle, ParticleSettings};
use trs_ui::text::{new_header, new_icon_text_button, new_selectable_text_panel, new_text_box, new_text_panel, new_ui_text};
use trs_ui::sliders::{new_colored_slider, new_colored_slider_simple, new_vertical_slider, take_sets, BlipColor};
use trs_ui::style::StyleDimension;
use trs_ui::textdraw::TextInput;
use trs_ui::list;
use trs_ui::tree::{ElementTree, NodeId, KIND_ELEMENT, KIND_LIST};
use trs_ui::user_interface::{FrameInput, UserInterface};
use trs_ui::widgets::{
    image_button_set_hover_image, new_colored_image_button, new_cycling_image, new_horizontal_separator, new_image, new_image_button,
    new_image_framed, new_image_with_border, new_panel, new_particle_layer, new_progress_bar, new_scrollbar, new_sliced_image,
    new_toggle_image, new_vertical_separator, progress_bar_set_progress, Widget,
};

const SPEC: &str = include_str!("../../../../csharp/spike/headless/ui_widget_fixtures.tsv");
const SPEC_8B4: &str = include_str!("../../../../csharp/spike/headless/ui_widget_fixtures_8b4.tsv");
const TEXTURES: &str = include_str!("data/widgets_textures.txt");
const VANILLA_LAYOUT: &str = include_str!("data/widgets_vanilla_layout.txt");
const VANILLA_DRAWS: &str = include_str!("data/widgets_vanilla_draws.txt");
const VANILLA_LAYOUT_8B4: &str = include_str!("data/widgets8b4_vanilla_layout.txt");
const VANILLA_DRAWS_8B4: &str = include_str!("data/widgets8b4_vanilla_draws.txt");

struct Spec {
    index: usize,
    parent: Option<usize>,
    state: bool,
    name: String,
    fields: Vec<(String, String)>,
}

enum Row {
    Element(Spec),
    Step([i32; 5]),
}

struct Fixture {
    name: String,
    rows: Vec<Row>,
}

impl Spec {
    fn field(&self, key: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    fn args(&self) -> Vec<&str> {
        match self.field("ARGS") {
            Some(v) if !v.is_empty() => v.split(',').collect(),
            _ => Vec::new(),
        }
    }
}

fn parse_fixtures(spec: &str) -> Vec<Fixture> {
    let mut out: Vec<Fixture> = Vec::new();
    for raw in spec.lines() {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        match f[0] {
            "fixture" => out.push(Fixture { name: f[1].to_string(), rows: Vec::new() }),
            "step" => {
                let v: Vec<i32> = f[1..6].iter().map(|s| s.parse().unwrap()).collect();
                out.last_mut().unwrap().rows.push(Row::Step([v[0], v[1], v[2], v[3], v[4]]));
            }
            _ => {
                let spec = Spec {
                    index: f[0].parse().unwrap(),
                    parent: if f[1] == "-" { None } else { Some(f[1].parse().unwrap()) },
                    state: f[2] == "state",
                    name: f[3].to_string(),
                    fields: f[4..]
                        .iter()
                        .map(|kv| {
                            let eq = kv.find('=').unwrap();
                            (kv[..eq].to_string(), kv[eq + 1..].to_string())
                        })
                        .collect(),
                };
                out.last_mut().unwrap().rows.push(Row::Element(spec));
            }
        }
    }
    out
}

fn assets() -> Assets {
    let mut a = Assets::new();
    for line in TEXTURES.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        assert_eq!(f[0], "tex");
        a.add(f[1], f[2].parse().unwrap(), f[3].parse().unwrap());
    }
    a
}

// ---- value parsers (the probe's formats: "pixels/percent", "r/g/b/a", "x/y", "x/y/w/h", "1" for true) ----

fn style(v: &str) -> StyleDimension {
    let mut p = v.split('/');
    StyleDimension::new(p.next().unwrap().parse().unwrap(), p.next().unwrap().parse().unwrap())
}

fn floats(v: &str) -> Vec<f32> {
    v.split('/').map(|s| s.parse().unwrap()).collect()
}

fn ints(v: &str) -> Vec<i32> {
    v.split('/').map(|s| s.parse().unwrap()).collect()
}

fn color(v: &str) -> [u8; 4] {
    let c = ints(v);
    [c[0] as u8, c[1] as u8, c[2] as u8, c[3] as u8]
}

/// A text argument of a fixture: "empty" is the empty string.
fn text_arg(v: &str) -> &str {
    if v == "empty" { "" } else { v }
}

/// The probe's `store:<value>` argument of a slider.
fn store_value(v: &str) -> f32 {
    v.split_once(':').unwrap().1.parse().unwrap()
}

fn flag(v: &str) -> bool {
    v == "1" || v == "true"
}

/// The fixture's element rows, built as the probe builds them: the widget's constructor, then the layout fields, then SET and
/// CALL, then `Append` to its parent.
fn build(tree: &mut ElementTree, assets: &Assets, fx: &Fixture) -> Vec<NodeId> {
    let mut built: Vec<NodeId> = Vec::new();
    for row in &fx.rows {
        let Row::Element(s) = row else { continue };
        let a = s.args();
        let id = if s.state {
            tree.new_state("UIState")
        } else {
            match s.name.as_str() {
                "UIElement" => tree.new_element("UIElement", KIND_ELEMENT),
                "UIPanel" if a.is_empty() => new_panel(tree, assets, None),
                "UIPanel" => new_panel(tree, assets, Some((a[0], a[1], a[2].parse().unwrap(), a[3].parse().unwrap()))),
                "UIImage" => new_image(tree, assets, a[0]),
                "UIImageFramed" => {
                    let r = ints(a[1]);
                    new_image_framed(tree, assets, a[0], [r[0], r[1], r[2], r[3]])
                }
                "UIImageWithBorder" => new_image_with_border(tree, assets, a[0], a[1]),
                "UISlicedImage" => new_sliced_image(tree, assets, a[0]),
                "UIImageButton" => {
                    let frame = a.get(1).map(|r| {
                        let r = ints(r);
                        [r[0], r[1], r[2], r[3]]
                    });
                    new_image_button(tree, assets, a[0], frame)
                }
                "UIColoredImageButton" => new_colored_image_button(tree, assets, a[0], a.get(1) == Some(&"1")),
                "UIToggleImage" => {
                    let on = ints(a[3]);
                    let off = ints(a[4]);
                    new_toggle_image(tree, assets, a[0], a[1].parse().unwrap(), a[2].parse().unwrap(), [on[0], on[1]], [off[0], off[1]])
                }
                "UIProgressBar" => new_progress_bar(tree, assets),
                "UIScrollbar" => new_scrollbar(tree, assets, a.first() == Some(&"cyan")),
                "UIHorizontalSeparator" => new_horizontal_separator(tree, assets, a.get(1).map_or(true, |v| *v == "1")),
                "UIVerticalSeparator" => new_vertical_separator(tree, assets),
                "UICyclingImage" => {
                    let frames: Vec<&str> = a[0].split('+').collect();
                    new_cycling_image(tree, assets, &frames)
                }
                "UIParticleLayer" => new_particle_layer(tree),
                // ARGS: store:<value> (the probe's SliderStore), the blip ("null" or "ramp") and the colour.
                "UIVerticalSlider" => new_vertical_slider(tree, assets, store_value(a[0]), true),
                "UIColoredSlider" => {
                    let blip = if a[1] == "ramp" {
                        Some(BlipColor(Rc::new(|s: f32| [(s * 255.0) as i32 as u8, ((1.0 - s) * 255.0) as i32 as u8, 128, 255])))
                    } else {
                        None
                    };
                    new_colored_slider(tree, assets, store_value(a[0]), true, blip, color(a[2]))
                }
                "UIColoredSliderSimple" => new_colored_slider_simple(tree, assets),
                // ARGS=text,scale,large ("empty" is the empty string, text.rs).
                "UITextPanel" => new_text_panel(tree, assets, text_arg(a[0]), a[1].parse().unwrap(), flag(a[2])),
                "UITextBox" => new_text_box(tree, assets, text_arg(a[0]), a[1].parse().unwrap(), flag(a[2])),
                "UISelectableTextPanel" => new_selectable_text_panel(tree, assets, text_arg(a[0]), a[1].parse().unwrap(), flag(a[2])),
                "UIText" => new_ui_text(tree, assets, text_arg(a[0]), a[1].parse().unwrap(), flag(a[2])),
                "UIHeader" => new_header(tree, assets, if a.is_empty() { None } else { Some(text_arg(a[0])) }),
                // ARGS=title,textColor,icon (or null),textSize,alignX,widthReduction (the last two are unused by vanilla).
                "UIIconTextButton" => new_icon_text_button(tree, assets, Some(text_arg(a[0])), color(a[1]), if a[2] == "null" { None } else { Some(a[2]) }, a[3].parse().unwrap()),
                "UIList" => list::new_list(tree, "UIList"),
                other => panic!("widget class {other} is not ported yet"),
            }
        };
        layout(tree, id, s);
        members(tree, assets, id, s);
        built.push(id);
        if let Some(p) = s.parent {
            // A UIList takes its items with Add (its own _items list), other elements with Append (the probe does the same).
            if tree.get(built[p]).kind == KIND_LIST {
                list::add(tree, built[p], id);
            } else {
                tree.append(built[p], id);
            }
        }
        assert_eq!(s.index, built.len() - 1);
    }
    // The probe's second pass, per row in order: ITEMS (a UIList's added items), SCROLL, REMOVE and CLEAR.
    for s in fx.rows.iter().filter_map(|r| if let Row::Element(s) = r { Some(s) } else { None }) {
        let id = built[s.index];
        if let Some(items) = s.field("ITEMS") {
            let (count, height) = items.split_once('/').unwrap();
            for _ in 0..count.parse::<usize>().unwrap() {
                let item = tree.new_element("UIElement", KIND_ELEMENT);
                tree.get_mut(item).width = StyleDimension::new(0.0, 1.0);
                tree.get_mut(item).height = StyleDimension::new(height.parse().unwrap(), 0.0);
                list::add(tree, id, item);
            }
        }
        if let Some(sc) = s.field("SCROLL") {
            list::set_scrollbar(tree, id, built[sc.parse::<usize>().unwrap()]);
        }
        if let Some(rm) = s.field("REMOVE") {
            list::remove(tree, id, built[rm.parse::<usize>().unwrap()]);
        }
        if s.field("CLEAR") == Some("1") {
            list::clear(tree, id);
        }
        // PARTICLES=n: the probe's n particles, added to the layer in order (UiLayoutProbe.cs ProbeParticle).
        if let Some(n) = s.field("PARTICLES") {
            let tex = assets.get("Images/MagicPixel");
            for k in 0..n.parse::<usize>().unwrap() {
                let p: Rc<RefCell<dyn Particle>> = Rc::new(RefCell::new(ProbeParticle::new(k, tex)));
                match &mut tree.get_mut(id).widget {
                    Widget::ParticleLayer(l) => l.add(p),
                    w => panic!("PARTICLES on {w:?}"),
                }
            }
        }
    }
    built
}

fn layout(tree: &mut ElementTree, id: NodeId, s: &Spec) {
    let set = |key: &str| s.field(key).map(style);
    let e = tree.get_mut(id);
    if let Some(v) = set("L") {
        e.left = v;
    }
    if let Some(v) = set("T") {
        e.top = v;
    }
    if let Some(v) = set("W") {
        e.width = v;
    }
    if let Some(v) = set("H") {
        e.height = v;
    }
    if let Some(v) = set("MINW") {
        e.min_width = v;
    }
    if let Some(v) = set("MAXW") {
        e.max_width = v;
    }
    if let Some(v) = set("MINH") {
        e.min_height = v;
    }
    if let Some(v) = set("MAXH") {
        e.max_height = v;
    }
    if let Some(v) = s.field("HA") {
        e.h_align = v.parse().unwrap();
    }
    if let Some(v) = s.field("VA") {
        e.v_align = v.parse().unwrap();
    }
    if let Some(v) = s.field("PAD") {
        let p = floats(v);
        e.padding = [p[0], p[1], p[2], p[3]];
    }
    if let Some(v) = s.field("MAR") {
        let m = floats(v);
        e.margin = [m[0], m[1], m[2], m[3]];
    }
}

/// SET (the public fields and properties the probe sets) and CALL (the public methods it calls), for the members slice 1 has.
fn members(tree: &mut ElementTree, assets: &Assets, id: NodeId, s: &Spec) {
    if let Some(set) = s.field("SET") {
        for kv in set.split(';').filter(|x| !x.is_empty()) {
            let (key, value) = kv.split_once('=').unwrap();
            if key == "OverflowHidden" {
                tree.get_mut(id).overflow_hidden = flag(value);
                continue;
            }
            // The setters that run code on the tree (the property setters of UIText and UIHeader, UIIconTextButton's field).
            match (&tree.get(id).widget, key) {
                (Widget::Text(_), "IsWrapped") => {
                    trs_ui::text::ui_text_set_wrapped(tree, id, flag(value));
                    continue;
                }
                (Widget::Header(_), "Text") => {
                    trs_ui::text::header_set_text(tree, id, value);
                    continue;
                }
                (Widget::IconButton(_), "FadeFromBlack") => {
                    trs_ui::text::icon_button_set_fade(tree, id, value.parse().unwrap());
                    continue;
                }
                _ => {}
            }
            let w = &mut tree.get_mut(id).widget;
            match (w, key) {
                (Widget::Panel(p), "BorderColor") => p.border_color = color(value),
                (Widget::Panel(p), "BackgroundColor") => p.background_color = color(value),
                (Widget::Image(i), "ScaleToFit") => i.scale_to_fit = flag(value),
                (Widget::Image(i), "Color") => i.color = color(value),
                (Widget::Image(i), "ImageScale") => i.image_scale = value.parse().unwrap(),
                (Widget::Image(i), "NormalizedOrigin") => {
                    let v = floats(value);
                    i.normalized_origin = [v[0], v[1]];
                }
                (Widget::Image(i), "Rotation") => i.rotation = value.parse().unwrap(),
                (Widget::Image(i), "RemoveFloatingPointsFromDrawPosition") => i.remove_floating_points = flag(value),
                (Widget::ImageFramed(i), "Color") => i.color = color(value),
                (Widget::Sliced(i), "Color") => i.color = color(value),
                (Widget::ImageButton(b), "Color") => b.color = color(value),
                (Widget::ImageButton(b), "BorderColor") => b.border_color = color(value),
                (Widget::CyclingImage(c), "FramesPerCycle") => c.frames_per_cycle = value.parse().unwrap(),
                (Widget::ColoredSliderSimple(s), "FillPercent") => s.fill_percent = value.parse().unwrap(),
                (Widget::ColoredSliderSimple(s), "FilledColor") => s.filled_color = color(value),
                (Widget::ParticleLayer(p), "AnchorPositionOffsetByPercents") => {
                    let v = floats(value);
                    p.anchor_percents = [v[0], v[1]];
                }
                (Widget::ParticleLayer(p), "AnchorPositionOffsetByPixels") => {
                    let v = floats(value);
                    p.anchor_pixels = [v[0], v[1]];
                }
                (Widget::TextBox(b), "ShowInputTicker") => b.show_input_ticker = flag(value),
                (Widget::TextBox(b), "HideSelf") => b.hide_self = flag(value),
                (Widget::TextBox(b), "DrawPanel") => b.panel.draw_panel = flag(value),
                (Widget::TextBox(b), "HideContents") => b.panel.hide_contents = flag(value),
                (Widget::TextBox(b), "TextColor") => b.panel.color = color(value),
                (Widget::TextPanel(t), "DrawPanel") => t.draw_panel = flag(value),
                (Widget::TextPanel(t), "HideContents") => t.hide_contents = flag(value),
                (Widget::TextPanel(t), "TextColor") => t.color = color(value),
                (Widget::SelectablePanel(p), "DrawPanel") => p.panel.draw_panel = flag(value),
                (Widget::SelectablePanel(p), "Selected") => p.selected = flag(value),
                (Widget::SelectablePanel(p), "TextColor") => p.panel.color = color(value),
                (Widget::Text(t), "TextColor") => t.color = color(value),
                (Widget::Text(t), "ShadowColor") => t.shadow_color = color(value),
                (Widget::Text(t), "DynamicallyScaleDownToWidth") => t.dynamically_scale_down_to_width = flag(value),
                (Widget::Text(t), "TextOriginX") => t.text_origin_x = value.parse().unwrap(),
                (Widget::Text(t), "TextOriginY") => t.text_origin_y = value.parse().unwrap(),
                (w, key) => panic!("SET {key} on {w:?} is not ported"),
            }
        }
    }
    if let Some(calls) = s.field("CALL") {
        for c in calls.split('|').filter(|x| !x.is_empty()) {
            let (name, args) = c.split_once(':').unwrap();
            let a: Vec<&str> = args.split(',').collect();
            let ints_of = |i: usize| -> Vec<i32> { a[i].split('/').map(|x| x.parse().unwrap()).collect() };
            let number = |i: usize| -> f32 { a[i].parse().unwrap() };
            let flag_of = |i: usize| flag(a[i]);
            // The text widgets' calls need the tree (the min sizes they set), so they run first (text.rs).
            match name {
                "Write" => {
                    trs_ui::text::write(tree, id, a[0]);
                    continue;
                }
                "Backspace" => {
                    trs_ui::text::backspace(tree, id);
                    continue;
                }
                "CursorLeft" => {
                    trs_ui::text::cursor_left(tree, id);
                    continue;
                }
                "CursorRight" => {
                    trs_ui::text::cursor_right(tree, id);
                    continue;
                }
                "SetTextMaxLength" => {
                    trs_ui::text::set_text_max_length(tree, id, a[0].parse().unwrap());
                    continue;
                }
                _ => {}
            }
            match (&mut tree.get_mut(id).widget, name) {
                // SetSliceDepths(top, bottom, left, right)
                (Widget::Sliced(i), "SetSliceDepths") => {
                    let v: Vec<i32> = a.iter().map(|x| x.parse().unwrap()).collect();
                    i.set_slice_depths(v[0], v[1], v[2], v[3]);
                }
                // SetHoverImage(texture, frame)
                (Widget::ImageButton(_), "SetHoverImage") => {
                    let r = ints_of(1);
                    image_button_set_hover_image(tree, assets, id, a[0], Some([r[0], r[1], r[2], r[3]]));
                }
                // SetVisibility(whenActive, whenInactive)
                (Widget::ImageButton(b), "SetVisibility") => b.set_visibility(number(0), number(1)),
                (Widget::ColoredImageButton(b), "SetSelected") => b.selected = flag_of(0),
                (Widget::ToggleImage(t), "SetState") => t.set_state(flag_of(0)),
                (Widget::ProgressBar(_), "SetProgress") => progress_bar_set_progress(tree, id, number(0)),
                (Widget::Scrollbar(sb), "SetView") => sb.set_view(number(0), number(1)),
                (w, name) => panic!("CALL {name} on {w:?} is not ported"),
            }
        }
    }
}

// ---- the output: the layout dump and the canonical draw lines ----

fn bits4(c: trs_ui::style::CalculatedStyle) -> String {
    format!("{:08x} {:08x} {:08x} {:08x}", c.x.to_bits(), c.y.to_bits(), c.width.to_bits(), c.height.to_bits())
}

fn layout_lines(tree: &ElementTree, root: NodeId, label: &str, out: &mut Vec<String>) {
    let mut all = Vec::new();
    tree.walk(root, &mut all);
    for (i, &id) in all.iter().enumerate() {
        let e = tree.get(id);
        out.push(format!(
            "layout {label} {i} {} d:{} i:{} o:{}",
            e.name,
            bits4(tree.dimensions(id)),
            bits4(tree.inner_dimensions(id)),
            bits4(tree.outer_dimensions(id))
        ));
    }
}

/// Runs every fixture: the layout dump and the draw lines, as the vanilla probe prints them.
fn run_all(spec: &str) -> Option<(Vec<String>, Vec<String>)> {
    let mut assets = assets();
    common::load_text_fonts(&mut assets, "widgets")?;
    let mut layout = Vec::new();
    let mut draws = Vec::new();
    let mut pending = Vec::new();
    for fx in parse_fixtures(spec) {
        let mut tree = ElementTree::new([1152.0, 864.0], 1.0);
        let built = build(&mut tree, &assets, &fx);
        let root = built[0];
        let mut ui = UserInterface::new(tree);
        let quiet = FrameInput { mouse: [0.0, 0.0], left: false, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: true, ignore_mouse_interface: false };
        ui.set_state(Some(root), &quiet);
        // The warm-up update (200 ms), as the probe's: it ends the 200 ms click disable of SetState.
        ui.update(&FrameInput { total_ms: 200.0, elapsed_ms: 200.0, ..quiet });
        let mut step_no = 0;
        for row in &fx.rows {
            let Row::Step(s) = row else { continue };
            let input = FrameInput {
                mouse: [s[0] as f32, s[1] as f32],
                left: s[2] == 1,
                right: s[3] == 1,
                scroll: s[4],
                total_ms: (1000 + 16 * step_no) as f64,
                elapsed_ms: 16.0,
                game_menu: true,
                ignore_mouse_interface: false,
            };
            ui.update(&input);
            let label = format!("{}/{}", fx.name, step_no);
            let mut batch = UiBatch::new();
            batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(Affine2::IDENTITY)).unwrap();
            // The trigger is the mouse button (the probe sets PlayerInput.Triggers from the step); no gamepad, no ignored mouse.
            let draw_input = DrawInput { mouse: input.mouse, left: input.left, trigger_left: input.left, ignore_mouse_interface: false, using_gamepad: false, text: TextInput { pulse: 0, mouse: input.mouse, glyph_time: 0.1 } };
            draw_tree(&mut ui.tree, root, draw_input, &mut batch).unwrap();
            // The setter calls of the frame (the probe's SliderStore) are the getter values of the next frame.
            take_sets(&mut ui.tree);
            batch.end().unwrap();
            draw_lines(&batch, &assets, &label, &mut draws, &mut pending);
            layout_lines(&ui.tree, root, &label, &mut layout);
            step_no += 1;
        }
    }
    Some((layout, draws))
}

fn first_diff(name: &str, got: &[String], want: &str) {
    let want: Vec<&str> = want.lines().collect();
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        assert_eq!(g, w, "{name}: line {} differs", i + 1);
    }
    assert_eq!(got.len(), want.len(), "{name}: line counts differ");
}

#[test]
fn widget_layout_equals_vanilla() {
    let Some((layout, _)) = run_all(SPEC) else { return };
    first_diff("layout", &layout, VANILLA_LAYOUT);
}

#[test]
fn widget_draw_calls_equal_vanilla() {
    let Some((_, draws)) = run_all(SPEC) else { return };
    first_diff("draws", &draws, VANILLA_DRAWS);
}

/// The text widgets of 8b4 slice 5 (`ui_widget_fixtures_8b4.tsv`): the layout dump and the draw record, text rows and glyph
/// draws included.
#[test]
fn text_widget_layout_equals_vanilla() {
    let Some((layout, _)) = run_all(SPEC_8B4) else { return };
    first_diff("layout", &layout, VANILLA_LAYOUT_8B4);
}

#[test]
fn text_widget_draw_calls_equal_vanilla() {
    let Some((_, draws)) = run_all(SPEC_8B4) else { return };
    first_diff("draws", &draws, VANILLA_DRAWS_8B4);
}

/// The probe's particle (UiLayoutProbe.cs `ProbeParticle`): a fixed step each update, living 30 + 5 * id updates, drawing one
/// texel of the magic pixel at the anchor plus its offset.
#[derive(Debug)]
struct ProbeParticle {
    id: usize,
    age: i32,
    offset: [f32; 2],
    tex: Tex,
}

impl ProbeParticle {
    fn new(id: usize, tex: Tex) -> Self {
        ProbeParticle { id, age: 0, offset: [id as f32 * 7.0, id as f32 * 3.0], tex }
    }
}

impl Particle for ProbeParticle {
    fn should_be_removed(&self) -> bool {
        self.age >= 30 + 5 * self.id as i32
    }

    fn update(&mut self, _settings: &ParticleSettings) {
        self.age += 1;
        self.offset = [self.offset[0] + 1.5, self.offset[1] - 0.5];
    }

    fn draw(&self, settings: &ParticleSettings, batch: &mut UiBatch) -> Result<(), UiError> {
        let p = [settings.anchor[0] + self.offset[0], settings.anchor[1] + self.offset[1]];
        let color = [255, (255 - 3 * self.age) as u8, (128 + self.id) as u8, 255];
        batch.draw_at(self.tex.id, self.tex.size, Some([0, 0, 1, 1]), p, color, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)
    }
}
