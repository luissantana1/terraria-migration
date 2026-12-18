#!/usr/bin/env python3
"""Generate rust/crates/trs_ui/src/banner_tables.rs: BannerSystem's three static tables (plan 72, 10a.6 item 3).

Source (pristine, read as plain text): pristine/Terraria/GameContent/BannerSystem.cs
  BannerToItem(int banner): an ordered if-chain. `if (banner == N) return A;`, `if (banner >= N) return A + banner - N;`, then the
      fallback `return A + banner - 1;`. The first match wins; evaluated here for banners 0..=292 in the C# order.
  NPCtoBanner(int i): `switch (i) { case N: return M; ... default: return 0; }` (one label per return).
  BannerToNPC(int i): `return i switch { N => M, ..., _ => 0 };`.

Any other shape in these three functions is an error (the generator stops rather than guess).

    tools/gen-banner-tables.py                  write the file (byte-equal on rerun)
    tools/gen-banner-tables.py --check          re-derive everything and exit 1 if the file on disk differs
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SRC = os.path.join(ROOT, "pristine", "Terraria", "GameContent", "BannerSystem.cs")
OUT = os.path.join(ROOT, "rust", "crates", "trs_ui", "src", "banner_tables.rs")
BANNERS = 293  # BannerSystem.MaxBannerTypes


def function_body(text, signature):
    start = text.index(signature)
    brace = text.index("{", start)
    depth = 0
    for i in range(brace, len(text)):
        if text[i] == "{":
            depth += 1
        elif text[i] == "}":
            depth -= 1
            if depth == 0:
                return text[brace + 1:i]
    raise SystemExit("unclosed body: " + signature)


def banner_to_item_rules(body):
    rules = []
    fallback = None
    for raw in body.splitlines():
        line = raw.strip()
        if not line or line in ("{", "}") or line.startswith("int num = 0"):
            continue
        m = re.fullmatch(r"if \(banner == (\d+)\)", line)
        if m:
            rules.append(("eq", int(m.group(1)), None))
            continue
        m = re.fullmatch(r"if \(banner >= (\d+)\)", line)
        if m:
            rules.append(("ge", int(m.group(1)), None))
            continue
        m = re.fullmatch(r"return (\d+);", line)
        if m and rules and rules[-1][2] is None:
            kind, n, _ = rules[-1]
            rules[-1] = (kind, n, ("const", int(m.group(1))))
            continue
        m = re.fullmatch(r"return (\d+) \+ banner - (\d+);", line)
        if m and rules and rules[-1][2] is None:
            kind, n, _ = rules[-1]
            rules[-1] = (kind, n, ("ramp", int(m.group(1)), int(m.group(2))))
            continue
        m = re.fullmatch(r"return (\d+) \+ banner - (\d+);", line)
        if m and fallback is None:
            fallback = (int(m.group(1)), int(m.group(2)))
            continue
        raise SystemExit("BannerToItem: unexpected line: " + line)
    if fallback is None:
        raise SystemExit("BannerToItem: no fallback return")
    for kind, n, val in rules:
        if val is None:
            raise SystemExit("BannerToItem: a condition without a return")
    return rules, fallback


def eval_banner_to_item(rules, fallback, banner):
    for kind, n, val in rules:
        hit = banner == n if kind == "eq" else banner >= n
        if hit:
            if val[0] == "const":
                return val[1]
            return val[1] + banner - val[2]
    return fallback[0] + banner - fallback[1]


def npc_to_banner_pairs(body):
    pairs = []
    pending = []
    for raw in body.splitlines():
        line = raw.strip()
        if not line or line in ("{", "}", "switch (i)", "return 0;"):
            continue
        if line == "default:":
            # A group of labels that falls through to `default: return 0;` gives no banner (not in the table).
            pending = []
            continue
        m = re.fullmatch(r"case (-?\d+):", line)
        if m:
            pending.append(int(m.group(1)))
            continue
        m = re.fullmatch(r"return (\d+);", line)
        if m and pending:
            value = int(m.group(1))
            for npc in pending:
                pairs.append((npc, value))
            pending = []
            continue
        raise SystemExit("NPCtoBanner: unexpected line: " + line)
    if pending:
        raise SystemExit("NPCtoBanner: a label without a return")
    keys = [k for k, _ in pairs]
    if len(keys) != len(set(keys)):
        raise SystemExit("NPCtoBanner: duplicate case label")
    return sorted(pairs)


def banner_to_npc_pairs(body):
    pairs = []
    for raw in body.splitlines():
        line = raw.strip().rstrip(",").strip()
        if not line or line in ("{", "}", "return i switch", "};") or line.startswith("return i switch") or line.startswith("};"):
            continue
        m = re.fullmatch(r"(\d+) => (-?\d+)", line)
        if m:
            pairs.append((int(m.group(1)), int(m.group(2))))
            continue
        if re.fullmatch(r"_ => 0", line):
            continue
        raise SystemExit("BannerToNPC: unexpected line: " + line)
    return pairs


def render(text):
    item_body = function_body(text, "public static int BannerToItem(int banner)")
    rules, fallback = banner_to_item_rules(item_body)
    item = [eval_banner_to_item(rules, fallback, b) for b in range(BANNERS)]
    npc_pairs = npc_to_banner_pairs(function_body(text, "public static int NPCtoBanner(int i)"))
    b2n_body = function_body(text, "public static int BannerToNPC(int i)")
    b2n_pairs = banner_to_npc_pairs(b2n_body)
    b2n = [0] * BANNERS
    for b, npc in b2n_pairs:
        if not 0 <= b < BANNERS:
            raise SystemExit("BannerToNPC: banner %d outside 0..%d" % (b, BANNERS - 1))
        b2n[b] = npc
    out = []
    out.append("//! GENERATED by tools/gen-banner-tables.py from pristine/Terraria/GameContent/BannerSystem.cs. Do not edit.")
    out.append("//!")
    out.append("//! Plan 72, 10a.6 item 3: the banner claim window's tables (`BannerToItem`, `NPCtoBanner`, `BannerToNPC`). Banner ids are")
    out.append("//! 0..=292 (`BannerSystem.MaxBannerTypes` 293). `BannerToItem(0)` is the fallback of the C# chain (1614), kept as it is.")
    out.append("")
    out.append("/// `BannerSystem.MaxBannerTypes`.")
    out.append("pub const BANNER_TYPES: usize = %d;" % BANNERS)
    out.append("")
    out.append("/// `BannerToItem(banner)` for banner 0..=292 (the C# if-chain, first match wins).")
    out.append("pub const BANNER_TO_ITEM: [i32; %d] = [" % BANNERS)
    for i in range(0, BANNERS, 16):
        out.append("    " + ", ".join(str(v) for v in item[i:i + 16]) + ",")
    out.append("];")
    out.append("")
    out.append("/// `BannerToNPC(banner)` for banner 0..=292; 0 where the C# switch has no arm (`_ => 0`).")
    out.append("pub const BANNER_TO_NPC: [i32; %d] = [" % BANNERS)
    for i in range(0, BANNERS, 16):
        out.append("    " + ", ".join(str(v) for v in b2n[i:i + 16]) + ",")
    out.append("];")
    out.append("")
    out.append("/// `NPCtoBanner(npc)` as (npc type, banner) pairs, sorted by npc type (the C# switch; a missing npc is banner 0).")
    out.append("pub const NPC_TO_BANNER: [(i32, i32); %d] = [" % len(npc_pairs))
    for npc, banner in npc_pairs:
        out.append("    (%d, %d)," % (npc, banner))
    out.append("];")
    out.append("")
    out.append("/// `BannerToItem(banner)`, or `None` outside 0..=292.")
    out.append("pub fn banner_to_item(banner: i32) -> Option<i32> {")
    out.append("    usize::try_from(banner).ok().and_then(|b| BANNER_TO_ITEM.get(b).copied())")
    out.append("}")
    out.append("")
    out.append("/// `BannerToNPC(banner)`: the npc type, or 0 for no banner (or one outside 0..=292).")
    out.append("pub fn banner_to_npc(banner: i32) -> i32 {")
    out.append("    usize::try_from(banner).ok().and_then(|b| BANNER_TO_NPC.get(b).copied()).unwrap_or(0)")
    out.append("}")
    out.append("")
    out.append("/// `NPCtoBanner(npc)`: the banner of an npc type, or 0 when the npc gives none.")
    out.append("pub fn npc_to_banner(npc: i32) -> i32 {")
    out.append("    NPC_TO_BANNER.binary_search_by_key(&npc, |&(n, _)| n).map(|i| NPC_TO_BANNER[i].1).unwrap_or(0)")
    out.append("}")
    out.append("")
    out.append("#[cfg(test)]")
    out.append("mod tests {")
    out.append("    use super::*;")
    out.append("")
    out.append("    #[test]")
    out.append("    fn the_chain_and_the_switches_match_the_cited_arms() {")
    out.append("        // BannerToItem: the first arm (292), a ramp (banner >= 276), the fallback (banner 1 and 0).")
    out.append("        assert_eq!(banner_to_item(292), Some(5673));")
    out.append("        assert_eq!(banner_to_item(276), Some(4965));")
    out.append("        assert_eq!(banner_to_item(1), Some(1615));")
    out.append("        assert_eq!(banner_to_item(0), Some(1614), \"the fallback at 0\");")
    out.append("        assert_eq!(banner_to_item(293), None);")
    out.append("        // BannerToNPC and NPCtoBanner: the first arm, the last arm, a middle arm and the missing arm.")
    out.append("        assert_eq!(banner_to_npc(1), 102);")
    out.append("        assert_eq!(banner_to_npc(292), 694);")
    out.append("        assert_eq!(banner_to_npc(12), 239);")
    out.append("        assert_eq!(banner_to_npc(0), 0, \"banner 0 has no arm (the _ => 0)\");")
    out.append("        assert_eq!(npc_to_banner(102), 1);")
    out.append("        assert_eq!(npc_to_banner(694), 292);")
    out.append("        assert_eq!(npc_to_banner(-1000), 0, \"no case label: the default\");")
    out.append("    }")
    out.append("")
    out.append("    #[test]")
    out.append("    fn npc_to_banner_is_the_inverse_of_banner_to_npc_where_both_exist() {")
    out.append("        for b in 1..BANNER_TYPES as i32 {")
    out.append("            let npc = banner_to_npc(b);")
    out.append("            if npc != 0 && npc_to_banner(npc) != 0 {")
    out.append("                assert_eq!(npc_to_banner(npc), b, \"banner {b} npc {npc}\");")
    out.append("            }")
    out.append("        }")
    out.append("    }")
    out.append("}")
    return "\n".join(out) + "\n"


def main(argv):
    check = "--check" in argv
    with open(SRC, encoding="utf-8") as f:
        text = f.read()
    rendered = render(text)
    if check:
        try:
            with open(OUT, encoding="utf-8") as f:
                on_disk = f.read()
        except FileNotFoundError:
            on_disk = None
        if on_disk != rendered:
            print("gen-banner-tables: %s differs from the generator output" % OUT)
            return 1
        print("gen-banner-tables: ok (%d banners, %d npc pairs)" % (BANNERS, rendered.count("\n    (")))
        return 0
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write(rendered)
    print("gen-banner-tables: wrote %s" % OUT)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
