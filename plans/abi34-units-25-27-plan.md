# ABI 34 units 25, 26, 27: buff chain (`UpdateBuffs`, entry 400)

Status: **done (smoke only)** at `6cd518c`, 2026-11-30: units 25-27 ported, no stops, not admitted. Result in `plans/player-abi34-brief.md`, section "Status at `6cd518c`". Written 2026-11-30 after the units 32/33 smoke pass.

## Scope

- Entry 400 is `UpdateBuffs`. It needs units 25, 26 and 27 together; none is admitted on its own.
- Pristine source: `terraria-reference/decompiled-pristine/Terraria/Player.cs`, `UpdateBuffs` from line 9942 to 12155.
- Split (confirm before porting):
  - unit 25 (segment A): 9942 to the first segment boundary, verified earlier.
  - unit 26 (segment B): the next verified boundary, verified earlier up to 11393.
  - unit 27 (segment C): 11394 to 12155. **Not verified.** Read it in full first.
- Stubs to fill: `rust/crates/terraria_rs/src/player/u25_buffs_a.rs`, `u26_buffs_b.rs`, `u27_buffs_c.rs` (38 lines each). C# host files: `csharp/common/PortDiag/PlayerUnit25BuffsA.cs` and the matching 26/27 files.

## Rules (same as units 31-33)

1. Phases in source order. Each statement is native (record write), a CALL (managed statement), or a `NOT_ADMITTED` stop. Nothing is skipped silently.
2. Decline only before the first side-effecting CALL. A managed re-run after a partial native run repeats that CALL's effect. If a stop is needed after a side effect, report it instead of declining.
3. Reuse existing CALL ids before adding new ones. Search the existing CALL table in `player.rs` and `PlayerCalls.cs` first. New ids start at 602. Each new id needs a C# executor in `PlayerArmorCalls.cs` (or a sibling file for buffs) and a constant in `player.rs`, and the dispatch range in `PlayerCalls.cs` must cover it.
4. Items and world state come from `ctx` and `facts`, the same way units 31-33 read them. Do not add a world input field.
5. Do not admit anything. Do not change `ADMITTED` or `admits()`. Do not run a census, a fixture or a live game.

## Steps

1. Read pristine `UpdateBuffs` 9942-12155 in full. Write the segment boundaries and the statement counts (assignments, if-blocks, CALL sites, switch cases) into the commit message of the first commit.
2. Inventory the CALLs the body makes: name, pristine line, existing id or "new". Write the inventory to `plans/abi34-units-25-27-calls.md`.
3. Port unit 25, then 26, then 27. One commit per unit. Each commit must build on its own (`cargo test -p terraria_rs`, `tools/build-server.sh`, `tools/build-host.sh`).
4. Unit tests for each non-trivial branch, including the CALL sequence and the decline rule (decline only before the first side effect).
5. Commit locally with the Co-Authored-By line. Stage only the files you changed. Push nothing.

## Smoke (the only check this plan asks for)

- `cargo test -p terraria_rs` passes.
- Server and host builds show zero errors.
- Report the commit hashes, test counts and build results.

## Stop conditions

- A statement you cannot express natively or as a CALL: record it as a stop, with its pristine line, and continue the rest.
- Segment C cannot be read or does not split cleanly: stop after reading it and report.
- Any need to admit, change admission, or run a census or fixture: stop and ask.

## Not in this plan

- Parity, differential, census or live runs for units 25-27.
- The index-105 decision (unit 33), the enforcement of the decline rule in code, and the admission of 32/33. Those wait for the owner.
