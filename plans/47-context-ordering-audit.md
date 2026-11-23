# Plan: P23-LAB-004 — the context-ordering audit, and a generic detector for its bug class

> Inserted into `plans/41-projectile-sliced-roadmap.md` **before P23-FINAL-C5**. One row, then stop.
> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## The bug class, found twice

| Row | Defect |
|---|---|
| C3 | `Kill` ran the reference **before** packing the snapshot, so Rust selected the reference's own type-1110 spawn |
| C4 | `KillRun` built the pump's context **after** the shadow reference ran, so the reference's own `UseAbility(false)` cleared the flag and shadow and live read different facts |

Same shape: **the harness read the world after a reference had already mutated it, so Rust saw facts
the real game would never present.** Two different pieces of pre-reference data, two separate
discoveries, both found only because a focused pair happened to disagree. There is no reason to think
there is not a third.

**And the consequence reaches backwards:** every focused result from C1, C2, C3 and the P23-0xx rows
was produced under the old ordering. Nothing failed, which suggests most references do not mutate what
the context reads — but that is an inference, not a measurement.

## Part 1 — audit by context field, not by type

**Do not audit ~200 references asking "does this touch anything the context reads".** That is
error-prone and unbounded. Invert it: the context is a **closed set of 44 fields**
(`KillContext`, `rust/crates/terraria_rs/src/projectile.rs:751`). For each field, ask **what writes the
state behind it**. Fifteen or so are plausibly reference-mutable; the rest are world constants.

Likely candidates, to confirm rather than assume:

- `local_player_active`, `local_player_dead`, `local_player_creative_god_mode`,
  `local_player_center_x/y`, `local_player_rect_*`
- `owner_player_center_x/y`, `owner_player_valid`, **`owner_set_apprentice_t3`** (already saved and
  restored by `KillCommonSweep`, so known-mutable), **`owner_mount_ability_active`** (the C4 finding)
- `type80_tile_x/y`, `type80_tile_present/active/is_127` — any reference that places or kills tiles
- `rainbow_npcs`, `rainbow_npc_count` — the rainbow-slime reference mutates NPC colour
- `k23_target_npcs/count`, `k23_target_projectiles/count`, `k23_shield`, `k23_local_player`,
  `k23_town_npcs/count` — the C1–C4 packed snapshots

For each field: name the writers, and say whether any is reachable from a reference. Then **re-run only
the types whose references can reach a field that is actually read for them.** Record the count of
types re-run and the count cleared by analysis — if the answer is "none needed re-running", that is a
result worth having, stated as a measurement rather than an assumption.

## Part 2 — the generic detector, which is the real deliverable

Fixing the ordering twice by hand will not stop a third instance. **Assert the invariant instead of
arranging it**, and the mechanism already exists: `LaboratoryGuard` fingerprints storages before and
after a sweep. Do the same to the context.

1. Build the context.
2. Run the reference.
3. **Re-build the context and compare it to the first.** Any difference means a reference mutated a
   fact Rust reads — fail the run and name the field.

That is one detector for the entire bug class, it reuses a proven pattern, and it converts "we
remembered to order this correctly" into "an incorrect order announces itself". Gate it behind the
existing `PROJECTILE_LAB_GUARD=1` if the second capture is expensive.

**Acceptance for part 2 is the same standard as LAB-001: reintroduce both historical defects and
confirm the detector catches each.** Put the context build back after the reference and confirm it
reports `owner_mount_ability_active`; do the equivalent for the C3 snapshot ordering. Revert both and
verify byte-identically.

And carry the LAB-002/C4 lesson: **a silent detector has three meanings** — uncovered, unreachable, or
repaired-by-restore. Establish which before concluding, and say so.

## Part 3 — close the guard's player bound

`c4-uncovered-mount` persisted silently because **only player 0 is under the guard**, while services 6
and 7 act on `Main.player[owner]` where owner is an index. Extend the guard's player section to the
owner slot at minimum, and state the new bound.

## Acceptance

Per part: the field-by-field writer table and the re-run list with counts; the detector plus both
reintroductions caught and reverted; the widened player coverage. Plus the standing bar — focused
guarded pair byte-identical to baseline tick 0 with zero unsupported paths, mismatches and leaks; full
Rust suite; three builds at zero errors; `projectile-lifecycle` a zero-edit fixed point in both trees;
save pre-set captured first and compared.

## Do not

- Begin C5.
- Re-run every type blindly. The audit exists to make the re-run list small and justified.
- Weaken `KillCommonSweep`, the LAB-001 guard or the LAB-002 repair.
- Commit, unless the operator asks.
