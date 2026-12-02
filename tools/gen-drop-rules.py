#!/usr/bin/env python3
"""GENERATED-SOURCE TOOL (plans/59 ABI 40 unit 53, decision D7): the NPC drop database as data.

Reads pristine ItemDropRules/ItemDropDatabase.cs and ItemDropRules/SlimeBodyItemDropRule.cs (read only), runs the
Populate() call graph in a small C# interpreter (locals, helper methods, struct copies, object and array
initializers, casts, the ternary, the chain methods), and emits
rust/crates/terraria_rs/src/item/drop_table.rs: the rule arena, the global list, the per-type lists in registration
order, and the slime drop-range table.

Usage: gen-drop-rules.py [--check]

--check  regenerates in memory and fails if the file on disk differs, or if the self-test finds an unknown site.
Self-test: every registration call (Register*), rule constructor (ItemDropRule.X and new X), and chain method
(OnSuccess / OnFailedRoll / OnFailedConditions) in the methods that Populate() reaches must be accounted for by the
interpreter. The unknown count is printed and must be 0. Methods Populate() never reaches (the public Register*
API: RemoveFromNPC, RegisterToMultipleNPCsRemixSeed, ...) are printed as "unreached API sites" and are not counted.
Unknown C# constructs raise Unsupported and exit 2 (no silent rows).

Floats are evaluated as IEEE single where a float operand is involved (C# float arithmetic), then truncated by casts.
"""
import os
import re
import struct
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE_DIR = os.path.join(ROOT, "pristine", "Terraria", "GameContent", "ItemDropRules")
DB_CS = os.path.join(PRISTINE_DIR, "ItemDropDatabase.cs")
SLIME_CS = os.path.join(PRISTINE_DIR, "SlimeBodyItemDropRule.cs")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "drop_table.rs")


class Unsupported(Exception):
    pass


class ReturnSignal(Exception):
    def __init__(self, value):
        self.value = value


# ---------------------------------------------------------------- tokens

TOKEN_RE = re.compile(
    r"\s*(?:"
    r'("(?:[^"\\]|\\.)*")'  # string
    r"|(\d+\.\d*f?|\d+f|\d+\.\d+f?)"  # float
    r"|(\d+)"  # int
    r"|([A-Za-z_][A-Za-z_0-9]*)"  # identifier (no dots: member access is parsed)
    r"|(==|!=|<=|>=|&&|\|\||\+=|-=|\*=|/=|[-+*/%<>=!&|?:;,(){}\[\].])"
    r")"
)


def tokenize(text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    text = re.sub(r"//[^\n]*", "", text)
    out = []
    pos = 0
    text = text.rstrip()
    while pos < len(text):
        if text[pos].isspace():
            pos += 1
            continue
        m = TOKEN_RE.match(text, pos)
        if not m:
            raise Unsupported(f"cannot tokenize at {text[pos:pos + 30]!r}")
        pos = m.end()
        if m.group(1) is not None:
            out.append(("str", m.group(1)[1:-1]))
        elif m.group(2) is not None:
            s = m.group(2).rstrip("f")
            out.append(("float", float(s)))
        elif m.group(3) is not None:
            out.append(("int", int(m.group(3))))
        elif m.group(4) is not None:
            out.append(("id", m.group(4)))
        else:
            out.append(("op", m.group(5)))
    return out


def f32(x):
    return struct.unpack("f", struct.pack("f", x))[0]


# ---------------------------------------------------------------- values

class Node:
    """A rule (an IItemDropRule). `kind` is the Rust Kind text; `fields` its named fields."""

    def __init__(self, kind, fields):
        self.kind = kind
        self.fields = fields
        self.chains = []  # (chain_kind, Node)


class Cond:
    def __init__(self, name, args):
        self.name = name
        self.args = args


CONDITION_CLASSES = {
    # C# class name -> (Rust variant, number of constructor args)
    "NeverTrue": ("NeverTrue", 0),
    "Easymode": ("Easymode", 0),
    "IsHardmode": ("IsHardmode", 0),
    "RemixSeed": ("RemixSeed", 0),
    "NotRemixSeed": ("NotRemixSeed", 0),
    "RemixSeedEasymode": ("RemixSeedEasymode", 0),
    "RemixSeedHardmode": ("RemixSeedHardmode", 0),
    "NotRemixSeedEasymode": ("NotRemixSeedEasymode", 0),
    "NotRemixSeedHardmode": ("NotRemixSeedHardmode", 0),
    "NotExpert": ("NotExpert", 0),
    "IsExpert": ("IsExpert", 0),
    "IsMasterMode": ("IsMasterMode", 0),
    "NotMasterMode": ("NotMasterMode", 0),
    "DownedAllMechBosses": ("DownedAllMechBosses", 0),
    "DownedPlantera": ("DownedPlantera", 0),
    "FirstTimeKillingPlantera": ("FirstTimeKillingPlantera", 0),
    "IsBloodMoonAndNotFromStatue": ("IsBloodMoonAndNotFromStatue", 0),
    "FrostMoonDropGatingChance": ("FrostMoonDropGatingChance", 0),
    "PumpkinMoonDropGatingChance": ("PumpkinMoonDropGatingChance", 0),
    "FrostMoonDropGateForTrophies": ("FrostMoonDropGateForTrophies", 0),
    "PumpkinMoonDropGateForTrophies": ("PumpkinMoonDropGateForTrophies", 0),
    "IsPumpkinMoon": ("IsPumpkinMoon", 0),
    "FromCertainWaveAndAbove": ("FromCertainWaveAndAbove", 1),
    "PirateMap": ("PirateMap", 0),
    "IsChristmas": ("IsChristmas", 0),
    "DropExtraGel": ("DropExtraGel", 0),
    "NotDropExtraGel": ("NotDropExtraGel", 0),
    "MissingTwin": ("MissingTwin", 0),
    "EmpressOfLightIsGenuinelyEnraged": ("EmpressOfLightIsGenuinelyEnraged", 0),
    "RedHatSkeletron": ("RedHatSkeletron", 0),
    "MechdusaKill": ("MechdusaKill", 0),
    "LegacyHack_IsBossAndExpert": ("LegacyHackIsBossAndExpert", 0),
    "LegacyHack_IsBossAndNotExpert": ("LegacyHackIsBossAndNotExpert", 0),
    "LegacyHack_IsABoss": ("LegacyHackIsABoss", 0),
    "IsCrimson": ("IsCrimson", 0),
    "IsCorruption": ("IsCorruption", 0),
    "IsCrimsonAndNotExpert": ("IsCrimsonAndNotExpert", 0),
    "IsCorruptionAndNotExpert": ("IsCorruptionAndNotExpert", 0),
    "HalloweenWeapons": ("HalloweenWeapons", 0),
    "SoulOfNight": ("SoulOfNight", 0),
    "SoulOfLight": ("SoulOfLight", 0),
    "NotFromStatue": ("NotFromStatue", 0),
    "HalloweenGoodieBagDrop": ("HalloweenGoodieBagDrop", 0),
    "XmasPresentDrop": ("XmasPresentDrop", 0),
    "LivingFlames": ("LivingFlames", 0),
    "NamedNPC": ("NamedNpc", 1),
    "HallowKeyCondition": ("HallowKeyCondition", 0),
    "JungleKeyCondition": ("JungleKeyCondition", 0),
    "CorruptKeyCondition": ("CorruptKeyCondition", 0),
    "CrimsonKeyCondition": ("CrimsonKeyCondition", 0),
    "FrozenKeyCondition": ("FrozenKeyCondition", 0),
    "DesertKeyCondition": ("DesertKeyCondition", 0),
    "BeatAnyMechBoss": ("BeatAnyMechBoss", 0),
    "YoyoCascade": ("YoyoCascade", 0),
    "YoyosAmarok": ("YoyosAmarok", 0),
    "YoyosYelets": ("YoyosYelets", 0),
    "YoyosKraken": ("YoyosKraken", 0),
    "YoyosHelFire": ("YoyosHelFire", 0),
    "WindyEnoughForKiteDrops": ("WindyEnoughForKiteDrops", 0),
    "EyeOfCthulhuDefeatedAndNoAltarsInWorld": ("EyeOfCthulhuDefeatedAndNoAltarsInWorld", 0),
    "TenthAnniversaryIsUp": ("TenthAnniversaryIsUp", 0),
    "TenthAnniversaryIsNotUp": ("TenthAnniversaryIsNotUp", 0),
    "DontStarveIsUp": ("DontStarveIsUp", 0),
    "DontStarveIsNotUp": ("DontStarveIsNotUp", 0),
    "SkyblockIsUp": ("SkyblockIsUp", 0),
    "SkyblockIsNotUp": ("SkyblockIsNotUp", 0),
    "SkyblockIsUpNoSickle": ("SkyblockIsUpNoSickle", 0),
    "MechanicalBossesDummyCondition": ("AlwaysTrue", 0),
}

RULE_CLASSES = {
    "CommonDrop", "CommonDropNotScalingWithLuck", "CommonDropScalingWithOnlyBadLuck", "CommonDropWithRerolls",
    "ItemDropWithConditionRule", "DropPerPlayerOnThePlayer", "DropLocalPerClientAndResetsNPCMoneyTo0",
    "OneFromOptionsDropRule", "OneFromOptionsNotScaledWithLuckDropRule", "DropNothing", "LeadingConditionRule",
    "OneFromRulesRule", "FromOptionsWithoutRepeatsDropRule", "DropBasedOnExpertMode", "DropBasedOnMasterMode",
    "DropBasedOnMasterAndExpertMode", "DropBasedOnExtraGel", "DropOneByOne", "MechBossSpawnersDropRule",
    "SlimeBodyItemDropRule", "StatueMimicItemDropRule",
}

CHAIN_METHODS = {"OnSuccess": "OnSuccess", "OnFailedRoll": "OnFailedRoll", "OnFailedConditions": "OnFailedConditions"}

REGISTER_CALLS = {"RegisterToNPC", "RegisterToMultipleNPCs", "RegisterToGlobal", "RegisterToMultipleNPCsNotRemixSeed",
                  "RegisterToMultipleNPCsRemixSeed", "RemoveFromNPC", "RemoveFromMultipleNPCs"}

# Calls Populate makes that belong to the Rust lookup, not to the registrations.
RUNTIME_CALLS = {"PrepareNPCNetIDsByTypeDictionary", "TrimDuplicateRulesForNegativeIDs"}

INT_TYPES = {"int", "short", "byte", "long"}
FLOAT_TYPES = {"float", "double"}


# ---------------------------------------------------------------- parser

class Parser:
    """Parses a token list into expression tuples and statement tuples. Every site-bearing tuple carries its token
    index in `site`, so the self-test can match executed sites to the static ones."""

    def __init__(self, toks, base=0):
        self.t = toks
        self.i = base

    def peek(self, k=0):
        j = self.i + k
        return self.t[j] if j < len(self.t) else ("eof", None)

    def at(self, val, k=0):
        tok = self.peek(k)
        return tok[0] in ("op", "id") and tok[1] == val

    def take(self, val=None):
        tok = self.peek()
        if val is not None and not (tok[0] in ("op", "id") and tok[1] == val):
            raise Unsupported(f"expected {val!r} at token {self.i}, got {tok!r}")
        self.i += 1
        return tok

    # statements
    def block_or_stmt(self):
        if self.at("{"):
            self.take("{")
            stmts = []
            while not self.at("}"):
                stmts.append(self.stmt())
            self.take("}")
            return ("block", stmts)
        return self.stmt()

    def stmt(self):
        if self.at("{"):
            return self.block_or_stmt()
        if self.at("return"):
            self.take("return")
            if self.at(";"):
                self.take(";")
                return ("return", ("lit", None))
            e = self.expr()
            self.take(";")
            return ("return", e)
        if self.at("if"):
            self.take("if")
            self.take("(")
            c = self.expr()
            self.take(")")
            then = self.block_or_stmt()
            other = None
            if self.at("else"):
                self.take("else")
                other = self.block_or_stmt()
            return ("if", c, then, other)
        if self.peek()[0] == "id" and self.peek()[1] in ("for", "foreach", "while", "switch", "do", "try", "throw",
                                                          "break", "continue"):
            raise Unsupported(f"statement {self.peek()[1]!r} is not in the interpreter's subset")
        if self.is_decl():
            return self.decl()
        lhs = self.expr()
        if self.at("="):
            self.take("=")
            rhs = self.expr()
            self.take(";")
            return ("assign", lhs, rhs)
        self.take(";")
        return ("exprstmt", lhs)

    def is_decl(self):
        # Type: ID ('.' ID)* ('[' ']')?  then ID then '=' or ';'
        if self.peek()[0] != "id":
            return False
        k = 1
        while self.at(".", k) and self.peek(k + 1)[0] == "id":
            k += 2
        if self.at("[", k) and self.at("]", k + 1):
            k += 2
        return self.peek(k)[0] == "id" and (self.at("=", k + 1) or self.at(";", k + 1)) and not self.at("(", k)

    def decl(self):
        tname = self.take()[1]
        is_arr = False
        while self.at("."):
            self.take(".")
            tname += "." + self.take()[1]
        if self.at("["):
            self.take("[")
            self.take("]")
            is_arr = True
        name = self.take()[1]
        init = None
        if self.at("="):
            self.take("=")
            init = self.expr()
        self.take(";")
        return ("decl", tname + ("[]" if is_arr else ""), name, init)

    # expressions, in C# precedence
    def expr(self):
        return self.ternary()

    def ternary(self):
        c = self.binary(0)
        if self.at("?"):
            self.take("?")
            a = self.expr()
            self.take(":")
            b = self.expr()
            return ("tern", c, a, b)
        return c

    LEVELS = [["||"], ["&&"], ["==", "!="], ["<", ">", "<=", ">="], ["+", "-"], ["*", "/", "%"]]

    def binary(self, lvl):
        if lvl == len(self.LEVELS):
            return self.unary()
        e = self.binary(lvl + 1)
        while self.peek()[0] == "op" and self.peek()[1] in self.LEVELS[lvl]:
            op = self.take()[1]
            e = ("bin", op, e, self.binary(lvl + 1))
        return e

    def unary(self):
        if self.at("!") or self.at("-") or self.at("+"):
            op = self.take()[1]
            return ("un", op, self.unary())
        if self.at("(") and self.peek(1)[0] == "id" and self.peek(1)[1] in INT_TYPES | FLOAT_TYPES and self.at(")", 2):
            self.take("(")
            ty = self.take()[1]
            self.take(")")
            return ("cast", ty, self.unary())
        return self.postfix()

    CLASS_HEADS = ("ItemDropRule", "Conditions", "DropOneByOne")

    def postfix(self):
        e = self.primary()
        while True:
            if self.at(".") and e[0] == "name" and e[1] in self.CLASS_HEADS:
                self.take(".")
                name = self.take()[1]
                e = ("classref", f"{e[1]}.{name}", e[2])
            elif self.at("."):
                self.take(".")
                name = self.take()[1]
                e = ("member", e, name, self.i - 1)
            elif self.at("["):
                self.take("[")
                idx = self.expr()
                self.take("]")
                e = ("index", e, idx)
            elif self.at("("):
                self.take("(")
                args = self.args()
                e = ("call", e, args)
            else:
                return e

    def args(self):
        out = []
        while not self.at(")"):
            name = None
            if self.peek()[0] == "id" and self.at(":", 1):
                name = self.take()[1]
                self.take(":")
            out.append((name, self.expr()))
            if self.at(","):
                self.take(",")
        self.take(")")
        return out

    def primary(self):
        tok = self.peek()
        if tok[0] == "int":
            self.take()
            return ("lit", tok[1])
        if tok[0] == "float":
            self.take()
            return ("lit", f32(tok[1]))
        if tok[0] == "str":
            self.take()
            return ("lit", tok[1])
        if tok[0] == "id" and tok[1] in ("true", "false"):
            self.take()
            return ("lit", tok[1] == "true")
        if tok[0] == "id" and tok[1] == "null":
            self.take()
            return ("lit", None)
        if tok[0] == "op" and tok[1] == "(":
            self.take("(")
            e = self.expr()
            self.take(")")
            return e
        if tok[0] == "id" and tok[1] == "new":
            site = self.i
            self.take("new")
            tname = self.take()[1]
            while self.at("."):
                self.take(".")
                tname += "." + self.take()[1]
            if self.at("["):
                self.take("[")
                size = None if self.at("]") else self.expr()
                self.take("]")
                items = None
                if self.at("{"):
                    self.take("{")
                    items = []
                    while not self.at("}"):
                        items.append(self.expr())
                        if self.at(","):
                            self.take(",")
                    self.take("}")
                return ("newarr", tname, size, items, site)
            args = []
            if self.at("("):
                self.take("(")
                args = self.args()
            init = None
            if self.at("{"):
                self.take("{")
                init = []
                while not self.at("}"):
                    fname = self.take()[1]
                    self.take("=")
                    init.append((fname, self.expr()))
                    if self.at(","):
                        self.take(",")
                self.take("}")
            return ("new", tname, args, init, site)
        if tok[0] == "id":
            self.take()
            return ("name", tok[1], self.i - 1)
        raise Unsupported(f"unexpected token {tok!r} at {self.i}")


# ---------------------------------------------------------------- class model

class ClassModel:
    def __init__(self, toks):
        self.toks = toks
        self.methods = {}  # name -> (params[(type, name)], body_start, body_end)
        self.fields = {}  # name -> expr tuple
        self._scan()

    def _scan(self):
        t = self.toks
        # find the class body: first '{' after 'class'
        ci = next(i for i, x in enumerate(t) if x == ("id", "class"))
        depth = 0
        i = ci
        while t[i] != ("op", "{"):
            i += 1
        body_start = i + 1
        depth = 1
        i = body_start
        while depth > 0:
            tok = t[i]
            if tok == ("op", "{"):
                depth += 1
            elif tok == ("op", "}"):
                depth -= 1
            elif depth == 1 and tok[0] == "id" and i + 1 < len(t) and t[i + 1] == ("op", "("):
                prev = t[i - 1]
                if prev[0] == "id" or prev == ("op", "]"):
                    name = tok[1]
                    # parameters
                    j = i + 2
                    params = []
                    while t[j] != ("op", ")"):
                        if t[j] == ("op", ","):
                            j += 1
                            continue
                        # type tokens then name
                        ptype = []
                        while t[j + 1][0] == "id" or t[j + 1] in (("op", "["), ("op", "]")) or t[j + 1] == ("op", "."):
                            ptype.append(t[j][1] if t[j][0] == "id" else t[j][1])
                            j += 1
                        if t[j][0] == "op":
                            ptype.append(t[j][1])
                            j += 1
                        pname = t[j][1]
                        j += 1
                        params.append((pname, ""))
                    # the body opens at the ')' + '{' (skip ': base' etc. not present in this file)
                    j += 1
                    if t[j] != ("op", "{"):
                        raise Unsupported(f"method {name} without a body")
                    k = j + 1
                    d = 1
                    while d > 0:
                        if t[k] == ("op", "{"):
                            d += 1
                        elif t[k] == ("op", "}"):
                            d -= 1
                        k += 1
                    self.methods[name] = (params, j + 1, k - 1)
                    i = k
                    continue
            elif depth == 1 and tok[0] == "id" and tok[1] not in ("public", "private", "static", "readonly"):
                # field: '[type] name = <literal>;' (only int literals are needed by the database)
                j = i
                while t[j] != ("op", ";") and t[j] != ("op", "("):
                    j += 1
                if t[j] == ("op", ";") and ("op", "=") in t[i:j]:
                    eq = t.index(("op", "="), i, j)
                    name = t[eq - 1][1]
                    if eq + 2 == j and t[eq + 1][0] == "int":
                        self.fields[name] = ("lit", t[eq + 1][1])
                    i = j + 1
                    continue
            i += 1

    def body_tokens(self, name):
        _, s, e = self.methods[name]
        return s, e


# ---------------------------------------------------------------- interpreter

class Interp:
    def __init__(self, model):
        self.m = model
        self.toks = model.toks
        self.globals = []  # (type, node)
        self.by_type_seq = []  # (type, node) in call order
        self.excluded = []  # (variant net id, node): a type rule removed from a variant's copy (RemoveFromMultipleNPCs)
        self.sites_executed = set()
        self.calls_seen = []
        self.depth = 0

    # environments: list of dicts
    def lookup(self, env, name):
        for scope in reversed(env):
            if name in scope:
                return scope[name]
        if name in self.m.fields:
            return self.eval(self.m.fields[name], [{}])
        raise Unsupported(f"unknown name {name}")

    def assign_name(self, env, name, value):
        for scope in reversed(env):
            if name in scope:
                scope[name] = value
                return
        raise Unsupported(f"assignment to unknown name {name}")

    @staticmethod
    def copy_value(v):
        # DropOneByOne.Parameters is a struct: C# copies it on assignment and when passed by value.
        return dict(v) if isinstance(v, dict) else v

    def run_method(self, name, args, site=None):
        params, s, e = self.m.methods[name]
        scope = {}
        for (pname, _), value in zip(params, args):
            scope[pname] = self.copy_value(value)
        if len(args) != len(params):
            raise Unsupported(f"{name}: {len(args)} arguments for {len(params)} parameters")
        self.depth += 1
        if self.depth > 50:
            raise Unsupported("call depth")
        try:
            self.exec_block(self.stmts_between(s, e), [scope])
        except ReturnSignal as r:
            return r.value
        finally:
            self.depth -= 1
        return None

    def stmts_between(self, s, e):
        p = Parser(self.toks, s)
        stmts = []
        while p.i < e:
            stmts.append(p.stmt())
        return stmts

    def exec_block(self, stmts, env):
        env.append({})
        try:
            for st in stmts:
                self.exec_stmt(st, env)
        finally:
            env.pop()

    def exec_stmt(self, st, env):
        k = st[0]
        if k == "block":
            self.exec_block(st[1], env)
        elif k == "return":
            raise ReturnSignal(self.eval(st[1], env))
        elif k == "if":
            if self.eval(st[1], env):
                self.exec_stmt(st[2], env)
            elif st[3] is not None:
                self.exec_stmt(st[3], env)
        elif k == "decl":
            _, tname, name, init = st
            value = self.eval(init, env) if init is not None else None
            if tname in ("int", "short", "float", "double", "byte", "long") and value is None:
                value = 0
            env[-1][name] = self.copy_value(value)
        elif k == "assign":
            value = self.copy_value(self.eval(st[2], env))
            lhs = st[1]
            if lhs[0] == "name":
                self.assign_name(env, lhs[1], value)
            elif lhs[0] == "member":
                obj = self.eval(lhs[1], env)
                if not isinstance(obj, dict):
                    raise Unsupported(f"member assignment on {type(obj).__name__}")
                obj[lhs[2]] = value
            elif lhs[0] == "index":
                arr = self.eval(lhs[1], env)
                arr[self.eval(lhs[2], env)] = value
            else:
                raise Unsupported("assignment target")
        elif k == "exprstmt":
            self.eval(st[1], env)
        else:
            raise Unsupported(f"statement {k}")

    # expressions
    def eval(self, e, env):
        k = e[0]
        if k == "lit":
            return e[1]
        if k == "name":
            name = e[1]
            if name in ("int", "short", "float", "double"):
                raise Unsupported(f"type name {name} used as a value")
            if name in self.m.methods:
                return ("methodref", name)
            if name in REGISTER_CALLS or name in RUNTIME_CALLS:
                return ("methodref", name)
            return self.lookup(env, name)
        if k == "member":
            obj = self.eval(e[1], env)
            name = e[2]
            if isinstance(obj, list) and name == "Length":
                return len(obj)
            if isinstance(obj, dict):
                return obj[name]
            if isinstance(obj, Node) and name in CHAIN_METHODS:
                return ("chainref", obj, CHAIN_METHODS[name])
            raise Unsupported(f"member {name} of {type(obj).__name__}")
        if k == "classref":
            return ("classref", e[1])
        if k == "index":
            return self.eval(e[1], env)[self.eval(e[2], env)]
        if k == "tern":
            return self.eval(e[2], env) if self.eval(e[1], env) else self.eval(e[3], env)
        if k == "un":
            v = self.eval(e[2], env)
            return (not v) if e[1] == "!" else (-v if e[1] == "-" else v)
        if k == "cast":
            v = self.eval(e[2], env)
            if e[1] in INT_TYPES:
                return int(v)  # C# truncates toward zero
            return f32(float(v)) if e[1] == "float" else float(v)
        if k == "bin":
            return self.binop(e[1], self.eval(e[2], env), lambda: self.eval(e[3], env), e)
        if k == "newarr":
            _, tname, size, items, site = e
            self.sites_executed.add(site)  # array creation is not a registration site
            vals = [self.eval(x, env) for x in items] if items is not None else None
            if size is None:
                return list(vals or [])
            n = self.eval(size, env)
            if vals is not None:
                if len(vals) != n:
                    raise Unsupported("array size mismatch")
                return list(vals)
            return [0] * n
        if k == "new":
            return self.new(e, env)
        if k == "call":
            return self.call(e, env)
        raise Unsupported(f"expression {k}")

    def binop(self, op, a, bthunk, e):
        if op == "&&":
            return bool(a) and bool(bthunk())
        if op == "||":
            return bool(a) or bool(bthunk())
        b = bthunk()
        isf = isinstance(a, float) or isinstance(b, float)
        if op == "+":
            return f32(a + b) if isf else a + b
        if op == "-":
            return f32(a - b) if isf else a - b
        if op == "*":
            return f32(a * b) if isf else a * b
        if op == "/":
            if isf:
                return f32(a / b)
            if b == 0:
                raise Unsupported("integer division by zero")
            q = abs(a) // abs(b)
            return q if (a >= 0) == (b >= 0) else -q
        if op == "%":
            return a % b
        return {"==": a == b, "!=": a != b, "<": a < b, ">": a > b, "<=": a <= b, ">=": a >= b}[op]

    def new(self, e, env):
        _, tname, args, init, site = e
        if tname.startswith("Conditions."):
            cname = tname[len("Conditions."):]
            if cname not in CONDITION_CLASSES:
                raise Unsupported(f"condition class {cname} is not mapped")
            variant, nargs = CONDITION_CLASSES[cname]
            vals = [self.eval(x, env) for _, x in args]
            if len(vals) != nargs:
                raise Unsupported(f"{cname}: {len(vals)} arguments")
            self.sites_executed.add(site)
            return Cond(variant, vals)
        if tname == "DropOneByOne.Parameters":
            self.sites_executed.add(site)
            params = {}
            for fname, x in init or []:
                params[fname] = self.eval(x, env)
            return params
        if tname.startswith("LegacyHack") or tname in RULE_CLASSES:
            return self.make_rule(tname.split(".")[-1], args, env, site)
        raise Unsupported(f"type {tname} is not in the interpreter's subset")

    def flat_args(self, args, env, fixed):
        """Arguments with the `params` tail flattened: a single array argument stands for the list."""
        vals = [self.eval(x, env) for _, x in args]
        head = vals[:fixed]
        tail = vals[fixed:]
        if len(tail) == 1 and isinstance(tail[0], list):
            tail = tail[0]
        return head, tail

    def make_rule(self, cname, args, env, site):
        self.sites_executed.add(site)
        ev = lambda i: self.eval(args[i][1], env)
        if cname == "CommonDrop":
            return Node("Common", dict(item=ev(0), denom=ev(1), min=ev(2) if len(args) > 2 else 1,
                                       max=ev(3) if len(args) > 3 else 1, numer=ev(4) if len(args) > 4 else 1))
        if cname == "CommonDropNotScalingWithLuck":
            return Node("NotScalingWithLuck", dict(item=ev(0), denom=ev(1), min=ev(2), max=ev(3), numer=1))
        if cname == "CommonDropWithRerolls":
            return Node("Rerolls", dict(item=ev(0), denom=ev(1), min=ev(2), max=ev(3), numer=1, times=ev(4) + 1))
        if cname == "ItemDropWithConditionRule":
            return Node("WithCondition", dict(item=ev(0), denom=ev(1), min=ev(2), max=ev(3), cond=ev(4),
                                              numer=ev(5) if len(args) > 5 else 1))
        if cname == "DropPerPlayerOnThePlayer":
            return Node("PerPlayer", dict(item=ev(0), denom=ev(1), min=ev(2), max=ev(3), numer=1, cond=ev(4)))
        if cname == "DropLocalPerClientAndResetsNPCMoneyTo0":
            return Node("LocalPerClient", dict(item=ev(0), denom=ev(1), min=ev(2), max=ev(3), numer=1, cond=ev(4)))
        if cname == "OneFromOptionsDropRule":
            head, tail = self.flat_args(args, env, 2)
            return Node("OneFromOptions", dict(denom=head[0], numer=head[1], options=list(tail)))
        if cname == "OneFromOptionsNotScaledWithLuckDropRule":
            head, tail = self.flat_args(args, env, 2)
            return Node("OneFromOptionsNotScalingWithLuck", dict(denom=head[0], numer=head[1], options=list(tail)))
        if cname == "DropNothing":
            return Node("DropNothing", {})
        if cname == "LeadingConditionRule":
            return Node("Leading", dict(cond=ev(0)))
        if cname == "OneFromRulesRule":
            head, tail = self.flat_args(args, env, 1)
            return Node("OneFromRules", dict(denom=head[0], options=list(tail)))
        if cname == "FromOptionsWithoutRepeatsDropRule":
            head, tail = self.flat_args(args, env, 1)
            return Node("FromOptionsWithoutRepeats", dict(count=head[0], options=list(tail)))
        if cname == "DropBasedOnExpertMode":
            return Node("ExpertMode", dict(normal=ev(0), expert=ev(1)))
        if cname == "DropBasedOnMasterMode":
            return Node("MasterMode", dict(default=ev(0), master=ev(1)))
        if cname == "DropBasedOnMasterAndExpertMode":
            return Node("MasterAndExpert", dict(default=ev(0), expert=ev(1), master=ev(2)))
        if cname == "DropBasedOnExtraGel":
            return Node("ExtraGel", dict(normal=ev(0), extra=ev(1)))
        if cname == "DropOneByOne":
            p = self.copy_value(ev(1))  # a struct argument is passed by value
            return Node("OneByOne", dict(item=ev(0), params=p))
        if cname == "MechBossSpawnersDropRule":
            return Node("MechBossSpawners", {})
        if cname == "SlimeBodyItemDropRule":
            return Node("SlimeBody", {})
        if cname == "StatueMimicItemDropRule":
            return Node("StatueMimic", {})
        raise Unsupported(f"rule class {cname}")

    def factory(self, name, args, env, site):
        """ItemDropRule.* static factories (each returns a rule; defaults as in pristine ItemDropRule.cs)."""
        self.sites_executed.add(site)
        vals = [self.eval(x, env) for _, x in args]

        def opt(i, default):
            return vals[i] if len(vals) > i else default

        if name == "Common":
            return Node("Common", dict(item=vals[0], denom=opt(1, 1), min=opt(2, 1), max=opt(3, 1), numer=1))
        if name == "BossBag":
            return Node("ExpertMode", dict(normal=Node("DropNothing", {}),
                                           expert=Node("LocalPerClient", dict(item=vals[0], denom=1, min=1, max=1,
                                                                              numer=1, cond=None))))
        if name == "BossBagByCondition":
            return Node("ExpertMode", dict(normal=Node("DropNothing", {}),
                                           expert=Node("LocalPerClient", dict(item=vals[1], denom=1, min=1, max=1,
                                                                              numer=1, cond=vals[0]))))
        if name == "ExpertGetsRerolls":
            return Node("ExpertMode", dict(
                normal=Node("Rerolls", dict(item=vals[0], denom=vals[1], min=1, max=1, numer=1, times=1)),
                expert=Node("Rerolls", dict(item=vals[0], denom=vals[1], min=1, max=1, numer=1, times=vals[2] + 1))))
        if name == "MasterModeCommonDrop":
            return Node("WithCondition", dict(item=vals[0], denom=1, min=1, max=1, numer=1,
                                              cond=Cond("IsMasterMode", [])))
        if name == "MasterModeDropOnAllPlayers":
            return Node("MasterMode", dict(default=Node("DropNothing", {}),
                                           master=Node("PerPlayer", dict(item=vals[0], denom=opt(1, 1), min=1, max=1,
                                                                         numer=1, cond=Cond("IsMasterMode", [])))))
        if name == "WithRerolls":
            return Node("Rerolls", dict(item=vals[0], denom=opt(2, 1), min=opt(3, 1), max=opt(4, 1), numer=1,
                                        times=vals[1] + 1))
        if name == "ByCondition":
            return Node("WithCondition", dict(item=vals[1], denom=opt(2, 1), min=opt(3, 1), max=opt(4, 1),
                                              numer=opt(5, 1), cond=vals[0]))
        if name == "ScalingWithOnlyBadLuck":
            return Node("ScalingWithOnlyBadLuck", dict(item=vals[0], denom=opt(1, 1), min=opt(2, 1), max=opt(3, 1),
                                                       numer=1))
        if name == "NotScalingWithLuck":
            return Node("NotScalingWithLuck", dict(item=vals[0], denom=opt(1, 1), min=opt(2, 1), max=opt(3, 1),
                                                   numer=1))
        if name == "OneFromOptionsNotScalingWithLuck":
            return Node("OneFromOptionsNotScalingWithLuck",
                        dict(denom=vals[0], numer=1, options=self.tail(vals, 1)))
        if name == "OneFromOptionsNotScalingWithLuckWithX":
            return Node("OneFromOptionsNotScalingWithLuck",
                        dict(denom=vals[0], numer=vals[1], options=self.tail(vals, 2)))
        if name == "OneFromOptions":
            return Node("OneFromOptions", dict(denom=vals[0], numer=1, options=self.tail(vals, 1)))
        if name == "OneFromOptionsWithNumerator":
            return Node("OneFromOptions", dict(denom=vals[0], numer=vals[1], options=self.tail(vals, 2)))
        if name == "DropNothing":
            return Node("DropNothing", {})
        if name == "Gel":
            denom, mn, mx = opt(0, 1), opt(1, 1), opt(2, 1)
            return Node("ExtraGel", dict(
                normal=Node("Common", dict(item=23, denom=denom, min=mn, max=mx, numer=1)),
                extra=Node("Common", dict(item=23, denom=denom, min=mn * 2, max=mx * 2, numer=1))))
        if name == "NormalvsExpert":
            return Node("ExpertMode", dict(
                normal=Node("Common", dict(item=vals[0], denom=vals[1], min=1, max=1, numer=1)),
                expert=Node("Common", dict(item=vals[0], denom=vals[2], min=1, max=1, numer=1))))
        if name == "NormalvsExpertNotScalingWithLuck":
            return Node("ExpertMode", dict(
                normal=Node("NotScalingWithLuck", dict(item=vals[0], denom=vals[1], min=1, max=1, numer=1)),
                expert=Node("NotScalingWithLuck", dict(item=vals[0], denom=vals[2], min=1, max=1, numer=1))))
        if name == "NormalvsExpertOneFromOptionsNotScalingWithLuck":
            opts = self.tail(vals, 2)
            return Node("ExpertMode", dict(
                normal=Node("OneFromOptionsNotScalingWithLuck", dict(denom=vals[0], numer=1, options=opts)),
                expert=Node("OneFromOptionsNotScalingWithLuck", dict(denom=vals[1], numer=1, options=opts))))
        if name == "NormalvsExpertOneFromOptions":
            opts = self.tail(vals, 2)
            return Node("ExpertMode", dict(
                normal=Node("OneFromOptions", dict(denom=vals[0], numer=1, options=opts)),
                expert=Node("OneFromOptions", dict(denom=vals[1], numer=1, options=opts))))
        if name == "Food":
            return Node("WithCondition", dict(item=vals[0], denom=vals[1], min=opt(2, 1), max=opt(3, 1), numer=1,
                                              cond=Cond("NotFromStatue", [])))
        if name == "StatusImmunityItem":
            return Node("ExpertMode", dict(
                normal=Node("Rerolls", dict(item=vals[0], denom=vals[1], min=1, max=1, numer=1, times=1)),
                expert=Node("Rerolls", dict(item=vals[0], denom=vals[1], min=1, max=1, numer=1, times=2))))
        raise Unsupported(f"ItemDropRule.{name} is not in the interpreter's subset")

    @staticmethod
    def tail(vals, fixed):
        rest = vals[fixed:]
        if len(rest) == 1 and isinstance(rest[0], list):
            return list(rest[0])
        return list(rest)

    def call(self, e, env):
        _, callee, args = e
        if callee[0] == "name":
            name, site = callee[1], callee[2]
            if name in REGISTER_CALLS or name in RUNTIME_CALLS:
                return self.register(name, args, env, site)
            if name in self.m.methods:
                self.calls_seen.append(name)
                vals = [self.eval(x, env) for _, x in args]
                return self.run_method(name, vals)
            raise Unsupported(f"call to {name}")
        if callee[0] == "classref" and callee[1].startswith("ItemDropRule."):
            return self.factory(callee[1].split(".", 1)[1], args, env, callee[2])
        if callee[0] == "member" and callee[2] in CHAIN_METHODS:
            node = self.eval(callee[1], env)
            self.sites_executed.add(callee[3])
            if not isinstance(node, Node):
                raise Unsupported("chain method on a non-rule")
            child = self.eval(args[0][1], env)
            if not isinstance(child, Node):
                raise Unsupported(f"{callee[2]} with a non-rule argument")
            # hideLootReport only affects the loot report, which the resolver does not read
            node.chains.append((CHAIN_METHODS[callee[2]], child))
            return child
        raise Unsupported(f"call target {callee[0]} {callee[1]!r}")

    def register(self, name, args, env, site):
        self.sites_executed.add(site)
        if name == "RunTimeCallsPlaceholder":
            return None
        if name in RUNTIME_CALLS:
            return None
        if name == "RegisterToNPC":
            ty = self.eval(args[0][1], env)
            node = self.eval(args[1][1], env)
            self.by_type_seq.append((ty, node))
            return node
        if name == "RegisterToMultipleNPCs":
            node = self.eval(args[0][1], env)
            ids = []
            for _, x in args[1:]:
                v = self.eval(x, env)
                ids.extend(v if isinstance(v, list) else [v])
            for ty in ids:
                self.by_type_seq.append((ty, node))
            return node
        if name in ("RemoveFromNPC", "RemoveFromMultipleNPCs"):
            # `List.Remove`: the first registration of this object for the type goes, if there is one
            if name == "RemoveFromNPC":
                ty, node = self.eval(args[0][1], env), self.eval(args[1][1], env)
                targets = [(ty, node)]
            else:
                node = self.eval(args[0][1], env)
                targets = []
                for _, x in args[1:]:
                    v = self.eval(x, env)
                    targets.extend((ty, node) for ty in (v if isinstance(v, list) else [v]))
            for ty, n in targets:
                hit = False
                for k, (t2, n2) in enumerate(self.by_type_seq):
                    if t2 == ty and n2 is n:
                        del self.by_type_seq[k]
                        hit = True
                        break
                # A variant's copy of a type rule (pristine copies at RegisterToNPC) is removed from the variant's list.
                if not hit and ty < 0:
                    self.excluded.append((ty, n))
            return node
        if name == "RegisterToGlobal":
            node = self.eval(args[0][1], env)
            self.globals.append(node)
            return node
        if name in ("RegisterToMultipleNPCsNotRemixSeed", "RegisterToMultipleNPCsRemixSeed"):
            node = self.eval(args[0][1], env)
            ids = []
            for _, x in args[1:]:
                v = self.eval(x, env)
                ids.extend(v if isinstance(v, list) else [v])
            cond = "NotRemixSeedHardmode" if name.endswith("NotRemixSeed") else "RemixSeedHardmode"
            for ty in ids:
                leading = Node("Leading", dict(cond=Cond(cond, [])))
                leading.chains.append(("OnSuccess", node))
                self.by_type_seq.append((ty, leading))
            return node
        raise Unsupported(f"register {name}")


# ---------------------------------------------------------------- collection and emission

class Emitter:
    def __init__(self):
        self.ids = {}  # id(node) -> index
        self.nodes = []  # ordered

    def index(self, node):
        key = id(node)
        if key in self.ids:
            return self.ids[key]
        # children first so that chains refer to earlier ids (not required, but keeps the table readable)
        for _, child in node.chains:
            self.index(child)
        for v in node.fields.values():
            self.index_value(v)
        self.ids[key] = len(self.nodes)
        self.nodes.append(node)
        return self.ids[key]

    def index_value(self, v):
        if isinstance(v, Node):
            self.index(v)
        elif isinstance(v, list):
            for x in v:
                if isinstance(x, Node):
                    self.index(x)

    def rs_cond(self, c):
        if c is None:
            return "None"
        if not isinstance(c, Cond):
            raise Unsupported(f"condition value {c!r}")
        if c.args:
            if c.name == "NamedNpc":
                raise Unsupported("NamedNPC needs a key")
            return f"Some(Cond::{c.name}({c.args[0]}))"
        return f"Some(Cond::{c.name})"

    def rs_cond_value(self, c):
        if not isinstance(c, Cond):
            raise Unsupported(f"condition value {c!r}")
        if c.name == "NamedNpc":
            return f'Cond::NamedNpc("{c.args[0]}")'
        if c.args:
            return f"Cond::{c.name}({c.args[0]})"
        return f"Cond::{c.name}"

    def rs_node(self, node):
        f = node.fields
        chains = ", ".join(
            f"Chain {{ kind: ChainKind::{k}, rule: {self.index(child)} }}" for k, child in node.chains)
        chains = f"vec![{chains}]"
        k = node.kind
        i = lambda key: str(int(f[key]))
        if k == "Common":
            kind = f"Kind::Common {{ item: {i('item')}, denom: {i('denom')}, numer: {i('numer')}, min: {i('min')}, max: {i('max')} }}"
        elif k == "Rerolls":
            kind = (f"Kind::Rerolls {{ item: {i('item')}, denom: {i('denom')}, numer: {i('numer')}, min: {i('min')}, "
                    f"max: {i('max')}, times: {i('times')} }}")
        elif k == "NotScalingWithLuck":
            kind = (f"Kind::NotScalingWithLuck {{ item: {i('item')}, denom: {i('denom')}, numer: {i('numer')}, "
                    f"min: {i('min')}, max: {i('max')} }}")
        elif k == "ScalingWithOnlyBadLuck":
            kind = (f"Kind::ScalingWithOnlyBadLuck {{ item: {i('item')}, denom: {i('denom')}, numer: {i('numer')}, "
                    f"min: {i('min')}, max: {i('max')} }}")
        elif k == "WithCondition":
            kind = (f"Kind::WithCondition {{ item: {i('item')}, denom: {i('denom')}, numer: {i('numer')}, "
                    f"min: {i('min')}, max: {i('max')}, cond: {self.rs_cond_value(f['cond'])} }}")
        elif k in ("PerPlayer", "LocalPerClient"):
            cond = "None" if f["cond"] is None else f"Some({self.rs_cond_value(f['cond'])})"
            kind = (f"Kind::{k} {{ item: {i('item')}, denom: {i('denom')}, numer: {i('numer')}, min: {i('min')}, "
                    f"max: {i('max')}, cond: {cond} }}")
        elif k == "OneFromOptions" or k == "OneFromOptionsNotScalingWithLuck":
            kind = (f"Kind::{k} {{ denom: {i('denom')}, numer: {i('numer')}, "
                    f"options: vec![{', '.join(str(int(x)) for x in f['options'])}] }}")
        elif k == "DropNothing":
            kind = "Kind::DropNothing"
        elif k == "Leading":
            kind = f"Kind::Leading {{ cond: {self.rs_cond_value(f['cond'])} }}"
        elif k == "OneFromRules":
            ids = [str(self.index(x)) for x in f["options"]]
            kind = f"Kind::OneFromRules {{ denom: {i('denom')}, options: vec![{', '.join(ids)}] }}"
        elif k == "FromOptionsWithoutRepeats":
            kind = (f"Kind::FromOptionsWithoutRepeats {{ count: {i('count')}, "
                    f"options: vec![{', '.join(str(int(x)) for x in f['options'])}] }}")
        elif k == "ExpertMode":
            kind = f"Kind::ExpertMode {{ normal: {self.index(f['normal'])}, expert: {self.index(f['expert'])} }}"
        elif k == "MasterMode":
            kind = f"Kind::MasterMode {{ default: {self.index(f['default'])}, master: {self.index(f['master'])} }}"
        elif k == "MasterAndExpert":
            kind = (f"Kind::MasterAndExpert {{ default: {self.index(f['default'])}, "
                    f"expert: {self.index(f['expert'])}, master: {self.index(f['master'])} }}")
        elif k == "ExtraGel":
            kind = f"Kind::ExtraGel {{ normal: {self.index(f['normal'])}, extra: {self.index(f['extra'])} }}"
        elif k == "OneByOne":
            p = f["params"]
            kind = (f"Kind::OneByOne {{ item: {i('item')}, params: OneByOneParams {{ "
                    f"chance_numerator: {p['ChanceNumerator']}, chance_denominator: {p['ChanceDenominator']}, "
                    f"min_count: {p['MinimumItemDropsCount']}, max_count: {p['MaximumItemDropsCount']}, "
                    f"min_stack_base: {p['MinimumStackPerChunkBase']}, max_stack_base: {p['MaximumStackPerChunkBase']}, "
                    f"bonus_min_per_player: {p['BonusMinDropsPerChunkPerPlayer']}, "
                    f"bonus_max_per_player: {p['BonusMaxDropsPerChunkPerPlayer']} }} }}")
        elif k == "MechBossSpawners":
            kind = "Kind::MechBossSpawners"
        elif k == "SlimeBody":
            kind = "Kind::SlimeBody"
        elif k == "StatueMimic":
            kind = "Kind::StatueMimic"
        else:
            raise Unsupported(f"node kind {k}")
        return f"Node {{ kind: {kind}, chains: {chains} }}"


def parse_slime_table(path):
    """SlimeBodyItemDropRule.GetDropInfo: `case N:` labels, then the min and max assignments before `break;`."""
    text = open(path, encoding="utf-8").read()
    text = re.sub(r"//[^\n]*", "", text)
    body = text[text.index("public void GetDropInfo"):]
    labels = []
    out = {}
    default = (1, 1)
    lo = hi = None
    for raw in body.splitlines():
        line = raw.strip()
        m = re.match(r"case (\d+):", line)
        if m:
            labels.append(int(m.group(1)))
            continue
        m = re.match(r"amountDroppedMinimum = (\d+);", line)
        if m:
            lo = int(m.group(1))
            continue
        m = re.match(r"amountDroppedMaximum = (\d+);", line)
        if m:
            hi = int(m.group(1))
            continue
        if line == "break;" and labels:
            if lo is None or hi is None:
                raise Unsupported("slime case without both bounds")
            for lab in labels:
                if lab in out:
                    raise Unsupported(f"slime case {lab} listed twice")
                out[lab] = (lo, hi)
            labels, lo, hi = [], None, None
    if labels:
        raise Unsupported("slime case labels without a body")
    return out, default


def build():
    text = open(DB_CS, encoding="utf-8").read()
    toks = tokenize(text)
    model = ClassModel(toks)
    interp = Interp(model)
    # Populate, and the methods it reaches
    interp.run_method("Populate", [])
    # Static sites in the reached methods
    reached = set()
    todo = ["Populate"]
    while todo:
        name = todo.pop()
        if name in reached or name in REGISTER_CALLS or name in RUNTIME_CALLS:
            # the registration API bodies are the interpreter's builtins, not pristine registrations
            continue
        reached.add(name)
        s, e = model.body_tokens(name)
        for j in range(s, e):
            tok = toks[j]
            if tok[0] == "id" and tok[1] in model.methods and j + 1 < len(toks) and toks[j + 1] == ("op", "("):
                todo.append(tok[1])
    return model, interp, reached


SITE_RE = None


def static_sites(model, names):
    """Token indices of the registration calls, rule constructors and chain methods in the given methods."""
    toks = model.toks
    sites = {}
    for name in names:
        s, e = model.body_tokens(name)
        for j in range(s, e):
            tok = toks[j]
            nxt = toks[j + 1] if j + 1 < len(toks) else ("eof", None)
            if tok[0] == "id" and tok[1] in REGISTER_CALLS and nxt == ("op", "("):
                sites[j] = "register"
            elif tok[0] == "id" and tok[1] == "ItemDropRule" and nxt == ("op", "."):
                sites[j] = "factory"
            elif tok[0] == "id" and tok[1] == "new":
                cls = toks[j + 1][1]
                if j + 2 < len(toks) and toks[j + 2] == ("op", "."):
                    cls = cls + "." + toks[j + 3][1]
                if cls.startswith("Conditions.") or cls.split(".")[-1] in RULE_CLASSES or \
                        cls.split(".")[-1].startswith("LegacyHack") or cls == "DropOneByOne.Parameters":
                    sites[j] = "ctor"
            elif tok[0] == "id" and tok[1] in CHAIN_METHODS and j > 0 and toks[j - 1] == ("op", ".") \
                    and nxt == ("op", "("):
                sites[j] = "chain"
    return sites


def check_sites(model, interp, reached):
    """Every static site in the reached methods must have run through the interpreter."""
    sites = static_sites(model, sorted(reached))
    executed = interp.sites_executed
    unknown = [j for j in sites if j not in executed]
    unreached = static_sites(model, [n for n in model.methods if n not in reached])
    return sites, unknown, unreached


def render(interp, model):
    em = Emitter()
    regs = []
    for seq, (target, node) in enumerate(interp.by_type_seq):
        if not isinstance(node, Node):
            raise Unsupported("registration of a non-rule")
        if not isinstance(target, int) or target == 0:
            raise Unsupported(f"registration to net id {target!r}")
        regs.append((target, seq, em.index(node)))
    excl = []
    for ty, n in interp.excluded:
        if not isinstance(n, Node):
            raise Unsupported("exclusion of a non-rule")
        excl.append((ty, em.index(n)))
    globals_idx = []
    for n in interp.globals:
        if not isinstance(n, Node):
            raise Unsupported("global registration of a non-rule")
        globals_idx.append(em.index(n))
    nodes_text = [em.rs_node(n) for n in em.nodes]
    slime, _ = parse_slime_table(SLIME_CS)
    types = {t for t, _, _ in regs if t > 0}
    variants = {t for t, _, _ in regs if t < 0}
    lines = []
    lines.append("//! GENERATED by tools/gen-drop-rules.py from pristine ItemDropRules/ItemDropDatabase.cs and")
    lines.append("//! SlimeBodyItemDropRule.cs (plans/59 ABI 40 unit 53, D7). Do not edit.")
    lines.append("//!")
    lines.append(f"//! {len(em.nodes)} rule nodes, {len(regs)} registrations ({len(types)} NPC types, "
                 f"{len(variants)} variant net ids), {len(globals_idx)} global rules.")
    lines.append("")
    lines.append("#![allow(clippy::all)]")
    lines.append("")
    lines.append("use super::drop_rules::{Chain, ChainKind, Cond, Kind, Node, OneByOneParams, RuleId};")
    lines.append("")
    lines.append("/// The rule arena. Index = `RuleId`.")
    lines.append("pub fn builtin_nodes() -> Vec<Node> {")
    lines.append("    vec![")
    for t in nodes_text:
        lines.append(f"        {t},")
    lines.append("    ]")
    lines.append("}")
    lines.append("")
    lines.append("/// The global rules, in registration order.")
    lines.append("pub fn builtin_global() -> &'static [RuleId] {")
    lines.append(f"    &[{', '.join(str(x) for x in globals_idx)}]")
    lines.append("}")
    lines.append("")
    lines.append("/// Every type or variant registration: (target net id, sequence number, rule), in call order.")
    lines.append("/// A positive target is an NPC type; a negative one is a variant net id registered directly.")
    lines.append("pub fn builtin_registrations() -> &'static [(i32, u32, RuleId)] {")
    lines.append("    &[")
    for target, seq, idx in regs:
        lines.append(f"        ({target}, {seq}, {idx}),")
    lines.append("    ]")
    lines.append("}")
    lines.append("")
    lines.append("/// Type rules a variant net id does not get (its copy was removed): (variant net id, rule), in call order.")
    lines.append("pub fn builtin_excluded() -> &'static [(i32, RuleId)] {")
    lines.append("    &[")
    for ty, idx in excl:
        lines.append(f"        ({ty}, {idx}),")
    lines.append("    ]")
    lines.append("}")
    lines.append("")
    lines.append("/// `SlimeBodyItemDropRule.GetDropInfo`: the (minimum, maximum) stack for an item the slime holds.")
    lines.append("pub fn slime_drop_range(item: i32) -> (i32, i32) {")
    lines.append("    match item {")
    for lab in sorted(slime):
        lo, hi = slime[lab]
        lines.append(f"        {lab} => ({lo}, {hi}),")
    lines.append("        _ => (1, 1),")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    text = "\n".join(lines)
    return text, len(em.nodes), len(regs), len(globals_idx), len(types), len(variants), len(slime)


def main():
    check = "--check" in sys.argv
    model, interp, reached = build()
    sites, unknown, unreached = check_sites(model, interp, reached)
    text, nodes, regs, globs, types, variants, slime_n = render(interp, model)
    print(f"reached methods: {len(reached)} of {len(model.methods)}; reached sites: {len(sites)}; "
          f"accounted: {len(sites) - len(unknown)}")
    print(f"unreached API sites (not counted): {len(unreached)}")
    print(f"registrations: {regs} (global {globs}), rule nodes: {nodes}, NPC types: {types}, "
          f"variant net ids: {variants}")
    print(f"slime cases: {slime_n}")
    print(f"unknown: {len(unknown)}")
    if unknown:
        for j in unknown[:20]:
            print("  unknown site at token", j, model.toks[j], file=sys.stderr)
        raise SystemExit(f"gen-drop-rules: {len(unknown)} unknown sites")
    if check:
        cur = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        if cur != text:
            print(f"{OUT} would change", file=sys.stderr)
            sys.exit(1)
        print("drop table is current")
        return
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    print("wrote", OUT)


if __name__ == "__main__":
    try:
        main()
    except Unsupported as e:
        print("gen-drop-rules: unsupported:", e, file=sys.stderr)
        sys.exit(2)
