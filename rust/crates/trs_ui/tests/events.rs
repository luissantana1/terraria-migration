//! The event order check (plan 70, 8b2 slice 3): the scripted mouse sequence of `csharp/spike/headless/ui_event_script.tsv`,
//! replayed on the menu fixture (`ui_layout_fixtures.tsv`) with `UserInterface`. The handler lines must equal the vanilla
//! probe's (`tests/data/events_vanilla.txt`, from `UiLayoutProbe.cs` in event mode, two runs equal). The primitives (`ToPoint`,
//! `Rectangle.Contains`) and the layer list are checked here too.

use trs_ui::input::{contains_point, element_at};
use trs_ui::{ElementTree, FrameInput, KIND_ELEMENT, LayerTable, NodeId, Rect, UserInterface, KIND_STATE};

const SPEC: &str = include_str!("../../../../csharp/spike/headless/ui_layout_fixtures.tsv");
const SCRIPT: &str = include_str!("../../../../csharp/spike/headless/ui_event_script.tsv");
const VANILLA_EVENTS: &str = include_str!("data/events_vanilla.txt");
const VANILLA_LAYERS: &str = include_str!("data/layers_vanilla.txt");

/// Every mouse kind (bits 0..=10).
const ALL_LISTENS: u16 = 0x07FF;

/// The menu fixture, built like the layout test builds it (`tests/layout.rs`): the same fields, the same order.
fn build_menu() -> (ElementTree, Vec<NodeId>) {
    let mut tree = ElementTree::new([1152.0, 864.0], 1.0);
    let mut ids: Vec<NodeId> = Vec::new();
    let mut in_menu = false;
    for raw in SPEC.lines() {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        if f[0] == "fixture" {
            in_menu = f[1] == "menu";
            continue;
        }
        if !in_menu {
            continue;
        }
        let name = f[4];
        let fields: Vec<(&str, &str)> = f[5..]
            .iter()
            .map(|kv| {
                let eq = kv.find('=').unwrap();
                (&kv[..eq], &kv[eq + 1..])
            })
            .collect();
        let get = |k: &str, d: &str| -> String { fields.iter().find(|(key, _)| *key == k).map(|(_, v)| v.to_string()).unwrap_or(d.to_string()) };
        let dim = |k: &str, d: &str| -> trs_ui::StyleDimension {
            let v = get(k, d);
            let mut p = v.split('/');
            trs_ui::StyleDimension::new(p.next().unwrap().parse().unwrap(), p.next().unwrap().parse().unwrap())
        };
        let four = |k: &str| -> [f32; 4] {
            let v = get(k, "0/0/0/0");
            let mut r = [0.0f32; 4];
            for (i, s) in v.split('/').enumerate() {
                r[i] = s.parse().unwrap();
            }
            r
        };
        if f[3] == "state" {
            let id = tree.new_state(name);
            tree.get_mut(id).listens = ALL_LISTENS;
            ids.push(id);
            continue;
        }
        let id = tree.new_element(name, KIND_ELEMENT);
        {
            let left = dim("L", "0/0");
            let top = dim("T", "0/0");
            let width = dim("W", "0/0");
            let height = dim("H", "0/0");
            let min_w = dim("MINW", "0/0");
            let max_w = dim("MAXW", "0/1");
            let min_h = dim("MINH", "0/0");
            let max_h = dim("MAXH", "0/1");
            let ha: f32 = get("HA", "0").parse().unwrap();
            let va: f32 = get("VA", "0").parse().unwrap();
            let pad = four("PAD");
            let mar = four("MAR");
            let e = tree.get_mut(id);
            e.left = left;
            e.top = top;
            e.width = width;
            e.height = height;
            e.min_width = min_w;
            e.max_width = max_w;
            e.min_height = min_h;
            e.max_height = max_h;
            e.h_align = ha;
            e.v_align = va;
            e.padding = pad;
            e.margin = mar;
            e.listens = ALL_LISTENS;
        }
        let parent = ids[f[2].parse::<usize>().unwrap()];
        tree.append(parent, id);
        ids.push(id);
    }
    (tree, ids)
}

fn input(mouse: [f32; 2], left: bool, right: bool, scroll: i32, total: f64, elapsed: f64) -> FrameInput {
    FrameInput { mouse, left, right, scroll, total_ms: total, elapsed_ms: elapsed, game_menu: true, ignore_mouse_interface: false }
}

/// The replay: the output lines in the probe's format (`[ui-events] step <n>`, then the handler lines).
fn replay() -> Vec<String> {
    let (tree, ids) = build_menu();
    let root = ids[0];
    let mut ui = UserInterface::new(tree);
    // The empty state of the script (vanilla's `new UIState()`), created after the menu as the probe does.
    let other = ui.tree.new_state("other");
    let start = input([0.0, 0.0], false, false, 0, 0.0, 0.0);
    ui.set_state(Some(root), &start);
    // The silent warm-up: 200 ms, so that SetState's click disable ends before step 0.
    ui.update(&input([0.0, 0.0], false, false, 0, 200.0, 200.0));
    ui.events.clear();

    let mut out = Vec::new();
    for raw in SCRIPT.lines() {
        if raw.is_empty() || raw.starts_with('#') || raw.starts_with("step\t") {
            continue;
        }
        let c: Vec<&str> = raw.split('\t').collect();
        let step: i32 = c[0].parse().unwrap();
        let frame = input(
            [c[1].parse::<i32>().unwrap() as f32, c[2].parse::<i32>().unwrap() as f32],
            c[3] == "1",
            c[4] == "1",
            c[7].parse().unwrap(),
            c[6].parse::<i32>().unwrap() as f64,
            c[5].parse::<i32>().unwrap() as f64,
        );
        out.push(format!("[ui-events] step {}", step));
        match c[8] {
            "set_other" => ui.set_state(Some(other), &frame),
            "set_menu" => ui.set_state(Some(root), &frame),
            _ => {}
        }
        ui.update(&frame);
        for e in ui.events.drain(..) {
            let mut line = format!(
                "[ui-events] {} {} {} {} {}",
                e.kind.name(),
                e.listening,
                e.target,
                e.mouse[0],
                e.mouse[1]
            );
            if let Some(s) = e.scroll {
                line.push_str(&format!(" {}", s));
            }
            out.push(line);
        }
    }
    out
}

#[test]
fn event_order_matches_vanilla_on_the_scripted_sequence() {
    let ours = replay();
    let vanilla: Vec<&str> = VANILLA_EVENTS.lines().collect();
    assert_eq!(ours.len(), vanilla.len(), "line count");
    let mut mismatches = 0;
    for (i, (a, b)) in ours.iter().zip(vanilla.iter()).enumerate() {
        if a != b {
            if mismatches < 5 {
                eprintln!("line {}:\n  port:    {}\n  vanilla: {}", i + 1, a, b);
            }
            mismatches += 1;
        }
    }
    assert_eq!(mismatches, 0, "{} of {} lines differ", mismatches, ours.len());
}

#[test]
fn the_script_exercises_clicks_double_clicks_bubbling_and_the_disable() {
    let lines = replay();
    let has = |kind: &str| lines.iter().any(|l| l.starts_with(&format!("[ui-events] {} ", kind)));
    for kind in ["MouseOver", "MouseOut", "LeftDown", "LeftUp", "LeftClick", "LeftDoubleClick", "RightClick", "RightDoubleClick", "ScrollWheel"] {
        assert!(has(kind), "the script has no {}", kind);
    }
    // Step 16 to 20 are inside the 200 ms click disable: no press on the menu in those steps.
    let steps: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("[ui-events] step ")).map(|(i, _)| i).collect();
    for s in 16..=20 {
        let from = steps[s];
        let to = steps.get(s + 1).copied().unwrap_or(lines.len());
        assert!(!lines[from..to].iter().any(|l| l.contains("LeftDown") || l.contains("LeftClick")), "step {} clicked while disabled", s);
    }
}

#[test]
fn to_point_truncates_and_contains_is_half_open() {
    // The probe's `prim topoint` lines: Vector2.ToPoint truncates (-0.5 gives 0, 2.7 gives 2).
    for (x, y, px, py) in [(-0.5f32, 2.7f32, 0, 2), (2.5, 3.5, 2, 3), (9.99, 9.99, 9, 9), (10.0, 10.0, 10, 10), (-0.0, 0.0, 0, 0), (0.4, 0.6, 0, 0)] {
        assert_eq!((x as i32, y as i32), (px, py), "topoint {} {}", x, y);
    }
    // The probe's `prim contains` lines for 0,0,10,10.
    let r = Rect { x: 0, y: 0, width: 10, height: 10 };
    for (x, y, want) in [(0, 0, true), (9, 9, true), (10, 5, false), (5, 10, false), (-1, 5, false)] {
        assert_eq!(r.contains(x, y), want, "contains {} {}", x, y);
    }
}

#[test]
fn the_layer_list_is_vanillas_43_layers_in_order() {
    let table = LayerTable::vanilla();
    let vanilla: Vec<(String, String)> = VANILLA_LAYERS
        .lines()
        .map(|l| {
            // "layer <i> <name> <scale>": the name has spaces and a colon.
            let rest = l.strip_prefix("layer ").unwrap();
            let (i, rest) = rest.split_once(' ').unwrap();
            let (name, scale) = rest.rsplit_once(' ').unwrap();
            assert!(i.parse::<usize>().is_ok());
            (name.to_string(), scale.to_string())
        })
        .collect();
    let ours: Vec<(String, String)> = table.layers().iter().map(|l| (l.name.clone(), l.scale.name().to_string())).collect();
    assert_eq!(ours.len(), 43);
    assert_eq!(ours, vanilla);
}

#[test]
fn an_element_under_the_mouse_is_the_last_child_that_contains_it() {
    // The overflow element (index 11) is the frame's last child: it wins the hit test over the buttons (vanilla's order).
    let (tree, ids) = build_menu();
    let hit = element_at(&tree, ids[0], [576.0, 194.0]);
    assert_eq!(hit, Some(ids[11]));
    assert!(contains_point(&tree, ids[11], [576.0, 194.0]));
    assert_eq!(tree.get(ids[0]).kind, KIND_STATE);
}
