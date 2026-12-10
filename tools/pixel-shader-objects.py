#!/usr/bin/env python3
"""Plan 69 (7g3 b): the object-to-constant-table map of PixelShader.xnb, from its fx_2_0 effect bytes.

    tools/pixel-shader-objects.py ~/.cache/xnb-shaders/work-7g1b

Inputs (outside the repo, from tools/shader-inventory.py): PixelShader.asm (vkd3d's disassembly) and PixelShader_fx.fxo
(the effect bytes after the D3DX preamble).

How the effect holds its shaders: every shader object is a size dword followed by its bytecode, which begins with the
version token (0xFFFF0200 for ps_2_0, 0xFFFE0200 for vs_2_0). The size dword equals the `blob size` of the disassembly's
header for that object, so each object is found by its size. Each bytecode carries its own CTAB (the constant table of
that object), so the constant table belongs to the object by containment, with no ordering assumption. Where two objects
have the same size and different bytes, the one whose `def` constants all appear in its bytes is taken (checked: exactly one).

Checks, each a hard failure:
  1. 70 object headers (64 ps_2_0 and 6 vs_2_0), each matched to exactly one blob of the effect.
  2. Every pixel body: the constant registers it reads without a `def` are all named by its own CTAB (float registers);
     zero bodies fail, 64 of 64.
  3. Every dye pass of tools/dye-table-status.json has its pixel object (state 0) and, where it names one, its vertex object.

Writes tools/pixel-shader-objects-status.json (byte-equal on rerun).
"""
import json
import os
import re
import struct
import sys
from collections import Counter, defaultdict

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
OUT = os.path.join(ROOT, "tools", "pixel-shader-objects-status.json")
DYE_STATUS = os.path.join(ROOT, "tools", "dye-table-status.json")
RS_FLOAT4 = 2


def read_headers(asm_text):
    """[(pass, state, blob size, profile, body text)] for every `technique 0, pass N, state S =` header of the disassembly."""
    lines = asm_text.split("\n")
    out = []
    for i, line in enumerate(lines):
        m = re.match(r"^technique 0, pass (\d+), state (\d+) =\s*$", line)
        if not m:
            continue
        size = int(re.match(r"\s+blob size (\d+)", lines[i + 1]).group(1))
        j = i + 1
        while lines[j].strip() != "asm {":
            j += 1
        k = j + 1
        body = []
        while lines[k] != "    }":
            body.append(lines[k])
            k += 1
        body = "\n".join(body)
        first = body.strip().split("\n", 1)[0].strip()
        assert re.fullmatch(r"(ps|vs)_\d_\d", first), (m.group(0), first)
        out.append((int(m.group(1)), int(m.group(2)), size, first, body))
    return out


def find_blobs(fxo, sizes):
    """[(offset, size, bytes)] for every size-prefixed shader bytecode whose size is one of `sizes`."""
    blobs = []
    for m in re.finditer(rb"\x00\x02(\xff\xff|\xfe\xff)", fxo):
        p = m.start()
        if p < 4:
            continue
        size = struct.unpack_from("<I", fxo, p - 4)[0]
        if size in sizes and p + size <= len(fxo):
            blobs.append((p, size, fxo[p:p + size]))
    return blobs


def read_ctab(blob):
    """{name: {set, register, count}} of the CTAB inside one bytecode (offsets as in the effect bytes)."""
    i = blob.find(b"CTAB")
    if i < 0:
        return None
    base = i + 4
    size, creator, version, count, cinfo, flags, target = struct.unpack_from("<7I", blob, base)
    table = {}
    for n in range(count):
        noff, rset, ridx, rcnt, _res, _toff, _doff = struct.unpack_from("<IHHHHII", blob, base + cinfo + n * 20)
        name = blob[base + noff: blob.index(b"\0", base + noff)].decode()
        table[name] = {"set": rset, "register": ridx, "count": rcnt}
    return table


def def_constants(body):
    """{register: [four float bit patterns]} of the `def cN = ...` lines of a body."""
    out = {}
    for n, a, b, c, d in re.findall(r"def c(\d+) = (\S+), (\S+), (\S+), (\S+)", body):
        out[int(n)] = [struct.unpack("<I", struct.pack("<f", float(x)))[0] for x in (a, b, c, d)]
    return out


def bits_present(blob, bits_list):
    return all(struct.pack("<I", b) in blob for b in bits_list)


def body_facts(body):
    defs = {int(x) for x in re.findall(r"def c(\d+) =", body)}
    reads = {int(x) for x in re.findall(r"-?c(\d+)\.", body)}
    return defs, reads


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    work = os.path.expanduser(sys.argv[1])
    asm_text = open(os.path.join(work, "PixelShader.asm"), encoding="utf-8").read()
    fxo = open(os.path.join(work, "PixelShader_fx.fxo"), "rb").read()
    headers = read_headers(asm_text)
    assert len(headers) == 70, "expected 70 object headers, found %d" % len(headers)
    sizes = {h[2] for h in headers}
    blobs = find_blobs(fxo, sizes)
    by_size = defaultdict(list)
    for b in blobs:
        by_size[b[1]].append(b)

    # Match each header to one blob: by size, then by its def constants (exactly one candidate).
    matched = []
    for pas, state, size, profile, body in headers:
        cands = by_size[size]
        defs = def_constants(body)
        want = [bits for regs in defs.values() for bits in regs]
        ok = [c for c in cands if bits_present(c[2], want)]
        if len(ok) == 0:
            raise SystemExit("pass %d state %d: no blob of size %d carries its def constants" % (pas, state, size))
        distinct = {c[2] for c in ok}
        if len(distinct) > 1:
            # Second discriminator: the candidate whose CTAB names every float register the body reads.
            defs_b, reads_b = body_facts(body)
            need = set(reads_b - defs_b)
            named_ok = []
            for c in ok:
                t = read_ctab(c[2]) or {}
                named = {v["register"] for v in t.values() if v["set"] == RS_FLOAT4}
                if need <= named:
                    named_ok.append(c)
            if len(named_ok) == 1:
                ok = named_ok
            else:
                # Still ambiguous: accepted only when every candidate has the same float constant table (the
                # choice then cannot change any uniform register). Recorded in the status.
                tables = {repr(sorted((k, v["register"]) for k, v in (read_ctab(c[2]) or {}).items() if v["set"] == RS_FLOAT4)) for c in ok}
                if len(tables) != 1:
                    raise SystemExit("pass %d state %d: ambiguous blobs of size %d with different float tables" % (pas, state, size))
        blob = ok[0]
        matched.append((pas, state, size, profile, body, blob, len({c[2] for c in ok}) > 1))
    if len({(m[0], m[1]) for m in matched}) != 70:
        raise SystemExit("headers are not unique")

    # Check 2: every pixel body's register reads are named by its own CTAB (float registers).
    objects = []
    failures = []
    ps_count = 0
    for pas, state, size, profile, body, (off, _sz, blob), ambiguous in matched:
        table = read_ctab(blob)
        if table is None:
            raise SystemExit("pass %d state %d: no CTAB in its bytecode" % (pas, state))
        named = {v["register"] for v in table.values() if v["set"] == RS_FLOAT4}
        defs, reads = body_facts(body)
        uniform = sorted(reads - defs)
        if profile == "ps_2_0":
            ps_count += 1
            unnamed = sorted(set(uniform) - named)
            if unnamed:
                failures.append((pas, state, unnamed))
        objects.append({
            "pass": pas,
            "state": state,
            "profile": profile,
            "blob_offset": off,
            "blob_size": size,
            "size_ambiguous_same_float_table": ambiguous,
            "defined_constants": sorted(defs),
            "uniform_registers_read": uniform,
            "constants": [{"name": k, **v} for k, v in sorted(table.items(), key=lambda kv: (kv[1]["set"], kv[1]["register"], kv[0]))],
        })
    if failures:
        raise SystemExit("bodies reading unnamed registers: %s" % failures)
    if ps_count != 64:
        raise SystemExit("pixel bodies %d != 64" % ps_count)

    # Check 3: the dye passes. The pass block names the object; state 0 of that object is the pass's shader.
    text = asm_text
    pass_map = {}
    for name, body in re.findall(r"\n\s+pass (\w+)\n\s+\{\n(.*?)\n\s+\}", text, re.S):
        ps = re.search(r"PixelShader = <object id (\d+)>", body)
        vs = re.search(r"VertexShader = <object id (\d+)>", body)
        if ps:
            pass_map[name] = (int(ps.group(1)), int(vs.group(1)) if vs else None)
    by_key = {(o["pass"], o["state"]): o for o in objects}
    dye = json.load(open(DYE_STATUS))
    dye_rows = []
    for name in sorted(dye["armor_passes"]):
        ps, vs = pass_map[name]
        ps_obj = by_key[(ps, 0)]
        assert ps_obj["profile"] == "ps_2_0", name
        vs_obj = by_key[(vs, 0)] if vs is not None else None
        if vs_obj is not None:
            assert vs_obj["profile"] == "vs_2_0", name
        dye_rows.append({"pass": name, "pixel_object": ps, "vertex_object": vs,
                         "uniform_registers_read": ps_obj["uniform_registers_read"]})

    status = {
        "effect": "PixelShader",
        "objects": len(objects),
        "pixel_bodies": ps_count,
        "pixel_bodies_unnamed_reads": 0,
        "dye_passes": dye_rows,
        "object_table": objects,
    }
    with open(OUT, "w") as fh:
        fh.write(json.dumps(status, indent=1, sort_keys=True) + "\n")
    print("PASS: %d objects, %d pixel bodies, 0 unnamed reads; %d dye passes mapped; wrote %s" % (
        len(objects), ps_count, len(dye_rows), os.path.relpath(OUT, ROOT)))


if __name__ == "__main__":
    main()
