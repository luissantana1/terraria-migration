# Plan: P23-LAB-001 — systematise the Kill laboratory's isolation

> Inserted into `plans/41-projectile-sliced-roadmap.md` **before P23-FINAL-C4**. One row, then stop.
> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Why this row exists

The laboratory lets a C# reference run so its decisions can be recorded, then restores the world so
the game proceeds untouched. **Its isolation has leaked three times, each found by a failure rather
than by design, and twice as a *delayed* failure far from its cause:**

1. a shallow `Main.projectile` **array clone** — new array, shared objects — let synthetic children
   mutate saved projectiles → **delayed four-draw RNG divergence at tick 516**, while every individual
   command comparison passed;
2. the type-1053 reference placed **lava** during command recording; tiles were not isolated at all
   → delayed baseline drift, repaired by snapshotting `[0,16)²`;
3. spawns from an earlier run **survived in `Main.projectile`** and were selected by later sweeps
   → shadow mismatch during P23-FINAL-C3.

Three storages, three repairs, each prompted by the next failure. The design is "block the holes we
have hit", which cannot stop hole number four.

**This row is sequenced before C4 deliberately.** C4 covers services 1, 6, 7 and 11 — packed entity
decisions and *explicit host effects* — so it touches more storages than C3 did. The cost of a leak
is asymmetric: minutes inside a focused slice, a bisect through everything since the last good
checkpoint if it surfaces in a 600-tick run.

## The work

### 1. Enumerate, do not recall

Write the inventory in `LOG.md` **before** code: every mutable thing a Kill reference can reach.
Start from the references that exist (`ReferenceK23Service`, `ReferenceK23ExactSpawn`,
`ReferenceRainbowSlimeDeath`, `ReferenceType385Spawn`, the falling-tile and item-return references)
and read what each writes. Known members: `Main.projectile`, `Main.dust`, `Main.gore`, `Main.item`,
NPC slots, the tile and liquid window, wiring, achievements, tracked sound slots, **the `Main.rand`
cursor**, and any `Main` statics a reference assigns.

State for each: snapshot granularity, and whether identity or value or both must be preserved.

### 2. Snapshot and restore by identity *and* value

Leak 1 is the proof that identity matters: restoring the array is useless when the objects inside it
were shared and mutated. Where a storage holds reference types, either swap in genuinely disposable
instances or deep-restore the fields that were touched.

### 3. One test per storage that deliberately dirties it

Mutate each enumerated storage inside a laboratory run and assert exact restoration. An isolation
nobody has watched fail is not evidence — the same standard as the layout offset assertion, which was
proven by deliberately perturbing `shimmerTime`.

### 4. Fail closed — the part that actually pays

Hash a broad sweep of game state immediately before and immediately after each laboratory run, and
assert equality. **This is the only mechanism that catches a leak from a storage nobody enumerated**,
which is what happened all three times. A leak then surfaces **in the slice that caused it**, not as a
divergence hundreds of ticks later.

Make the hash broad and cheap rather than precise: entity array contents, the tile/liquid window, the
RNG cursor, and the counters. If it is too slow for every call, gate it behind an env flag that the
focused pairs and the checkpoint rows set.

## Acceptance — the three historical leaks are the test set

The strongest acceptance available is that the detector catches **real** failures, not hypotheses.
Reintroduce each historical leak deliberately, one at a time, and confirm the new mechanism catches it
**immediately and locally**:

| Leak | Reintroduce by | Must be caught |
|---|---|---|
| 1 | restoring `Main.projectile` as a shallow clone instead of a disposable swap | at the laboratory run, not at tick 516 |
| 2 | skipping the tile/liquid snapshot while running the type-1053 reference | at the laboratory run, not as later drift |
| 3 | not clearing the array between runs | at the laboratory run |

Revert each after proving it is caught, and verify the revert byte-identically.

Plus the standing bar: the full Rust suite passes; Rust, server and client builds have zero errors;
`projectile-lifecycle` is a zero-edit fixed point in both private trees; a focused paired run is
byte-identical and matches baseline tick 0 with zero unsupported paths and zero mismatches; all ten
save hashes unchanged.

**And fix the `TEST_LOCK` fragility while here, if it is cheap.** A panic while holding the lock
failed 57 tests during C3 and obscured the one real cause. A guard that releases on unwind, or not
sharing a global lock, prevents the next missing fixture doing the same.

## Do not

- Begin C4. One row, then stop.
- Weaken any existing isolation. `KillCommonSweep` must keep swapping disposable
  `Main.projectile`/`dust`/`gore` arrays and snapshotting tiles `[0,16)²`; this row **generalises**
  that, it does not replace it with something looser.
- Commit, unless the operator asks.

## Report back

The enumerated inventory and anything it turned up that was not already isolated; the per-storage
restoration tests; the before/after detector and its cost; and for each of the three historical leaks,
whether the detector caught it and where. Name any storage you could not enumerate or could not hash,
and why.
