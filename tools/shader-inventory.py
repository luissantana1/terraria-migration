#!/usr/bin/env python3
"""Plan 69 (7g1 b): inventory of a vanilla effect XNB (PixelShader, ScreenShader, TileShader).

usage: shader-inventory.py <effect.xnb> --work <dir> --unlzx <xnb-unlzx> --vkd3d <vkd3d-compiler> [--vkd3d-lib <dir>] [--json <out>]

Steps (the route of the 2026-12 PixelShader extraction, ~/.cache/xnb-shaders/NOTES.md):
1. The XNB is decompressed by `xnb-unlzx` (an external tool, run without a shell).
2. The EffectReader payload is read (7-bit counts and names, then the uint32 length and the effect bytes), as
   scripts/extract_effect.py does.
3. The fx_2_0 part is the bytes from the version word 01 09 FF FE on: the D3DX preamble (magic 0xBCF00BCF) before it is
   dropped, because vkd3d-compiler reads the effect without it.
4. `vkd3d-compiler -x fx` writes the disassembly (work/<name>.asm).
5. The counts come from the disassembly: techniques and their passes (names), the top-level uniforms (`sampler`, `float`
   and vector/matrix declarations), and the shader profiles used (`ps_*`, `vs_*`).

Prints a JSON summary (stdout, or --json <file>). Nothing is written next to the input.
"""
import argparse
import json
import os
import re
import struct
import subprocess
import sys

FX_VERSION = b"\x01\x09\xff\xfe"  # fx_2_0 version word, little endian (0xFEFF0901)
DECL = re.compile(r"^(sampler|float\d?x?\d?|int\d?x?\d?|bool|uint|half\d?x?\d?)\s+(\w+)\s*=")
TECH = re.compile(r"^technique\s+([A-Za-z_]\w*)\s*$")  # not the state blocks "technique 0, pass 61, state 0"
PASS = re.compile(r"^\s+pass\s+(\S+)")


def read_7bit(buf, i):
    result = shift = 0
    while True:
        b = buf[i]
        i += 1
        result |= (b & 0x7F) << shift
        if not b & 0x80:
            return result, i
        shift += 7


def read_string(buf, i):
    n, i = read_7bit(buf, i)
    return buf[i:i + n].decode("utf-8"), i + n


def effect_bytes(decompressed):
    """The effect of an EffectReader payload (scripts/extract_effect.py's reading)."""
    buf = decompressed
    i = 0
    count, i = read_7bit(buf, i)
    readers = []
    for _ in range(count):
        name, i = read_string(buf, i)
        (version,) = struct.unpack_from("<i", buf, i)
        i += 4
        readers.append((name, version))
    _shared, i = read_7bit(buf, i)
    type_id, i = read_7bit(buf, i)
    reader = readers[type_id - 1][0] if type_id else ""
    if "EffectReader" not in reader:
        sys.exit("primary object is not an Effect: %r" % reader)
    (length,) = struct.unpack_from("<I", buf, i)
    i += 4
    return buf[i:i + length]


def fx_part(effect):
    at = effect.find(FX_VERSION)
    if at < 0:
        sys.exit("no fx_2_0 version word in the effect")
    return effect[at:]


def parse_asm(text):
    techniques, cur = [], None
    uniforms, profiles = [], {}
    for line in text.splitlines():
        m = TECH.match(line)
        if m:
            cur = {"name": m.group(1), "passes": []}
            techniques.append(cur)
            continue
        m = PASS.match(line)
        if m and cur is not None:
            cur["passes"].append(m.group(1))
            continue
        m = DECL.match(line)
        if m:
            uniforms.append({"type": m.group(1), "name": m.group(2)})
    for p in re.findall(r"\b(ps|vs)_(\d)_(\d)\b", text):
        key = "%s_%s_%s" % p
        profiles[key] = profiles.get(key, 0) + 1
    return {
        "techniques": [{"name": t["name"], "passes": len(t["passes"]), "pass_names": t["passes"]} for t in techniques],
        "pass_total": sum(len(t["passes"]) for t in techniques),
        "uniforms": uniforms,
        "profiles": profiles,
    }


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("xnb")
    ap.add_argument("--work", required=True)
    ap.add_argument("--unlzx", required=True)
    ap.add_argument("--vkd3d", required=True)
    ap.add_argument("--vkd3d-lib")
    ap.add_argument("--json")
    a = ap.parse_args(argv)

    name = os.path.splitext(os.path.basename(a.xnb))[0]
    os.makedirs(a.work, exist_ok=True)
    dec = os.path.join(a.work, name + ".bin")
    subprocess.run([a.unlzx, a.xnb, dec], check=True)
    with open(dec, "rb") as f:
        effect = effect_bytes(f.read())
    fx = fx_part(effect)
    fxo = os.path.join(a.work, name + "_fx.fxo")
    with open(fxo, "wb") as f:
        f.write(fx)
    env = dict(os.environ)
    if a.vkd3d_lib:
        env["LD_LIBRARY_PATH"] = a.vkd3d_lib
    asm_path = os.path.join(a.work, name + ".asm")
    with open(asm_path, "w", encoding="utf-8") as out:
        r = subprocess.run([a.vkd3d, "-x", "fx", fxo], stdout=out, stderr=subprocess.PIPE, env=env)
    if r.returncode != 0:
        sys.exit("vkd3d-compiler failed: %s" % r.stderr.decode("utf-8", "replace")[:400])
    with open(asm_path, encoding="utf-8") as f:
        summary = parse_asm(f.read())
    summary = {"file": os.path.basename(a.xnb), "effect_bytes": len(effect), "fx_bytes": len(fx),
               "asm_lines": sum(1 for _ in open(asm_path, encoding="utf-8")), **summary}
    text = json.dumps(summary, indent=1)
    if a.json:
        with open(a.json, "w", encoding="utf-8") as f:
            f.write(text + "\n")
    print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
