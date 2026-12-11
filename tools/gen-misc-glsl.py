#!/usr/bin/env python3
"""Generate the 16 misc passes of vanilla's PixelShader (plan 69, 7g4 s2): the passes the 22 MiscShaderData registrations use.

    tools/gen-misc-glsl.py [--rust] [--glsl] [--work ~/.cache/xnb-shaders/work-7g1b]

The pass-to-body binding is the one of tools/pixel-shader-passes.py (7g4 s1): the pass's pixel body is the disassembly's
header (pass index, state 1 if the pass has a vertex shader else 0), the vertex body (pass index, state 0). The registers
and preshaders are those of tools/pixel-shader-preshaders-status.json (rows keyed by pass index).

--rust writes (generated; do not edit):
  rust/crates/trs_present/src/misc_program.rs          the 16 bodies as `DyePass` records (the same struct as the dye passes),
                                                       in name order (the order of `trs_render::shaders::MISC_PASS_NAMES`),
                                                       plus MISC_VERTEX_STAGE and the sampler masks
  rust/crates/trs_present/tests/data/misc_preshader_expect.txt   the preshader fixture of the 16 passes
--glsl writes rust/crates/trs_render_vk/shaders/misc/mNN.frag (NN = the index in name order), vs_a.vert and vs_b.vert (the
two vertex-shader bodies of the 6 vertex passes, translated) and vs_sprite.vert (XNA SpriteBatch's own vertex stage, for the
passes that have no vertex shader of their own).

Nothing is guessed: an unknown instruction, operand, preshader op or table stops the run, and a vertex body that is not one of
the two known shapes stops it.
"""
import importlib.util
import json
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
TOOLS = os.path.join(ROOT, "tools")
RUST_DATA = os.path.join(ROOT, "rust", "crates", "trs_present", "src", "misc_program.rs")
EXPECT = os.path.join(ROOT, "rust", "crates", "trs_present", "tests", "data", "misc_preshader_expect.txt")
GLSL_DIR = os.path.join(ROOT, "rust", "crates", "trs_render_vk", "shaders", "misc")
DEFAULT_WORK = "~/.cache/xnb-shaders/work-7g1b"
BLOCK_VEC4 = 24   # per draw: c0-c15, MatrixTransform columns (c16-c19), flags, atlas rect, atlas clamp, spare

# The vertex body shapes (the disassembly's lines after `vs_2_0` and the dcl lines).
VS_COMMON = ["dp4 oPos.x, v0.xyzw, c16.xyzw", "dp4 oPos.y, v0.xyzw, c17.xyzw", "dp4 oPos.z, v0.xyzw, c18.xyzw",
             "dp4 oPos.w, v0.xyzw, c19.xyzw", "mov oD0.xyzw, v1.xyzw"]
VS_A = VS_COMMON + ["mov oT0.xyz, v2.xyzw"]                       # the strip drawers: texcoord Vector3
VS_B = VS_COMMON + ["mov oT0.xy, v2.xyzw", "mov oT1.xy, v0.xyzw"]  # HorizonClouds and LitNature: texcoord Vector2, t1 = position


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


dye = load_module("dye", os.path.join(TOOLS, "gen-dye-glsl.py"))
pre = load_module("pre", os.path.join(TOOLS, "pixel-shader-preshaders.py"))


def misc_passes(work):
    status = json.load(open(os.path.join(TOOLS, "pixel-shader-preshaders-status.json")))
    table = json.load(open(os.path.join(TOOLS, "pixel-shader-passes-status.json")))
    rows = {(r["pass"], r["state"]): r for r in status["object_table"]}
    asm, headers, by_size = pre.load_effect(work, "PixelShader")
    matched = pre.match_blobs(headers, by_size)
    out = []
    for name in sorted(table["misc_pass_names"]):
        t = next(x for x in table["passes"] if x["name"] == name and x["first_of_name"])
        idx = t["index"]
        st = 1 if t["vs_object_id"] else 0
        hit = [m for m in matched if m[0] == idx and m[1] == st]
        if len(hit) != 1 or hit[0][3] != "ps_2_0":
            raise SystemExit("%s: pass %d state %d is not exactly one ps body" % (name, idx, st))
        body, blob = hit[0][4], hit[0][5][2]
        row = rows[(idx, st)]
        uniforms = []
        for reg, info in sorted(row["registers"].items(), key=lambda kv: int(kv[0])):
            if info["source"] == "ctab":
                if info["name"] not in dye.PARAMS:
                    raise SystemExit("%s: unknown parameter %s" % (name, info["name"]))
                uniforms.append((int(reg), info["name"]))
        vs_text = None
        flavor = 0
        if st:
            vhit = [m for m in matched if m[0] == idx and m[1] == 0 and m[3] == "vs_2_0"]
            if len(vhit) != 1:
                raise SystemExit("%s: vertex body" % name)
            lines = [l.strip() for l in vhit[0][4].split("\n") if l.strip()]
            core = [l for l in lines if not l.startswith(("vs_2_0", "dcl"))]
            decls = [l for l in lines if l.startswith("dcl")]
            if decls != ["dcl_position0 v0", "dcl_color v1", "dcl_texcoord0 v2"]:
                raise SystemExit("%s: vertex declarations %s" % (name, decls))
            flavor = 1 if core == VS_A else 2 if core == VS_B else 0
            if not flavor:
                raise SystemExit("%s: a vertex body of an unknown shape: %s" % (name, core))
            vs_text = core
        out.append({"name": name, "object": t["ps_object_id"], "pass_index": idx, "body": body, "uniforms": uniforms,
                    "pre": pre.parse_preshader(blob), "vertex_stage": flavor,
                    "expr": {int(r): info["components"] for r, info in row["registers"].items() if info["source"] == "preshader"},
                    "samplers": dye_samplers(body), "reads_t1": bool(re.search(r"\bt1\b", body))})
    return out


def dye_samplers(body):
    return sorted(int(m) for m in re.findall(r"dcl_2d s(\d)", body))


PRELUDE = """layout(set = 0, binding = 0) uniform texture2D atlas;
layout(set = 0, binding = 1) uniform sampler atlas_sampler;
layout(std430, set = 1, binding = 0) readonly buffer MiscBlocks { vec4 blocks[]; };
layout(set = 1, binding = 1) uniform texture2D image0;
layout(set = 1, binding = 2) uniform texture2D image1;
layout(set = 1, binding = 3) uniform texture2D image2;
layout(set = 1, binding = 4) uniform sampler samp_linear_wrap;
layout(set = 1, binding = 5) uniform sampler samp_linear_clamp;
layout(set = 1, binding = 6) uniform sampler samp_point_wrap;
layout(set = 1, binding = 7) uniform sampler samp_point_clamp;
layout(push_constant) uniform Push {
    vec2 viewport;      // drawable size in pixels (the sprite vertex stage)
    uint block;         // the draw's block: blocks[block * 24 + k]
    uint spare;
} push;
"""

SAMPLE_FUNCS = """
// The sampler state of the draw (block flags.x): 0 LinearWrap (MiscShaderData's default), 1 LinearClamp (StardewValleyFade),
// 2 PointWrap, 3 PointClamp (the check's exact mode). textureLod: no derivatives, so the mode may differ between draws.
vec4 sample_image(texture2D img, vec2 c, int mode) {
    if (mode == 0) return textureLod(sampler2D(img, samp_linear_wrap), c, 0.0);
    if (mode == 1) return textureLod(sampler2D(img, samp_linear_clamp), c, 0.0);
    if (mode == 2) return textureLod(sampler2D(img, samp_point_wrap), c, 0.0);
    return textureLod(sampler2D(img, samp_point_clamp), c, 0.0);
}
"""


def fragment(p):
    defs = {int(x) for x in re.findall(r"def c(\d+) =", p["body"])}
    texcoords = ("t0", "t1") if p["reads_t1"] else ("t0",)

    def texld(sampler, coord):
        return "sample%d((%s).xy)" % (sampler, coord)

    body_lines, temps, consts, _has_s1 = dye.translate(p["name"], p["body"], defs, None, texld=texld, texcoords=texcoords)
    uniform_regs = {r for r, _n in p["uniforms"]} | set(p["expr"].keys())
    for c in consts:
        if c not in defs and c not in uniform_regs:
            raise SystemExit("%s: c%d read but neither a def nor a uniform" % (p["name"], c))
        if c not in defs and c >= 16:
            raise SystemExit("%s: uniform c%d beyond the block" % (p["name"], c))
    head = [
        "#version 450",
        "// GENERATED by tools/gen-misc-glsl.py from vanilla PixelShader pass %s (pass %d, object %d; the ps_2_0 disassembly and its" % (p["name"], p["pass_index"], p["object"]),
        "// preshader). Do not edit: rerun the generator. v0 is the vertex colour, t0 the texcoord (xyz as the vertex stage gives it),",
        "// t1 the vertex position (HorizonClouds, LitNature). The constant registers come from the draw's block (blocks[push.block * 24 + N]);",
        "// s0 is the atlas texture (block flags.y = 1: origin and size in the block, as sprite_dye.vert) or image0; s1 and s2 are image1, image2.",
        "",
        PRELUDE,
        "layout(location = 0) in vec4 v_color;",
        "layout(location = 1) in vec3 v_t0;",
        "layout(location = 2) in vec2 v_t1;",
        "",
        "layout(location = 0) out vec4 out_color;",
        SAMPLE_FUNCS,
        "// s0: the atlas texture of a sprite-like draw, or image0.",
        "vec4 sample0(vec2 c) {",
        "    int base = int(push.block) * %d;" % BLOCK_VEC4,
        "    if (blocks[base + 20].y > 0.5) {",
        "        vec4 o = blocks[base + 21];",
        "        vec4 k = blocks[base + 22];",
        "        return textureLod(sampler2D(atlas, atlas_sampler), clamp(o.xy + c * o.zw, k.xy, k.zw), 0.0);",
        "    }",
        "    return sample_image(image0, c, int(blocks[base + 20].x + 0.5));",
        "}",
        "vec4 sample1(vec2 c) { return sample_image(image1, c, int(blocks[int(push.block) * %d + 20].x + 0.5)); }" % BLOCK_VEC4,
        "vec4 sample2(vec2 c) { return sample_image(image2, c, int(blocks[int(push.block) * %d + 20].x + 0.5)); }" % BLOCK_VEC4,
        "",
        "void main() {",
        "    int base = int(push.block) * %d;" % BLOCK_VEC4,
        "    vec4 v0 = v_color;",
        "    vec4 t0 = vec4(v_t0, 0.0);",
        "    vec4 t1 = vec4(v_t1, 0.0, 0.0);",
    ]
    for r in sorted(temps):
        head.append("    vec4 r%d = vec4(0.0);" % r)
    head.append("    vec4 ocol = vec4(0.0);")
    for c in sorted(consts):
        if c in defs:
            vals = re.search(r"def c%d = ([^\n]+)" % c, p["body"]).group(1)
            comps = [dye.glsl_float(float(x)) for x in vals.split(",")]
            head.append("    const vec4 c%d = vec4(%s);" % (c, ", ".join(comps)))
        else:
            head.append("    vec4 c%d = blocks[base + %d];" % (c, c))
    tail = ["    ocol = round(clamp(ocol, 0.0, 1.0) * 255.0) / 255.0;", "    out_color = ocol;", "}", ""]
    return "\n".join(head + body_lines + tail)


VERT_COMMON = """layout(location = 0) in vec3 a_pos;     // MiscVertex.position (a strip's Vector2 position has z = 0)
layout(location = 1) in vec4 a_color;   // MiscVertex.color, unorm8x4 (XNA's Color vertex element)
layout(location = 2) in vec3 a_uv;      // MiscVertex.uv (a strip's texcoord is a Vector3; a sprite's has z = 0)

layout(location = 0) out vec4 v_color;
layout(location = 1) out vec3 v_t0;
layout(location = 2) out vec2 v_t1;
"""


def vertex(kind):
    head = ["#version 450"]
    if kind == "sprite":
        head += [
            "// GENERATED by tools/gen-misc-glsl.py. The vertex stage of the misc passes that have no vertex shader of their own: XNA",
            "// SpriteBatch's SpriteEffect, reduced to what the port needs: pixels (the drawable's, origin top left) to clip space as",
            "// sprite.vert does (Vulkan clip y is down, so no flip), t0 = the texcoord, v0 = the colour.",
            "",
            PRELUDE,
            VERT_COMMON,
            "void main() {",
            "    vec2 ndc = a_pos.xy / push.viewport * 2.0 - 1.0;",
            "    if (push.spare != 0u) ndc.y = -ndc.y;  // the flipped view (gravDir not 1): the mirror in clip space (L3 part E)",
            "    gl_Position = vec4(ndc, 0.0, 1.0);",
            "    v_color = a_color;",
            "    v_t0 = a_uv;",
            "    v_t1 = a_pos.xy;",
            "}",
            "",
        ]
    else:
        shape = VS_A if kind == "a" else VS_B
        head += [
            "// GENERATED by tools/gen-misc-glsl.py from the vs_2_0 body of the passes %s:" % ("MagicMissile, FinalFractalVertex, Aurora, StormLightning" if kind == "a" else "HorizonClouds, LitNature"),
            "//   " + "; ".join(shape),
            "// v0 = (position, 1) (a Vector2 position has z = 0), v1 the colour, v2 the texcoord. c16-c19 are the columns of",
            "// MatrixTransform (D3DXPC_MATRIX_COLUMNS: register i is the i-th column of XNA's Matrix, so oPos.x = dot(v0, c16)).",
            "// The block holds them as blocks[block * 24 + 16 .. 19]. Vulkan's clip y is down and D3D's is up: y is negated.",
            "",
            PRELUDE,
            VERT_COMMON,
            "void main() {",
            "    int base = int(push.block) * %d;" % BLOCK_VEC4,
            "    vec4 v0 = vec4(a_pos, 1.0);",
            "    vec4 c16 = blocks[base + 16];",
            "    vec4 c17 = blocks[base + 17];",
            "    vec4 c18 = blocks[base + 18];",
            "    vec4 c19 = blocks[base + 19];",
            "    vec4 o = vec4(dot(v0, c16), dot(v0, c17), dot(v0, c18), dot(v0, c19));",
            "    float sy = (push.spare != 0u) ? o.y : -o.y;  // the flipped view (gravDir not 1) mirrors clip y (L3 part E)",
            "    gl_Position = vec4(o.x, sy, o.z, o.w);",
            "    v_color = a_color;",
        ]
        if kind == "a":
            head += ["    v_t0 = a_uv;", "    v_t1 = vec2(0.0);"]
        else:
            head += ["    v_t0 = vec3(a_uv.xy, 0.0);", "    v_t1 = v0.xy;"]
        head += ["}", ""]
    return "\n".join(head)


def write_extra_rust(passes):
    lines = ["",
             "/// The vertex stage of each pass (`vertex_stage` of tools/gen-misc-glsl.py): 0 the sprite stage (no vertex shader of its own),",
             "/// 1 the strip stage (`vs_a.vert`: texcoord Vector3), 2 the sprite-vertex stage with its own matrix (`vs_b.vert`: texcoord",
             "/// Vector2, t1 = the position).",
             "pub static MISC_VERTEX_STAGE: [u8; %d] = [%s];" % (len(passes), ", ".join(str(p["vertex_stage"]) for p in passes)),
             "/// Bit k set: the pass reads sampler k (s0 the draw's texture or image0, s1 image1, s2 image2).",
             "pub static MISC_SAMPLER_MASK: [u8; %d] = [%s];" % (len(passes), ", ".join(str(sum(1 << s for s in p["samplers"])) for p in passes)),
             "/// The pass reads t1 (the vertex position).",
             "pub static MISC_READS_T1: [bool; %d] = [%s];" % (len(passes), ", ".join("true" if p["reads_t1"] else "false" for p in passes)),
             ""]
    with open(RUST_DATA, "a") as fh:
        fh.write("\n".join(lines))


STAGES = os.path.join(ROOT, "rust", "crates", "trs_render_vk", "src", "misc_stages.rs")


def write_stages(passes):
    lines = ["//! GENERATED by tools/gen-misc-glsl.py (plan 69, 7g4 s2): the vertex stage of each misc pass (the same table as",
             "//! `trs_present::misc_program::MISC_VERTEX_STAGE`, which a test in tests/misc_gpu.rs compares): 0 the sprite stage",
             "//! (`vs_sprite.vert`), 1 the strip stage (`vs_a.vert`), 2 the sprite-vertex stage with its own matrix (`vs_b.vert`).",
             "",
             "pub(crate) static VERTEX_STAGE: [u8; %d] = [%s];" % (len(passes), ", ".join(str(p["vertex_stage"]) for p in passes)),
             ""]
    with open(STAGES, "w") as fh:
        fh.write("\n".join(lines))


def main():
    args = sys.argv[1:]
    work = os.path.expanduser(DEFAULT_WORK)
    if "--work" in args:
        work = os.path.expanduser(args[args.index("--work") + 1])
    if not {"--rust", "--glsl"} & set(args):
        raise SystemExit(__doc__)
    passes = misc_passes(work)
    if len(passes) != 16:
        raise SystemExit("%d misc passes, expected 16" % len(passes))
    if "--rust" in args:
        title = ["//! Plan 69, 7g4 s2: the 16 misc passes of vanilla's `PixelShader.xnb` (the passes of the 22 `MiscShaderData`",
                 "//! registrations), GENERATED by tools/gen-misc-glsl.py from the disassembly and the FXLC preshaders (do not edit by",
                 "//! hand). Passes are in name order, the order of `trs_render::shaders::MISC_PASS_NAMES`. The same record as the dye",
                 "//! passes (`DyePass`), so `dye_draw::dye_block` evaluates the preshader."]
        max_reg = dye.write_rust(passes, work, path=RUST_DATA, array="MISC_PASSES", title=title)
        write_extra_rust(passes)
        write_stages(passes)
        n = dye.write_expect(passes, path=EXPECT, label="misc", seed=7004)
        print("rust: %d passes, max register c%d, %d expectation lines" % (len(passes), max_reg, n))
        for i, p in enumerate(passes):
            print("  %2d %-22s pass %2d object %2d vertex stage %d samplers %s%s" % (
                i, p["name"], p["pass_index"], p["object"], p["vertex_stage"], p["samplers"], " t1" if p["reads_t1"] else ""))
    if "--glsl" in args:
        os.makedirs(GLSL_DIR, exist_ok=True)
        for i, p in enumerate(passes):
            with open(os.path.join(GLSL_DIR, "m%02d.frag" % i), "w") as fh:
                fh.write(fragment(p))
        for kind, name in (("sprite", "vs_sprite.vert"), ("a", "vs_a.vert"), ("b", "vs_b.vert")):
            with open(os.path.join(GLSL_DIR, name), "w") as fh:
                fh.write(vertex(kind))
        print("glsl: wrote %d fragment and 3 vertex files under %s" % (len(passes), os.path.relpath(GLSL_DIR, ROOT)))


if __name__ == "__main__":
    main()
