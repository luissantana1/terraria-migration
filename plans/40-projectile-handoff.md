# Projectile Migration Handoff (2026-11-21)

## Objective and current boundary

The active objective is still the full Projectile migration through ABI 23-27. Do **not** treat the current
Kill corpus as completion. ABI remains 23. ABI 24 (update/movement), ABI 25 (all AI), ABI 26
(damage/interactions), and ABI 27 (remaining gameplay and scheduler replacement) have not started.

The accepted production ABI-23 checkpoint is still type 616, bounded slice P23-000:

- 194 reviewed active Kill types;
- 398 targeted Kill calls and 400 calls in each paired 600-tick run;
- zero unsupported paths and zero Projectile mismatches;
- shadow, Rust-live, and `oracle/mybase.txt` traces are byte-identical;
- 227 Rust tests pass;
- client and server builds have zero errors;
- sandbox and normal save trees are unchanged;
- evidence is in `reports/projectile-abi23-kill/type616-*-600.txt`,
  `reports/run-server-585429.log`, `reports/run-server-36623.log`, and
  `reports/projectile-abi23-p23-000/`.

The accepted checkpoint and its prior history are recorded in `plans/39-projectile-ownership.md`,
`STEPS.md`, `csharp/WIRING.md`, and `LOG.md`.

## Active bounded slice

The authoritative queue is `plans/41-projectile-sliced-roadmap.md`. Exactly one row is active. The current
row is P23-003: add only the type-716/718 tile-effect radius/center rules, restored lab cases, and production
admission for types 715-718. Do not add type 589 or any later slice in the same task.

P23-000 accepted type 616. Its focused one-tick pair and both 600-tick arms are identical, the full suite
passes 227 tests, both managed builds have zero errors, and complete pre/post save-tree hashes match. No
validation process is running at handoff time.

P23-001 added a deliberately non-production native probe for the shared type-715-718 state transition.
Types 715/716 center a 128x128 damage hitbox and types 717/718 center a 240x240 hitbox before emitting the
ordered `Damage` request. Two focused tests cover all four types plus transactional pointer/type rejection.
Rust and the server build successfully, and the focused one-tick type-616 shadow/live regression is
byte-identical with 16 Kill calls, zero unsupported paths and zero mismatches. The production allow-list and
accepted type/call counts did not change; P23-002 must supply the independent explosion service before these
types can advance toward admission.

P23-002 added command 27 and an independent tape around the preserved `AI_147_Explosion` host service.
Rust owns the exact Damage-to-service order and packs type, staged position, dimensions and AI selector;
shadow mode compares that payload without replaying effects, while live mode can execute the preserved host
service once. The new rewrite changes the service to internal and replaces its `KillCSharp` call atomically;
both trees apply two edits once and produce zero edits on the second pass. Four focused AI-147 tests pass,
both managed targets and Rust build, and the one-tick regression remains byte-identical with zero mismatches
or unsupported paths. The command remains unreachable in production and its counter remains zero until
P23-003 adds the tile rules, laboratory coverage and allow-list admission.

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

Execute one row from plan 41, commit and push it, then stop. Every external mutation needs an independently
recorded shadow tape or a previously accepted tape; private C# references must not re-enter public Rust
wrappers. A zero-call path is not acceptance. Full builds and paired 600-tick runs occur in the explicit
checkpoint rows rather than being silently appended to ordinary implementation slices.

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
