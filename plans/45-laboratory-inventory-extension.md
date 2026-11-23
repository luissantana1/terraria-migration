# Plan: P23-LAB-003 — extend the laboratory inventory to achievements and tracked sounds

> Inserted into `plans/41-projectile-sliced-roadmap.md` **before P23-FINAL-C4**. One row, then stop.
> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Why these two, ahead of the other uncovered storages

LAB-001 enumerated ten storages and left five uncovered: `SoundEngine` tracked sounds,
`Main.Achievements`, the NetMessage queue, liquid/wiring statics outside the tile window, and
reference-typed fields (identity only). These two come first because they are **demonstrably
reachable**, not speculative.

**`Main.Achievements` is the serious one.** The Kill pump's case 10 calls
`Main.Achievements.GetCondition("TO_INFINITY_AND_BEYOND","Do").Complete()` and is counted as
`_killAchievementCommands`, so it is a live path. And achievement state **persists outside every file
the save checks cover** — those verify worlds and players. So a laboratory run can permanently
complete an achievement on the operator's profile and **nothing in the entire verification apparatus
would notice.** It is the only known storage where a leak escapes into state that is never checked.

**Tracked sounds are the lesser half but not inert.** Six sites. Service 5 plays a tracked sound and
writes its `SlotId` as a float into the spawned projectile's `localAI[0]`, so a leaked slot can feed
back into simulation state rather than staying purely audio.

## The work

Same shape as LAB-001:

1. **Read what each actually writes** before coding, and record it in the inventory in `LOG.md`.
2. **Snapshot, restore, fingerprint** — add both to `LaboratoryGuard` alongside the existing ten.
3. **A dirty-and-restore test for each**, as the ten already have.

## The likely difficulty, stated in advance

**Achievements may not expose a clean snapshot/restore.** An array can be swapped; an achievement
system may have no accessible way to un-complete a condition. If that is the case, **do not invent
one and do not reach into private state to force it.**

The honest fallback is **detect without restore**: assert the condition was *not* completed across the
laboratory run and fail loudly if it was. That catches the leak without being able to reverse it,
which is strictly better than the current position of neither detecting nor reversing it. Record which
of the two you achieved, per storage — "detected and restored" and "detected only" are different
claims and the inventory should say which.

If even detection is impossible for some part of the achievement state, say so and name it. A storage
that cannot be observed is a bound on the guard, and bounds belong in the record.

## Acceptance

1. Both storages in the inventory with their snapshot granularity and whether identity, value or both
   must survive.
2. A dirty-and-restore test per storage, passing — or, for anything that can only be detected,
   a dirty-and-**detect** test, labelled as such.
3. **Apply the LAB-002 lesson.** If you reintroduce a leak in either storage and the guard reports
   nothing, that is a finding, not a pass: establish whether the guard does not cover the path, or
   the defect is not reachable there, **before concluding either**. Report which.
4. Focused guarded pair byte-identical between shadow and `RUST_LIVE=1`, matching baseline tick 0,
   zero unsupported paths, zero mismatches, zero leaks.
5. Full Rust suite; Rust, server and host builds at zero errors; `projectile-lifecycle` a zero-edit
   fixed point in both private trees.
6. Save pre-set captured **before** the row, post-set compared against it.

## Do not

- Begin C4.
- Reach into private achievement state to force a restore that the API does not offer.
- Weaken `KillCommonSweep`, the LAB-001 guard or the LAB-002 repair; this extends their coverage.
- Commit, unless the operator asks.

## Report back

What each storage writes; whether you achieved restore or detection-only for each; the test results;
the outcome of the leak reintroduction including any case where the guard reported nothing and what
that turned out to mean; and the focused pair, builds, fixed points and save hashes.
