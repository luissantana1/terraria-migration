//! Plan 69, 7g3 c: the preshader evaluator of the armour dye passes. A dye's constant registers that the body reads but
//! the shader's own CTAB does not name are outputs of a small CPU program (the D3DX effect's preshader, decoded by
//! `tools/pixel-shader-preshaders.py` and written into `dye_program.rs` by `tools/gen-dye-glsl.py`). This module runs
//! that program in f64 from the parameter values, the way the decoder's symbolic run orders the operations:
//!
//! - an operand is (table, offset): table 1 literal (the CLIT pool, doubles), 2 the preshader's own CTAB (a parameter
//!   component: offset = register * 4 + component), 4 an output constant (the shader's constant register, offset =
//!   register * 4 + component), 7 a temporary;
//! - for a scalar instruction, input 0 is read at its first component for every output component;
//! - `dot` is not in the dye set; `cmp(a, b, c)` is `b` when `a >= 0`, else `c`.
//!
//! The outputs are f64 here; the caller stores them as f32 in the constant registers (D3DX does the same).

use std::collections::HashMap;

/// The preshader ops the dye programs use (the names of `tools/pixel-shader-preshaders.py`'s OPS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PsOp {
    Mov,
    Neg,
    Rcp,
    Frc,
    Add,
    Mul,
    Cmp,
    Sin,
    Cos,
}

impl PsOp {
    pub fn arity(self) -> usize {
        match self {
            PsOp::Mov | PsOp::Neg | PsOp::Rcp | PsOp::Frc | PsOp::Sin | PsOp::Cos => 1,
            PsOp::Add | PsOp::Mul => 2,
            PsOp::Cmp => 3,
        }
    }

    fn apply(self, a: &[f64]) -> f64 {
        match self {
            PsOp::Mov => a[0],
            PsOp::Neg => -a[0],
            PsOp::Rcp => 1.0 / a[0],
            PsOp::Frc => a[0] - a[0].floor(),
            PsOp::Add => a[0] + a[1],
            PsOp::Mul => a[0] * a[1],
            PsOp::Cmp => {
                if a[0] >= 0.0 {
                    a[1]
                } else {
                    a[2]
                }
            }
            PsOp::Sin => a[0].sin(),
            PsOp::Cos => a[0].cos(),
        }
    }
}

pub const TABLE_LITERAL: u8 = 1;
pub const TABLE_PARAM: u8 = 2;
pub const TABLE_OUT: u8 = 4;
pub const TABLE_TEMP: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PsOperand {
    pub table: u8,
    pub offset: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PsIns {
    pub op: PsOp,
    pub comps: u32,
    pub scalar: bool,
    pub ins: &'static [PsOperand],
    pub out: PsOperand,
}

/// One output constant component the preshader wrote: register, component, value.
pub type PsOutput = (u32, u32, f64);

/// Runs a preshader. `inputs` is its CTAB (parameter, register, count), `literals` its CLIT pool, `param(name, comp)`
/// the parameter values. Returns the output constants (table 4) in (register, component) order. Every operand the
/// program reads must be written or named; anything else is an error, so a truncated or edited program cannot pass.
pub fn run(
    inputs: &[(&str, u32, u32)],
    literals: &[f64],
    ins: &[PsIns],
    param: &dyn Fn(&str, usize) -> Result<f64, String>,
) -> Result<Vec<PsOutput>, String> {
    let mut names: HashMap<u32, (&str, u32)> = HashMap::new();
    for &(name, reg, count) in inputs {
        for o in reg * 4..(reg + count) * 4 {
            names.insert(o, (name, o - reg * 4));
        }
    }
    let mut store: HashMap<(u8, u32), f64> = HashMap::new();
    for i in ins {
        if i.ins.len() != i.op.arity() {
            return Err(format!("{:?} with {} inputs, arity {}", i.op, i.ins.len(), i.op.arity()));
        }
        if i.out.table != TABLE_OUT && i.out.table != TABLE_TEMP {
            return Err(format!("preshader output to table {}", i.out.table));
        }
        let mut values = Vec::with_capacity(i.comps as usize);
        for k in 0..i.comps {
            let mut args = [0f64; 3];
            for (j, r) in i.ins.iter().enumerate() {
                let scalar0 = i.scalar && j == 0;
                args[j] = read(r, k, scalar0, literals, &names, &store, param)?;
            }
            values.push(i.op.apply(&args[..i.op.arity()]));
        }
        for (k, v) in values.into_iter().enumerate() {
            store.insert((i.out.table, i.out.offset + k as u32), v);
        }
    }
    let mut out: Vec<PsOutput> = store
        .iter()
        .filter(|((t, _), _)| *t == TABLE_OUT)
        .map(|((_, off), v)| (off / 4, off % 4, *v))
        .collect();
    out.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    Ok(out)
}

fn read(
    r: &PsOperand,
    k: u32,
    scalar0: bool,
    literals: &[f64],
    names: &HashMap<u32, (&str, u32)>,
    store: &HashMap<(u8, u32), f64>,
    param: &dyn Fn(&str, usize) -> Result<f64, String>,
) -> Result<f64, String> {
    let off = r.offset + if scalar0 { 0 } else { k };
    match r.table {
        TABLE_LITERAL => literals.get(off as usize).copied().ok_or_else(|| format!("literal {off} out of range")),
        TABLE_PARAM => {
            let (name, comp) = names.get(&off).ok_or_else(|| format!("preshader reads const offset {off} its CTAB does not name"))?;
            param(name, *comp as usize)
        }
        TABLE_TEMP => store.get(&(TABLE_TEMP, off)).copied().ok_or_else(|| format!("preshader reads an unwritten temp {off}")),
        t => Err(format!("preshader reads table {t}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(table: u8, offset: u32) -> PsOperand {
        PsOperand { table, offset }
    }

    /// A static operand list for a test program (the program's inputs are `&'static`, as the generated data is).
    fn ops(v: Vec<PsOperand>) -> &'static [PsOperand] {
        Box::leak(v.into_boxed_slice())
    }

    #[test]
    fn each_op_is_its_definition() {
        assert_eq!(PsOp::Rcp.apply(&[4.0]), 0.25);
        assert_eq!(PsOp::Neg.apply(&[2.5]), -2.5);
        assert_eq!(PsOp::Frc.apply(&[-2.25]), 0.75);
        assert_eq!(PsOp::Add.apply(&[1.5, 2.0]), 3.5);
        assert_eq!(PsOp::Mul.apply(&[1.5, -2.0]), -3.0);
        assert_eq!(PsOp::Cmp.apply(&[0.0, 7.0, 9.0]), 7.0, "a zero test is >= 0");
        assert_eq!(PsOp::Cmp.apply(&[-0.0, 7.0, 9.0]), 7.0, "negative zero is >= 0");
        assert_eq!(PsOp::Cmp.apply(&[-1e-300, 7.0, 9.0]), 9.0);
        assert_eq!(PsOp::Sin.apply(&[0.0]), 0.0);
        assert_eq!(PsOp::Cos.apply(&[0.0]), 1.0);
    }

    #[test]
    fn a_scalar_instruction_reads_input_zero_at_its_first_component() {
        // out.xyz = rcp(param.y) broadcast: input 0 is scalar, so every output component reads component 0 of it.
        let ins = [PsIns { op: PsOp::Rcp, comps: 3, scalar: true, ins: ops(vec![p(TABLE_PARAM, 1 * 4 + 1)]), out: p(TABLE_OUT, 5 * 4) }];
        let out = run(&[("v", 1, 1)], &[], &ins, &|_, c| Ok([0.0, 4.0, 0.0, 0.0][c])).unwrap();
        assert_eq!(out, vec![(5, 0, 0.25), (5, 1, 0.25), (5, 2, 0.25)]);
    }

    #[test]
    fn an_unnamed_or_unwritten_operand_is_an_error() {
        let read_unwritten = [PsIns { op: PsOp::Mov, comps: 1, scalar: false, ins: ops(vec![p(TABLE_TEMP, 0)]), out: p(TABLE_OUT, 0) }];
        assert!(run(&[], &[], &read_unwritten, &|_, _| Ok(0.0)).is_err());
        let unnamed = [PsIns { op: PsOp::Mov, comps: 1, scalar: false, ins: ops(vec![p(TABLE_PARAM, 9)]), out: p(TABLE_OUT, 0) }];
        assert!(run(&[("v", 0, 1)], &[], &unnamed, &|_, _| Ok(0.0)).is_err());
        let bad_table = [PsIns { op: PsOp::Mov, comps: 1, scalar: false, ins: ops(vec![p(3, 0)]), out: p(TABLE_OUT, 0) }];
        assert!(run(&[], &[], &bad_table, &|_, _| Ok(0.0)).is_err());
    }

    #[test]
    fn literals_and_temporaries_chain() {
        // t = 2 + 3 (literals), out.x = t * param.x
        let ins = [
            PsIns { op: PsOp::Add, comps: 1, scalar: false, ins: ops(vec![p(TABLE_LITERAL, 0), p(TABLE_LITERAL, 1)]), out: p(TABLE_TEMP, 0) },
            PsIns { op: PsOp::Mul, comps: 1, scalar: false, ins: ops(vec![p(TABLE_TEMP, 0), p(TABLE_PARAM, 0)]), out: p(TABLE_OUT, 2 * 4) },
        ];
        let out = run(&[("k", 0, 1)], &[2.0, 3.0], &ins, &|_, _| Ok(0.5)).unwrap();
        assert_eq!(out, vec![(2, 0, 2.5)]);
    }

    #[test]
    fn a_bad_arity_or_output_table_is_an_error() {
        let bad = [PsIns { op: PsOp::Add, comps: 1, scalar: false, ins: ops(vec![p(TABLE_LITERAL, 0)]), out: p(TABLE_OUT, 0) }];
        assert!(run(&[], &[1.0], &bad, &|_, _| Ok(0.0)).is_err());
        let to_literal = [PsIns { op: PsOp::Mov, comps: 1, scalar: false, ins: ops(vec![p(TABLE_LITERAL, 0)]), out: p(TABLE_LITERAL, 0) }];
        assert!(run(&[], &[1.0], &to_literal, &|_, _| Ok(0.0)).is_err());
    }
}
