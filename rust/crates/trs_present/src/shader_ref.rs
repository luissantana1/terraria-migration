//! Plan 69, 7g1 c: the check harness's CPU reference for vanilla's pixel shaders (`PixelShader.xnb` and the others).
//!
//! The reference is vanilla's own maths, read from the disassembly that `tools/shader-inventory.py` writes (the
//! `technique 0, pass N, state M =` blocks, `asm { ... }`), and run here on the CPU. The instruction set is the one the
//! `ps_2_0` passes use (`def`, `dcl`, `texld`, `mul`, `mov`, and the `add` and `mad` the later passes need); any other opcode
//! is an error, so a pass this reader does not know cannot pass silently.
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
}

#[derive(Clone, Copy, Debug)]
struct Dst {
    reg: Reg,
    mask: [bool; 4],
}

#[derive(Clone, Debug)]
enum Op {
    Mov(Dst, Src),
    Mul(Dst, Src, Src),
    Add(Dst, Src, Src),
    Mad(Dst, Src, Src, Src),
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
    Ok(Src { reg, swz: [l[0], l[1], l[2], l[3]] })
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
    Ok(Dst { reg, mask })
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
    /// Reads the `asm { ... }` block of the state `technique 0, pass <object>, state 0` from a disassembly text.
    pub fn from_disassembly(text: &str, object: u32) -> Result<PsProgram, String> {
        let key = format!("technique 0, pass {object}, state 0 =");
        let start = text.find(&key).ok_or_else(|| format!("no state block for object {object}"))?;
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
            let op = match (op, toks.len()) {
                ("mov", 2) => Op::Mov(parse_dst(toks[0])?, parse_src(toks[1])?),
                ("mul", 3) => Op::Mul(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?),
                ("add", 3) => Op::Add(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?),
                ("mad", 4) => Op::Mad(parse_dst(toks[0])?, parse_src(toks[1])?, parse_src(toks[2])?, parse_src(toks[3])?),
                ("texld", 3) => {
                    let s = parse_src(toks[2])?;
                    if s.reg.kind != Kind::Sampler {
                        return Err(format!("texld without a sampler: {line}"));
                    }
                    Op::Texld(parse_dst(toks[0])?, parse_src(toks[1])?, s.reg.index)
                }
                _ => return Err(format!("unsupported instruction: {line}")),
            };
            prog.ops.push(op);
        }
        Ok(prog)
    }

    /// Runs the program: `colour` is the input `v0`, `texcoord` the input `t0` (u, v), `samplers[i]` is `s<i>`.
    /// Returns `oC0`.
    pub fn run(&self, colour: [f32; 4], texcoord: [f32; 2], samplers: &[&dyn Tex2D]) -> Result<[f32; 4], String> {
        let mut temps = vec![[0f32; 4]; 32];
        let mut out = [0f32; 4];
        let read = |temps: &Vec<[f32; 4]>, s: &Src| -> Result<[f32; 4], String> {
            let v = match s.reg.kind {
                Kind::Temp => temps[s.reg.index],
                Kind::Const => *self.consts.get(&s.reg.index).ok_or_else(|| format!("constant c{} not defined", s.reg.index))?,
                Kind::Colour => colour,
                Kind::Texcoord => [texcoord[0], texcoord[1], 0.0, 0.0],
                _ => return Err(format!("register kind {:?} is not a source value", s.reg.kind)),
            };
            Ok([v[s.swz[0]], v[s.swz[1]], v[s.swz[2]], v[s.swz[3]]])
        };
        let write = |temps: &mut Vec<[f32; 4]>, out: &mut [f32; 4], d: &Dst, val: [f32; 4]| -> Result<(), String> {
            let target: &mut [f32; 4] = match d.reg.kind {
                Kind::Temp => &mut temps[d.reg.index],
                Kind::Output => out,
                _ => return Err(format!("register kind {:?} is not a destination", d.reg.kind)),
            };
            for i in 0..4 {
                if d.mask[i] {
                    target[i] = val[i];
                }
            }
            Ok(())
        };
        for op in &self.ops {
            match op {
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

/// The port's maths for `HorizonClouds` (the same operations, in the same order, as vanilla's pass): the texel times the
/// vertex colour, times the alpha of the second sampler at (0.5, 0.5), on every channel. The check compares this with the
/// reference run of the disassembly; the GLSL of the same pass is `shaders/horizon_clouds.frag` (7g1 d).
pub fn horizon_clouds_port(texel: [f32; 4], colour: [f32; 4], second_alpha_at_centre: f32) -> [f32; 4] {
    let t = [texel[0] * colour[0], texel[1] * colour[1], texel[2] * colour[2], texel[3] * colour[3]];
    [t[0] * second_alpha_at_centre, t[1] * second_alpha_at_centre, t[2] * second_alpha_at_centre, t[3] * second_alpha_at_centre]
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
    fn horizon_clouds_shape() {
        let text = "technique 0, pass 62, state 0 =\n    blob size 348\n    asm {\n        ps_2_0\n        def c0 = 5.00000000e-01, 0.00000000e+00, 0.00000000e+00, 0.00000000e+00\n        dcl v0\n        dcl t0\n        dcl_2d s0\n        dcl_2d s1\n        texld r0.xyzw, t0.xyzw, s0.xyzw\n        mul r0.xyzw, r0.xyzw, v0.xyzw\n        mov r1.xy, c0.x\n        texld r1.xyzw, r1.xyzw, s1.xyzw\n        mul r0.xyzw, r0.xyzw, r1.w\n        mov oC0.xyzw, r0.xyzw\n    }\n";
        let p = PsProgram::from_disassembly(text, 62).unwrap();
        let texel = Constant([0.25, 0.5, 0.75, 1.0]);
        let second = Constant([0.0, 0.0, 0.0, 0.5]);
        let colour = [1.0, 0.5, 0.25, 0.5];
        let out = p.run(colour, [0.3, 0.7], &[&texel, &second]).unwrap();
        assert_eq!(out, horizon_clouds_port([0.25, 0.5, 0.75, 1.0], colour, 0.5));
    }

    #[test]
    fn unknown_opcode_is_an_error() {
        assert!(PsProgram::from_lines(["dp3 r0.xyz, r0, r1"].into_iter()).is_err());
    }
}
