#!/usr/bin/env python3
"""Plan 69 (7g3 b, final): the parameter-to-register map of PixelShader.xnb, read from the fx_2_0 preshaders.

    tools/pixel-shader-preshaders.py ~/.cache/xnb-shaders/work-7g1b

Why the shader CTAB alone does not name every register: the D3DX effect compiler moves constant expressions out of the
shader into a PRESHADER, a small program that runs on the CPU when the effect parameters change. The shader's own
CTAB names only the constants the shader takes straight from a parameter (for example `uColor` at c3). The other
constant registers (c0-c2 of a pass that computes `1 - uSaturation`, say) are OUTPUTS of the preshader. Each shader
bytecode therefore carries, after its `END` token... (see below), a comment `PRES` that holds
  - its own CTAB (the preshader's inputs: effect parameter names and their preshader register),
  - `PRSI` (bookkeeping), `CLIT` (the literal pool, doubles) and `FXLC` (the preshader instructions).
Layout, as Wine's d3dx9_36 `preshader.c` (LGPL, read as the format reference) reads it:
  FXLC: dword count, then per instruction: opcode dword (bits 20-30 opcode, bit 31 scalar flag, bits 0-15 component
  count), input count, then input operands and one output operand, each [relative flag][table][offset] (3 dwords; the
  relative form adds a second register). Tables: 1 immediate (CLIT, double components), 2 const (the preshader CTAB's
  float4 registers: offset = register * 4 + component), 3 input, 4 output const (the shader's float constant registers:
  offset = register * 4 + component), 5 output bool, 6 output int, 7 temp.
This tool symbolically evaluates every instruction, so each output register component is an expression over named effect
parameters and literals. Nothing is guessed: an operand it cannot read stops the run.

Checks, each a hard failure:
  1. 70 shader objects (64 ps_2_0, 6 vs_2_0), each matched to one blob (the method of tools/pixel-shader-objects.py).
  2. Every pixel body: each constant register component it reads is a `def`, a register its own CTAB names, or a
     component its own preshader writes (zero unnamed reads). Every preshader input is named by the preshader CTAB.
  3. Every dye pass (tools/dye-table-status.json) has its pixel object, and every parameter name found is checked
     against the parameter names ArmorShaderData and the engine set (pristine/); names not found there are listed.
  4. TileShader: the same rule gives 45 of 45 (reads named by the CTAB or the preshader).

Writes tools/pixel-shader-preshaders-status.json (byte-equal on rerun).
"""
import importlib.util
import json
import math
import os
import re
import struct
import sys
from collections import defaultdict

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
OUT = os.path.join(ROOT, "tools", "pixel-shader-preshaders-status.json")
DYE_STATUS = os.path.join(ROOT, "tools", "dye-table-status.json")
PRISTINE = os.path.join(ROOT, "pristine")

_spec = importlib.util.spec_from_file_location("pso", os.path.join(ROOT, "tools", "pixel-shader-objects.py"))
pso = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pso)

OPS = {  # opcode: (mnemonic, input count)
    0x000: ("nop", 0), 0x100: ("mov", 1), 0x101: ("neg", 1), 0x103: ("rcp", 1), 0x104: ("frc", 1), 0x105: ("exp", 1),
    0x106: ("log", 1), 0x107: ("rsq", 1), 0x108: ("sin", 1), 0x109: ("cos", 1), 0x10A: ("asin", 1), 0x10B: ("acos", 1),
    0x10C: ("atan", 1), 0x200: ("min", 2), 0x201: ("max", 2), 0x202: ("lt", 2), 0x203: ("ge", 2), 0x204: ("add", 2),
    0x205: ("mul", 2), 0x206: ("atan2", 2), 0x208: ("div", 2), 0x300: ("cmp", 3), 0x500: ("dot", 2),
}
T_IMMED, T_CONST, T_INPUT, T_OCONST, T_OBCONST, T_OICONST, T_TEMP = 1, 2, 3, 4, 5, 6, 7


def comments(blob):
    """The bytecode's comment blocks: [(fourcc, payload words)] (a comment is 0xFFFE | size, fourcc, data)."""
    words = struct.unpack_from("<%dI" % (len(blob) // 4), blob, 0)
    out = []
    i = 1
    while i < len(words):
        w = words[i]
        if w & 0xFFFF == 0xFFFE:
            size = w >> 16
            out.append((words[i + 1].to_bytes(4, "little"), list(words[i + 2: i + 1 + size]), i))
            i += size + 1
        elif w == 0x0000FFFF:
            break
        else:
            i += 1
            # instruction: skip by the length field (bits 24-27), as the ps_2_0 token stream
            n = (w >> 24) & 0xF
            i += n
    return out


def comment_find(blob, name):
    """Search the comment stream, not the instruction stream, for a comment called `name` (bytes)."""
    words = struct.unpack_from("<%dI" % (len(blob) // 4), blob, 0)
    for i in range(1, len(words) - 1):
        w = words[i]
        if w & 0xFFFF == 0xFFFE and words[i + 1].to_bytes(4, "little") == name:
            size = w >> 16
            return words[i + 2: i + 1 + size]
    return None


def ctab_entries(words_or_bytes):
    """[(name, set, register, count)] from a CTAB payload given as bytes (after the 'CTAB' fourcc)."""
    b = words_or_bytes
    size, creator, version, count, cinfo, flags, target = struct.unpack_from("<7I", b, 0)
    out = []
    for n in range(count):
        noff, rset, ridx, rcnt, _res, _toff, _doff = struct.unpack_from("<IHHHHII", b, cinfo + n * 20)
        out.append((b[noff:b.index(b"\0", noff)].decode(), rset, ridx, rcnt))
    return out


def parse_preshader(blob):
    """None, or {'ctab': entries, 'literals': [double], 'instructions': [...]} of the PRES block of a bytecode."""
    pres = comment_find(blob, b"PRES")
    if pres is None:
        return None
    raw = struct.pack("<%dI" % len(pres), *pres)
    # pres[0] is the preshader version token; then nested comments (the same 0xFFFE | size layout).
    sub = {}
    i = 1
    while i < len(pres):
        w = pres[i]
        if w & 0xFFFF != 0xFFFE:
            if w == 0x0000FFFF:
                break
            raise SystemExit("unexpected token %#x in a preshader" % w)
        size = w >> 16
        sub[pres[i + 1].to_bytes(4, "little")] = pres[i + 2: i + 1 + size]
        i += size + 1
    ctab = ctab_entries(struct.pack("<%dI" % len(sub[b"CTAB"]), *sub[b"CTAB"]))
    lit = []
    if b"CLIT" in sub:
        n = sub[b"CLIT"][0]
        lit = list(struct.unpack_from("<%dd" % n, struct.pack("<%dI" % (len(sub[b"CLIT"]) - 1), *sub[b"CLIT"][1:]), 0))
    fx = sub[b"FXLC"]
    count, p = fx[0], 1
    ins = []

    def reg(p):
        rel = None
        if fx[p]:
            assert fx[p] == 1, "unknown relative flag"
            rel = (fx[p + 1], fx[p + 2])
            p += 3
        else:
            p += 1
        return (fx[p], fx[p + 1], rel), p + 2

    for _ in range(count):
        raw_op = fx[p]
        opc = (raw_op & 0x7FF00000) >> 20
        comps = raw_op & 0xFFFF
        scalar = bool(raw_op & 0x80000000)
        nin = fx[p + 1]
        p += 2
        if opc not in OPS or OPS[opc][1] != nin:
            raise SystemExit("unknown preshader opcode %#x with %d inputs" % (opc, nin))
        ins_in = []
        for _j in range(nin):
            r, p = reg(p)
            ins_in.append(r)
        out, p = reg(p)
        ins.append({"op": OPS[opc][0], "comps": comps, "scalar": scalar, "in": ins_in, "out": out})
    # The comment is padded after the last instruction (observed: dwords 0xF0F0F0F0, 0x0F0F0F0F); anything else is an error.
    assert p <= len(fx) and all(w in (0xF0F0F0F0, 0x0F0F0F0F) for w in fx[p:]), "FXLC not fully consumed: %r" % (fx[p:],)
    return {"ctab": ctab, "literals": lit, "instructions": ins}


def fmt(x):
    return repr(float(x)) if not float(x).is_integer() else str(int(x)) + ".0"


def run_preshader(ps):
    """Symbolic run: {register: {component: (expression, sorted parameter list)}} of the output float constants."""
    names = {}
    for name, rset, reg, cnt in ps["ctab"]:
        if rset != 2:
            raise SystemExit("preshader CTAB entry %s of register set %d" % (name, rset))
        for o in range(reg * 4, (reg + cnt) * 4):
            names[o] = (name, o - reg * 4)
    store = {}  # (table, offset) -> (expr, deps)

    def get(r, k, nin_scalar0):
        table, off, rel = r
        if rel is not None:
            raise SystemExit("relative addressing in a preshader is not supported")
        off = off + (0 if nin_scalar0 else k)
        if table == T_IMMED:
            v = ps["literals"][off]
            return (fmt(v), ())
        if table == T_CONST:
            if off not in names:
                raise SystemExit("preshader reads const offset %d that its CTAB does not name" % off)
            nm, c = names[off]
            return ("%s[%d]" % (nm, c), (nm,))
        if table == T_TEMP:
            if (table, off) not in store:
                raise SystemExit("preshader reads an unwritten temp offset %d" % off)
            return store[(table, off)]
        raise SystemExit("preshader reads table %d (unsupported)" % table)

    for ins in ps["instructions"]:
        op = ins["op"]
        n = ins["comps"]
        if op == "dot":
            a = [get(ins["in"][0], k, False) for k in range(n)]
            b = [get(ins["in"][1], k, False) for k in range(n)]
            e = "dot(" + ", ".join(x[0] for x in a) + "; " + ", ".join(x[0] for x in b) + ")"
            deps = tuple(sorted({d for x in a + b for d in x[1]}))
            res = [(e, deps)]
            targets = [0]
        else:
            res = []
            for k in range(n):
                args = [get(r, k, ins["scalar"] and j == 0) for j, r in enumerate(ins["in"])]
                e = "%s(%s)" % (op, ", ".join(x[0] for x in args)) if op != "mov" else args[0][0]
                res.append((e, tuple(sorted({d for x in args for d in x[1]}))))
            targets = range(n)
        t, off, rel = ins["out"]
        if rel is not None or t not in (T_TEMP, T_OCONST):
            raise SystemExit("preshader output to table %d (unsupported)" % t)
        for k, r in zip(targets, res):
            store[(t, off + k)] = r
    out = defaultdict(dict)
    for (t, off), v in store.items():
        if t == T_OCONST:
            out[off // 4][off % 4] = v
    return out


def reads_with_components(body):
    """{register: set of component indices} that a pixel body reads as constants (minus defs), mask-aware: a destination
    component i reads source swizzle position i, except the ops whose source components are fixed (dp3 3, dp4 4, dp2add
    2 + the scalar, rcp/rsq/exp/log/sincos/pow: the first swizzle component). The disassembler prints an identity
    swizzle in full and a replicated one as one letter (`c0.x`); a short swizzle repeats its last letter."""
    defs = {int(x) for x in re.findall(r"def c(\d+) =", body)}
    reads = defaultdict(set)

    def swz(sw):
        sw = sw or "xyzw"
        return (sw + sw[-1] * 4)[:4]

    for line in body.split("\n"):
        line = line.strip()
        m = re.match(r"^([a-z0-9_]+)\s+(.*)$", line)
        if not m or m.group(1) in ("def", "defi", "defb", "dcl", "ps_2_0", "vs_2_0") or m.group(1).startswith("dcl"):
            continue
        op = m.group(1).replace("_sat", "")
        ops = [x.strip() for x in m.group(2).split(", ")]
        dm = re.match(r"^[A-Za-z0-9]+(?:\.([xyzw]+))?$", ops[0])
        if not dm:
            raise SystemExit("cannot read destination of: " + line)
        mask = ["xyzw".index(ch) for ch in (dm.group(1) or "xyzw")]
        for j, src in enumerate(ops[1:]):
            sm = re.match(r"^-?(?:abs\()?c(\d+)(?:\.([xyzw]+))?\)?$", src)
            if not sm:
                if re.search(r"(^|[^a-z])c\d+", src):
                    raise SystemExit("cannot read source %r of: %s" % (src, line))
                continue
            r, sw = int(sm.group(1)), swz(sm.group(2))
            if r in defs:
                continue
            if op == "dp4":
                used = range(4)
            elif op == "dp3":
                used = range(3)
            elif op == "dp2add":
                used = range(2) if j < 2 else [0]
            elif op in ("rcp", "rsq", "exp", "log", "sincos", "pow"):
                used = [0]
            else:
                used = mask
            for i in used:
                reads[r].add("xyzw".index(sw[i]))
    return defs, {r: c for r, c in reads.items()}


def load_effect(work, name):
    asm = open(os.path.join(work, name + ".asm"), encoding="utf-8").read()
    fxo = open(os.path.join(work, name + "_fx.fxo"), "rb").read()
    headers = pso.read_headers(asm)
    sizes = {h[2] for h in headers}
    by_size = defaultdict(list)
    for b in pso.find_blobs(fxo, sizes):
        by_size[b[1]].append(b)
    return asm, headers, by_size


def analyse(blob, body):
    """Facts of one pixel body with its blob: coverage by CTAB and preshader; the preshader's outputs."""
    t = pso.read_ctab(blob) or {}
    named = {v["register"]: k for k, v in t.items() if v["set"] == pso.RS_FLOAT4}
    ranges = {}
    for k, v in t.items():
        if v["set"] == pso.RS_FLOAT4:
            for r in range(v["register"], v["register"] + v["count"]):
                ranges[r] = k
    ps = parse_preshader(blob)
    out = run_preshader(ps) if ps else {}
    defs, reads = reads_with_components(body)
    unnamed = []
    for r, comps in sorted(reads.items()):
        if r in ranges:
            continue
        missing = sorted(c for c in comps if c not in out.get(r, {}))
        if missing:
            unnamed.append((r, missing))
    return t, ranges, ps, out, defs, reads, unnamed


def match_blobs(headers, by_size):
    matched = []
    for pas, state, size, profile, body in headers:
        defs = pso.def_constants(body)
        want = [bits for regs in defs.values() for bits in regs]
        ok = [c for c in by_size[size] if pso.bits_present(c[2], want)]
        if not ok:
            raise SystemExit("pass %d state %d: no blob of size %d carries its def constants" % (pas, state, size))
        distinct = []
        for c in ok:
            if c[2] not in [d[2] for d in distinct]:
                distinct.append(c)
        if len(distinct) > 1 and profile == "ps_2_0":
            good = [c for c in distinct if not analyse(c[2], body)[6]]
            if len(good) == 1:
                distinct = good
            elif len(good) == 0:
                raise SystemExit("pass %d state %d: no candidate blob covers the body's reads" % (pas, state))
            # several fully covering candidates: accepted only if they give the same register facts
            else:
                sigs = {repr((sorted(analyse(c[2], body)[1].items()), sorted((r, sorted(comps)) for r, comps in analyse(c[2], body)[3].items()))) for c in good}
                if len(sigs) != 1:
                    raise SystemExit("pass %d state %d: ambiguous blobs with different register facts" % (pas, state))
                distinct = good[:1]
        matched.append((pas, state, size, profile, body, distinct[0]))
    return matched


def pass_names(asm):
    """{name: (ps object id, vs object id or None, pass index)} of the FIRST pass of each name (the EffectPassCollection
    indexer returns the first), and the list of (name, pass index, ps id, vs id) of every pass in technique order.

    The `pass N` of the disassembly headers (and `row["pass"]` below) is the PASS INDEX, not an object id: see
    tools/pixel-shader-passes.py (7g4 s1), which found that 7g3's dye rows used the object id as the header (off by one
    for every dye pass)."""
    m = {}
    allp = []
    for idx, (name, body) in enumerate(re.findall(r"\n\s+pass (\w+)\n\s+\{\n(.*?)\n\s+\}", asm, re.S)):
        ps = re.search(r"PixelShader = <object id (\d+)>", body)
        vs = re.search(r"VertexShader = <object id (\d+)>", body)
        if ps:
            entry = (int(ps.group(1)), int(vs.group(1)) if vs else None, idx)
            allp.append((name,) + entry)
            m.setdefault(name, entry)
    return m, allp


def effect_table(work, name):
    asm, headers, by_size = load_effect(work, name)
    matched = match_blobs(headers, by_size)
    rows = []
    unnamed_all = []
    ps_count = 0
    for pas, state, size, profile, body, (off, _s, blob) in matched:
        if profile != "ps_2_0":
            continue
        ps_count += 1
        t, ranges, ps, out, defs, reads, unnamed = analyse(blob, body)
        if unnamed:
            unnamed_all.append((pas, state, unnamed))
        regs = {}
        for r, comps in sorted(reads.items()):
            if r in ranges:
                regs[str(r)] = {"source": "ctab", "name": ranges[r]}
            else:
                regs[str(r)] = {"source": "preshader",
                                "components": {"xyzw"[c]: {"expr": out[r][c][0], "params": list(out[r][c][1])} for c in sorted(comps) if c in out[r]}}
        rows.append({
            "pass": pas, "state": state, "blob_offset": off, "blob_size": size,
            "defs": sorted(defs),
            "preshader_instructions": len(ps["instructions"]) if ps else 0,
            "preshader_inputs": sorted({n for n, _s, _r, _c in ps["ctab"]}) if ps else [],
            "registers": regs,
        })
    return asm, rows, unnamed_all, ps_count


def pristine_param_sites(wanted):
    """{name: sorted list of pristine files (relative) that hold the quoted string "name"} for the wanted names."""
    sites = defaultdict(list)
    for dirpath, _d, files in sorted(os.walk(PRISTINE)):
        for f in sorted(files):
            if f.endswith(".cs"):
                txt = open(os.path.join(dirpath, f), encoding="utf-8", errors="replace").read()
                for n in wanted:
                    if '"%s"' % n in txt:
                        sites[n].append(os.path.relpath(os.path.join(dirpath, f), PRISTINE))
    return {n: sorted(sites.get(n, [])) for n in wanted}


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    work = os.path.expanduser(sys.argv[1])

    # PixelShader
    asm, rows, unnamed, ps_count = effect_table(work, "PixelShader")
    if ps_count != 64:
        raise SystemExit("pixel bodies %d != 64" % ps_count)
    if unnamed:
        raise SystemExit("PixelShader bodies reading unnamed registers: %s" % unnamed)
    # TileShader (cross-check)
    _a, trows, tunnamed, tcount = effect_table(work, "TileShader")
    if tcount != 45 or tunnamed:
        raise SystemExit("TileShader: %d pixel bodies, unnamed %s" % (tcount, tunnamed))

    # parameter -> register -> pass
    names, all_passes = pass_names(asm)
    pass_of_index = defaultdict(list)
    for n, _ps, _vs, idx in all_passes:
        pass_of_index[idx].append(n)
    inv = defaultdict(list)
    for row in rows:
        for r, info in row["registers"].items():
            if info["source"] == "ctab":
                inv[info["name"]].append({"pass_index": row["pass"], "state": row["state"], "register": int(r), "via": "ctab"})
            else:
                for comp, d in info["components"].items():
                    for p in d["params"]:
                        inv[p].append({"pass_index": row["pass"], "state": row["state"], "register": int(r), "component": comp, "via": "preshader"})
    for p in inv:
        inv[p].sort(key=lambda e: (e["pass_index"], e["state"], e["register"], e.get("component", "")))
    dye = json.load(open(DYE_STATUS))
    dye_rows = []
    for name in sorted(dye["armor_passes"]):
        ps, vs, pidx = names[name]
        # The body of a dye pass is the one under header (pass index, state 0): dye passes have no vertex shader.
        assert vs is None, name
        match = [r for r in rows if r["pass"] == pidx and r["state"] == 0]
        assert len(match) == 1, name
        dye_rows.append({"pass": name, "pass_index": pidx, "pixel_object": ps, "vertex_object": vs,
                         "parameters": sorted({info["name"] for info in match[0]["registers"].values() if info["source"] == "ctab"} |
                                              {p for info in match[0]["registers"].values() if info["source"] == "preshader"
                                               for d in info["components"].values() for p in d["params"]})})
    all_params = sorted(inv)
    sites = pristine_param_sites(all_params)
    not_in_pristine = [p for p in all_params if not sites[p]]
    armor_sites = {p: [x for x in v if x.endswith("ArmorShaderData.cs")] for p, v in sites.items()}

    status = {
        "effect": "PixelShader",
        "pixel_bodies": ps_count,
        "pixel_bodies_unnamed_reads": 0,
        "tile_shader_pixel_bodies": tcount,
        "tile_shader_unnamed_reads": 0,
        "bodies_with_preshader": sum(1 for r in rows if r["preshader_instructions"]),
        "parameters": all_params,
        "parameters_not_found_in_pristine_strings": not_in_pristine,
        "parameter_pristine_files": sites,
        "parameters_set_by_ArmorShaderData": sorted(p for p, v in armor_sites.items() if v),
        "pass_names_by_pass_index": {str(k): v for k, v in sorted(pass_of_index.items())},
        "dye_passes": dye_rows,
        "parameter_to_registers": {k: v for k, v in sorted(inv.items())},
        "object_table": rows,
    }
    with open(OUT, "w") as fh:
        fh.write(json.dumps(status, indent=1, sort_keys=True) + "\n")
    print("PASS: PixelShader %d pixel bodies, 0 unnamed reads (%d use a preshader); TileShader %d of %d; %d parameters; "
          "%d not among pristine strings: %s; wrote %s" % (
              ps_count, status["bodies_with_preshader"], tcount, tcount, len(all_params), len(not_in_pristine), not_in_pristine,
              os.path.relpath(OUT, ROOT)))


if __name__ == "__main__":
    main()
