#!/usr/bin/env python3
"""Generate the 40 armour dye passes of vanilla's PixelShader (plan 69, 7g3 c).

    tools/gen-dye-glsl.py [--rust] [--glsl] [--work ~/.cache/xnb-shaders/work-7g1b]

--rust writes (generated; do not edit):
  rust/crates/trs_present/src/dye_program.rs            the 40 bodies (ps_2_0 text), their CTAB uniform registers,
                                                        and the preshader programs (FXLC, decoded by
                                                        tools/pixel-shader-preshaders.py), in dye-name order
  rust/crates/trs_present/tests/data/dye_preshader_expect.txt
                                                        the preshader's register values per pass and parameter set,
                                                        evaluated from the JSON's symbolic expressions (the cross-check
                                                        of the Rust evaluator; parameter sets fixed by a seed)
--glsl writes rust/crates/trs_render_vk/shaders/dye/pNN.frag (NN = the index in dye-name order), one fragment shader per
pass: the same operations, in the same order, as the body; the constant registers come from the sprite's dye block
(`blocks[base + N]`, base = 16 x the block index that the sprite carries in its instance; see shaders/sprite.vert).

Nothing is guessed: an unknown instruction, operand, preshader opcode or table stops the run. The 40 passes are the
`dye_passes` of tools/pixel-shader-preshaders-status.json, checked against tools/dye-table-status.json's `armor_passes`.
"""
import importlib.util
import json
import math
import os
import random
import re
import struct
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
STATUS = os.path.join(ROOT, "tools", "pixel-shader-preshaders-status.json")
DYE = os.path.join(ROOT, "tools", "dye-table-status.json")
RUST_DATA = os.path.join(ROOT, "rust", "crates", "trs_present", "src", "dye_program.rs")
EXPECT = os.path.join(ROOT, "rust", "crates", "trs_present", "tests", "data", "dye_preshader_expect.txt")
GLSL_DIR = os.path.join(ROOT, "rust", "crates", "trs_render_vk", "shaders", "dye")
DEFAULT_WORK = "~/.cache/xnb-shaders/work-7g1b"

PARAMS = ["uColor", "uDirection", "uDrawPosition", "uImageSize0", "uImageSize1", "uLightSource", "uOpacity", "uRotation",
          "uSaturation", "uSecondaryColor", "uShaderSpecificData", "uSourceRect", "uTargetPosition", "uTime"]
# The preshader ops the 40 dye programs use (tools/pixel-shader-preshaders.py's OPS names); anything else stops the run.
PRE_OPS = {"mov", "neg", "rcp", "frc", "add", "mul", "cmp", "sin", "cos"}
# The shader body ops (ps_2_0 mnemonics) the 40 bodies use, with the `_sat` modifier; anything else stops the run.
BODY_OPS = {"mov", "mul", "add", "mad", "min", "max", "cmp", "frc", "abs", "rcp", "rsq", "lrp", "sincos", "dp2add", "dp3",
            "dp4", "texld", "pow", "exp", "nrm", "log"}   # nrm, log: the ScreenShader bodies (7g5 s2)   # pow and exp: used by the misc passes (7g4 s2), not by the dye bodies
UNIFORM_BLOCK = 16   # vec4 registers per dye block (the largest register any dye body reads is c15)


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def dye_passes(work):
    """The 40 dye passes in dye-name order: dicts with name, object, body (text), uniforms, pre (the decoded preshader)."""
    pre = load_module("pre", os.path.join(ROOT, "tools", "pixel-shader-preshaders.py"))
    status = json.load(open(STATUS))
    dye = json.load(open(DYE))
    rows = {r["pass"]: r for r in status["object_table"]}
    names = sorted(x["pass"] for x in status["dye_passes"])
    if names != sorted(dye["armor_passes"].keys()) or len(names) != 40:
        raise SystemExit("dye passes of the preshader table differ from tools/dye-table-status.json armor_passes")
    asm, headers, by_size = pre.load_effect(work, "PixelShader")
    matched = pre.match_blobs(headers, by_size)
    by_name = {x["pass"]: x for x in status["dye_passes"]}
    out = []
    for name in names:
        obj = by_name[name]["pass_index"]   # the header number is the PASS INDEX (7g4 s1), not the object id
        hits = [m for m in matched if m[0] == obj and m[1] == 0]
        if len(hits) != 1:
            raise SystemExit("%s: pass %d has %d state-0 bodies" % (name, obj, len(hits)))
        _pas, _state, _size, profile, body, (_off, _s, blob) = hits[0]
        if profile != "ps_2_0":
            raise SystemExit("%s: not a pixel body" % name)
        ps = pre.parse_preshader(blob)
        uniforms = []
        for reg, info in sorted(rows[obj]["registers"].items(), key=lambda kv: int(kv[0])):
            if info["source"] == "ctab":
                if info["name"] not in PARAMS:
                    raise SystemExit("%s: unknown parameter %s" % (name, info["name"]))
                uniforms.append((int(reg), info["name"]))
        out.append({"name": name, "object": by_name[name]["pixel_object"], "pass_index": obj, "body": body, "uniforms": uniforms, "pre": ps,
                    "expr": {int(r): info["components"] for r, info in rows[obj]["registers"].items()
                             if info["source"] == "preshader"}})
    return out


def check_pre(name, ps):
    """The preshader's instructions, with every operand and op checked; returns (inputs, literals, instructions)."""
    if ps is None:
        return [], [], []
    inputs = []
    for n, rset, reg, cnt in ps["ctab"]:
        if rset != 2:
            raise SystemExit("%s: preshader CTAB entry %s is not float4" % (name, n))
        inputs.append((n, reg, cnt))
    ins = []
    for i in ps["instructions"]:
        if i["op"] not in PRE_OPS:
            raise SystemExit("%s: preshader op %s not in the dye set" % (name, i["op"]))
        for table, _off, rel in i["in"] + [i["out"]]:
            if rel is not None:
                raise SystemExit("%s: relative preshader operand" % name)
            if table not in (1, 2, 4, 7):
                raise SystemExit("%s: preshader table %d not in the dye set" % (name, table))
        ins.append(i)
    return inputs, ps["literals"], ins


def rust_float(v):
    return repr(float(v))


def write_rust(passes, work, path=None, array="DYE_PASSES", title=None):
    """Writes the pass table. The default is the dye table (dye_program.rs, which also defines `DyePass`); the misc passes
    (tools/gen-misc-glsl.py) pass their own path, array name and title and reuse `DyePass`."""
    own = path is None
    path = path or RUST_DATA
    title = title or ["//! Plan 69, 7g3 c: the 40 armour dye passes of vanilla's `PixelShader.xnb`, GENERATED by tools/gen-dye-glsl.py",
                      "//! from the disassembly and the FXLC preshaders (do not edit by hand). Passes are in dye-name order, the order",
                      "//! of `trs_render::shaders::DYE_PASS_NAMES`."]
    lines = list(title) + [""]
    lines += ["use crate::dye_preshader::{PsIns, PsOp, PsOperand};"]
    if own:
        lines += [
            "",
            "/// One dye pass: its vanilla name, its pixel object, the body (ps_2_0 text), the constant registers the body reads",
            "/// straight from a parameter (`uniforms`: register, parameter), and the preshader that computes the others.",
            "pub struct DyePass {",
            "    pub name: &'static str,",
            "    /// The pass's pixel object id (technique state value) and its pass index (the disassembly's `pass N` header, 7g4 s1).",
            "    pub object: u32,",
            "    pub pass_index: u32,",
            "    pub body: &'static str,",
            "    pub uniforms: &'static [(u32, &'static str)],",
            "    /// The preshader's own CTAB: (parameter, preshader register, count).",
            "    pub pre_inputs: &'static [(&'static str, u32, u32)],",
            "    pub pre_literals: &'static [f64],",
            "    pub pre_ins: &'static [PsIns],",
            "}",
        ]
    else:
        lines += ["use crate::dye_program::DyePass;"]
    lines += ["", "pub static %s: [DyePass; %d] = [" % (array, len(passes))]

    max_reg = 0
    max_def = 0
    for p in passes:
        inputs, lits, ins = check_pre(p["name"], p["pre"])
        for reg, _n in p["uniforms"]:
            max_reg = max(max_reg, reg)
        # The body's own constants (def) are not uploaded: only the registers it reads without defining them count.
        reads = [int(r) for line in p["body"].split("\n") if not line.strip().startswith("def ")
                 for r in re.findall(r"\bc(\d+)\b", line)]
        defined = [int(r) for r in re.findall(r"def c(\d+) =", p["body"])]
        max_def = max([max_def] + defined)
        defined_here = set(int(r) for r in re.findall(r"def c(\d+) =", p["body"]))
        for reg in reads:
            if reg not in defined_here:
                max_reg = max(max_reg, reg)
        for reg in p["expr"]:
            max_reg = max(max_reg, reg)
        lines.append("    DyePass {")
        lines.append('        name: "%s",' % p["name"])
        lines.append("        object: %d," % p["object"])
        lines.append("        pass_index: %d," % p["pass_index"])
        lines.append("        body: r#\"")
        lines.append(p["body"].strip("\n"))
        lines.append("\"#,")
        lines.append("        uniforms: &[%s]," % ", ".join("(%d, \"%s\")" % (r, n) for r, n in p["uniforms"]))
        lines.append("        pre_inputs: &[%s]," % ", ".join("(\"%s\", %d, %d)" % (n, r, c) for n, r, c in inputs))
        lines.append("        pre_literals: &[%s]," % ", ".join(rust_float(v) for v in lits))
        lines.append("        pre_ins: &[")
        for i in ins:
            ops = {"mov": "Mov", "neg": "Neg", "rcp": "Rcp", "frc": "Frc", "add": "Add", "mul": "Mul", "cmp": "Cmp",
                   "sin": "Sin", "cos": "Cos"}
            srcs = ", ".join("PsOperand { table: %d, offset: %d }" % (t, o) for t, o, _r in i["in"])
            ot, oo, _r = i["out"]
            lines.append("            PsIns { op: PsOp::%s, comps: %d, scalar: %s, ins: &[%s], out: PsOperand { table: %d, offset: %d } }," % (
                ops[i["op"]], i["comps"], "true" if i["scalar"] else "false", srcs, ot, oo))
        lines.append("        ],")
        lines.append("    },")
    lines.append("];")
    lines.append("")
    kind = "DYE" if own else "MISC"
    lines.append("/// The largest constant register any %s body or preshader writes or reads (the block holds %d vec4s)." % (kind.lower(), UNIFORM_BLOCK))
    lines.append("pub const MAX_%s_REGISTER: u32 = %d;" % (kind, max_reg))
    lines.insert(len(lines) - 1, "/// The largest body-defined (def) constant register: a constant of the body, not uploaded.")
    lines.insert(len(lines) - 1, "pub const MAX_%s_DEF_REGISTER: u32 = %d;" % (kind, max_def))
    if max_reg >= UNIFORM_BLOCK:
        raise SystemExit("a dye register %d does not fit the block of %d" % (max_reg, UNIFORM_BLOCK))
    with open(path, "w") as fh:
        fh.write("\n".join(lines) + "\n")
    return max_reg


# --- the expression cross-check (the JSON's symbolic expressions, evaluated numerically) -------------------------------

TOKEN = re.compile(r"\s*(?:(-?\d+(?:\.\d+)?(?:e[+-]?\d+)?)|([A-Za-z_][A-Za-z0-9_]*)|(\[|\]|\(|\)|,|;))")


def parse_expr(text):
    toks = []
    pos = 0
    text = text.strip()
    while pos < len(text):
        m = TOKEN.match(text, pos)
        if not m:
            raise SystemExit("cannot tokenise expression %r at %d" % (text, pos))
        toks.append(m.group(1) or m.group(2) or m.group(3))
        pos = m.end()
    i = [0]

    def peek():
        return toks[i[0]] if i[0] < len(toks) else None

    def take(expected=None):
        t = toks[i[0]]
        i[0] += 1
        if expected is not None and t != expected:
            raise SystemExit("expected %r got %r in %r" % (expected, t, text))
        return t

    def node():
        t = take()
        if re.fullmatch(r"-?\d+(\.\d+)?(e[+-]?\d+)?", t):
            return ("num", float(t))
        if peek() == "[":
            take("[")
            k = int(take())
            take("]")
            return ("param", t, k)
        take("(")
        args = []
        if peek() != ")":
            while True:
                args.append(node())
                if peek() in (",", ";"):
                    take()
                    continue
                break
        take(")")
        return ("op", t, args)

    tree = node()
    if i[0] != len(toks):
        raise SystemExit("trailing tokens in %r" % text)
    return tree


def eval_tree(tree, params):
    kind = tree[0]
    if kind == "num":
        return tree[1]
    if kind == "param":
        return params[tree[1]][tree[2]]
    name, args = tree[1], [eval_tree(a, params) for a in tree[2]]
    if name == "add":
        return args[0] + args[1]
    if name == "mul":
        return args[0] * args[1]
    if name == "neg":
        return -args[0]
    if name == "mov":
        return args[0]
    if name == "rcp":
        return 1.0 / args[0]
    if name == "frc":
        return args[0] - math.floor(args[0])
    if name == "sin":
        return math.sin(args[0])
    if name == "cos":
        return math.cos(args[0])
    if name == "cmp":
        return args[1] if args[0] >= 0.0 else args[2]
    raise SystemExit("expression op %s not in the dye set" % name)


def param_sets(count, seed):
    """Parameter sets: float values exact in f32, positive where a reciprocal reads them."""
    rng = random.Random(seed)

    def f32(x):
        return struct.unpack("<f", struct.pack("<f", x))[0]

    sets = []
    for _ in range(count):
        p = {}
        p["uColor"] = [f32(rng.uniform(0.0, 1.0)) for _ in range(4)]
        p["uSecondaryColor"] = [f32(rng.uniform(0.0, 1.0)) for _ in range(4)]
        p["uSaturation"] = [f32(rng.uniform(0.1, 1.5)), 0.0, 0.0, 0.0]
        p["uOpacity"] = [f32(rng.uniform(0.0, 1.0)), 0.0, 0.0, 0.0]
        p["uImageSize0"] = [f32(rng.uniform(16.0, 512.0)), f32(rng.uniform(16.0, 512.0)), 0.0, 0.0]
        p["uImageSize1"] = [f32(rng.uniform(16.0, 512.0)), f32(rng.uniform(16.0, 512.0)), 0.0, 0.0]
        p["uSourceRect"] = [f32(rng.uniform(0.0, 500.0)), f32(rng.uniform(0.0, 500.0)),
                            f32(rng.uniform(4.0, 300.0)), f32(rng.uniform(4.0, 300.0))]
        p["uTime"] = [f32(rng.uniform(0.0, 1000.0)), 0.0, 0.0, 0.0]
        p["uRotation"] = [f32(rng.uniform(-3.14, 3.14)), 0.0, 0.0, 0.0]
        p["uDirection"] = [f32(rng.choice([-1.0, 1.0])), 0.0, 0.0, 0.0]
        p["uDrawPosition"] = [f32(rng.uniform(0.0, 1000.0)), f32(rng.uniform(0.0, 1000.0)), 0.0, 0.0]
        p["uTargetPosition"] = [f32(rng.uniform(0.0, 1000.0)), f32(rng.uniform(0.0, 1000.0)), 0.0, 0.0]
        p["uLightSource"] = [f32(rng.uniform(0.0, 1.0)) for _ in range(4)]
        p["uShaderSpecificData"] = [f32(rng.uniform(0.0, 10.0)) for _ in range(4)]
        sets.append(p)
    return sets


def write_expect(passes, path=None, label="dye", seed=7003):
    path = path or EXPECT
    sets = param_sets(5, seed)
    lines = ["# GENERATED by tools/gen-%s-glsl.py: the preshader expressions of the %d %s passes, evaluated at 5 parameter" % (label, len(passes), label),
             "# sets (seeded). SET <set> <param> <4 f32 bit patterns>; EXPECT <pass index> <set> <register> <component> <f64 bits>.",
             "# The Rust evaluator (trs_present::dye_preshader) must reproduce every EXPECT (tests/%s_preshader.rs)." % label]
    for s, p in enumerate(sets):
        for name in PARAMS:
            bits = " ".join("%08x" % struct.unpack("<I", struct.pack("<f", v))[0] for v in p[name])
            lines.append("SET %d %s %s" % (s, name, bits))
    count = 0
    for pi, pss in enumerate(passes):
        for reg, comps in sorted(pss["expr"].items()):
            for comp, info in sorted(comps.items()):
                tree = parse_expr(info["expr"])
                for s, p in enumerate(sets):
                    v = eval_tree(tree, p)
                    bits = struct.unpack("<Q", struct.pack("<d", v))[0]
                    lines.append("EXPECT %d %d %d %d %016x" % (pi, s, reg, "xyzw".index(comp), bits))
                    count += 1
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as fh:
        fh.write("\n".join(lines) + "\n")
    return count


PASS_FOR_EXPECT = []


# --- GLSL ----------------------------------------------------------------------------------------------------------

def glsl_float(v):
    s = "%.9g" % v
    if "e" in s:
        mant, exp = s.split("e")
        if "." not in mant:
            mant += ".0"
        return mant + "e" + exp
    if "." not in s:
        s += ".0"
    return s


def operand(tok):
    neg = tok.startswith("-")
    tok = tok.lstrip("-")
    reg, _, sw = tok.partition(".")
    sw = sw or "xyzw"
    if len(sw) == 1:
        sw = sw * 4
    while len(sw) < 4:
        sw += sw[-1]
    return reg, sw[:4], neg


def translate(name, body, defs, uniforms_used, texld=None, texcoords=("t0",)):
    """The statements of one body as GLSL lines. Raises on an unknown op or operand.

    texld(sampler index, coordinate expression) -> GLSL vec4 expression; the default is the dye path (s0 the atlas, s1 the dye
    image). texcoords: the texture coordinate registers the caller declares (the misc passes also read t1)."""
    out = []
    used_temps = set()
    used_consts = set()
    has_s1 = False
    tmp = [0]

    def new_temp(expr):
        tmp[0] += 1
        n = "_t%d" % tmp[0]
        out.append("    vec4 %s = %s;" % (n, expr))
        return n

    def src(tok):
        reg, sw, neg = operand(tok)
        if reg.startswith("c"):
            used_consts.add(int(reg[1:]))
        elif reg.startswith("r"):
            used_temps.add(int(reg[1:]))
        elif reg == "v0" or reg in texcoords:
            pass
        elif reg.startswith("s"):
            raise SystemExit("%s: a sampler used as a value" % name)
        else:
            raise SystemExit("%s: unknown operand %s" % (name, tok))
        e = "%s.%s" % (reg, sw)
        return "-(%s)" % e if neg else e

    def scalar(tok):
        return "(%s).x" % src(tok)

    def write(dst_tok, value, sat):
        reg, mask, _ = operand(dst_tok)
        if reg == "oC0":
            target = "ocol"
        elif reg.startswith("r"):
            used_temps.add(int(reg[1:]))
            target = reg
        else:
            raise SystemExit("%s: destination %s" % (name, dst_tok))
        v = new_temp("clamp(%s, 0.0, 1.0)" % value if sat else value)
        for letter in sorted(set(mask), key="xyzw".index):
            out.append("    %s.%s = %s.%s;" % (target, letter, v, letter))

    for raw in body.split("\n"):
        line = raw.strip().rstrip(";").strip()
        if not line or line.startswith(("ps_2_0", "vs_2_0", "dcl", "def ")):
            continue
        op, _, args = line.partition(" ")
        toks = [t.strip() for t in args.split(",")] if args else []
        sat = op.endswith("_sat")
        base = op[:-4] if sat else op
        if base not in BODY_OPS:
            raise SystemExit("%s: body op %s not in the dye set" % (name, op))
        if base == "texld" and texld is not None:
            sampler = int(toks[2].partition(".")[0][1:])
            write(toks[0], texld(sampler, src(toks[1])), sat)
        elif base == "texld":
            sampler = toks[2].partition(".")[0]
            if sampler == "s0":
                # The atlas coordinate of the sprite-local coordinate c is v_atlas.xy + c * v_atlas.zw (sprite_dye.vert).
                coord = src(toks[1])
                value = "texture(sampler2D(atlas, atlas_sampler), clamp(v_atlas.xy + (%s).xy * v_atlas.zw, v_atlas_clamp.xy, v_atlas_clamp.zw))" % coord
            elif sampler == "s1":
                has_s1 = True
                coord = src(toks[1])
                value = "texture(sampler2D(image1, image_sampler), (%s).xy)" % coord
            else:
                raise SystemExit("%s: sampler %s" % (name, sampler))
            write(toks[0], value, sat)
        elif base == "mov":
            write(toks[0], src(toks[1]), sat)
        elif base == "mul":
            write(toks[0], "(%s) * (%s)" % (src(toks[1]), src(toks[2])), sat)
        elif base == "add":
            write(toks[0], "(%s) + (%s)" % (src(toks[1]), src(toks[2])), sat)
        elif base == "mad":
            write(toks[0], "(%s) * (%s) + (%s)" % (src(toks[1]), src(toks[2]), src(toks[3])), sat)
        elif base == "min":
            write(toks[0], "min(%s, %s)" % (src(toks[1]), src(toks[2])), sat)
        elif base == "max":
            write(toks[0], "max(%s, %s)" % (src(toks[1]), src(toks[2])), sat)
        elif base == "abs":
            write(toks[0], "abs(%s)" % src(toks[1]), sat)
        elif base == "frc":
            a = src(toks[1])
            write(toks[0], "(%s) - floor(%s)" % (a, a), sat)
        elif base == "rcp":
            write(toks[0], "vec4(1.0 / %s)" % scalar(toks[1]), sat)
        elif base == "pow":
            # ps_2_0 pow (a scalar op): |src0.x| ^ src1.x, written to each masked component.
            write(toks[0], "vec4(pow(abs(%s), %s))" % (scalar(toks[1]), scalar(toks[2])), sat)
        elif base == "exp":
            write(toks[0], "vec4(exp2(%s))" % scalar(toks[1]), sat)
        elif base == "rsq":
            write(toks[0], "vec4(inversesqrt(abs(%s)))" % scalar(toks[1]), sat)
        elif base == "cmp":
            a, b, c = src(toks[1]), src(toks[2]), src(toks[3])
            pick = ", ".join("(%s).%s >= 0.0 ? (%s).%s : (%s).%s" % (a, L, b, L, c, L) for L in "xyzw")
            write(toks[0], "vec4(%s)" % pick, sat)
        elif base == "lrp":
            a, b, c = src(toks[1]), src(toks[2]), src(toks[3])
            write(toks[0], "(%s) * (%s) + (vec4(1.0) - (%s)) * (%s)" % (a, b, a, c), sat)
        elif base == "dp3":
            write(toks[0], "vec4(dot((%s).xyz, (%s).xyz))" % (src(toks[1]), src(toks[2])), sat)
        elif base == "dp4":
            write(toks[0], "vec4(dot(%s, %s))" % (src(toks[1]), src(toks[2])), sat)
        elif base == "dp2add":
            write(toks[0], "vec4(dot((%s).xy, (%s).xy) + (%s))" % (src(toks[1]), src(toks[2]), scalar(toks[3])), sat)
        elif base == "nrm":
            # ps_2_0 nrm: xyz normalised; a body only reads the masked xyz (FilterSepia writes r2.xyz).
            write(toks[0], "vec4(normalize((%s).xyz), 0.0)" % src(toks[1]), sat)
        elif base == "log":
            write(toks[0], "vec4(log2(abs(%s)))" % scalar(toks[1]), sat)
        elif base == "sincos":
            if not set(toks[0].partition(".")[2] or "xy") <= {"x", "y"}:
                raise SystemExit("%s: sincos mask" % name)
            a = scalar(toks[1])
            write(toks[0], "vec4(cos(%s), sin(%s), 0.0, 0.0)" % (a, a), sat)
        else:
            raise SystemExit("%s: unhandled %s" % (name, op))
    return out, used_temps, used_consts, has_s1


def write_glsl(passes):
    written = []
    for idx, p in enumerate(passes):
        defs = {int(x) for x in re.findall(r"def c(\d+) =", p["body"])}
        body_lines, temps, consts, has_s1 = translate(p["name"], p["body"], defs, None)
        # A constant register comes from the block: a CTAB-named uniform or a preshader output.
        uniform_regs = {r for r, _n in p["uniforms"]} | set(p["expr"].keys())
        for c in consts:
            if c not in defs and c not in uniform_regs:
                raise SystemExit("%s: c%d read but neither a def nor a uniform" % (p["name"], c))
            if c not in defs and c >= UNIFORM_BLOCK:
                raise SystemExit("%s: uniform c%d beyond the block" % (p["name"], c))
        head = [
            "#version 450",
            "// GENERATED by tools/gen-dye-glsl.py from vanilla PixelShader pass %s (pass %d, object %d; the ps_2_0 disassembly and its" % (p["name"], p["pass_index"], p["object"]),
            "// preshader). Do not edit: rerun the generator. The colour input v0 is the sprite's colour (as vanilla's draw gives it);",
            "// t0 is the sprite-local texcoord (vanilla's), v_params_b.xy; a sample at a sprite-local coordinate c reads the atlas at",
            "// clamp(v_atlas.xy + c * v_atlas.zw, v_atlas_clamp) (sprite_dye.vert). The constant registers come from the sprite's dye",
            "// block: v_params_b.z is the block index.",
            "",
            "layout(set = 0, binding = 0) uniform texture2D atlas;",
            "layout(set = 0, binding = 1) uniform sampler atlas_sampler;",
            "layout(std430, set = 1, binding = 0) readonly buffer DyeBlocks { vec4 blocks[]; };",
        ]
        if has_s1:
            head += ["layout(set = 1, binding = 1) uniform texture2D image1;",
                     "layout(set = 1, binding = 2) uniform sampler image_sampler;"]
        head += [
            "",
            "layout(location = 0) in vec2 v_uv;",
            "layout(location = 1) in vec4 v_color;",
            "layout(location = 3) in vec4 v_params_b;",
            "layout(location = 4) in vec4 v_atlas;",
            "layout(location = 5) in vec4 v_atlas_clamp;",
            "",
            "layout(location = 0) out vec4 out_color;",
            "",
            "void main() {",
            "    int base = int(v_params_b.z + 0.5) * %d;" % UNIFORM_BLOCK,
            "    vec4 v0 = v_color;",
            "    vec4 t0 = vec4(v_params_b.xy, 0.0, 0.0);",
        ]
        for r in sorted(temps):
            head.append("    vec4 r%d = vec4(0.0);" % r)
        head.append("    vec4 ocol = vec4(0.0);")
        for c in sorted(consts):
            if c in defs:
                vals = re.search(r"def c%d = ([^\n]+)" % c, p["body"]).group(1)
                comps = [glsl_float(float(x)) for x in vals.split(",")]
                head.append("    const vec4 c%d = vec4(%s);" % (c, ", ".join(comps)))
            else:
                head.append("    vec4 c%d = blocks[base + %d];" % (c, c))
        tail = ["    ocol = round(clamp(ocol, 0.0, 1.0) * 255.0) / 255.0;", "    out_color = ocol;", "}", ""]
        path = os.path.join(GLSL_DIR, "p%02d.frag" % idx)
        with open(path, "w") as fh:
            fh.write("\n".join(head + body_lines + tail))
        written.append(path)
    return written


def main():
    args = sys.argv[1:]
    work = os.path.expanduser(DEFAULT_WORK)
    if "--work" in args:
        work = os.path.expanduser(args[args.index("--work") + 1])
    if not args or not {"--rust", "--glsl"} & set(args):
        raise SystemExit(__doc__)
    passes = dye_passes(work)
    global PASS_FOR_EXPECT
    PASS_FOR_EXPECT = passes
    if "--rust" in args:
        max_reg = write_rust(passes, work)
        n = write_expect(passes)
        print("rust: %d passes, max register c%d, %d expectation lines" % (len(passes), max_reg, n))
        print("names (dye-name order):")
        for i, p in enumerate(passes):
            print("  %d %s" % (i, p["name"]))
    if "--glsl" in args:
        os.makedirs(GLSL_DIR, exist_ok=True)
        written = write_glsl(passes)
        print("glsl: wrote %d files under %s" % (len(written), os.path.relpath(GLSL_DIR, ROOT)))


if __name__ == "__main__":
    main()
