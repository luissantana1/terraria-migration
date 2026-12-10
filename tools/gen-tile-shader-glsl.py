#!/usr/bin/env python3
"""Generate the GLSL of the TileShader passes 0-43 from vanilla's ps_2_0 disassembly.

Platform step 7g2 slice c (plans/69-entities-dust-backgrounds-shaders.md). Each pass becomes one fragment shader,
`rust/crates/trs_render_vk/shaders/tile/pNN.frag`, built by naga in `build.rs` like the other passes. The translation is
mechanical: the same operations, in the same order, as the disassembly; `def` constants become literals; the six settings
(the uniforms c0-c5, named by the CTAB map in tools/tile-shader-status.json) come from the sprite's parameters:

    c0 leafMinHue, c1 leafMaxHue, c2 leafMinSat, c3 leafMaxSat   -> v_params.x, .y, .z, .w (location 2)
    c4 leafHueTestOffset, c5 invertSpecialGroupResult           -> v_params_b.x, .y (location 3)

The paint stage's colour input v0 is white (the target draw uses Color.White), and the output is written to an 8-bit
target (clamped, rounded), then the sprite's tint multiplies it (as `sprite.frag` does). Inputs: the atlas texel (s0 at
the texture coordinate t0 = v_uv).

    tools/gen-tile-shader-glsl.py ~/.cache/xnb-shaders/work-7g1b/TileShader.asm [--passes 0-27]

Writes the files (generated; do not edit) and prints the passes written. The generator refuses an unknown instruction.
"""
import json
import os
import re
import struct
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
OUT_DIR = os.path.join(ROOT, "rust", "crates", "trs_render_vk", "shaders", "tile")
STATUS = os.path.join(ROOT, "tools", "tile-shader-status.json")
LAST_BOUND = 43   # passes 0-43 are the paint index map's range (plan 69, 7g2 table); pass 44 is unbound in vanilla

LANE = {  # register -> the sprite parameter that carries it (see the module docstring)
    0: "v_params.x", 1: "v_params.y", 2: "v_params.z", 3: "v_params.w", 4: "v_params_b.x", 5: "v_params_b.y",
}


def f32(text):
    return struct.unpack("<f", struct.pack("<f", float(text)))[0]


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


def read_passes(asm_path):
    text = open(asm_path, encoding="utf-8").read()
    blocks = re.findall(r"technique 0, pass (\d+), state 0 =\n\s+blob size \d+\n\s+asm \{\n(.*?)\n\s+\}", text, re.S)
    return {int(i): body for i, body in blocks}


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


def swz_expr(reg, sw, neg):
    e = f"{reg}.{sw}"
    return f"-({e})" if neg else e


def translate(pass_index, body, out_lines, used):
    """Appends the statements of one pass to out_lines; records the registers it uses in `used`."""
    tmp = [0]

    def new_temp(expr):
        tmp[0] += 1
        name = f"_t{tmp[0]}"
        out_lines.append(f"    vec4 {name} = {expr};")
        return name

    def src(tok):
        reg, sw, neg = operand(tok)
        used.add(reg)
        return swz_expr(reg, sw, neg)

    def write(dst_tok, value):
        reg, mask, _ = operand(dst_tok)
        if reg == "oC0":
            target = "ocol"
        else:
            used.add(reg)
            target = reg
        letters = sorted(set(mask), key="xyzw".index)
        v = new_temp(value)
        for L in letters:
            out_lines.append(f"    {target}.{L} = {v}.{L};")

    for raw in body.split("\n"):
        line = raw.strip().rstrip(";").strip()
        if not line or line.startswith(("ps_2_0", "vs_2_0", "dcl")):
            continue
        if line.startswith("def "):
            continue
        op, _, args = line.partition(" ")
        toks = [t.strip() for t in args.split(",")] if args else []
        if op == "mov" and len(toks) == 2:
            write(toks[0], src(toks[1]))
        elif op == "mul" and len(toks) == 3:
            write(toks[0], f"({src(toks[1])}) * ({src(toks[2])})")
        elif op == "add" and len(toks) == 3:
            write(toks[0], f"({src(toks[1])}) + ({src(toks[2])})")
        elif op == "mad" and len(toks) == 4:
            write(toks[0], f"({src(toks[1])}) * ({src(toks[2])}) + ({src(toks[3])})")
        elif op == "min" and len(toks) == 3:
            write(toks[0], f"min({src(toks[1])}, {src(toks[2])})")
        elif op == "max" and len(toks) == 3:
            write(toks[0], f"max({src(toks[1])}, {src(toks[2])})")
        elif op == "abs" and len(toks) == 2:
            write(toks[0], f"abs({src(toks[1])})")
        elif op == "frc" and len(toks) == 2:
            a = new_temp(src(toks[1]))
            write(toks[0], f"{a} - floor({a})")
        elif op == "rcp" and len(toks) == 2:
            write(toks[0], f"vec4(1.0 / ({src(toks[1])}).x)")
        elif op == "cmp" and len(toks) == 4:
            a = new_temp(src(toks[1]))
            b = new_temp(src(toks[2]))
            c = new_temp(src(toks[3]))
            write(toks[0], f"vec4({a}.x >= 0.0 ? {b}.x : {c}.x, {a}.y >= 0.0 ? {b}.y : {c}.y, "
                           f"{a}.z >= 0.0 ? {b}.z : {c}.z, {a}.w >= 0.0 ? {b}.w : {c}.w)")
        elif op == "texld" and len(toks) == 3:
            sampler = toks[2].partition(".")[0]
            if sampler != "s0":
                raise SystemExit(f"pass {pass_index}: texld from {sampler}: the paint pass samples s0 only")
            coord = src(toks[1])
            dst_reg, mask, _ = operand(toks[0])
            used.add(dst_reg)
            v = new_temp(f"texture(sampler2D(atlas, atlas_sampler), ({coord}).xy)")
            for L in sorted(set(mask), key="xyzw".index):
                out_lines.append(f"    {dst_reg}.{L} = {v}.{L};")
        else:
            raise SystemExit(f"pass {pass_index}: unsupported instruction {line!r}")


def generate(pass_index, body):
    used = set()
    stmts = []
    translate(pass_index, body, stmts, used)
    # The constants the pass defines and the settings it reads, as vec4 declarations.
    decl = []
    defs = dict((int(c), [f32(x) for x in vals.split(",")]) for c, vals in re.findall(r"def c(\d+) = ([^\n]+)", body))
    reads_c = set(int(x) for x in re.findall(r"-?c(\d+)\.", body))
    for c in sorted(defs):
        v = defs[c]
        decl.append(f"    const vec4 c{c} = vec4({', '.join(glsl_float(x) for x in v)});")
    for c in sorted(reads_c - set(defs)):
        if c not in LANE:
            raise SystemExit(f"pass {pass_index}: reads c{c}, which the CTAB does not name")
        decl.append(f"    vec4 c{c} = vec4({LANE[c]});")
    regs = sorted({int(r[1:]) for r in used if re.fullmatch(r"r\d+", r)})
    reads_c = set(int(x) for x in re.findall(r"-?c(\d+)\.", body))
    for r in regs:
        decl.insert(0, f"    vec4 r{r} = vec4(0.0);")
    if "t0" in used or any("t0" in s for s in stmts):
        decl.insert(0, "    vec4 t0 = vec4(v_uv, 0.0, 0.0);")
    decl.insert(0, "    vec4 v0 = vec4(1.0);")
    reads_c = set(int(x) for x in re.findall(r"-?c(\d+)\.", body)) - set(defs)
    head = [
        "#version 450",
        f"// GENERATED by tools/gen-tile-shader-glsl.py from TileShader pass {pass_index} (object {pass_index + 1}; the",
        "// vanilla ps_2_0 disassembly). Do not edit: rerun the generator. The paint stage: the colour input is white, the",
        "// output is an 8-bit target, and the sprite's tint is applied after (sprite.frag's order).",
        "",
        "layout(set = 0, binding = 0) uniform texture2D atlas;",
        "layout(set = 0, binding = 1) uniform sampler atlas_sampler;",
        "",
        "layout(location = 0) in vec2 v_uv;",
        "layout(location = 1) in vec4 v_color;",
    ] + ([ "layout(location = 2) in vec4 v_params;" ] if reads_c & {0, 1, 2, 3} else []) + (
        [ "layout(location = 3) in vec4 v_params_b;" ] if reads_c & {4, 5} else []) + [
        "",
        "layout(location = 0) out vec4 out_color;",
        "",
        "void main() {",
    ]
    tail = [
        "    vec4 ocol = vec4(0.0);",
        "    // the pass's statements",
    ]
    end = [
        "    ocol = round(clamp(ocol, 0.0, 1.0) * 255.0) / 255.0;",
        "    out_color = ocol * v_color;",
        "}",
        "",
    ]
    return "\n".join(head + decl + tail + stmts + end)


def main():
    args = sys.argv[1:]
    if not args:
        raise SystemExit(__doc__)
    asm = args[0]
    lo, hi = 0, LAST_BOUND
    if len(args) == 3 and args[1] == "--passes":
        lo, _, hi = args[2].partition("-")
        lo, hi = int(lo), int(hi)
    status = json.load(open(STATUS, encoding="utf-8"))
    lanes = {r["register"]: r["name"] for r in status["leaf_registers"]}
    if sorted(lanes) != [0, 1, 2, 3, 4, 5]:
        raise SystemExit("tools/tile-shader-status.json does not name c0-c5")
    passes = read_passes(asm)
    os.makedirs(OUT_DIR, exist_ok=True)
    written = []
    for p in range(lo, hi + 1):
        if p not in passes:
            raise SystemExit(f"pass {p} not in {asm}")
        text = generate(p, passes[p])
        path = os.path.join(OUT_DIR, f"p{p:02d}.frag")
        tmp = path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            f.write(text)
        os.replace(tmp, path)
        written.append(p)
    print(f"wrote {len(written)} passes to {os.path.relpath(OUT_DIR, ROOT)}: {written[0]}-{written[-1]}")


if __name__ == "__main__":
    main()
