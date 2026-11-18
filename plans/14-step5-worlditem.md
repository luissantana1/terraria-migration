# Plan: Step 5, batch 1 — `WorldItem` in native memory (no ownership move)

> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Background: `plans/13-step5-tile-grid-scope.md` and, in `LOG.md`, "Step 5: the cheap path does not
> exist", "the aliasing wall is specific to tiles", and "Step 5's first subject: `WorldItem`".
> **This batch moves no ownership.** C# stays authoritative throughout.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Why `WorldItem` and not the tile grid

The grid is deferred: 51 confirmed dangerous aliased bindings and 779 unresolvable without a precise
call graph. `WorldItem` has **19 fields, one reference (`Name`), 108 B × 401 slots ≈ 43 KB, one slot
replacement, two detached instances, no null-as-state, no address-of, no reflection, no
`Clone`/`CopyFrom`, no identity comparisons** — and two properties nothing else has:

- **The oracle already hashes items per tick** (`Oracle.cs:1284`), so Step 5's pass criterion exists
  already.
- **Items are already exercised in situ** (`Oracle.cs:1043`, tile breaking "and the item drops it
  creates"), which is the property Tier 0, lighting and `Collision` all lacked.

## The work

1. **Verify the field set and the packed size** against `WorldItem.cs` before anything else. The
   survey says 19 fields, 18 value, 1 reference, 108 B packed. The tile-grid episode began with my
   miscounting fields; do not inherit a number.
2. **`layout.rs`**: explicit offsets and sizes for the 18 value fields, with a **startup
   size-and-offset assertion on both sides** — C# computing the same offsets and failing loudly on
   disagreement. This is the guide's requirement and it is the thing that makes every later step
   trustworthy.
3. **Decide `Name`** explicitly and record it. Recommendation: it stays in C# unless
   `WorldItem.UpdateItem` (`:343`) or anything it calls reads it. Check rather than assume.
4. **Allocate the native buffer** (401 slots) and **mirror every C# write** into it. C# remains the
   source of truth; nothing reads from native memory yet. Enumerate the write sites first, into
   `LOG.md`, the way branches were enumerated for Tier 0.
5. **Compare per tick, full-state**: hash the native buffer and require equality with the C# side on
   every tick of a 600-tick run. A mismatch means the write enumeration is incomplete — which is the
   whole point of doing this before ownership moves.

**Stop and report when step 5 is clean.** Ownership, and any Rust-side item logic, are later batches.

## Acceptance

- Field set and packed size verified against the source, stated.
- Offset assertions present and passing on both sides; show the failure mode works by perturbing one
  offset deliberately and confirming it is caught, then reverting.
- Write-site enumeration in `LOG.md`, with a count.
- **600-tick run: native buffer and C# agree on every tick**, including ticks where items are created,
  picked up and destroyed. State the number of ticks on which any item was active, and the peak active
  count — if those are near zero the subsystem is not exercised after all and that is a stop-and-report.
- Default baseline byte identical to `oracle/mybase.txt`.
- `cargo test --release` green. Real saves unchanged (`36be1e8e59558b175afd4db6303424b8`).
- The repeat rule for any rng-only disagreement.

## Do not

- Move ownership, or read from the native buffer anywhere the game can see.
- Touch the tile grid.
- Port `UpdateItem` or any item logic. This batch builds and verifies a mirror, nothing else.
- Commit.

## Report back

The verified field set and size, the `Name` decision, the offset-assertion check including the
deliberate-perturbation result, the write-site count, the per-tick comparison result with the active
counts, and the baseline check. Name anything you could not enumerate and why.
