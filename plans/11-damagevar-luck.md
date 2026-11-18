# Plan: item 4 — `DamageVar`'s luck branches

> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Background: `plans/04-damagevar.md`, and in `LOG.md` the entries "Batch 05, item 4", "closed as a
> known intermittent" and "The rng drift is general, not luck-specific".
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## This is a verification gap, not a port. Do not write a new export.

`Main.DamageVar` (`Main.cs:67620`) already hands Rust exactly two things — `DamageVarScale` and
`DamageVarRound` — and **the luck branches call those same two exports, nothing else.** Every `rand`
draw and every comparison, including `num2 > num` and `num3 < num`, stays in C# by design. So there
is no new arithmetic to move and no new boundary to decide. If you find yourself designing an export,
stop: the scope has drifted.

What was missing is coverage: the luck paths were wired and exercised, but their **mutation tests
were never run**, because at the time the luck configuration had an unexplained `rng` outlier and a
mutation cannot be read against a baseline that may move.

**That blocker is gone.** The drift is now known to be general rather than luck-specific (a default
run drifted on its own), and the repeat-before-reading rule is in force and has been exercised twice.
So the luck configuration can be made deterministic in the same sense everything else is.

## The branch structure, from the body

Ten outcomes, and the **draw count differs between them**, which is why `rng` is the acceptance
criterion and not a footnote:

| # | Branch | `rand` draws |
|---|---|---|
| L1 | `DebugOptions.NoDamageVar` early return | 0 |
| L2 | base roll, always | 1 (`k`) |
| L3 | `luck > 0f`, roll **fails** (`rand.NextFloat() >= luck`) | 2 |
| L4 | `luck > 0f`, roll **passes** | 3 (`k`, `NextFloat`, `k2`) |
| L5 | L4 and `num2 > num` → candidate taken | 3 |
| L6 | L4 and `num2 <= num` → candidate discarded | 3 |
| L7 | `luck < 0f`, roll **fails** | 2 |
| L8 | `luck < 0f`, roll **passes** | 3 (`k`, `NextFloat`, `k3`) |
| L9 | L8 and `num3 < num` → candidate taken | 3 |
| L10 | L8 and `num3 >= num` → candidate discarded | 3 |
| L11 | `luck == 0f` → neither branch | 1 |

Verify this table against the body before relying on it; it is read, not measured.

## The work, in this order

1. **Determinism of the `ORACLE_LUCK=1` configuration.** Two 600-tick runs byte identical including
   `rng`, under the repeat rule: an rng-only disagreement is repeated before it is read, a repeat that
   also disagrees is a failure, anything touching a hashed field is a failure at once. State the
   number of repeats you needed. This is the gate everything below depends on, so do it first and
   report if it will not hold.
2. **Branch counters, one per row above**, with a hit count each. A row with zero hits is not covered,
   and the luck schedule must be adjusted until every reachable row has hits. L1 is reachable only
   through `DebugOptions.NoDamageVar`; if that is not settable, record it as unreachable with the
   reason rather than leaving a blank.
3. **The `rng` check per branch.** For each row, assert the **expected draw count** against the
   measured cursor movement. This is the part the earlier work never did, and it is the strongest
   evidence available for this unit: a luck branch that draws the wrong number of values is a
   divergence the hash alone would not catch.
4. **Mutations.** Two kinds, and both are needed:
   - **Rust-side**, on `DamageVarScale` / `DamageVarRound`, to confirm the gate still sees value
     errors on the luck paths specifically. Note these bite on *all* branches at once, so they prove
     the path is live, not that a particular row is covered.
   - **C#-side control flow**, to prove each row is distinguishable: flip `num2 > num` to `>=`, flip
     `num3 < num` to `<=`, and invert one roll test. Each should be caught, and each tells you a row
     is genuinely exercised. Restore after each, and verify the restore.
5. **`RUST_LIVE=1` on the luck configuration**, byte identical including `rng`, plus the default
   configuration still byte identical to `oracle/mybase.txt`.

## The limit that is permanent, and must be recorded

The luck values come from a **scripted assignment plus a direct `DamageVar` call**, not from a
player-owned projectile. The game's own luck path is `Projectile.cs:12971`
(`ownedBySomeone ? Main.DamageVar(num15, Main.player[owner].luck)`), which sits inside `Damage_PVE`,
which is gated on `owner == Main.myPlayer` (`Projectile.cs:12521`). On a dedicated server that is
unreachable: owner 0 never deals damage, owner 255 is not player-owned. See "The oracle's structural
limit" in `STEPS.md`.

So `STEPS.md` must say, for item 4: **luck branches verified by a scripted direct call; the game's
own projectile path is unreachable on this oracle.** Same honesty as `swing_damage`'s row. Do not
write "PASSED" unqualified.

## Also

`ORACLE_LUCK=1` is a **separate configuration with its own baseline**. The default baseline must stay
byte identical to `oracle/mybase.txt` — verify and state it. Standing rules: measure any `Math.*`
primitive under Mono rather than assuming .NET semantics (`Math.Round` is already in this unit);
console and headless server only; no game runs; no commits.

## Report back

Per branch row: hit count, expected vs measured draw count, and the mutation result. Plus the
determinism result and how many repeats it needed, the `RUST_LIVE` result, and the default-baseline
check. Name any row you could not reach and why.
