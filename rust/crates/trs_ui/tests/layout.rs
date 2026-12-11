//! The layout check (plan 70, 8b2 slice 2): the three fixture trees of `csharp/spike/headless/ui_layout_fixtures.tsv` (the
//! same file the vanilla probe reads), built with `ElementTree`, laid out at four frames (UI scale and screen), and dumped
//! as the float bit patterns of the dimensions, the inner and the outer rectangles. The dump must equal the vanilla dump
//! (`tests/data/layout_vanilla.txt`, from `csharp/spike/headless/UiLayoutProbe.cs`, run twice with equal output) line for line.

use trs_ui::{ElementTree, KIND_ELEMENT, KIND_STATE};

const SPEC: &str = include_str!("../../../../csharp/spike/headless/ui_layout_fixtures.tsv");
const VANILLA: &str = include_str!("data/layout_vanilla.txt");

/// The frames: (UI scale, screen width, screen height). The same list as `UiLayoutProbe.cs`.
const FRAMES: [(f32, i32, i32); 4] = [(1.0, 1152, 864), (1.2, 1152, 864), (0.75, 1920, 1080), (1.5, 1920, 1080)];

struct Spec {
    index: usize,
    parent: Option<usize>,
    state: bool,
    name: String,
    fields: Vec<(String, String)>,
}

impl Spec {
    fn field(&self, key: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    fn dim(&self, key: &str, fallback: &str) -> trs_ui::StyleDimension {
        let v = self.field(key).unwrap_or(fallback);
        let mut p = v.split('/');
        let px: f32 = p.next().unwrap().parse().unwrap();
        let pc: f32 = p.next().unwrap().parse().unwrap();
        trs_ui::StyleDimension::new(px, pc)
    }

    fn four(&self, key: &str) -> [f32; 4] {
        let v = self.field(key).unwrap_or("0/0/0/0");
        let mut r = [0.0f32; 4];
        for (i, s) in v.split('/').enumerate() {
            r[i] = s.parse().unwrap();
        }
        r
    }

    fn scalar(&self, key: &str) -> f32 {
        self.field(key).map(|v| v.parse().unwrap()).unwrap_or(0.0)
    }
}

fn parse_fixtures() -> Vec<(String, Vec<Spec>)> {
    let mut out: Vec<(String, Vec<Spec>)> = Vec::new();
    for raw in SPEC.lines() {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        if f[0] == "fixture" {
            out.push((f[1].to_string(), Vec::new()));
            continue;
        }
        let spec = Spec {
            index: f[1].parse().unwrap(),
            parent: if f[2] == "-" { None } else { Some(f[2].parse().unwrap()) },
            state: f[3] == "state",
            name: f[4].to_string(),
            fields: f[5..]
                .iter()
                .map(|kv| {
                    let eq = kv.find('=').unwrap();
                    (kv[..eq].to_string(), kv[eq + 1..].to_string())
                })
                .collect(),
        };
        out.last_mut().unwrap().1.push(spec);
    }
    out
}

fn bits(f: f32) -> String {
    format!("{:08x}", f.to_bits())
}

fn rect(c: trs_ui::CalculatedStyle) -> String {
    format!("{} {} {} {}", bits(c.x), bits(c.y), bits(c.width), bits(c.height))
}

/// The dump of every fixture and frame, in the probe's line format (without the probe's prefix).
fn dump() -> Vec<String> {
    let mut lines = Vec::new();
    for (fixture, specs) in parse_fixtures() {
        let mut tree = ElementTree::new([1152.0, 864.0], 1.0);
        let mut ids = Vec::new();
        for s in &specs {
            if s.state {
                ids.push(tree.new_state(&s.name));
                continue;
            }
            let id = tree.new_element(&s.name, KIND_ELEMENT);
            {
                let e = tree.get_mut(id);
                e.left = s.dim("L", "0/0");
                e.top = s.dim("T", "0/0");
                e.width = s.dim("W", "0/0");
                e.height = s.dim("H", "0/0");
                e.min_width = s.dim("MINW", "0/0");
                e.max_width = s.dim("MAXW", "0/1");
                e.min_height = s.dim("MINH", "0/0");
                e.max_height = s.dim("MAXH", "0/1");
                e.h_align = s.scalar("HA");
                e.v_align = s.scalar("VA");
                e.padding = s.four("PAD");
                e.margin = s.four("MAR");
            }
            tree.append(s.parent.map(|p| ids[p]).unwrap(), id);
            ids.push(id);
        }
        let root = ids[0];
        assert_eq!(specs[0].index, 0);
        assert!(specs[0].state && tree.get(root).kind == KIND_STATE);
        for &(scale, w, h) in FRAMES.iter() {
            tree.screen = [w as f32, h as f32];
            tree.ui_scale = scale;
            tree.recalculate(root);
            lines.push(format!("frame {} {} {} {}", fixture, bits(scale), w, h));
            for (i, &id) in ids.iter().enumerate() {
                lines.push(format!(
                    "{} {} {} d:{} i:{} o:{}",
                    fixture,
                    i,
                    specs[i].name,
                    rect(tree.dimensions(id)),
                    rect(tree.inner_dimensions(id)),
                    rect(tree.outer_dimensions(id)),
                ));
            }
        }
    }
    lines
}

#[test]
fn layout_matches_vanilla_dump_line_for_line() {
    let ours = dump();
    let vanilla: Vec<&str> = VANILLA.lines().collect();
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
fn fixture_trees_have_the_expected_sizes() {
    let fixtures = parse_fixtures();
    let sizes: Vec<(String, usize)> = fixtures.iter().map(|(n, s)| (n.clone(), s.len())).collect();
    assert_eq!(sizes, vec![("menu".to_string(), 13), ("inventory".to_string(), 51), ("bestiary".to_string(), 95)]);
}

#[test]
fn a_list_child_gets_an_unbounded_height() {
    // UIElement.Recalculate: when the parent is a UIList, the parent's height is float.MaxValue for the child's own height.
    let mut tree = ElementTree::new([800.0, 600.0], 1.0);
    let root = tree.new_state("root");
    let list = tree.new_element("list", trs_ui::KIND_LIST);
    tree.get_mut(list).height = trs_ui::StyleDimension::new(100.0, 0.0);
    tree.append(root, list);
    let child = tree.new_element("child", KIND_ELEMENT);
    tree.get_mut(child).height = trs_ui::StyleDimension::new(0.0, 1.0);
    tree.append(list, child);
    assert_eq!(tree.dimensions(child).height, f32::MAX);
    assert_eq!(tree.dimensions(list).height, 100.0);
}

#[test]
fn the_clamp_follows_xna_order() {
    // XNA's MathHelper.Clamp: the maximum first, then the minimum (they only differ when min > max).
    assert_eq!(trs_ui::clamp(5.0, 0.0, 3.0), 3.0);
    assert_eq!(trs_ui::clamp(-1.0, 0.0, 3.0), 0.0);
    assert_eq!(trs_ui::clamp(2.0, 4.0, 3.0), 4.0);
}
