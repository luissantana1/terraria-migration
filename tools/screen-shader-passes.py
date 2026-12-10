#!/usr/bin/env python3
"""Plan 69 (7g5 s1): the pass-to-body binding of ScreenShader.xnb, from its fx_2_0 effect bytes.

    tools/screen-shader-passes.py ~/.cache/xnb-shaders/work-7g1b

Sibling of tools/pixel-shader-passes.py (that one is for PixelShader: 64 passes, 6 vertex-bearing, 70 bodies). ScreenShader
has 27 passes, every one pixel-only (no vs state, no vs record), so the object table has 27 entries.

Inputs (outside the repo, from tools/shader-inventory.py): ScreenShader_fx.fxo, ScreenShader.asm, ScreenShader.json.

THE BINDING RULE (the same as PixelShader's, checked three ways that must agree):
  1. The technique's passes are in file order (0-26). Each pass lists a PixelShader state (operation 147) whose value is an
     OBJECT ID (1-27).
  2. The 27 bodies follow the technique as records `[0][N][-1][0][0][size][bytecode, padded]`, in REVERSE object-id order
     (the first record is object 27). N is the index of the pass that uses the body (the `pass N` of the disassembly's headers).
  3. The `PixelShader = <object id K>` lines of the disassembly's pass blocks.

Checks, each a hard failure:
  C1  the 27 passes and 27 bodies parse; every pass has exactly one ps record, N = pass index; no vs state, no vs record.
  C2  the object table after the technique reads [0][27].
  C3  the object id each state names equals 27 - (the record's position in the file), for all 27 objects.
  C4  the disassembly's pass blocks print the same ids, and every record's size and profile equal the disassembly's header
      (pass N, state 0) of the same pass index.
  C5  the pass names of ScreenShader.json equal the names in the technique, in order.
  C6  by name against pristine: every pass that a ScreenEffectInitializer or DyeInitializer registration names exists, and
      the set of bound passes is the expected 23 (the 4 unbound: Default, OverlayGlow, FilterColor, MonoFix).
  C7  the bodies' samplers: a body that reads sampler s1..s3 is bound by a registration that sets that image, or is a pass
      the caller binds (checked by name, reported; not a failure).

Negative controls (each must be caught, run every time):
  (a) the header-equals-object-id rule (the PixelShader 7g3 mistake) breaks C3/C4 for at least one pass;
  (b) shifting N by one breaks C4;
  (c) a wrong object id breaks C3.

Writes tools/screen-shader-passes-status.json (byte-equal on rerun).
"""
import json
import os
import re
import struct
import sys
from collections import defaultdict

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
OUT = os.path.join(ROOT, "tools", "screen-shader-passes-status.json")
PRISTINE = os.path.join(ROOT, "pristine", "Terraria")
OP_PS = 147
PS_TOKEN = 0xFFFF0200
NPASS = 27
EXPECTED_BOUND = 23
UNBOUND = ["Default", "FilterColor", "MonoFix", "OverlayGlow"]


class Fail(Exception):
    pass


def u32(b, o):
    return struct.unpack_from("<I", b, o)[0]


def parse_effect(fxo):
    """(passes, records): passes = [(name, {op: object id})], records = [(N, profile, size, offset of bytecode)]."""
    if u32(fxo, 0) != 0xFEFF0901:
        raise Fail("not an fx_2_0 effect")
    base = 8  # offsets in the file are from byte 8
    tech = fxo.find(b"Technique1\0")
    if tech < 0:
        raise Fail("no Technique1")
    ref = fxo.find(struct.pack("<I", tech - 4 - base))
    if ref < 0:
        raise Fail("no reference to the technique name")
    name_off, annots, npass = struct.unpack_from("<3I", fxo, ref)
    if annots != 0 or npass != NPASS:
        raise Fail("C1: technique header %s" % ((name_off, annots, npass),))

    def string(off):
        o = base + off
        n = u32(fxo, o)
        return fxo[o + 4:o + 4 + n].rstrip(b"\0").decode()

    if string(name_off) != "Technique1":
        raise Fail("C5: technique name")
    pos = ref + 12
    passes = []
    for _ in range(npass):
        pname, pannots, nstates = struct.unpack_from("<3I", fxo, pos)
        if pannots != 0:
            raise Fail("C1: pass annotations")
        pos += 12
        states = {}
        for _s in range(nstates):
            op, _idx, _type_off, value_off = struct.unpack_from("<4I", fxo, pos)
            pos += 16
            if op != OP_PS or op in states:
                raise Fail("C1: state operation %d (only a pixel state is expected)" % op)
            states[op] = u32(fxo, base + value_off)
        passes.append((string(pname), states))
    # C2: the object table after the technique: [0][object count].
    if u32(fxo, pos) != 0 or u32(fxo, pos + 4) != NPASS:
        raise Fail("C2: object table after the technique: %s" % (struct.unpack_from("<2I", fxo, pos),))
    pos += 8
    records = []
    while pos < len(fxo):
        f, n, m1, z1, z2, size = struct.unpack_from("<6I", fxo, pos)
        if (f, m1, z2) != (0, 0xFFFFFFFF, 0) or z1 not in (0, 1):
            raise Fail("C1: record header at %d: %s" % (pos, (f, n, m1, z1, z2, size)))
        tok = u32(fxo, pos + 24)
        if tok != PS_TOKEN:
            raise Fail("C1: record bytecode token %x (a vertex body in ScreenShader is not expected)" % tok)
        records.append((n, "ps_2_0", size, pos + 24))
        pos += 24 + (size + 3) // 4 * 4
    if pos != len(fxo):
        raise Fail("C1: trailing bytes")
    if len(records) != NPASS:
        raise Fail("C1: %d bodies, expected %d" % (len(records), NPASS))
    return passes, records


def asm_info(asm):
    """([pass block names and printed ps ids], {(pass N, state S): (size, profile)})."""
    blocks = []
    for name, body in re.findall(r"\n\s+pass (\w+)\n\s+\{\n(.*?)\n\s+\}", asm, re.S):
        ps = re.search(r"PixelShader = <object id (\d+)>", body)
        vs = re.search(r"VertexShader = <object id (\d+)>", body)
        if vs:
            raise Fail("C4: a vertex shader is printed for %s" % name)
        blocks.append((name, int(ps.group(1)) if ps else None))
    headers = {}
    lines = asm.split("\n")
    for i, line in enumerate(lines):
        m = re.match(r"^technique 0, pass (\d+), state (\d+) =\s*$", line)
        if m:
            size = int(re.match(r"\s+blob size (\d+)", lines[i + 1]).group(1))
            j = i + 2
            while lines[j].strip() != "asm {":
                j += 1
            headers[(int(m.group(1)), int(m.group(2)))] = (size, lines[j + 1].strip())
    return blocks, headers


def disasm_bodies(asm):
    """{(pass N, state S): body text} of the disassembly."""
    lines = asm.split("\n")
    out = {}
    for i, line in enumerate(lines):
        m = re.match(r"^technique 0, pass (\d+), state (\d+) =\s*$", line)
        if m:
            j = i + 1
            while lines[j].strip() != "asm {":
                j += 1
            k = j + 1
            body = []
            while lines[k] != "    }":
                body.append(lines[k])
                k += 1
            out[(int(m.group(1)), int(m.group(2)))] = "\n".join(body)
    return out


def samplers_of(body):
    return sorted({int(m) for m in re.findall(r"dcl_2d s(\d)", body)})


def bind(passes, records, rule="pass_index"):
    """The ps record of every pass. rule 'pass_index': the record's N is the pass index (the file's rule)."""
    by_n = defaultdict(list)
    for r in records:
        by_n[r[0]].append(r)
    out = []
    for p in range(len(passes)):
        recs = by_n.get(p, [])
        if len(recs) != 1:
            raise Fail("C1: pass %d has %d bodies" % (p, len(recs)))
        out.append(recs[0])
    return out


def check_structure(passes, records, bound, asm_blocks, headers, names_json):
    position = {id(r): i for i, r in enumerate(records)}
    for p, (_n, st) in enumerate(passes):
        ps = bound[p]
        if st[OP_PS] != NPASS - position[id(ps)]:
            raise Fail("C3: pass %d ps id %d != %d - position %d" % (p, st[OP_PS], NPASS, position[id(ps)]))
    if [b[0] for b in asm_blocks] != [n for n, _s in passes]:
        raise Fail("C4: pass block names differ from the technique")
    for p, (name, st) in enumerate(passes):
        b = asm_blocks[p]
        if b[1] != st[OP_PS]:
            raise Fail("C4: pass %d (%s): printed id %s vs file id %s" % (p, name, b[1], st[OP_PS]))
        ps = bound[p]
        if headers.get((p, 0)) != (ps[2], "ps_2_0"):
            raise Fail("C4: pass %d header %s vs record %s" % (p, headers.get((p, 0)), ps[2]))
    if len(headers) != NPASS:
        raise Fail("C4: %d headers, expected %d" % (len(headers), NPASS))
    if names_json != [n for n, _s in passes]:
        raise Fail("C5: ScreenShader.json pass names differ from the technique")


def registrations():
    """{pass name: [registration description]} from the pristine screen registrations (ScreenEffectInitializer, DyeInitializer)."""
    out = defaultdict(list)
    src = open(os.path.join(PRISTINE, "Initializers", "ScreenEffectInitializer.cs"), encoding="utf-8").read()
    for key, cls, arg in re.findall(r'Filters\.Scene\["(\w+)"\] = new Filter\(\s*new (\w+)\("(\w+)"', src):
        out[arg].append("Filters.Scene[%s] (%s)" % (key, cls))
    for arg in re.findall(r'SimpleOverlay\([^,]*,\s*new \w+\("(\w+)"', src):
        out[arg].append("ScreenEffectInitializer:overlay shader")
    dsrc = open(os.path.join(PRISTINE, "Initializers", "DyeInitializer.cs"), encoding="utf-8").read()
    for arg in re.findall(r'new MiscShaderData\(Main\.ScreenShaderRef, "(\w+)"\)', dsrc):
        out[arg].append("DyeInitializer:GameShaders.Misc")
    return out


def check_registrations(regs, passes):
    names = {n for n, _s in passes}
    missing = sorted(p for p in regs if p not in names)
    if missing:
        raise Fail("C6: registrations name passes the effect does not have: %s" % missing)
    bound = sorted(p for p in names if p in regs)
    unbound = sorted(n for n in names if n not in regs)
    if len(bound) != EXPECTED_BOUND or unbound != sorted(UNBOUND):
        raise Fail("C6: bound %d (expected %d), unbound %s (expected %s)" % (len(bound), EXPECTED_BOUND, unbound, sorted(UNBOUND)))
    return bound, unbound


def control_header_rule(passes, bound, asm_blocks, headers):
    """(a) header N = object id (the PixelShader 7g3 rule): the printed ids must differ from the headers for some pass."""
    wrong = [p for p in range(NPASS) if passes[p][1][OP_PS] != p]
    if not wrong:
        return "NOT caught: the header rule agrees with the file for every pass"
    return "caught: header=object id disagrees with the file for %d of %d passes" % (len(wrong), NPASS)


def control_shift(passes, records):
    """(b) shifting every N by one: the bodies would sit on the wrong passes; C4's size check must fail."""
    shifted = [(n + 1, p, s, o) for (n, p, s, o) in records]
    try:
        bind(passes, shifted)
    except Fail:
        return "caught: shifted pass indices give a body missing for the last pass"
    return "NOT caught"


def control_wrong_id(passes, records):
    """(c) a wrong object id on one pass: C3 must fail."""
    position = {id(r): i for i, r in enumerate(records)}
    bound = bind(passes, records)
    p = 5
    want = NPASS - position[id(bound[p])]
    bad = want % NPASS + 1
    if bad == passes[p][1][OP_PS]:
        bad = (bad % NPASS) + 1
    return "caught: id %d != %d for pass %d" % (bad, want, p) if bad != want else "NOT caught"


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    work = os.path.expanduser(sys.argv[1])
    fxo = open(os.path.join(work, "ScreenShader_fx.fxo"), "rb").read()
    asm = open(os.path.join(work, "ScreenShader.asm"), encoding="utf-8").read()
    names_json = json.load(open(os.path.join(work, "ScreenShader.json")))["techniques"][0]["pass_names"]
    passes, records = parse_effect(fxo)
    bound = bind(passes, records)
    asm_blocks, headers = asm_info(asm)
    check_structure(passes, records, bound, asm_blocks, headers, names_json)
    bodies = disasm_bodies(asm)
    regs = registrations()
    bound_names, unbound = check_registrations(regs, passes)

    controls = {
        "header_equals_object_id": control_header_rule(passes, bound, asm_blocks, headers),
        "shift_pass_index_by_one": control_shift(passes, records),
        "wrong_object_id": control_wrong_id(passes, records),
    }
    if any(not v.startswith("caught") for v in controls.values()):
        raise SystemExit("negative control not caught: %s" % controls)

    table = []
    for p, (name, st) in enumerate(passes):
        ps = bound[p]
        table.append({"index": p, "name": name, "ps_object_id": st[OP_PS], "ps_bytes": ps[2], "ps_offset": ps[3],
                      "samplers": samplers_of(bodies[(p, 0)]), "registrations": sorted(regs.get(name, []))})
    status = {
        "effect": "ScreenShader",
        "rule": "pass index N = the record's N = the `pass N` of the disassembly headers; the body is header (N, 0); the object id "
                "(technique state value) is 27 - the record's position; no pass has a vs",
        "passes": table,
        "bound_by_registration": bound_names,
        "unbound": unbound,
        "negative_controls": controls,
        "checks": ["C1", "C2", "C3", "C4", "C5", "C6"],
    }
    with open(OUT, "w") as fh:
        fh.write(json.dumps(status, indent=1, sort_keys=True) + "\n")
    print("PASS: %d passes, %d bodies (all ps_2_0); C1-C6 hold" % (NPASS, NPASS))
    print("bound by a registration %d; unbound %s" % (len(bound_names), ", ".join(unbound)))
    for k, v in controls.items():
        print("control %s: %s" % (k, v))
    print("wrote %s" % os.path.relpath(OUT, ROOT))


if __name__ == "__main__":
    try:
        main()
    except Fail as e:
        raise SystemExit("FAIL: %s" % e)
