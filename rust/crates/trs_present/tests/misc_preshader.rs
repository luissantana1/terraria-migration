//! Plan 69, 7g4 s2: the Rust preshader evaluator (the same evaluator as the dye passes, run on the 16 misc passes) against the JSON's symbolic expressions. The fixture
//! `data/misc_preshader_expect.txt` (written by tools/gen-misc-glsl.py from `tools/pixel-shader-preshaders-status.json`)
//! holds each output register component of the 16 passes at 5 seeded parameter sets, evaluated numerically from the
//! expression strings. The Rust evaluator (the FXLC program, in f64) must reproduce every value.
//!
//! Negative controls: a parameter moved in one set is caught, and a program with its last instruction dropped is caught.

use std::collections::HashMap;

use trs_present::dye_preshader::run;
use trs_present::misc_program::MISC_PASSES;

const EXPECT: &str = include_str!("data/misc_preshader_expect.txt");

struct Fixture {
    /// set index -> parameter name -> the four components (f32 values, widened to f64).
    sets: Vec<HashMap<String, [f64; 4]>>,
    /// (pass index, set index, register, component, value).
    rows: Vec<(usize, usize, u32, u32, f64)>,
}

fn fixture() -> Fixture {
    let mut sets: Vec<HashMap<String, [f64; 4]>> = Vec::new();
    let mut rows = Vec::new();
    for line in EXPECT.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first().copied() {
            Some("SET") => {
                let s: usize = f[1].parse().unwrap();
                if sets.len() <= s {
                    sets.resize_with(s + 1, HashMap::new);
                }
                let mut v = [0f64; 4];
                for (c, hex) in f[3..7].iter().enumerate() {
                    v[c] = f32::from_bits(u32::from_str_radix(hex, 16).unwrap()) as f64;
                }
                sets[s].insert(f[2].to_string(), v);
            }
            Some("EXPECT") => {
                let bits = u64::from_str_radix(f[5], 16).unwrap();
                rows.push((
                    f[1].parse().unwrap(),
                    f[2].parse().unwrap(),
                    f[3].parse().unwrap(),
                    f[4].parse().unwrap(),
                    f64::from_bits(bits),
                ));
            }
            _ => {}
        }
    }
    Fixture { sets, rows }
}

/// The Rust outputs of one pass at one set, as a map keyed by (register, component).
fn rust_outputs(
    pass: usize,
    params: &HashMap<String, [f64; 4]>,
    drop_last: bool,
) -> Result<HashMap<(u32, u32), f64>, String> {
    let p = &MISC_PASSES[pass];
    let ins = if drop_last && !p.pre_ins.is_empty() { &p.pre_ins[..p.pre_ins.len() - 1] } else { p.pre_ins };
    let param = |name: &str, comp: usize| -> Result<f64, String> {
        params.get(name).map(|v| v[comp]).ok_or_else(|| format!("no parameter {name}"))
    };
    let out = run(p.pre_inputs, p.pre_literals, ins, &param)?;
    Ok(out.into_iter().map(|(r, c, v)| ((r, c), v)).collect())
}

/// The fixture's values for one pass and set, as (register, component) -> value.
fn expected(fx: &Fixture, pass: usize, set: usize) -> HashMap<(u32, u32), f64> {
    fx.rows.iter().filter(|r| r.0 == pass && r.1 == set).map(|r| ((r.2, r.3), r.4)).collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0)
}

#[test]
fn the_fixture_covers_the_forty_passes() {
    let fx = fixture();
    assert_eq!(MISC_PASSES.len(), 16);
    assert_eq!(fx.sets.len(), 5);
    assert!(fx.rows.len() >= 150, "the fixture has {} rows", fx.rows.len());
    let passes: std::collections::BTreeSet<usize> = fx.rows.iter().map(|r| r.0).collect();
    assert!(passes.iter().all(|p| *p < 16));
}

#[test]
fn the_rust_evaluator_reproduces_every_expression_value() {
    let fx = fixture();
    let (mut compared, mut bitwise, mut worst) = (0usize, 0usize, 0f64);
    for pass in 0..MISC_PASSES.len() {
        for set in 0..fx.sets.len() {
            let want = expected(&fx, pass, set);
            let got = rust_outputs(pass, &fx.sets[set], false).unwrap_or_else(|e| panic!("{}: {e}", MISC_PASSES[pass].name));
            assert_eq!(
                got.keys().collect::<Vec<_>>().len(),
                want.len(),
                "{} set {set}: the evaluator writes {} constants, the expressions {}",
                MISC_PASSES[pass].name,
                got.len(),
                want.len()
            );
            for (key, w) in &want {
                let g = got.get(key).unwrap_or_else(|| panic!("{} set {set}: c{}.{} not written", MISC_PASSES[pass].name, key.0, key.1));
                compared += 1;
                if g.to_bits() == w.to_bits() {
                    bitwise += 1;
                }
                worst = worst.max((g - w).abs() / w.abs().max(1.0));
                assert!(close(*g, *w), "{} set {set} c{}.{}: rust {g} expression {w}", MISC_PASSES[pass].name, key.0, key.1);
            }
        }
    }
    println!("preshader cross-check: values {compared}, bitwise equal {bitwise}, worst relative difference {worst:e}");
    assert!(compared > 0);
}

#[test]
fn negative_control_a_moved_parameter_is_caught() {
    let fx = fixture();
    // Move uSaturation (and uColor) of set 0: every pass that reads them must now differ from its expression values.
    let mut moved = fx.sets[0].clone();
    moved.get_mut("uSaturation").unwrap()[0] += 0.25;
    moved.get_mut("uColor").unwrap()[0] += 0.25;
    let mut caught = 0usize;
    for pass in 0..MISC_PASSES.len() {
        let want = expected(&fx, pass, 0);
        if let Ok(got) = rust_outputs(pass, &moved, false) {
            caught += want.iter().filter(|(k, w)| got.get(k).map_or(true, |g| !close(*g, **w))).count();
        }
    }
    println!("negative control (a moved parameter): mismatches {caught}: {}", if caught > 0 { "caught" } else { "NOT caught" });
    assert!(caught > 0);
}

#[test]
fn negative_control_a_dropped_instruction_is_caught() {
    let fx = fixture();
    let mut caught = 0usize;
    for pass in 0..MISC_PASSES.len() {
        let want = expected(&fx, pass, 0);
        let got = rust_outputs(pass, &fx.sets[0], true).unwrap_or_default();
        caught += want.iter().filter(|(k, w)| got.get(k).map_or(true, |g| !close(*g, **w))).count();
    }
    println!("negative control (the last preshader instruction dropped): mismatches {caught}: {}", if caught > 0 { "caught" } else { "NOT caught" });
    assert!(caught > 0);
}
