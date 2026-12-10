#!/usr/bin/env python3
"""Plan 69 (7g4 s1): the pass-to-body binding of PixelShader.xnb, from its fx_2_0 effect bytes.

    tools/pixel-shader-passes.py ~/.cache/xnb-shaders/work-7g1b

Inputs (outside the repo, from tools/shader-inventory.py): PixelShader_fx.fxo (the effect bytes after the D3DX preamble),
PixelShader.asm (vkd3d's disassembly), PixelShader.json (the technique's pass names), and the pristine C# registrations.

THE BINDING RULE (what the file says, three independent ways that must agree):
  1. The technique's passes are in file order (0-63). A pass lists its shader state assignments: a vertex shader (state
     operation 146) and/or a pixel shader (147), each naming an OBJECT ID (1-70) through the value the state points at.
  2. The shader bodies follow the technique as 70 records `[0][N][-1][0][0][size][bytecode, padded]`, in REVERSE object-id
     order (the first record is object 70). N is the index of the pass that uses the body: this is the `pass N` of vkd3d's
     `technique 0, pass N, state S` headers. The header number is a PASS INDEX, not an object id.
  3. The object ids printed in the disassembly's pass blocks (`PixelShader = <object id K>`).
  Object id K and pass index P differ once a vertex shader precedes (a vs takes an id of its own): ids run 1..70 for 64
  passes, so for the first 47 passes id = P + 1 and from pass 53 (MagicMissile, vs id 54, ps id 55) they drift.

  The rule the 7g3 tools used (header = object id, `dye_passes` of pixel-shader-preshaders-status.json before this stop)
  is WRONG by one for the dye passes (and for HorizonClouds): see "Negative controls" below. ArmorMartian is the clear case:
  its body defines `c0 = (0, 2, 3, 0.5)` and DyeInitializer.cs says `UseColor(0f, 2f, 3f)`; that body is header 2, the
  object id of the pass is 3.

Checks, each a hard failure:
  C1  the 64 passes and 70 bodies parse; every pass has exactly one ps record (N = pass index) and 6 passes have a vs record.
  C2  the vs-bearing pass indices of the records equal those of the technique's state assignments (6 of 6).
  C3  the object id each state names equals 70 - (the record's position in the file), for all 70 objects.
  C4  the same ids are printed by the disassembly's pass blocks (`<object id K>`), and every record's size and profile
      equal the disassembly's header (pass N, state S) of the same pass index.
  C5  the pass names of PixelShader.json equal the names in the technique, in order.
  C6  ArmorMartian's body has the def (0, 2, 3, 0.5) that DyeInitializer.cs's UseColor(0f, 2f, 3f) names.
  C7  by name against pristine (every MiscShaderData registration of DyeInitializer.cs and
      PlayerTitaniumStormBuffTextureContent.cs): each registration's pass exists; the samplers its body reads (s1, s2)
      are all images the registration sets (UseImage1/2) or the call sites' own (LensFlare: the caller sets image 1);
      the pass's vs presence equals "UseProjectionMatrix" for the MagicMissile family.
  C8  by name against pristine (the armour and hair dye registrations): every dye registration that calls UseImage(...)
      names a pass whose body reads sampler s1 (Twilight, Phase, Gel, Fog, HallowBoss, ShiftingSands, ..., 14 sites), and
      every dye pass whose body reads s1 has at least one registration that sets an image.
  Negative controls (each must FAIL, run every time): (a) the old rule, header = object id, breaks C2, C6 and C8;
  (b) shifting N by one breaks C2; (c) a wrong vs id breaks C3.

How a pass is selected by MiscShaderData.Apply (pristine ShaderData.cs / MiscShaderData.cs): `ShaderData.Apply` calls
`Shader.CurrentTechnique.Passes[_passName].Apply()` (the EffectPassCollection indexer returns the FIRST pass of that name);
MiscShaderData.Apply sets the fixed uniform set before. Duplicated names: `ArmorPlaid` (passes 19 and 21).

Writes tools/pixel-shader-passes-status.json (byte-equal on rerun).
"""
import json
import os
import re
import struct
import sys
from collections import Counter, defaultdict

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
OUT = os.path.join(ROOT, "tools", "pixel-shader-passes-status.json")
PRISTINE = os.path.join(ROOT, "pristine", "Terraria")
OP_VS, OP_PS = 146, 147
PS_TOKEN, VS_TOKEN = 0xFFFF0200, 0xFFFE0200


class Fail(Exception):
    pass


def u32(b, o):
    return struct.unpack_from("<I", b, o)[0]


def parse_effect(fxo):
    """(passes, records): passes = [(name, {op: object id})], records = [(N, profile, size, offset of bytecode)]."""
    if u32(fxo, 0) != 0xFEFF0901:
        raise Fail("not an fx_2_0 effect")
    base = 8  # offsets in the file are from byte 8
    # The technique: find its name string, then the dword that points at it, then [name][annotations][passes].
    tech = fxo.find(b"Technique1\0")
    if tech < 0:
        raise Fail("no Technique1")
    ref = fxo.find(struct.pack("<I", tech - 4 - base))
    if ref < 0:
        raise Fail("no reference to the technique name")
    name_off, annots, npass = struct.unpack_from("<3I", fxo, ref)
    if annots != 0 or npass != 64:
        raise Fail("technique header %s" % ((name_off, annots, npass),))

    def string(off):
        o = base + off
        n = u32(fxo, o)
        return fxo[o + 4:o + 4 + n].rstrip(b"\0").decode()

    if string(name_off) != "Technique1":
        raise Fail("technique name")
    pos = ref + 12
    passes = []
    for _ in range(npass):
        pname, pannots, nstates = struct.unpack_from("<3I", fxo, pos)
        if pannots != 0:
            raise Fail("pass annotations")
        pos += 12
        states = {}
        for _s in range(nstates):
            op, _idx, _type_off, value_off = struct.unpack_from("<4I", fxo, pos)
            pos += 16
            if op not in (OP_VS, OP_PS) or op in states:
                raise Fail("state operation %d" % op)
            states[op] = u32(fxo, base + value_off)
        passes.append((string(pname), states))
    # After the passes: [0][object count] then the records.
    if u32(fxo, pos) != 0 or u32(fxo, pos + 4) != 70:
        raise Fail("object count after the technique: %s" % (struct.unpack_from("<2I", fxo, pos),))
    pos += 8
    records = []
    while pos < len(fxo):
        f, n, m1, z1, z2, size = struct.unpack_from("<6I", fxo, pos)
        if (f, m1, z2) != (0, 0xFFFFFFFF, 0) or z1 not in (0, 1):
            raise Fail("record header at %d: %s" % (pos, (f, n, m1, z1, z2, size)))
        tok = u32(fxo, pos + 24)
        if tok not in (PS_TOKEN, VS_TOKEN):
            raise Fail("record bytecode token %x" % tok)
        records.append((n, "ps_2_0" if tok == PS_TOKEN else "vs_2_0", size, pos + 24))
        pos += 24 + (size + 3) // 4 * 4
    if pos != len(fxo):
        raise Fail("trailing bytes")
    return passes, records


def asm_info(asm):
    """({pass name occurrences: [(name, ps id, vs id)]}, {(pass N, state S): (size, profile)})."""
    blocks = []
    for name, body in re.findall(r"\n\s+pass (\w+)\n\s+\{\n(.*?)\n\s+\}", asm, re.S):
        ps = re.search(r"PixelShader = <object id (\d+)>", body)
        vs = re.search(r"VertexShader = <object id (\d+)>", body)
        blocks.append((name, int(ps.group(1)) if ps else None, int(vs.group(1)) if vs else None))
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


def bind(passes, records, rule="pass_index"):
    """The ps and vs record of every pass. rule 'pass_index': the record's N is the pass index (the file's rule)."""
    by_n = defaultdict(list)
    for r in records:
        by_n[r[0]].append(r)
    out = []
    for p, (_name, _states) in enumerate(passes):
        recs = by_n.get(p, [])
        ps = [r for r in recs if r[1] == "ps_2_0"]
        vs = [r for r in recs if r[1] == "vs_2_0"]
        if len(ps) != 1 or len(vs) > 1:
            raise Fail("pass %d has %d ps and %d vs records" % (p, len(ps), len(vs)))
        out.append((ps[0], vs[0] if vs else None))
    return out


def check_structure(passes, records, bound, asm_blocks, headers, names_json):
    # C1 done by bind(). C2: the vs-bearing pass indices equal those of the technique's states.
    rec_vs = sorted(p for p, (_ps, vs) in enumerate(bound) if vs)
    state_vs = sorted(p for p, (_n, st) in enumerate(passes) if OP_VS in st)
    if rec_vs != state_vs or len(rec_vs) != 6:
        raise Fail("C2: records with a vs %s vs states with a vs %s" % (rec_vs, state_vs))
    # C3: the object id each state names equals 70 - (record position in the file).
    position = {id(r): i for i, r in enumerate(records)}
    for p, (_n, st) in enumerate(passes):
        ps, vs = bound[p]
        if st[OP_PS] != 70 - position[id(ps)]:
            raise Fail("C3: pass %d ps id %d != 70 - position %d" % (p, st[OP_PS], position[id(ps)]))
        if (OP_VS in st) != (vs is not None) or (vs is not None and st[OP_VS] != 70 - position[id(vs)]):
            raise Fail("C3: pass %d vs id" % p)
    # C4: the disassembly's pass blocks and headers.
    if [b[0] for b in asm_blocks] != [n for n, _s in passes]:
        raise Fail("C4: pass block names differ from the technique")
    for p, (name, st) in enumerate(passes):
        b = asm_blocks[p]
        if b[1] != st[OP_PS] or b[2] != st.get(OP_VS):
            raise Fail("C4: pass %d (%s): printed ids %s vs file ids %s" % (p, name, b[1:], (st[OP_PS], st.get(OP_VS))))
        ps, vs = bound[p]
        # vkd3d numbers a pass's states: ps is state 0 without a vs; with a vs the vs is state 0 and the ps state 1.
        s_ps, s_vs = (1, 0) if vs else (0, None)
        if headers.get((p, s_ps)) != (ps[2], "ps_2_0"):
            raise Fail("C4: pass %d ps header %s vs record %s" % (p, headers.get((p, s_ps)), ps[2]))
        if vs and headers.get((p, s_vs)) != (vs[2], "vs_2_0"):
            raise Fail("C4: pass %d vs header" % p)
    if len(headers) != 70:
        raise Fail("C4: %d headers" % len(headers))
    # C5: names of the json.
    if names_json != [n for n, _s in passes]:
        raise Fail("C5: PixelShader.json pass names differ from the technique")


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


def dye_image_passes():
    """{pass name: number of dye registrations that call UseImage} and the set of all dye pass names, from DyeInitializer.cs."""
    src = open(os.path.join(PRISTINE, "Initializers", "DyeInitializer.cs"), encoding="utf-8").read()
    with_image, all_names = Counter(), set()
    for m in re.finditer(r'new \w*(?:Armor|Hair)\w*ShaderData\(pixelShaderRef, "(\w+)"\)\)?([^;]*);', src):
        all_names.add(m.group(1))
        if ".UseImage(" in m.group(2):
            with_image[m.group(1)] += 1
    for m in re.finditer(r'new TwilightDyeShaderData\(pixelShaderRef, "(\w+)"\)\)?([^;]*);', src):
        all_names.add(m.group(1))
        if ".UseImage(" in m.group(2):
            with_image[m.group(1)] += 1
    return with_image, all_names


def check_dye_images(passes, bodies, rule="pass_index"):
    """C8. With rule 'object_id' the body of a pass is the one under header = its object id (the old rule)."""
    with_image, names = dye_image_passes()
    if sum(with_image.values()) < 14:
        raise Fail("C8: only %d UseImage dye registrations found" % sum(with_image.values()))
    reads_s1 = {}
    for name in names:
        p = first_index(passes, name)
        h = passes[p][1][OP_PS] if rule == "object_id" else p
        reads_s1[name] = 1 in samplers_of(bodies[(h, 0)])
    bad = sorted(n for n in with_image if not reads_s1[n])
    if bad:
        raise Fail("C8: UseImage dye pass(es) whose body reads no s1: %s" % bad)
    orphan = sorted(n for n, r in reads_s1.items() if r and n not in with_image)
    if orphan:
        raise Fail("C8: dye pass(es) reading s1 that no registration gives an image: %s" % orphan)
    return {"dye_passes_with_image": dict(sorted(with_image.items())), "dye_passes_reading_s1": sorted(n for n, r in reads_s1.items() if r)}


def check_martian(passes, bound, bodies):
    """C6: ArmorMartian's body defines (0, 2, 3, 0.5): the colour DyeInitializer gives it."""
    src = open(os.path.join(PRISTINE, "Initializers", "DyeInitializer.cs"), encoding="utf-8").read()
    if "new ArmorShaderData(pixelShaderRef, \"ArmorMartian\")).UseColor(0f, 2f, 3f)" not in src:
        raise Fail("C6: DyeInitializer.cs no longer holds the Martian UseColor(0, 2, 3)")
    p = first_index(passes, "ArmorMartian")
    body = bodies[(p, 0)]
    if not re.search(r"def c\d = 0\.0+e\+00, 2\.0+e\+00, 3\.0+e\+00, 5\.0+e-01", body):
        raise Fail("C6: pass %d (ArmorMartian) has no def (0, 2, 3, 0.5)" % p)


def first_index(passes, name):
    for i, (n, _s) in enumerate(passes):
        if n == name:
            return i
    raise Fail("no pass named %s" % name)


# --- the registrations (pristine) ---------------------------------------------------------------------------------------

REG = re.compile(r'GameShaders\.Misc\["(\w+)"\]\s*=\s*new MiscShaderData\((\w+(?:\.\w+)?), "(\w+)"\)((?:\.\w+\([^;]*?\))*);')
USE = re.compile(r"\.(Use\w+)\(([^()]*(?:\([^()]*\))?[^()]*)\)")
IMG = re.compile(r'GameShaders\.Misc\["(\w+)"\]\.UseImage(\d)\("Images/Extra_" \+ \(short\)(\d+)\)')


def registrations():
    src = open(os.path.join(PRISTINE, "Initializers", "DyeInitializer.cs"), encoding="utf-8").read()
    regs = {}
    for key, effect, pas, chain in REG.findall(src):
        calls = [(m[0], m[1].strip()) for m in USE.findall(chain)]
        regs[key] = {"key": key, "effect": "ScreenShader" if "Screen" in effect else "PixelShader", "pass": pas,
                     "projection_matrix": ("UseProjectionMatrix", "doUse: true") in calls,
                     "sampler_state": next((a for c, a in calls if c == "UseSamplerState"), None),
                     "images": {}, "source": "Initializers/DyeInitializer.cs"}
    for key, n, extra in IMG.findall(src):
        regs[key]["images"][int(n)] = int(extra)
    tsrc = open(os.path.join(PRISTINE, "GameContent", "PlayerTitaniumStormBuffTextureContent.cs"), encoding="utf-8").read()
    m = re.search(r'new MiscShaderData\(Main\.PixelShaderRef, "(\w+)"\);\s*_shaderData\.UseImage1\("Images/Extra_" \+ \(short\)(\d+)\)', tsrc)
    regs["TitaniumStorm"] = {"key": "TitaniumStorm", "effect": "PixelShader", "pass": m.group(1), "projection_matrix": False,
                             "sampler_state": None, "images": {1: int(m.group(2))},
                             "source": "GameContent/PlayerTitaniumStormBuffTextureContent.cs"}
    return regs


# Images a call site sets itself (not in the registration): pristine NextHorizonRenderer.cs 383-384 sets UseImage1 (the sun
# visibility texture) before Apply for LensFlare.
# The same texture is UseImage1 of LitNature (NextNatureRenderer.cs 131).
CALLER_IMAGES = {"LensFlare": {1: "caller: Main.HorizonHelper.SunVisibilityPixelTexture (NextHorizonRenderer.cs 383)"},
                 "LitNature": {1: "caller: Main.HorizonHelper.SunVisibilityPixelTexture (NextNatureRenderer.cs 131)"}}


def samplers_of(body):
    return sorted({int(m) for m in re.findall(r"dcl_2d s(\d)", body)})


def check_registrations(regs, passes, bound, bodies):
    ps_regs = {k: r for k, r in regs.items() if r["effect"] == "PixelShader"}
    if len(regs) != 22 or len(ps_regs) != 21:
        raise Fail("C7: %d registrations (%d on PixelShader)" % (len(regs), len(ps_regs)))
    for key, r in ps_regs.items():
        p = first_index(passes, r["pass"])
        ps, vs = bound[p]
        body = bodies[(p, 1 if vs else 0)]
        sams = samplers_of(body)
        have = set(r["images"]) | set(CALLER_IMAGES.get(key, {}))
        # s0 is the drawn texture (the draw's own, or UseImage0); s1 and s2 must be images the registration or caller sets.
        missing = [s for s in sams if s >= 1 and s not in have]
        # An image above the body's highest sampler is never read: flag it (not an error).
        r["pass_index"] = p
        r["ps_samplers"] = sams
        r["has_vs"] = vs is not None
        r["images_missing_for_body"] = missing
        r["images_unread_by_body"] = sorted(s for s in r["images"] if s not in sams)
        if missing:
            raise Fail("C7: %s (pass %s, index %d): the body reads sampler(s) %s that nothing sets" % (key, r["pass"], p, missing))
        if r["projection_matrix"] and vs is None:
            raise Fail("C7: %s uses the projection matrix but its pass has no vertex shader" % key)
        if vs is not None and not r["projection_matrix"] and key not in ("HorizonClouds", "LitNature"):
            raise Fail("C7: %s: a vertex pass without UseProjectionMatrix and not a transform-matrix caller" % key)
    return ps_regs


# --- negative controls ---------------------------------------------------------------------------------------------------

def control_old_rule(passes, records, bodies):
    """(a) the rule the 7g3 tools used: the body of header N for the pass whose object id is N. Must fail C2 or C6."""
    asm_ids = []
    for p, (_n, st) in enumerate(passes):
        asm_ids.append((st[OP_PS], st.get(OP_VS)))
    # C2 under the old rule: the headers with a vs are those of the state ids' passes.
    old_vs_headers = sorted(n for n, _p in [(r[0], r) for r in records if r[1] == "vs_2_0"])
    ids_with_vs = sorted(ps_id for ps_id, vs_id in asm_ids if vs_id is not None)
    if old_vs_headers == ids_with_vs:
        return "NOT CAUGHT: the old rule's vs headers equal the vs-bearing ps ids"
    # C6 under the old rule: ArmorMartian (object id 3) would take header 3.
    martian_id = passes[first_index(passes, "ArmorMartian")][1][OP_PS]
    body = bodies[(martian_id, 0)]
    if re.search(r"def c\d = 0\.0+e\+00, 2\.0+e\+00, 3\.0+e\+00, 5\.0+e-01", body):
        return "NOT CAUGHT: header %d has the Martian def" % martian_id
    try:
        check_dye_images(passes, bodies, rule="object_id")
        return "NOT CAUGHT: the old rule passes C8"
    except Fail as e:
        c8 = str(e)
    return "caught (C8 under the old rule: %s; old rule: vs headers %s but the ps ids with a vs are %s; ArmorMartian id %d -> header %d has no (0, 2, 3, 0.5))" % (
        c8, old_vs_headers, ids_with_vs, martian_id, martian_id)


def control_shift(passes, records):
    """(b) N shifted by one. Must fail C2."""
    shifted = [((n + 1) % 64, prof, size, off) for n, prof, size, off in records]
    try:
        check_structure(passes, shifted, bind(passes, shifted), *CONTROL_CTX)
    except Fail as e:
        return "caught (%s)" % e
    return "NOT CAUGHT"


def control_vs_id(passes, records, bound):
    """(c) a wrong vs id in the technique. Must fail C3."""
    wrong = [(n, dict(st)) for n, st in passes]
    wrong[53][1][OP_VS] += 1
    try:
        check_structure(wrong, records, bound, *CONTROL_CTX)
    except Fail as e:
        return "caught (%s)" % e
    return "NOT CAUGHT"


CONTROL_CTX = None


def main():
    global CONTROL_CTX
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    work = os.path.expanduser(sys.argv[1])
    fxo = open(os.path.join(work, "PixelShader_fx.fxo"), "rb").read()
    asm = open(os.path.join(work, "PixelShader.asm"), encoding="utf-8").read()
    names_json = json.load(open(os.path.join(work, "PixelShader.json")))["techniques"][0]["pass_names"]
    passes, records = parse_effect(fxo)
    bound = bind(passes, records)
    asm_blocks, headers = asm_info(asm)
    CONTROL_CTX = (asm_blocks, headers, names_json)
    check_structure(passes, records, bound, asm_blocks, headers, names_json)
    bodies = disasm_bodies(asm)
    check_martian(passes, bound, bodies)
    dye_images = check_dye_images(passes, bodies)
    regs = registrations()
    ps_regs = check_registrations(regs, passes, bound, bodies)

    controls = {
        "old_rule_header_equals_object_id": control_old_rule(passes, records, bodies),
        "shift_pass_index_by_one": control_shift(passes, records),
        "wrong_vs_id": control_vs_id(passes, records, bound),
    }
    if any(not v.startswith("caught") for v in controls.values()):
        raise SystemExit("negative control not caught: %s" % controls)

    table = []
    firsts = {}
    for p, (name, st) in enumerate(passes):
        ps, vs = bound[p]
        firsts.setdefault(name, p)
        table.append({"index": p, "name": name, "first_of_name": firsts[name] == p,
                      "ps_object_id": st[OP_PS], "vs_object_id": st.get(OP_VS),
                      "ps_header": [p, 1 if vs else 0], "vs_header": [p, 0] if vs else None,
                      "ps_bytes": ps[2], "ps_offset": ps[3], "vs_bytes": vs[2] if vs else None, "vs_offset": vs[3] if vs else None})
    misc_names = sorted({r["pass"] for r in ps_regs.values()})
    status = {
        "effect": "PixelShader",
        "rule": "pass index N = the record's N = the `pass N` of the disassembly headers; the ps body is header (N, 1 if the pass has a vs else 0), "
                "the vs body (N, 0); the object id (technique state value) is 70 - the record's position; NOT header = object id",
        "passes": table,
        "duplicate_names": sorted(n for n, c in Counter(n for n, _s in passes).items() if c > 1),
        "misc_pass_names": misc_names,
        "misc_pass_count": len(misc_names),
        "misc_registrations": {k: {kk: vv for kk, vv in sorted(v.items())} for k, v in sorted(regs.items())},
        "caller_images": CALLER_IMAGES,
        "dye_images_check": dye_images,
        "negative_controls": controls,
        "checks": ["C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8"],
    }
    with open(OUT, "w") as fh:
        fh.write(json.dumps(status, indent=1, sort_keys=True) + "\n")
    vs_passes = [t["name"] for t in table if t["vs_object_id"]]
    print("PASS: 64 passes, 70 bodies (64 ps + 6 vs); C1-C8 hold; vertex passes %s" % vs_passes)
    print("misc passes %d (%s); registrations %d (%d on PixelShader)" % (len(misc_names), ", ".join(misc_names), len(regs), len(ps_regs)))
    for k, v in controls.items():
        print("control %s: %s" % (k, v))
    print("wrote %s" % os.path.relpath(OUT, ROOT))


if __name__ == "__main__":
    try:
        main()
    except Fail as e:
        raise SystemExit("FAIL: %s" % e)
