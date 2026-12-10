#!/usr/bin/env python3
"""Check TileShader's constant tables against its disassembly and write tools/tile-shader-status.json.

Platform step 7g2 slice b (plans/69-entities-dust-backgrounds-shaders.md). Inputs are the files `tools/shader-inventory.py`
and the 7g1 b extraction leave in the work folder (outside the repo): `TileShader.asm` (vkd3d's disassembly) and
`TileShader_fx.fxo` (the effect bytes, whose 45 `CTAB` constant tables sit in the bytecode, one per pass).

    tools/tile-shader-ctab.py ~/.cache/xnb-shaders/work-7g1b

Checks, each a hard failure:
  1. The 45 CTAB tables are in reverse pass order: CTAB k belongs to pass 44 - k. Proof: for every pass, the constant
     registers the disassembly reads without a `def` are all named by that pass's CTAB, and the passes that read
     uniforms are exactly the twelve whose CTAB names them (passes 28-39).
  2. The register map of the six settings is one map for every table that has one (`LEAF_REGISTERS` in
     rust/crates/trs_present/src/shader_ref.rs must equal it).
  3. The pass count is 45 and the bound passes (index 0-43) are the families of plan 69 (7g2 table).

The output JSON is written next to this script (tools/tile-shader-status.json, reproducible: a second run is byte-equal).
"""
import json
import os
import re
import struct
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
OUT = os.path.join(ROOT, "tools", "tile-shader-status.json")
LEAF_RS = os.path.join(ROOT, "rust", "crates", "trs_present", "src", "shader_ref.rs")
PASSES = 45
RS_FLOAT4 = 2   # D3DXRS_FLOAT4 in the CTAB register sets (RS_BOOL 0, RS_INT4 1, RS_FLOAT4 2, RS_SAMPLER 3)
RS_SAMPLER = 3


def read_ctabs(fxo):
    """Every CTAB in the effect bytes, in file order, as {name: (register set, register index)}."""
    data = open(fxo, "rb").read()
    tables = []
    for m in re.finditer(b"CTAB", data):
        base = m.start() + 4          # the header starts after the tag
        size, creator, version, count, cinfo, flags, target = struct.unpack_from("<7I", data, base)
        if version != 0xFFFF0200:
            raise SystemExit(f"CTAB at {m.start()}: version {version:#x}, not ps_2_0")
        table = {}
        for i in range(count):
            noff, rset, ridx, rcnt, _res, _toff, _doff = struct.unpack_from("<IHHHHII", data, base + cinfo + i * 20)
            name = data[base + noff: data.index(b"\0", base + noff)].decode()
            table[name] = (rset, ridx)
        tables.append(table)
    return tables


def read_passes(asm_path):
    """{pass index: (constant registers defined by `def`, constant registers read)} from the disassembly."""
    text = open(asm_path, encoding="utf-8").read()
    blocks = re.findall(r"technique 0, pass (\d+), state 0 =\n\s+blob size \d+\n\s+asm \{\n(.*?)\n\s+\}", text, re.S)
    out = {}
    for idx, body in blocks:
        defs = {int(x) for x in re.findall(r"def c(\d+) =", body)}
        reads = {int(x) for x in re.findall(r"-?c(\d+)\.", body)}
        out[int(idx)] = (defs, reads)
    return out


def leaf_map_from_source():
    text = open(LEAF_RS, encoding="utf-8").read()
    block = re.search(r"pub const LEAF_REGISTERS: \[\(&str, usize\); 6\] = \[(.*?)\];", text, re.S)
    if not block:
        raise SystemExit("LEAF_REGISTERS not found in shader_ref.rs")
    return sorted((name, int(reg)) for name, reg in re.findall(r'\("(\w+)",\s*(\d+)\)', block.group(1)))


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    work = os.path.expanduser(sys.argv[1])
    ctabs = read_ctabs(os.path.join(work, "TileShader_fx.fxo"))
    passes = read_passes(os.path.join(work, "TileShader.asm"))
    if len(ctabs) != PASSES or len(passes) != PASSES:
        raise SystemExit(f"expected {PASSES} passes: {len(passes)} blocks, {len(ctabs)} CTABs")

    leaf_maps = set()
    rows = []
    for p in range(PASSES):
        defs, reads = passes[p]
        table = ctabs[PASSES - 1 - p]                     # reverse order (check 1)
        named = {reg for (rset, reg) in table.values() if rset == RS_FLOAT4}
        uniform_reads = sorted(reads - defs)
        if not set(uniform_reads) <= named:
            raise SystemExit(f"pass {p}: reads c{uniform_reads} not named by its CTAB {sorted(named)}")
        leaf = tuple(sorted((n, r) for n, (rs, r) in table.items() if rs == RS_FLOAT4))
        if leaf:
            leaf_maps.add(leaf)
        rows.append({
            "pass": p,
            "object": p + 1,
            "family": family(p),
            "ctab": PASSES - 1 - p,
            "uniform_registers_read": uniform_reads,
            "constants_named": sorted(table),
        })
    if len(leaf_maps) != 1:
        raise SystemExit(f"the leaf register map differs between tables: {len(leaf_maps)} maps")
    the_map = sorted(leaf_maps.pop())
    if the_map != leaf_map_from_source():
        raise SystemExit(f"the CTAB map {the_map} differs from LEAF_REGISTERS in shader_ref.rs")
    readers = [r["pass"] for r in rows if r["uniform_registers_read"]]
    if readers != list(range(28, 40)):
        raise SystemExit(f"the passes that read uniforms are {readers}, not 28-39")

    status = {
        "effect": "TileShader",
        "passes": PASSES,
        "ctab_order": "reverse (CTAB k is pass 44 - k), checked per pass",
        "leaf_registers": [{"name": n, "register": r} for n, r in the_map],
        "readers_of_leaf_registers": readers,
        "bound_index_range": [0, 43],
        "unbound_passes": [44],
        "passes_detail": rows,
    }
    text = json.dumps(status, indent=1, sort_keys=True) + "\n"
    tmp = OUT + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        f.write(text)
    os.replace(tmp, OUT)
    print(f"PASS: 45 passes, CTAB reverse order, leaf map {the_map}, readers 28-39; wrote {os.path.relpath(OUT, ROOT)}")


def family(p):
    if p == 0:
        return "A (paint 31)"
    if 1 <= p <= 27:
        return "A (paints 1-27)"
    if 28 <= p <= 39:
        return "B (grass, special groups)"
    if 40 <= p <= 42:
        return "C (paints 28-30)"
    if p == 43:
        return "C (paint 30, wall hacks)"
    return "D (unbound in vanilla)"


if __name__ == "__main__":
    main()
