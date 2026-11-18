# Plan: integrate Tier 0 (pure geometry in `Collision`)

> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Read `plans/07-tier0-pure-geometry.md` first — its "Reachability audit" and the three seam
> sections are the evidence behind every choice here, and it has the per-unit traps.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## What this batch is, and what it cannot be

Four units of pure geometry move to Rust, **verified by sweep only**. None of them is reachable in
situ on the headless oracle: unit 1 measured 0 calls in 600 ticks, unit 5's call sites all sit inside
`Damage_PVE` behind `owner == Main.myPlayer` (`Projectile.cs:12521`), unit 4 needs a conveyor belt,
and unit 6 is portal-gun only. See "The oracle's structural limit" in `STEPS.md`.

**Stated plainly, because it must not be glossed:** this batch produces units whose **arithmetic is
proved and whose integration is not**. `LOG.md`'s standing rule is that a sweep proves arithmetic and
only in-situ coverage proves integration, and neither substitutes for the other. These ship with the
integration half missing, by necessity rather than by choice. The operator has decided to proceed on
that basis; the job is to make the arithmetic half as strong as it can possibly be, and to record the
gap per unit rather than let it blur.

A consequence that changes the acceptance: **`RUST_LIVE=1` byte-identical is not evidence for these
units.** With zero in-situ calls a live run would be byte identical whether the Rust is right or
wrong. Run it anyway as a **regression guard on the wiring** — it must not perturb the baseline — but
do not report it as unit evidence.

## Units, in this order

| # | C# | Line | Donor |
|---|---|---|---|
| 1 | `CheckAABBvAABBCollision` | `:186` | `overlaps` (`../terraria-port/engine/crates/sim/src/items.rs:29`) — same four strict inequalities, different conjunction order |
| 5 | `CheckAABBvLineCollision` (lineWidth overload) | `:275` | none |
| 4 | `CheckAABBvLineCollision2` | `:265` | none |
| 6 | `DistFromSeg` `:122`, `PointOnLine` `:136`, `OneDimensionalIntersection` `:142`, `FindOverlapPoints` `:169` | none |

Unit 1 first: it is the only one with a donor and it is unit 5's callee, so it is the cheapest place
to find the harness works. **Then stop and report before unit 5.**

Unit 5 before unit 4, because unit 4 delegates to unit 5 at `:270` — once unit 5 is in Rust, unit 4
is a thin wrapper and its sweep can reuse unit 5's.

### Explicitly NOT in this batch

- **Unit 2 (`collisionOutcode` `:195`) and unit 3 (`CheckAABBvLineCollision` 4-arg `:227`) are dead
  code.** Nothing in the tree calls unit 3; unit 2's only callers are inside unit 3. Porting them
  would create replacements with no integration evidence *by construction* and no caller to regress.
  If they move at all it is as deletions under the guide's Step 7, which is a separate decision.
  **Do not port them. Do not delete them either.**
- `CheckLinevLine` (`:69`) — Tier 2, the `Vector2[]` allocation is its interface.

## Per-unit requirements that are easy to get wrong

These are all from `plans/07`, re-stated here so nothing is missed:

1. **`Epsilon` (`:61`) crosses as an explicit scalar parameter.** Do not bake it into Rust as a
   constant. It is `public static float`, nothing in the tree writes it, and its value is genuinely
   `MathF.E` ≈ 2.7182817 (confirmed from the IL — do not re-derive). **The sweep asserts
   `Collision.Epsilon == MathF.E`**, because a wrong constant would otherwise pass a shadow
   comparison against our own copy of the mistake.
2. **The float widening at `:129` and `:139`.** `DistFromSeg` returns `double` from `float` inputs,
   and `:129` compares `num5 < (double)Epsilon`; `:139` does the same. Mirror the widening exactly —
   do **not** compute in `f32` and widen at the end. This is the same class of error as the
   `DamageVar` round export, which passed shadow mode, in-situ *and* a byte-identical live run while
   being wrong.
3. **Second results get compared, not just returns.** `DistFromSeg` writes `ref float u`; unit 5
   writes `ref float collisionPoint`. Both are part of the result.
4. **`FindOverlapPoints` returns 0, 1 or 2 `float`s** (`:169`–`:184`) and **the length is semantic**.
   It crosses as a count plus two floats, and the shadow comparison must compare the count.
5. **Three of unit 6's four methods are private**, as is `OneDimensionalIntersection`. The sweep needs
   a test-only accessor or reflection — the route the knockback fingerprint used.
6. **`OneDimensionalIntersection` returns `Vector2[]`** built from a `List<Vector2>`. Decide
   explicitly whether it crosses at all or stays in C# with only `FindOverlapPoints` moving. **A
   `List`-building allocator is not a good boundary unit** — recommendation: port
   `FindOverlapPoints` and leave `OneDimensionalIntersection` in C#, and say so in the report.

## Verification, per unit

Since the sweep is carrying the entire weight, it has to be better than the previous ones:

1. **Sweep breadth is the acceptance.** `collisionOutcode`-style bitmask logic is gone with unit 2,
   but unit 5 has early-outs and unit 1 has four short-circuiting comparisons. Enumerate the branches
   from the decompile first, write them in `LOG.md`, then build a sweep that reaches **every one**,
   and say per branch how many sweep cases hit it. A branch with 0 cases is a failed acceptance, not
   a footnote.
2. **A mutation per branch**, each caught by the sweep. State the mutation, the branch, and the
   mismatch count it produced. A mutation that survives is either an unreached branch or a swallowed
   difference — rule 2 in `plans/05` applies: do not read a survival as unreachable without a second
   line of evidence.
3. **Deliberate edge cases**, chosen because they could fail: zero-dimension boxes; exactly-touching
   boxes (the inequalities are strict, so touching is **not** a collision); a degenerate segment with
   `a1 == a2`; a line entirely inside the box; a line entirely outside on each side; `lineWidth = 0`
   and a large `lineWidth`. For unit 6, points exactly `Epsilon` from the segment, since that is the
   comparison being ported.
4. **Shadow call count and mismatch count, separately, per export.** Zero calls proves nothing.
5. **`RUST_LIVE=1` run byte identical including `rng`**, and the default baseline still byte
   identical to `oracle/mybase.txt` — as a **wiring regression guard only**, reported as such.
6. `cargo test --release` green.
7. Real saves unchanged: world `36be1e8e59558b175afd4db6303424b8`.

**The rng rule applies to how you read any disagreement**: rng-only — hash and every other field
identical, `rng` alone differing — is repeated before it is read; a repeat that also disagrees is a
failure; anything touching a hashed field is a failure at once.

## Record in `STEPS.md`, per unit

Each unit's row must say **"arithmetic only — unreachable in situ on this oracle"** with the reason
(unit 1: 0 calls measured; unit 5: `Damage_PVE` gate; unit 4: no conveyor belt; unit 6: portal-gun
only). Do not write "PASSED" unqualified for any of them.

## Do not

- Port units 2 or 3, or delete them.
- Change `Main.myPlayer`, `Main.netMode`, or `dedServ` to make anything reachable.
- Run the game. Console and headless server only.
- Commit anything.
- Reopen the rng drift hunt.

## Report back

Per unit: the branch enumeration and sweep cases per branch, call counts and mismatch counts per
export, the mutation results branch by branch, the edge cases and their outcomes, the wiring
regression result, and the `Epsilon` assertion. Name any branch you could not reach and why. Say
plainly if something is uncertain rather than presenting it as settled — this will be independently
re-run before it is committed.
