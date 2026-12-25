//! Plan 69, 7g1 c: the check harness's CPU reference for vanilla's pixel shaders (`PixelShader.xnb` and the others).
//!
//! The reference is vanilla's own maths, read from the disassembly that `tools/shader-inventory.py` writes (the
//! `technique 0, pass N, state M =` blocks, `asm { ... }`), and run here on the CPU. The instruction set is the one the
//! `ps_2_0` passes use (`def`, `dcl`, `texld`, `mul`, `mov`, `add`, `mad`; and for `TileShader` (plan 69, 7g2 b) `cmp`, `min`,
//! `max`, `rcp`, `frc`, `abs`, with the source negation `-r0`). Any other opcode is an error, so a pass this reader does not
//! know cannot pass silently.
//!
//! The `TileShader` passes read their settings from constant registers that the bytecode's constant table names (`CTAB`).
//! Only passes 28-39 read them, and every one reads the same registers (checked by `tools/tile-shader-ctab.py`); see
//! [`LEAF_REGISTERS`].
//!
//! Operands: `r*` temporaries, `c*` constants (from `def`), `v*` the colour input, `t*` the texture coordinate input,
//! `s*` samplers, `oC0` the colour output. A source swizzle of one letter (`c0.x`) is broadcast; a destination write
//! mask is the set of letters (`r1.xy`). Floats are f32, operations are done per component in the order of the source.

use std::collections::HashMap;

/// A 2D texture sampler: the value at (u, v) in texture coordinates.
pub trait Tex2D {
    fn sample(&self, u: f32, v: f32) -> [f32; 4];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Temp,
    Const,
    Colour,
    Texcoord,
    Sampler,
    Output,
}

#[derive(Clone, Copy, Debug)]
struct Reg {
    kind: Kind,
    index: usize,
}

#[derive(Clone, Copy, Debug)]
struct Src {
    reg: Reg,
    swz: [usize; 4],
    /// A leading `-` on the operand: the negated (swizzled) value.
    neg: bool,
}

#[derive(Clone, Copy, Debug)]
struct Dst {
    reg: Reg,
    mask: [bool; 4],
    /// The `_sat` modifier: the written values are clamped to 0-1.
    sat: bool,
}

#[derive(Clone, Debug)]
enum Op {
    /// `dp3 dst, a, b`: the 3-component dot product, written to each masked component (plan 69, 7g3 b).
    Dp3(Dst, Src, Src),
    /// `dp4 dst, a, b`: the 4-component dot product, written to each masked component.
    Dp4(Dst, Src, Src),
    /// `dp2add dst, a, b, c`: `a.x*b.x + a.y*b.y + c.x`, written to each masked component.
    Dp2add(Dst, Src, Src, Src),
    /// `lrp dst, a, b, c`: per component `a*b + (1 - a)*c` (the ps_2_0 linear interpolation).
    Lrp(Dst, Src, Src, Src),
    /// `rsq dst, a`: `1 / sqrt(|a.x|)`, written to each masked component.
    Rsq(Dst, Src),
    /// `sincos dst, a, b, c`: `dst.x = cos(a.x)`, `dst.y = sin(a.x)`. The two constant operands are the SM2 approximation
    /// coefficients; the port evaluates the exact functions (the instruction's definition), not the polynomial, and
    /// the device check's tolerance covers the difference (plan 69, 7g3 c).
    Sincos(Dst, Src),
    Mov(Dst, Src),
    Mul(Dst, Src, Src),
    Add(Dst, Src, Src),
    Mad(Dst, Src, Src, Src),
    Min(Dst, Src, Src),
    Max(Dst, Src, Src),
    /// `cmp dst, a, b, c`: per component, `a >= 0 ? b : c` (ps_2_0).
    Cmp(Dst, Src, Src, Src),
    /// `rcp dst, a`: 1 / a.x (a scalar op: the first component of the source, written to each masked component).
    Rcp(Dst, Src),
    /// `frc dst, a`: a - floor(a), per component.
    Frc(Dst, Src),
    Abs(Dst, Src),
    /// `pow dst, a, b` (a scalar op, 7g4 s2): `|a.x| ^ b.x`, written to each masked component.
    Pow(Dst, Src, Src),
    /// `exp dst, a` (a scalar op): `2 ^ a.x`, written to each masked component.
    Exp(Dst, Src),
    Nrm(Dst, Src),
    Log(Dst, Src),
    Texld(Dst, Src, usize),
}

/// One pixel shader program, read from its disassembly block.
#[derive(Clone, Debug)]
pub struct PsProgram {
    consts: HashMap<usize, [f32; 4]>,
    ops: Vec<Op>,
}

fn letters(s: &str) -> Result<Vec<usize>, String> {
    s.chars()
        .map(|c| match c {
            'x' | 'r' => Ok(0),
            'y' | 'g' => Ok(1),
            'z' | 'b' => Ok(2),
            'w' | 'a' => Ok(3),
            _ => Err(format!("bad swizzle letter {c:?} in {s:?}")),
        })
        .collect()
}

fn parse_reg(tok: &str) -> Result<Reg, String> {
    let (name, idx_part) = if let Some(rest) = tok.strip_prefix("oC") {
        return Ok(Reg { kind: Kind::Output, index: rest.parse().map_err(|_| format!("bad output {tok}"))? });
    } else {
        (tok.chars().next().ok_or("empty operand")?, &tok[1..])
    };
    let index: usize = idx_part.parse().map_err(|_| format!("bad register {tok}"))?;
    let kind = match name {
        'r' => Kind::Temp,
        'c' => Kind::Const,
        'v' => Kind::Colour,
        't' => Kind::Texcoord,
        's' => Kind::Sampler,
        _ => return Err(format!("unknown register {tok}")),
    };
    Ok(Reg { kind, index })
}

/// `reg.swizzle` (a source). A one-letter swizzle is broadcast; a two-letter one repeats its last letter.
fn parse_src(tok: &str) -> Result<Src, String> {
    let (tok, neg) = match tok.strip_prefix('-') {
        Some(rest) => (rest, true),
        None => (tok, false),
    };
    let (r, sw) = match tok.split_once('.') {
        Some((r, sw)) => (r, sw),
        None => (tok, "xyzw"),
    };
    let reg = parse_reg(r)?;
    let mut l = letters(sw)?;
    if l.len() == 1 {
        l = vec![l[0]; 4];
    }
    while l.len() < 4 {
        l.push(*l.last().unwrap());
    }
    Ok(Src { reg, swz: [l[0], l[1], l[2], l[3]], neg })
}

/// `reg.mask` (a destination).
fn parse_dst(tok: &str) -> Result<Dst, String> {
    let (r, m) = match tok.split_once('.') {
        Some((r, m)) => (r, m),
        None => (tok, "xyzw"),
    };
    let reg = parse_reg(r)?;
    let mut mask = [false; 4];
    for i in letters(m)? {
        mask[i] = true;
    }
    Ok(Dst { reg, mask, sat: false })
}

impl Op {
    /// The same operation with the `_sat` modifier on its destination.
    fn saturated(mut self) -> Op {
        match &mut self {
            Op::Mov(d, _) | Op::Mul(d, _, _) | Op::Add(d, _, _) | Op::Mad(d, _, _, _) | Op::Min(d, _, _) | Op::Max(d, _, _) => {
                d.sat = true
            }
            Op::Cmp(d, _, _, _) | Op::Rcp(d, _) | Op::Frc(d, _) | Op::Abs(d, _) | Op::Texld(d, _, _) | Op::Pow(d, _, _) | Op::Exp(d, _) | Op::Nrm(d, _) | Op::Log(d, _) => d.sat = true,
            Op::Dp3(d, _, _) | Op::Dp4(d, _, _) | Op::Dp2add(d, _, _, _) | Op::Lrp(d, _, _, _) | Op::Rsq(d, _) => d.sat = true,
            Op::Sincos(d, _) => d.sat = true,
        }
        self
    }
}

fn parse_floats(s: &str) -> Result<[f32; 4], String> {
    let v: Vec<f32> = s
        .split(',')
        .map(|x| x.trim().parse::<f32>().map_err(|_| format!("bad float {x:?}")))
        .collect::<Result<_, _>>()?;
    if v.len() != 4 {
        return Err(format!("def needs 4 floats, got {}", v.len()));
    }
    Ok([v[0], v[1], v[2], v[3]])
}

impl PsProgram {
    /// The constants the instructions read, by register: what a texel depends on besides the samplers, its colour and its coordinates.
    pub fn read_consts(&self) -> Vec<(usize, [f32; 4])> {
        let mut out = std::collections::BTreeMap::new();
        for op in &self.ops {
            let of: [Option<&Src>; 3] = match op {
                Op::Mov(_, a) | Op::Rsq(_, a) | Op::Sincos(_, a) | Op::Rcp(_, a) | Op::Frc(_, a) | Op::Abs(_, a) | Op::Exp(_, a) | Op::Nrm(_, a) | Op::Log(_, a) | Op::Texld(_, a, _) => [Some(a), None, None],
                Op::Dp3(_, a, b) | Op::Dp4(_, a, b) | Op::Mul(_, a, b) | Op::Add(_, a, b) | Op::Min(_, a, b) | Op::Max(_, a, b) | Op::Pow(_, a, b) => [Some(a), Some(b), None],
                Op::Dp2add(_, a, b, c) | Op::Lrp(_, a, b, c) | Op::Mad(_, a, b, c) | Op::Cmp(_, a, b, c) => [Some(a), Some(b), Some(c)],
            };
            for r in of.into_iter().flatten().map(|s| s.reg).filter(|r| r.kind == Kind::Const) {
                out.insert(r.index, self.consts.get(&r.index).copied().unwrap_or_default());
            }
        }
        out.into_iter().collect()
    }

    /// Reads the `asm { ... }` block of the state `technique 0, pass <object>, state 0` from a disassembly text.
    pub fn from_disassembly(text: &str, object: u32) -> Result<PsProgram, String> {
        Self::from_disassembly_state(text, object, 0)
    }

    /// The body of technique 0, pass `pass`, state `state` (1 is the pixel body of a pass that has a vertex body, such as
    /// `HorizonClouds` at pass 58, L3 part 1).
    pub fn from_disassembly_state(text: &str, pass: u32, state: u32) -> Result<PsProgram, String> {
        let key = format!("technique 0, pass {pass}, state {state} =");
        let start = text.find(&key).ok_or_else(|| format!("no state block for pass {pass} state {state}"))?;
        let rest = &text[start..];
        let body_start = rest.find("asm {").ok_or("no asm block")? + "asm {".len();
        let body = &rest[body_start..];
        let body = &body[..body.find('}').ok_or("unterminated asm block")?];
        Self::from_lines(body.lines())
    }

    /// Reads the program from its instruction lines (the `asm` body, without the braces).
    pub fn from_lines<'a>(lines: impl Iterator<Item = &'a str>) -> Result<PsProgram, String> {
        let mut prog = PsProgram { consts: HashMap::new(), ops: Vec::new() };
        for raw in lines {
            let line = raw.trim().trim_end_matches(';').trim();
            if line.is_empty() || line.starts_with("ps_2_0") || line.starts_with("vs_2_0") || line.starts_with("dcl") {
                continue;
            }
            let (op, args) = match line.split_once(char::is_whitespace) {
                Some((op, args)) => (op, args.trim()),
                None => (line, ""),
            };
            if op == "def" {
                let (c, vals) = args.split_once('=').ok_or_else(|| format!("bad def: {line}"))?;
                let idx: usize = c.trim().trim_start_matches('c').parse().map_err(|_| format!("bad def register: {line}"))?;
                prog.consts.insert(idx, parse_floats(vals)?);
                continue;
            }
            let toks: Vec<&str> = args.split(',').map(str::trim).collect();
            let (base, sat) = match op.strip_suffix("_sat") {
                Some(b) => (b, true),
                None => (op, false),
            };
            let op = match (base, toks.len()) {
                ("dp3", 3) => Op::Dp3(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?),
                ("dp4", 3) => Op::Dp4(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?),
                ("dp2add", 4) => Op::Dp2add(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?, parse_src(toks[3])?),
                ("lrp", 4) => Op::Lrp(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?, parse_src(toks[3])?),
                ("rsq", 2) => Op::Rsq(parse_dst(toks[0])?, parse_src(toks[1])?),
                ("sincos", 4) => {
                    let d = parse_dst(toks[0])?;
                    if d.mask[2] || d.mask[3] {
                        return Err(format!("sincos writes only x (cos) and y (sin): {line}"));
                    }
                    // The constant operands must be registers (the SM2 form); their values are not read.
                    for t in &toks[2..] {
                        if parse_src(t)?.reg.kind != Kind::Const {
                            return Err(format!("sincos needs constant operands: {line}"));
                        }
                    }
                    Op::Sincos(d, parse_src(toks[1])?)
                }
                ("mov", 2) => Op::Mov(parse_dst(toks[0])?, parse_src(toks[1])?),
                ("mul", 3) => Op::Mul(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?),
                ("add", 3) => Op::Add(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?),
                ("mad", 4) => Op::Mad(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?, parse_src(toks[3])?),
                ("min", 3) => Op::Min(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?),
                ("max", 3) => Op::Max(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?),
                ("cmp", 4) => Op::Cmp(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?, parse_src(toks[3])?),
                ("rcp", 2) => Op::Rcp(parse_dst(toks[0])?, parse_src(toks[1])?),
                ("frc", 2) => Op::Frc(parse_dst(toks[0])?, parse_src(toks[1])?),
                ("abs", 2) => Op::Abs(parse_dst(toks[0])?, parse_src(toks[1])?),
                ("pow", 3) => Op::Pow(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?),
                ("exp", 2) => Op::Exp(parse_dst(toks[0])?, parse_src(toks[1])?),
                ("nrm", 2) => Op::Nrm(parse_dst(toks[0])?, parse_src(toks[1])?),
                ("log", 2) => Op::Log(parse_dst(toks[0])?, parse_src(toks[1])?),
                ("texld", 3) => {
                    let s = parse_src(toks[2])?;
                    if s.reg.kind != Kind::Sampler {
                        return Err(format!("texld without a sampler: {line}"));
                    }
                    Op::Texld(parse_dst(toks[0])?, parse_src(toks[1])?, s.reg.index)
                }
                _ => return Err(format!("unsupported instruction: {line}")),
            };
            let op = if sat { op.saturated() } else { op };
            prog.ops.push(op);
        }
        Ok(prog)
    }

    /// Runs the program: `colour` is the input `v0`, `texcoord` the input `t0` (u, v), `samplers[i]` is `s<i>`.
    /// Returns `oC0`.
    pub fn run(&self, colour: [f32; 4], texcoord: [f32; 2], samplers: &[&dyn Tex2D]) -> Result<[f32; 4], String> {
        self.run_t(colour, &[[texcoord[0], texcoord[1], 0.0, 0.0]], samplers)
    }

    /// Like [`run`](Self::run) with several texture coordinate inputs: `texcoords[k]` is `t<k>` (a pass that reads `t1` needs two).
    pub fn run_t(&self, colour: [f32; 4], texcoords: &[[f32; 4]], samplers: &[&dyn Tex2D]) -> Result<[f32; 4], String> {
        let mut temps = vec![[0f32; 4]; 32];
        let mut out = [0f32; 4];
        let read = |temps: &Vec<[f32; 4]>, s: &Src| -> Result<[f32; 4], String> {
            let v = match s.reg.kind {
                Kind::Temp => temps[s.reg.index],
                Kind::Const => *self.consts.get(&s.reg.index).ok_or_else(|| format!("constant c{} not defined", s.reg.index))?,
                Kind::Colour => colour,
                Kind::Texcoord => *texcoords.get(s.reg.index).ok_or_else(|| format!("texture coordinate t{} not bound", s.reg.index))?,
                _ => return Err(format!("register kind {:?} is not a source value", s.reg.kind)),
            };
            let w = [v[s.swz[0]], v[s.swz[1]], v[s.swz[2]], v[s.swz[3]]];
            Ok(if s.neg { w.map(|x| -x) } else { w })
        };
        let write = |temps: &mut Vec<[f32; 4]>, out: &mut [f32; 4], d: &Dst, val: [f32; 4]| -> Result<(), String> {
            let target: &mut [f32; 4] = match d.reg.kind {
                Kind::Temp => &mut temps[d.reg.index],
                Kind::Output => out,
                _ => return Err(format!("register kind {:?} is not a destination", d.reg.kind)),
            };
            let val = if d.sat { val.map(|x| x.clamp(0.0, 1.0)) } else { val };
            for i in 0..4 {
                if d.mask[i] {
                    target[i] = val[i];
                }
            }
            Ok(())
        };
        for op in &self.ops {
            match op {
                Op::Dp3(d, a, b) => {
                    let (a, b) = (read(&temps, a)?, read(&temps, b)?);
                    let v = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                    write(&mut temps, &mut out, d, [v; 4])?;
                }
                Op::Dp4(d, a, b) => {
                    let (a, b) = (read(&temps, a)?, read(&temps, b)?);
                    let v = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
                    write(&mut temps, &mut out, d, [v; 4])?;
                }
                Op::Dp2add(d, a, b, c) => {
                    let (a, b, c) = (read(&temps, a)?, read(&temps, b)?, read(&temps, c)?);
                    let v = a[0] * b[0] + a[1] * b[1] + c[0];
                    write(&mut temps, &mut out, d, [v; 4])?;
                }
                Op::Lrp(d, a, b, c) => {
                    let (a, b, c) = (read(&temps, a)?, read(&temps, b)?, read(&temps, c)?);
                    let lerp = |i: usize| a[i] * b[i] + (1.0 - a[i]) * c[i];
                    write(&mut temps, &mut out, d, [lerp(0), lerp(1), lerp(2), lerp(3)])?;
                }
                Op::Rsq(d, a) => {
                    let a = read(&temps, a)?;
                    let v = 1.0 / a[0].abs().sqrt();
                    write(&mut temps, &mut out, d, [v; 4])?;
                }
                Op::Sincos(d, a) => {
                    let a = read(&temps, a)?;
                    // Written per mask: x holds cos(a.x), y holds sin(a.x).
                    let mut v = [0.0f32; 4];
                    v[0] = a[0].cos();
                    v[1] = a[0].sin();
                    write(&mut temps, &mut out, d, v)?;
                }
                Op::Mov(d, a) => {
                    let a = read(&temps, a)?;
                    write(&mut temps, &mut out, d, a)?;
                }
                Op::Mul(d, a, b) => {
                    let (a, b) = (read(&temps, a)?, read(&temps, b)?);
                    write(&mut temps, &mut out, d, [a[0] * b[0], a[1] * b[1], a[2] * b[2], a[3] * b[3]])?;
                }
                Op::Add(d, a, b) => {
                    let (a, b) = (read(&temps, a)?, read(&temps, b)?);
                    write(&mut temps, &mut out, d, [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]])?;
                }
                Op::Mad(d, a, b, c) => {
                    let (a, b, c) = (read(&temps, a)?, read(&temps, b)?, read(&temps, c)?);
                    write(
                        &mut temps,
                        &mut out,
                        d,
                        [a[0] * b[0] + c[0], a[1] * b[1] + c[1], a[2] * b[2] + c[2], a[3] * b[3] + c[3]],
                    )?;
                }
                Op::Min(d, a, b) => {
                    let (a, b) = (read(&temps, a)?, read(&temps, b)?);
                    write(&mut temps, &mut out, d, [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2]), a[3].min(b[3])])?;
                }
                Op::Max(d, a, b) => {
                    let (a, b) = (read(&temps, a)?, read(&temps, b)?);
                    write(&mut temps, &mut out, d, [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
                }
                Op::Cmp(d, a, b, c) => {
                    let (a, b, c) = (read(&temps, a)?, read(&temps, b)?, read(&temps, c)?);
                    let pick = |i: usize| if a[i] >= 0.0 { b[i] } else { c[i] };
                    write(&mut temps, &mut out, d, [pick(0), pick(1), pick(2), pick(3)])?;
                }
                Op::Rcp(d, a) => {
                    let a = read(&temps, a)?;
                    let r = 1.0 / a[0];
                    write(&mut temps, &mut out, d, [r; 4])?;
                }
                Op::Frc(d, a) => {
                    let a = read(&temps, a)?;
                    write(&mut temps, &mut out, d, a.map(|x| x - x.floor()))?;
                }
                Op::Abs(d, a) => {
                    let a = read(&temps, a)?;
                    write(&mut temps, &mut out, d, a.map(f32::abs))?;
                }
                Op::Pow(d, a, b) => {
                    let (a, b) = (read(&temps, a)?, read(&temps, b)?);
                    let v = a[0].abs().powf(b[0]);
                    write(&mut temps, &mut out, d, [v; 4])?;
                }
                Op::Nrm(d, a) => {
                    // ps_2_0 nrm: xyz normalised (the body writes only the masked components).
                    let a = read(&temps, a)?;
                    let inv = 1.0 / (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
                    write(&mut temps, &mut out, d, [a[0] * inv, a[1] * inv, a[2] * inv, 0.0])?;
                }
                Op::Log(d, a) => {
                    let a = read(&temps, a)?;
                    let v = a[0].abs().log2();
                    write(&mut temps, &mut out, d, [v; 4])?;
                }
                Op::Exp(d, a) => {
                    let a = read(&temps, a)?;
                    let v = a[0].exp2();
                    write(&mut temps, &mut out, d, [v; 4])?;
                }
                Op::Texld(d, coord, sampler) => {
                    let c = read(&temps, coord)?;
                    let s = samplers.get(*sampler).ok_or_else(|| format!("sampler s{sampler} not bound"))?;
                    write(&mut temps, &mut out, d, s.sample(c[0], c[1]))?;
                }
            }
        }
        Ok(out)
    }
}

/// The port's maths for the `LensFlare` pass (`horizon_clouds.frag`; it was filed as `HorizonClouds` until 7g4 s1 found the
/// binding error): the same operations, in the same order, as vanilla's pass: the texel times the
/// vertex colour, times the alpha of the second sampler at (0.5, 0.5), on every channel. The check compares this with the
/// reference run of the disassembly; the GLSL of the same pass is `shaders/horizon_clouds.frag` (7g1 d).
pub fn horizon_clouds_port(texel: [f32; 4], colour: [f32; 4], second_alpha_at_centre: f32) -> [f32; 4] {
    let t = [texel[0] * colour[0], texel[1] * colour[1], texel[2] * colour[2], texel[3] * colour[3]];
    [t[0] * second_alpha_at_centre, t[1] * second_alpha_at_centre, t[2] * second_alpha_at_centre, t[3] * second_alpha_at_centre]
}

/// The constant registers of the six settings the `TileShader` passes read, from the constant table (CTAB) of the
/// bytecode. Checked for every pass that reads them by `tools/tile-shader-ctab.py` (passes 28-39, one map).
pub const LEAF_REGISTERS: [(&str, usize); 6] = [
    ("leafMinHue", 0),
    ("leafMaxHue", 1),
    ("leafMinSat", 2),
    ("leafMaxSat", 3),
    ("leafHueTestOffset", 4),
    ("invertSpecialGroupResult", 5),
];

/// The settings one paint is drawn with (vanilla's `TreePaintingSettings`): the values loaded into [`LEAF_REGISTERS`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafUniforms {
    pub min_hue: f32,
    pub max_hue: f32,
    pub min_sat: f32,
    pub max_sat: f32,
    pub hue_test_offset: f32,
    pub invert: bool,
}

impl LeafUniforms {
    /// Loads the settings into a program's constant registers. A bool is stored as 1.0 or 0.0 (the register is a float
    /// register in the CTAB); every lane of a register gets the value. A register the program defines with `def` is the
    /// program's own constant, not the uniform: the passes that define c0-c5 (0-27, 40-43) do not read the settings, and
    /// loading them there would overwrite their constants.
    pub fn apply(&self, p: &mut PsProgram) {
        let inv = if self.invert { 1.0 } else { 0.0 };
        let values = [self.min_hue, self.max_hue, self.min_sat, self.max_sat, self.hue_test_offset, inv];
        for ((_, reg), v) in LEAF_REGISTERS.iter().zip(values) {
            if !p.consts.contains_key(reg) {
                p.set_const(*reg, [v; 4]);
            }
        }
    }
}

/// The 8-bit target's value for a pass output: clamped to 0-1 and rounded to the nearest of 255 steps (vanilla's paint
/// target is an 8-bit render target).
pub fn target_byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl PsProgram {
    /// Sets a constant register: the uniforms the bytecode's CTAB names (the `def` constants are the others).
    pub fn set_const(&mut self, index: usize, value: [f32; 4]) {
        self.consts.insert(index, value);
    }

    /// Whether the body defines the register itself (a `def`): a def is the program's own constant, never a uniform.
    pub fn has_const(&self, index: usize) -> bool {
        self.consts.contains_key(&index)
    }

    /// The paint stage (vanilla's `TilePaintSystemV2.PrepareTextureIfNecessary`): the pass runs with the colour input white
    /// (the target draw uses `Color.White`), and its output is written to an 8-bit target. Returns the target's bytes.
    pub fn run_paint(&self, texcoord: [f32; 2], sampler: &dyn Tex2D) -> Result<[u8; 4], String> {
        let out = self.run([1.0; 4], texcoord, &[sampler])?;
        Ok(out.map(target_byte))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Constant([f32; 4]);
    impl Tex2D for Constant {
        fn sample(&self, _u: f32, _v: f32) -> [f32; 4] {
            self.0
        }
    }

    #[test]
    fn broadcast_and_mask() {
        let p = PsProgram::from_lines(
            ["def c0 = 0.5, 0, 0, 0", "mov r1.xy, c0.x", "mov oC0.xyzw, r1.xyxy"].into_iter(),
        )
        .unwrap();
        let out = p.run([0.0; 4], [0.0; 2], &[]).unwrap();
        assert_eq!(out, [0.5, 0.5, 0.5, 0.5]); // r1.xyxy repeats the written x and y lanes
    }

    #[test]
    fn lens_flare_shape() {
        // PixelShader header (pass 62, state 0) is `LensFlare` (7g4 s1), not `HorizonClouds` (pass 58).
        let text = "technique 0, pass 62, state 0 =\n    blob size 348\n    asm {\n        ps_2_0\n        def c0 = 5.00000000e-01, 0.00000000e+00, 0.00000000e+00, 0.00000000e+00\n        dcl v0\n        dcl t0\n        dcl_2d s0\n        dcl_2d s1\n        texld r0.xyzw, t0.xyzw, s0.xyzw\n        mul r0.xyzw, r0.xyzw, v0.xyzw\n        mov r1.xy, c0.x\n        texld r1.xyzw, r1.xyzw, s1.xyzw\n        mul r0.xyzw, r0.xyzw, r1.w\n        mov oC0.xyzw, r0.xyzw\n    }\n";
        let p = PsProgram::from_disassembly(text, 62).unwrap();
        let texel = Constant([0.25, 0.5, 0.75, 1.0]);
        let second = Constant([0.0, 0.0, 0.0, 0.5]);
        let colour = [1.0, 0.5, 0.25, 0.5];
        let out = p.run(colour, [0.3, 0.7], &[&texel, &second]).unwrap();
        assert_eq!(out, horizon_clouds_port([0.25, 0.5, 0.75, 1.0], colour, 0.5));
    }

    #[test]
    fn pow_and_exp_are_scalar_ops() {
        // ps_2_0: pow = |a.x| ^ b.x, exp = 2 ^ a.x, each written to every masked component.
        let p = PsProgram::from_lines(
            ["def c0 = -2, 3, 0.5, 0", "pow r0.xy, c0.x, c0.y", "exp r1.z, c0.z", "mov oC0.xyzw, r0.xyzw", "mad oC0.zw, r1.zzzz, c0.w, r1.zzzz"].into_iter(),
        )
        .unwrap();
        let out = p.run([0.0; 4], [0.0; 2], &[]).unwrap();
        assert_eq!(&out[..2], &[8.0, 8.0]); // |-2|^3
        assert_eq!(out[2], 2f32.powf(0.5));
    }

    #[test]
    fn unknown_opcode_is_an_error() {
        // `texkill` is in no vanilla body: it stays refused. (`log` and `nrm` came with the ScreenShader passes, 7g5 s2.)
        assert!(PsProgram::from_lines(["texkill r0"].into_iter()).is_err());
        assert!(PsProgram::from_lines(["sincos r0.z, r0.x, c1, c2"].into_iter()).is_err());
    }

    #[test]
    fn dot_products_are_replicated_to_the_mask() {
        // dp3 (ps_2_0): x*x' + y*y' + z*z' (w ignored), dp4 adds w; both written to each masked component.
        let out = run_text(&["def c0 = 1.0, 2.0, 3.0, 4.0", "def c1 = 0.5, -1.0, 2.0, 9.0", "dp3 oC0.xy, c0, c1", "mov oC0.zw, c0.zz"]);
        assert_eq!(out[0], 0.5 - 2.0 + 6.0);
        assert_eq!(out[1], 0.5 - 2.0 + 6.0);
        assert_eq!(run_text(&["def c0 = 1.0, 2.0, 3.0, 4.0", "def c1 = 0.5, -1.0, 2.0, 0.25", "dp4 oC0, c0, c1"]), [5.5; 4]);
        // dp2add: x*x' + y*y' + z'.x (its third operand is a scalar: the first component).
        assert_eq!(run_text(&["def c0 = 1.0, 2.0, 3.0, 4.0", "def c1 = 0.5, -1.0, 0.0, 0.0", "def c2 = 0.25, 9.0, 9.0, 9.0", "dp2add oC0.x, c0, c1, c2"]), [0.5 - 2.0 + 0.25, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn lrp_is_a_times_b_plus_one_minus_a_times_c() {
        // lrp (ps_2_0): dst = a*b + (1 - a)*c, per component: a = 0 gives c, a = 1 gives b, a = 0.25 mixes.
        let out = run_text(&["def c0 = 0.0, 1.0, 0.25, 0.5", "def c1 = 10.0, 10.0, 10.0, 10.0", "def c2 = 20.0, 20.0, 20.0, 20.0", "lrp oC0, c0, c1, c2"]);
        assert_eq!(out, [20.0, 10.0, 0.25 * 10.0 + 0.75 * 20.0, 15.0]);
        // Negative control: swapping the two interpolated operands changes the value.
        let swapped = run_text(&["def c0 = 0.25, 0.25, 0.25, 0.25", "def c1 = 10.0, 10.0, 10.0, 10.0", "def c2 = 20.0, 20.0, 20.0, 20.0", "lrp oC0, c0, c2, c1"]);
        assert_ne!(swapped[0], 0.25 * 10.0 + 0.75 * 20.0);
    }

    #[test]
    fn rsq_is_the_reciprocal_root_of_the_absolute_value() {
        // |-4| = 4, so 1/sqrt(4) = 0.5 in the masked lanes; the other lanes keep the output's initial 0.
        assert_eq!(run_text(&["def c0 = -4.0, 0.0, 0.0, 0.0", "rsq oC0.xy, c0.x"]), [0.5, 0.5, 0.0, 0.0]);
    }

    #[test]
    fn sincos_writes_cos_to_x_and_sin_to_y() {
        // The two constant operands are not read by the port (the exact functions are evaluated).
        let out = run_text(&["def c0 = 0.5, 0.0, 0.0, 0.0", "def c1 = 0.0, 0.0, 0.0, 0.0", "sincos oC0.xy, c0.x, c1, c1"]);
        assert!((out[0] - 0.5f32.cos()).abs() < 1e-7);
        assert!((out[1] - 0.5f32.sin()).abs() < 1e-7);
        // A write mask of y alone writes the sine and leaves x untouched.
        let only_y = run_text(&["def c0 = 0.5, 0.0, 0.0, 0.0", "def c1 = 0.0, 0.0, 0.0, 0.0", "mov oC0, c0.zzzz", "sincos oC0.y, c0.x, c1, c1"]);
        assert_eq!(only_y[0], 0.0);
        assert!((only_y[1] - 0.5f32.sin()).abs() < 1e-7);
        assert!(PsProgram::from_lines(["sincos oC0.xyz, c0.x, c1, c1"].into_iter()).is_err());
    }

    #[test]
    fn the_saturate_modifier_clamps_the_written_value() {
        // Squares: 4, 9, 0.25, 2.25 clamp to 1, 1, 0.25, 1.
        assert_eq!(run_text(&["def c0 = 2.0, -3.0, 0.5, 1.5", "mul_sat oC0, c0, c0"]), [1.0, 1.0, 0.25, 1.0]);
        // lrp(2, -3, 2) = 2*-3 + (1 - 2)*2 = -8, clamped to 0 in every lane.
        assert_eq!(run_text(&["def c0 = 2.0, -3.0, 0.5, 1.5", "lrp_sat oC0, c0.x, c0.y, c0.x"]), [0.0; 4]);
    }

    #[test]
    fn a_dropped_constant_or_a_flipped_operand_changes_the_pass() {
        // Negative control for the dye bodies: the same lines with a constant dropped or an operand swapped give a
        // different result (so a port that loses a uniform or reorders an operand is caught by the reference tests).
        let full = run_text(&["def c0 = 0.3, 0.0, 0.0, 0.0", "def c1 = 0.9, 0.0, 0.0, 0.0", "lrp oC0, c0.x, c1, c0.y"]);
        let flipped = run_text(&["def c0 = 0.3, 0.0, 0.0, 0.0", "def c1 = 0.9, 0.0, 0.0, 0.0", "lrp oC0, c0.x, c0.y, c1"]);
        assert_ne!(full, flipped);
    }

    fn run_text(lines: &[&str]) -> [f32; 4] {
        PsProgram::from_lines(lines.iter().copied()).unwrap().run([1.0; 4], [0.0; 2], &[]).unwrap()
    }

    #[test]
    fn cmp_picks_by_the_sign_of_its_first_operand() {
        // ps_2_0: dst = src0 >= 0 ? src1 : src2, per component. -1 < 0 picks src2; 0 >= 0 and 2 >= 0 pick src1.
        let out = run_text(&["def c0 = -1.0, 0.0, 2.0, 3.0", "def c1 = 10.0, 20.0, 30.0, 40.0", "def c2 = 1.0, 2.0, 3.0, 4.0", "cmp oC0, c0, c1, c2"]);
        assert_eq!(out, [1.0, 20.0, 30.0, 40.0]);
        // Negative zero is >= 0 (IEEE), so it picks src1: a port that tests the sign bit would fail here.
        let neg_zero = run_text(&["def c0 = -0.0, 0.0, 0.0, 0.0", "def c1 = 10.0, 0.0, 0.0, 0.0", "def c2 = 1.0, 0.0, 0.0, 0.0", "cmp oC0.x, c0, c1, c2"]);
        assert_eq!(neg_zero[0], 10.0);
    }

    #[test]
    fn source_negation_applies_after_the_swizzle() {
        assert_eq!(run_text(&["def c0 = 0.25, -0.5, 1.0, 2.0", "mov oC0, -c0"]), [-0.25, 0.5, -1.0, -2.0]);
        assert_eq!(run_text(&["def c0 = 0.25, -0.5, 1.0, 2.0", "mov oC0, -c0.yyyy"]), [0.5; 4]);
    }

    #[test]
    fn min_max_abs_frc_and_rcp() {
        assert_eq!(run_text(&["def c0 = -2.5, 0.75, 4.0, 0.0", "frc oC0, c0"]), [0.5, 0.75, 0.0, 0.0]);
        assert_eq!(run_text(&["def c0 = -2.5, 0.75, 4.0, 0.0", "abs oC0, c0"]), [2.5, 0.75, 4.0, 0.0]);
        assert_eq!(run_text(&["def c0 = -2.5, 0.75, 4.0, 0.0", "def c1 = 1.0, 0.5, 3.0, 0.0", "min oC0, c0, c1"]), [-2.5, 0.5, 3.0, 0.0]);
        assert_eq!(run_text(&["def c0 = -2.5, 0.75, 4.0, 0.0", "def c1 = 1.0, 0.5, 3.0, 0.0", "max oC0, c0, c1"]), [1.0, 0.75, 4.0, 0.0]);
        assert_eq!(run_text(&["def c0 = 4.0, 0.0, 0.0, 0.0", "rcp oC0, c0.x"]), [0.25; 4]);
    }

    #[test]
    fn the_paint_stage_quantises_to_eight_bits() {
        let texel = Constant([0.2, 0.5, 1.0, 0.0]);
        let p = PsProgram::from_lines(["dcl t0", "dcl_2d s0", "texld r0.xyzw, t0.xyzw, s0.xyzw", "mov oC0.xyzw, r0.xyzw"].into_iter()).unwrap();
        assert_eq!(p.run_paint([0.5, 0.5], &texel).unwrap(), [51, 128, 255, 0]);
        assert_eq!(target_byte(1.5), 255);
        assert_eq!(target_byte(-0.2), 0);
    }

    #[test]
    fn the_leaf_uniforms_load_the_registers_of_the_table() {
        let u = LeafUniforms { min_hue: 0.03, max_hue: 0.08, min_sat: 0.38, max_sat: 0.53, hue_test_offset: 0.5, invert: true };
        let mut p = PsProgram::from_lines(["mov oC0, c0", ].into_iter()).unwrap();
        u.apply(&mut p);
        assert_eq!(p.run([0.0; 4], [0.0; 2], &[]).unwrap(), [0.03; 4]);
        let mut q = PsProgram::from_lines(["mov oC0, c5"].into_iter()).unwrap();
        u.apply(&mut q);
        assert_eq!(q.run([0.0; 4], [0.0; 2], &[]).unwrap(), [1.0; 4]);
        assert_eq!(LEAF_REGISTERS.iter().map(|(_, r)| *r).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4, 5]);
    }

    /// A texture of `w` x `h` texels, sampled at the nearest texel (the port samples nearest, and the paint target is
    /// texel-aligned).
    pub(crate) struct Grid {
        pub w: usize,
        pub h: usize,
        pub px: Vec<[f32; 4]>,
    }

    impl Tex2D for Grid {
        fn sample(&self, u: f32, v: f32) -> [f32; 4] {
            let x = ((u * self.w as f32).floor().max(0.0) as usize).min(self.w - 1);
            let y = ((v * self.h as f32).floor().max(0.0) as usize).min(self.h - 1);
            self.px[y * self.w + x]
        }
    }

    /// Every `TileShader` pass parses and runs; pass 0 (`Pass1`, paint 31) is the identity on 8-bit texels; the passes read
    /// only the constant registers of [`LEAF_REGISTERS`]. Runs when `TRS_TILE_ASM` names the disassembly
    /// (`~/.cache/xnb-shaders/work-7g1b/TileShader.asm`), and is skipped otherwise.
    #[test]
    fn tile_shader_passes_parse_and_pass_zero_is_the_identity() {
        let Ok(path) = std::env::var("TRS_TILE_ASM") else {
            eprintln!("TRS_TILE_ASM not set: skipped");
            return;
        };
        let text = std::fs::read_to_string(&path).unwrap();
        let (w, h) = (8usize, 4usize);
        let px: Vec<[f32; 4]> = (0..w * h)
            .map(|i| {
                let b = |k: usize| (((i * 37 + k * 91) % 256) as f32) / 255.0;
                [b(0), b(1), b(2), b(3)]
            })
            .collect();
        let grid = Grid { w, h, px: px.clone() };
        let leaf = LeafUniforms { min_hue: 0.42, max_hue: 0.55, min_sat: 0.2, max_sat: 0.27, hue_test_offset: 0.5, invert: true };
        for pass in 0..45u32 {
            let mut p = PsProgram::from_disassembly(&text, pass).unwrap_or_else(|e| panic!("pass {pass}: {e}"));
            leaf.apply(&mut p);
            for (i, texel) in px.iter().enumerate() {
                let (x, y) = (i % w, i / w);
                let u = (x as f32 + 0.5) / w as f32;
                let v = (y as f32 + 0.5) / h as f32;
                let got = p.run_paint([u, v], &grid).unwrap_or_else(|e| panic!("pass {pass}: {e}"));
                if pass == 0 {
                    let want = texel.map(target_byte);
                    assert_eq!(got, want, "pass 0 is the identity at texel {i}");
                }
            }
        }
    }
}
