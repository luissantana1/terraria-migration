#!/usr/bin/env python3
"""What a compiler or the game's loader refused, written down so that the next try leaves out just that. Ends with 0 when there is something to leave out.
  settle.py code FOLDER CARGO.LOG REFUSED.TSV
  settle.py names - CHECK.LOG STRANGE.TSV
  settle.py content FOLDER CHECK.LOG UNWANTED.TSV"""
import functools, glob, re, sys
what, place, log, out = sys.argv[1:]
new = []
if what == "code":
    read = functools.cache(lambda f: open(f"{place}/{f}").read().split("\n")); bad = {}
    for l in open(log):
        m = re.match(r"src/(\w+\.rs):(\d+):\d+: error(?:\[\w+\])?: (.*)", l)
        if not m: continue
        lines = read(m[1]); n = int(m[2]) - 1
        while n >= 0 and not re.match(r"fn \w+\(", lines[n]) and not lines[n].startswith("pub extern"): n -= 1
        # Of the list of what is called first, the one the mistake is in.
        f = re.match(r"(\w+)\(.*\);$", lines[int(m[2]) - 1]) if n >= 0 and lines[n].startswith("fn awake(") else re.match(r"fn (\w+)\(", lines[n]) if n >= 0 else None
        # In what the translator itself puts around: the translated method that is called in that line, else in one of the next.
        own = {k[1] for k in (re.match(r"fn (\w+)\(", x) for x in lines) if k}
        f = f or next((x for x in re.finditer(r"\b([a-z]\w+)\(", lines[int(m[2]) - 1]) if x[1] in own), None)
        f = f or next((x for x in (re.search(r"\b([a-z]\w+)\((?:Player|Npc|Projectile)\(", k) for k in lines[n + 1:n + 6]) if x), None)
        if f: bad.setdefault(f[1], m[3])
    new = [f"{k}\t{v}\n" for k, v in bad.items()]
elif what == "names":
    new = sorted({m[1] + "\n" for l in open(log) if (m := re.search(r'MISTAKE.*nobody knows "([^"]+)"', l))})
else:
    # The files are put right at once too, so that the mod is read again only when all is found.
    def leave_out(file, text, field, why):
        esc = lambda t: t.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t")
        new.append(f"{esc(text)}\t{field}\t{why}\n")
        less = "".join(l for l in text.splitlines(True) if not l.startswith(field + " = ")) if field else ""
        all_ = open(file).read(); assert text in all_
        open(file, "w").write(all_.replace(text, less))
    def blocks(file): return [t.rstrip("\n") + "\n" for t in re.split(r"(?m)^(?=\[\[)", open(file).read())[1:]]
    for l in open(log):
        # Something names a thing that was left out before: that value goes, or the whole entry when it is nothing without it.
        m = re.search(r'NOT LOADED: .*?((?:there is|vanilla has) no [\w ]+) "(?:\w+:)?(\w+)"', l)
        for file in sorted(glob.glob(f"{place}/*.toml")) if m else []:
            for text in dict.fromkeys(blocks(file)):
                f = next((f for f, v in re.findall(r"(?m)^(\w+) = (.*)", text) if f != "name" and re.search(rf'"(?:\w+:)?{m[2]}"', v)), None)
                if f is None: continue
                whole = re.match(r"\[\[(recipe|drop)", text) or f in ("result", "npc", "item", "ingredients", "like")
                leave_out(file, text, "" if whole else f, f"{m[1]} {m[2]}")
        if m: continue
        m = re.search(r"NOT LOADED: (\w+\.toml), (\w+) (\d+): (.*)", l)
        if not m:
            # It names the thing and the value.
            m = re.search(r"NOT LOADED: (\w+\.toml), (?:\w+:)?(\w+): ((\w+):? .*)", l); file = f"{place}/{m[1]}" if m else ""
            for t in blocks(file) if m else []:
                if re.search(rf'(?m)^name = "{m[2]}"', t): leave_out(file, t, m[4] if re.search(rf"(?m)^{m[4]} = ", t) else "", m[3]); break
            continue
        file = f"{place}/{m[1]}"; parts = blocks(file); n = int(m[3]) - 1
        # It counts each kind for itself.
        if any(t.startswith(f"[[{m[2]}]]") for t in parts): parts = [t for t in parts if t.startswith(f"[[{m[2]}]]")]
        if n >= len(parts): continue
        text = parts[n]; name = re.search(r'(?m)^name = "(.*)"', text); why = m[4]
        said = why[len(name[1]) + 2:] if name and why.startswith(name[1] + ": ") else why
        word = re.match(r"\w+", said); field = word[0] if word and word[0] != "name" and re.search(rf"(?m)^{word[0]} = ", text) else ""
        leave_out(file, text, field, said)
        # The same value out of the same bounds elsewhere.
        r = re.match(r"(\w+) is not between (-?\d+) and (-?\d+)$", said)
        for t in dict.fromkeys(blocks(file)) if r and field else []:
            v = re.search(rf"(?m)^{field} = (-?\d+)$", t)
            if t[:t.index("\n")] == text[:text.index("\n")] and v and not int(r[2]) <= int(v[1]) <= int(r[3]): leave_out(file, t, field, said)
# What is in there already did not help: the same again would not either.
old = open(out).read() if glob.glob(glob.escape(out)) else ""; new = [l for l in new if l not in old]
open(out, "a").write("".join(new)); sys.exit(0 if new else 1)
