# Plan: P23-LAB-002 — repair `LifecycleSweep`'s shallow clone and bring it under the guard

> Inserted into `plans/41-projectile-sliced-roadmap.md` **before P23-FINAL-C4**. One row, then stop.
> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## The defect

`csharp/common/PortDiag/ProjectileBridge.cs:282`:

    Projectile[] savedProjectiles=(Projectile[])Main.projectile.Clone();

**This is leak 1 verbatim, not a variant of it.** A shallow array clone produces a new array holding
the *same* `Projectile` objects, so anything the swept code mutates through a slot is mutated in the
"saved" copy too. Restoring the array afterwards restores nothing. That exact construct produced the
delayed four-draw RNG divergence at tick 516 while every individual command comparison passed, and it
is still live — in `LifecycleSweep`, which **sits outside the `LaboratoryGuard` added by LAB-001**.

**Do not touch lines 283–284.** `generations` is `int[]` and `keys` is `int[,]`; for value-type arrays
a shallow clone *is* a deep copy. Changing them would be noise.

## The work

1. **Replace the clone with the disposable-swap pattern** that `KillCommonSweep` already uses: swap in
   a genuinely disposable `Main.projectile` whose slots are new objects, run, then restore the
   original array object. Follow `KillCommonSweep`'s shape rather than inventing a second idiom.
2. **Bring `LifecycleSweep` inside `LaboratoryGuard`** so its storages are fingerprinted before and
   after, exactly as the Kill laboratory's are.
3. **Record in `plans/41` that `PROJECTILE_LAB_GUARD=1` is mandatory for every checkpoint row** — the
   `CP`-prefixed rows and any 600-tick pair. The guard costs roughly 10x wall clock per arm (measured: unguarded 1-tick arm 52-56 s, guarded 530-610 s, so a guarded arm does not fit the 180 s repo-script cap), which is the right trade
   to skip in ordinary slices and the wrong one to skip in the runs where leaks have historically
   surfaced. A guard nobody sets during the runs that matter is close to no guard.

## Acceptance

The decisive test is the one LAB-001 established — **the detector must catch the defect being
repaired**:

1. With the repair in place, **reintroduce the shallow clone in `LifecycleSweep`** and confirm the
   guard reports a leaked `Main.projectile` **at the sweep, immediately**, not as later drift. Revert
   and verify byte-identically. If the guard does *not* catch it, the guard does not cover
   `LifecycleSweep` yet and step 2 is incomplete.
2. A clean control with the same filter: zero leaks.
3. Focused guarded pair byte-identical between shadow and `RUST_LIVE=1`, matching baseline tick 0,
   zero unsupported paths, zero mismatches, zero leaks.
4. Full Rust suite passes; Rust, server and host builds at zero errors; `projectile-lifecycle` a
   zero-edit fixed point in both private trees.
5. Save hashes unchanged. **Capture the pre-set first this time** so the post-set can be compared
   against it rather than against memory.

## Explicitly the next row, not this one

The inventory additions you identified — `Main.Achievements` (reachable: Kill pump case 10 completes
`TO_INFINITY_AND_BEYOND`, counted as `_killAchievementCommands`, and persistent **outside** every save
file we hash) and the six tracked-sound sites — are the row after this. Do not fold them in; a repair
and an extension in one row muddies which change the acceptance proved.

## Do not

- Begin C4.
- Touch lines 283–284.
- Weaken `KillCommonSweep` or the LAB-001 guard; this extends their coverage.
- Commit, unless the operator asks.

## Report back

The replacement's shape, whether the guard caught the reintroduced clone and where, the clean control,
the focused pair's numbers, builds, fixed points, and the before/after save hashes.
