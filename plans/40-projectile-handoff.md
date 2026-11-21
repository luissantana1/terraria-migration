# Projectile Migration Handoff (2026-11-20)

## Objective and current boundary

The active objective is still the full Projectile migration through ABI 23-27. Do **not** treat the current
Kill corpus as completion. ABI remains 23. ABI 24 (update/movement), ABI 25 (all AI), ABI 26
(damage/interactions), and ABI 27 (remaining gameplay and scheduler replacement) have not started.

The accepted ABI-23 checkpoint is type 587:

- 193 reviewed active Kill types;
- 396 targeted Kill calls and 398 calls in each paired 600-tick run;
- zero unsupported paths and zero Projectile mismatches;
- shadow, Rust-live, and `oracle/mybase.txt` traces are byte-identical;
- 226 Rust tests pass;
- client and server builds have zero errors;
- evidence is in `reports/projectile-abi23-kill/rainbow-slime-*-600.txt` and
  `reports/run-server-579754.log` / `reports/run-server-580045.log`.

The accepted checkpoint and its prior history are recorded in `plans/39-projectile-ownership.md`,
`STEPS.md`, `csharp/WIRING.md`, and `LOG.md`.

## Work in progress: type 616

Type 616 has been implemented but is not yet fully accepted.

Implemented:

- Rust admits type 616 in `rust/crates/terraria_rs/src/projectile.rs`.
- Rust center-resizes it to 80x80, emits visual recipe 70, then requests the existing taped `Damage`
  service.
- The managed recipe in `csharp/common/PortDiag/ProjectileBridge.cs` reproduces the original sound,
  4 smoke dusts, 80 flame dusts, one gore, and RNG order.
- The restored Kill lab includes type 616 and requires a damage command.
- Rust test `type_616_centers_visual_geometry_before_damage` passes.
- Server build passes with zero errors.
- Focused one-tick shadow/live traces are identical, zero mismatches:
  `reports/projectile-abi23-kill/type616-shadow.txt`,
  `reports/projectile-abi23-kill/type616-live.txt`,
  `reports/run-server-584723.log`, and `reports/run-server-584722.log`.
- The 600-tick shadow run completed with 400 Kill calls, zero unsupported paths/mismatches, and is
  byte-identical to `oracle/mybase.txt`:
  `reports/projectile-abi23-kill/type616-shadow-600.txt`,
  `reports/run-server-585429.log`.

Still required for type 616:

1. Run the missing Rust-live 600-tick test:

   ```bash
   RUST_LIVE=1 ./tools/run-oracle-server.sh Kingdom_of_Hoodlums \
     reports/projectile-abi23-kill/type616-live-600.txt 600
   ```

2. Require byte equality among the new live trace, the type-616 shadow trace, and `oracle/mybase.txt`.
3. Run the complete `cargo test --release` suite. Expected total is 227 tests.
4. Rebuild both managed targets. Server already passes; host must be rebuilt after recipe 70.
5. Run `git diff --check`.
6. Only after all gates pass, update the four migration records to 194 active types, 398 targeted calls,
   400 paired 600-tick calls, and 227 Rust tests.

No validation process is running at handoff time. The interrupted shadow process finished normally and its
artifact was collected.

## Important recent fix: laboratory isolation

`KillCommonSweep` now swaps in disposable `Main.projectile`, `Main.dust`, and `Main.gore` arrays and restores
the original array objects. Do not revert this to an array clone. A shallow projectile-array clone allowed
synthetic child spawns to mutate saved projectile objects, producing a delayed four-draw RNG divergence at
tick 516 even though individual command comparisons passed.

`PROJECTILE_KILL_LAB_FILTER` accepts a comma-separated type list and is useful for focused pairs, for example:

```bash
PROJECTILE_KILL_LAB_FILTER=616 PROJECTILE_SHADOW=1 \
  ./tools/run-oracle-server.sh Kingdom_of_Hoodlums reports/projectile-abi23-kill/focus-shadow.txt 1
PROJECTILE_KILL_LAB_FILTER=616 RUST_LIVE=1 \
  ./tools/run-oracle-server.sh Kingdom_of_Hoodlums reports/projectile-abi23-kill/focus-live.txt 1
```

## Type 587 details

Type 587 uses command kind 26 (`KILL_COMMAND_RAINBOW_SLIME_DEATH`). Rust packs width, height, position,
old velocity, and hue. `ReferenceRainbowSlimeDeath` performs the exact slime/baby-slime rectangle filter,
NPC color blend, sound, and dust sequence. Its laboratory installs an intersecting inactive NPC slot,
verifies the alpha mutation, and restores all fields. The rewriter mode
`projectile-kill-rainbow-slime-tape` applied once and reached a zero-edit fixed point in both private trees.

## Files currently involved

- `rust/crates/terraria_rs/src/projectile.rs`
- `csharp/common/PortDiag/ProjectileBridge.cs`
- `tools/rewriter/Rewriter.cs`
- private generated trees: `server/Terraria/Projectile.cs`, `host/Terraria/Projectile.cs`
- records: `plans/39-projectile-ownership.md`, `STEPS.md`, `csharp/WIRING.md`, `LOG.md`

The worktree contains extensive pre-existing uncommitted migration work. Preserve it. Do not reset, clean,
or replace the private decompiled trees. Use `apply_patch` for tracked edits.

## Next implementation sequence

After accepting type 616:

1. Continue the remaining `KillCSharp` branches, using the decompiled method as the reference and preserving
   exact float/RNG/command order. Nearby unported branches include the 715-718 explosion family and type 589,
   but select batches by shared dependencies rather than numeric order.
2. Every external mutation needs an independently recorded shadow tape or a previously accepted tape; do not
   compare Rust against a C# path that re-enters the public Rust wrapper.
3. Keep adding each admitted type to the explicit Rust allow-list and the restored C# laboratory. A zero-call
   path is not acceptance.
4. Once every substantive `Kill` branch is owned, fold the incremental rewrites into the requested atomic
   `projectile-lifecycle` mode, add the visible lifecycle demonstration, and complete all ABI-23 gates.
5. Then proceed in order: ABI 24 update/movement, ABI 25 AI dispatch, ABI 26 damage/interactions, ABI 27
   fishing/reflection/shimmer/golf/remaining gameplay and the single native scheduler boundary.

## Validation commands and invariants

```bash
cd /home/luis/games/Terraria-port-decomp/terraria-migration/rust
cargo test --release
cargo build --release

cd /home/luis/games/Terraria-port-decomp/terraria-migration
./tools/build-server.sh
./tools/build-host.sh
PROJECTILE_SHADOW=1 ./tools/run-oracle-server.sh Kingdom_of_Hoodlums reports/projectile-shadow.txt 600
RUST_LIVE=1 ./tools/run-oracle-server.sh Kingdom_of_Hoodlums reports/projectile-live.txt 600
cmp reports/projectile-shadow.txt reports/projectile-live.txt
cmp reports/projectile-shadow.txt oracle/mybase.txt
```

All accepted runs must have nonzero targeted coverage, zero mismatches, zero unsupported Kill paths, exact
trace equality, and unchanged saves. `run-oracle-server.sh` prints the normal Terraria world hash from
`~/.local/share/Terraria/Worlds`; the oracle itself runs against `/home/luis/.cache/ref-sandbox-1`.

## Known warnings and non-blockers

- Rust tests currently emit five existing `unused_unsafe` warnings.
- Release library build emits one existing unused-import warning in `snapshot.rs`.
- Managed builds have many existing warnings but must have zero errors.
- ABI 23 is deliberately not marked complete; presentation-only adapters may stay managed, but all gameplay
  decisions required by the plan still have to migrate.
