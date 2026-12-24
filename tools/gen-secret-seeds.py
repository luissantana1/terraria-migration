#!/usr/bin/env python3
"""Generate rust/crates/terraria_rs/src/secret_seed_tables.rs: the secret seed table, the world seed options and the BCrypt
tables that `Secrets.ToSecret` uses (plan 72, 10a.8 follow-up, decision 2).

Sources (pristine, read as plain text):
  pristine/Terraria/WorldGen.cs                      class SecretSeed: `public static SecretSeed NAME = Register("KEY", SoundID.S, "CODE");`
                                                     in declaration order (= `AllSecretSeeds` order, which the seed queries walk).
  pristine/Terraria/WorldBuilding/WorldSeedOption_*.cs  ServerConfigName, SpecialSeedNames, SpecialSeedValues of each option class.
  pristine/Terraria/WorldBuilding/WorldGenerationOptions.cs  the `Register<T>()` order of the static constructor (the option list).
  pristine/BCrypt/Net/BCrypt.cs                      POrig (18 words), SOrig (1024 words), BfCryptCiphertext (6 words): the
                                                     Blowfish initial state of `CryptRaw`, used by `Secrets.ToSecret`.

Any other shape in these sources is an error (the generator stops rather than guess).

    tools/gen-secret-seeds.py                  write the file (byte-equal on rerun)
    tools/gen-secret-seeds.py --check          re-derive everything and exit 1 if the file on disk differs
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
WORLDGEN = os.path.join(ROOT, "pristine", "Terraria", "WorldGen.cs")
OPTIONS_DIR = os.path.join(ROOT, "pristine", "Terraria", "WorldBuilding")
GENOPTIONS = os.path.join(OPTIONS_DIR, "WorldGenerationOptions.cs")
BCRYPT = os.path.join(ROOT, "pristine", "BCrypt", "Net", "BCrypt.cs")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "secret_seed_tables.rs")

EXPECTED_SECRET_SEEDS = 37
EXPECTED_OPTIONS = 10


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def secret_seeds(text):
    rows = []
    pat = re.compile(r'public static SecretSeed (\w+) = Register\("([^"]+)", SoundID\.(\w+), "([A-Za-z0-9+/=]+)"\);')
    for m in pat.finditer(text):
        rows.append((m.group(1), m.group(2), m.group(3), m.group(4)))
    if len(rows) != EXPECTED_SECRET_SEEDS:
        raise SystemExit(f"gen-secret-seeds: expected {EXPECTED_SECRET_SEEDS} Register lines, found {len(rows)}")
    if len({r[3] for r in rows}) != len(rows):
        raise SystemExit("gen-secret-seeds: duplicate codes")
    return rows


def word_array(text, name, count):
    m = re.search(r"(?:private|public|internal)?\s*static readonly uint\[\] " + name + r" = new uint\[(\d+)\]\s*\{([^}]*)\}", text, re.S)
    if m is None:
        m = re.search(r"uint\[\] " + name + r" = new uint\[(\d+)\]\s*\{([^}]*)\}", text, re.S)
    if m is None:
        raise SystemExit(f"gen-secret-seeds: array {name} not found in BCrypt.cs")
    if int(m.group(1)) != count:
        raise SystemExit(f"gen-secret-seeds: {name} declares {m.group(1)} words, expected {count}")
    words = [int(x) for x in re.findall(r"(\d+)u", m.group(2))]
    if len(words) != count:
        raise SystemExit(f"gen-secret-seeds: {name} has {len(words)} literals, expected {count}")
    return words


def options(text_gen, option_dir):
    order = re.findall(r"Register<(WorldSeedOption_\w+)>\(\);", text_gen)
    if len(order) != EXPECTED_OPTIONS:
        raise SystemExit(f"gen-secret-seeds: expected {EXPECTED_OPTIONS} Register<> calls, found {len(order)}")
    out = []
    for cls in order:
        src = read(os.path.join(option_dir, cls + ".cs"))
        cm = re.search(r'ServerConfigName => (null|"([^"]*)");', src)
        if cm is None:
            raise SystemExit(f"gen-secret-seeds: {cls}: no ServerConfigName")
        config = None if cm.group(1) == "null" else cm.group(2)
        nm = re.search(r"SpecialSeedNames = new string\[(\d+)\] \{([^}]*)\};|SpecialSeedNames = new string\[0\];", src)
        if nm is None:
            raise SystemExit(f"gen-secret-seeds: {cls}: no SpecialSeedNames")
        names = re.findall(r'"([^"]*)"', nm.group(2) or "")
        if len(names) != int(nm.group(1) or 0):
            raise SystemExit(f"gen-secret-seeds: {cls}: SpecialSeedNames count mismatch")
        vm = re.search(r"SpecialSeedValues = new int\[(\d+)\] \{([^}]*)\};|SpecialSeedValues = new int\[0\];", src)
        if vm is None:
            raise SystemExit(f"gen-secret-seeds: {cls}: no SpecialSeedValues")
        values = [int(x) for x in re.findall(r"-?\d+", vm.group(2) or "")]
        if len(values) != int(vm.group(1) or 0):
            raise SystemExit(f"gen-secret-seeds: {cls}: SpecialSeedValues count mismatch")
        out.append((cls, config, names, values))
    return out


def rs_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def render():
    gen = read(WORLDGEN)
    seeds = secret_seeds(gen)
    gen_options = read(GENOPTIONS)
    opts = options(gen_options, OPTIONS_DIR)
    bc = read(BCRYPT)
    p = word_array(bc, "POrig", 18)
    s = word_array(bc, "SOrig", 1024)
    cipher = word_array(bc, "BfCryptCiphertext", 6)

    lines = []
    lines.append("// Generated by tools/gen-secret-seeds.py from pristine/Terraria/WorldGen.cs (SecretSeed), the WorldSeedOption_*")
    lines.append("// classes and WorldGenerationOptions.cs, and pristine/BCrypt/Net/BCrypt.cs. Do not edit by hand; rerun the tool.")
    lines.append("")
    lines.append("/// One `WorldGen.SecretSeed`: the field name, the `Localization` key, `SoundID` name and the hashed code (`_code`,")
    lines.append("/// base64 of `Secrets.ToSecret(plain)`), in `AllSecretSeeds` order.")
    lines.append("#[derive(Clone, Copy, Debug, PartialEq, Eq)]")
    lines.append("pub struct SecretSeedDef {")
    lines.append("    pub field: &'static str,")
    lines.append("    pub localization: &'static str,")
    lines.append("    pub sound: &'static str,")
    lines.append("    pub code: &'static str,")
    lines.append("}")
    lines.append("")
    lines.append(f"pub const SECRET_SEEDS: [SecretSeedDef; {len(seeds)}] = [")
    for field, loc, sound, code in seeds:
        lines.append(f"    SecretSeedDef {{ field: {rs_str(field)}, localization: {rs_str(loc)}, sound: {rs_str(sound)}, code: {rs_str(code)} }},")
    lines.append("];")
    lines.append("")
    lines.append("/// One `AWorldGenerationOption` in `WorldGenerationOptions` order: the class, `ServerConfigName`, `SpecialSeedNames`")
    lines.append("/// (plain text, compared after removing non a-z0-9) and `SpecialSeedValues` (compared with `TranslateSeed`).")
    lines.append("#[derive(Clone, Copy, Debug, PartialEq, Eq)]")
    lines.append("pub struct WorldSeedOptionDef {")
    lines.append("    pub class: &'static str,")
    lines.append("    pub server_config: Option<&'static str>,")
    lines.append("    pub special_names: &'static [&'static str],")
    lines.append("    pub special_values: &'static [i32],")
    lines.append("}")
    lines.append("")
    lines.append(f"pub const WORLD_SEED_OPTIONS: [WorldSeedOptionDef; {len(opts)}] = [")
    for cls, config, names, values in opts:
        cfg = "None" if config is None else f"Some({rs_str(config)})"
        ns = "&[" + ", ".join(rs_str(n) for n in names) + "]"
        vs = "&[" + ", ".join(str(v) for v in values) + "]"
        lines.append(f"    WorldSeedOptionDef {{ class: {rs_str(cls)}, server_config: {cfg}, special_names: {ns}, special_values: {vs} }},")
    lines.append("];")
    lines.append("")
    lines.append("/// `Secrets`' BCrypt salt is the base64 `fT2JQQzNMJl2NRoMbo9RjA==` (16 bytes) and the cost is 4 (both in `Secrets.cs`).")
    lines.append("/// The Blowfish initial state of `BCrypt.Net.BCrypt.CryptRaw` (`POrig`, `SOrig`, `BfCryptCiphertext`).")
    lines.append("pub const BF_P_ORIG: [u32; 18] = [")
    for i in range(0, 18, 6):
        lines.append("    " + ", ".join(f"{x}u32" for x in p[i:i + 6]) + ",")
    lines.append("];")
    lines.append("")
    lines.append("pub const BF_S_ORIG: [u32; 1024] = [")
    for i in range(0, 1024, 8):
        lines.append("    " + ", ".join(f"{x}u32" for x in s[i:i + 8]) + ",")
    lines.append("];")
    lines.append("")
    lines.append("pub const BF_CIPHERTEXT: [u32; 6] = [" + ", ".join(f"{x}u32" for x in cipher) + "];")
    lines.append("")
    return "\n".join(lines)


def main(argv):
    text = render()
    if "--check" in argv:
        try:
            on_disk = read(OUT)
        except FileNotFoundError:
            on_disk = ""
        if on_disk != text:
            print(f"gen-secret-seeds: {OUT} differs from the pristine source; rerun without --check", file=sys.stderr)
            return 1
        print("gen-secret-seeds: up to date")
        return 0
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print(f"gen-secret-seeds: wrote {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
