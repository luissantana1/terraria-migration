# Projectile Migration Handoff (2026-11-21)

## Objective and current boundary

The active objective is still the full Projectile migration through ABI 23-27. Do **not** treat the current
Kill corpus as completion. ABI remains 23. ABI 24 (update/movement), ABI 25 (all AI), ABI 26
(damage/interactions), and ABI 27 (remaining gameplay and scheduler replacement) have not started.

The last full production ABI-23 checkpoint is CP23-001. Local focused acceptance has since reached P23-008S;
the next full checkpoint remains CP23-002 after five more bounded implementation rows:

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
row is P23-012: port only the owner-gated family 181, 189, 566, 178 and 289. Do not begin P23-013 in the
same bounded slice.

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

P23-003 is accepted locally. The native pump now orders sound, centered resize, Damage, command 27 and the
final tile service. Locally owned type 716 uses radius 3 and type 718 radius 5, both centered on the resized
projectile; 715/717 emit no tile mutation. A disposable 15x15 arena verifies the destructive/non-destructive
split and restores every original tile reference. Six focused tests and all three builds pass. Focused
shadow/live runs each make 18 Kill calls and four AI-147 commands with nonzero tile commands, zero unsupported
paths or mismatches, identical traces and an unchanged world hash. Accepted production coverage is now 198
active Kill types. These changes are intentionally uncommitted until the user requests a commit.

P23-004 and P23-005 are also accepted locally. Type 589 uses native color selection plus exact host visual
recipe 72; type 502 uses native admission plus exact ordered trail-position rainbow-dust recipe 73. Their
focused shadow/live traces are identical with zero unsupported paths or mismatches. Accepted focused coverage
is 200 active Kill types. These changes remain intentionally uncommitted until the user requests a commit.

CP23-001 is accepted locally: 235 Rust tests and all builds pass, both rewrite targets are fixed points, and
the repaired 600-tick shadow/live traces each contain 408 Kill calls with zero unsupported paths or mismatches
and match `oracle/mybase.txt`. The checkpoint caught synthetic tile drops escaping the AI-147 laboratory;
`Main.item` is now isolated and restored. Sandbox and normal save-tree hashes are unchanged.

P23-006 is accepted locally. `plans/42-projectile-kill-census.md` inventories the full 7,630-line preserved
Kill body and plan 41 now contains bounded source-family rows through the ABI-23 completion audit. The numeric
difference is diagnostic, not an admission list: nested exclusions, range endpoints and cross-entity type
tests must be reviewed inside their containing branch.

P23-007 through P23-008S are accepted locally. The latest slice, P23-008S, assigns visual recipe 79 and
command 30 to type 385. Rust owns the difficulty-dependent spawn parameters and the clamped 100-row native
tile-grid search; `ReferenceType385Spawn` independently records the C# decision in shadow mode. Two focused
tests, all builds and both rewrite fixed points pass. The paired one-tick traces are identical and match
baseline tick 0, with one spawn command, 20 Kill calls, zero unsupported paths and zero mismatches.

P23-008D is accepted locally. Types 424-426 preserve exact scaled centering and split recipes 80/81 around
the accepted Damage tape. The focused pair reports 24 Kill calls, zero unsupported paths or mismatches and
byte-identical baseline tick 0. P23-008L is the only next row.

P23-008L is accepted locally. Types 1037/1049 use independent command 31 for their early network update,
native two-stage geometry, the accepted Damage tape and wet-dependent visual recipe 83. Focused paired runs
make 22 Kill calls and two network commands with zero unsupported paths or mismatches. P23-009 is next.

P23-009 is accepted locally. Recipes 84-87 cover types 399, 323, 378 and 1097; command 32 independently
tapes the two randomized child groups. The focused pair makes 26 Kill calls and two group commands with zero
unsupported paths or mismatches and baseline-identical tick 0. P23-010 is the only next row.

P23-010 is accepted locally. Recipes 88-94 cover the eight presentation-only weapon-death branches and Rust
owns type 837's sound gate. The focused pair makes 34 Kill calls with zero unsupported paths or mismatches.
P23-011 is next.

P23-011 is accepted locally. Recipes 95-99 and native gates cover all eight branches; command 32 independently
tapes type 229's child group. The focused pair makes 34 Kill calls with zero unsupported paths or mismatches.
P23-012 is next.

P23-012 is accepted locally. Recipes 100-102 cover types 181, 189, 566, 178 and 289, including their exact
dense host RNG sequences. The focused pair makes 28 Kill calls with zero unsupported paths or mismatches.
P23-013V is also accepted locally. Recipes 103-106 cover the ten presentation-only chain-family types; its
focused pair makes 38 Kill calls with zero unsupported paths or mismatches. P23-013S is next and covers only
type 117's visual plus independently taped owner-local two-child spawn.

P23-013S is accepted locally. Recipe 107 and the independently taped command-32 service preserve type 117's
two randomized type-1124 children. The final focused pair makes 20 Kill calls, one group command and zero
unsupported paths or mismatches. CP23-002 is also accepted: 249 tests and all builds pass, paired 600-tick
runs make 500 Kill calls with zero unsupported paths/mismatches, all traces equal the baseline, and save
hashes are unchanged. P23-014V is also accepted: the packed dynamic pet gate and recipes 108-110 cover
types 191-194, 1024 and 93 with 30 focused Kill calls and zero mismatches. P23-014G1 is next.

P23-014G1 through P23-014G2C are accepted locally. Recipe 111 and independent network, item, world-spread
and lava-placement tapes cover types 99, 1013, 727, 1021, 1054, 1055, 1014, 1057, 1048 and 1053. The
final type-1053 pair makes 20 Kill calls, 45 ordered lava placements and one network command with zero
unsupported paths or mismatches; shadow/live traces are identical and match baseline tick 0. P23-015V is
next and is deliberately limited to types 1005 and 763.

P23-015V is accepted locally. Recipes 112/113 preserve type 1005 and 763 presentation plus their exact
per-iteration velocity changes. The paired runs make 22 Kill calls with zero unsupported paths or mismatches,
and their traces are identical to each other and baseline tick 0. P23-015G (type 772 only) is next.

P23-015G is accepted locally. Recipe 114 plus the independently taped command-35 geode service covers type
772 with 20 Kill calls, one geode command and zero unsupported paths or mismatches. P23-015R (type 1078 only)
is next.

P23-015R is accepted locally. Command 36, recipes 115/116 and the focused native test cover type 1078's
random item, sound, resize, Damage and final visuals. The pair makes 20 Kill calls and one random-item command
with zero unsupported paths or mismatches. P23-015S (type 655 only) is next.

P23-015S is accepted locally. Recipe 117 and command 37 cover both wet item and dry NPC branches; the
disposable laboratory now isolates NPC slots as well as projectiles, items, dust and gore. The focused pair
makes 21 Kill calls and two spawn commands with zero unsupported paths or mismatches.

CP23-002C is accepted locally. The full Rust suite passes 258 tests, all three builds pass, and both private
rewrites remain at zero edits. Shadow and Rust-live each make 543 Kill calls with zero unsupported paths or
mismatches; both 600-tick traces are byte-identical to each other and `oracle/mybase.txt`, and all normal and
sandbox save hashes remain unchanged. A checkpoint repair snapshots and restores the 16x16 tile area touched
by the type-1053 lava laboratory; without it, the lab leaked 45 placements into later liquid processing.
P23-016 is next.

P23-016V is accepted locally. Source audit split the family: 728/729 are presentation-only, while the six
remaining types share a separate branch with a type-723 item request. Recipes 118/119 cover the first pair;
the focused pair makes 23 Kill calls with zero unsupported paths or mismatches and baseline-identical output.
P23-016G (723-726, 907 and 1133 only) is next.

P23-016G1 is accepted locally. Recipe 120 covers the presentation-only 724-726/907/1133 variants and keeps
their type-specific sound, dust type, and velocity scaling managed. The focused pair makes 29 Kill calls with
zero unsupported paths or mismatches and baseline-identical output. P23-016G2 (type 723 only) is next.

P23-016G2 is accepted locally. Recipe 121 plus command 38 reproduce type 723's visuals and exact owner/AI
item-request gate. The independent tape and generalized rewrite reach a zero-edit fixed point; the focused
pair makes 22 Kill calls and one item command with zero unsupported paths or mismatches. P23-017 is next.

P23-017V is accepted locally. Recipes 122-124 cover 967/1026/177; type 969 uses the existing ordered
tracked-sound stop, and type 1134 terminates after its intentionally empty branch. The focused pair makes 30
Kill calls with zero unsupported paths or mismatches and baseline-identical output. P23-017S1 (91/92) is next.

## Important recent fix: laboratory isolation

`KillCommonSweep` now swaps in disposable `Main.projectile`, `Main.dust`, and `Main.gore` arrays and restores
the original array objects. Do not revert this to an array clone. A shallow projectile-array clone allowed
synthetic child spawns to mutate saved projectile objects, producing a delayed four-draw RNG divergence at
tick 516 even though individual command comparisons passed.

The same sweep snapshots both object identities and values for tiles `[0,16) x [0,16)`. This is required for
type 1053: its independent C# reference places lava during command recording. Restoring only projectile and
entity arrays leaves tile/liquid state behind and causes delayed baseline drift.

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

Execute one row from plan 41, then stop unless the user explicitly asks to continue. Commit and push only
when the user requests it. Every external mutation needs an independently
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

The latest full checkpoint, CP23-004A/B, passes 277 Rust tests and both managed builds. Its paired 600-tick
runs make 691 Kill calls per arm with zero unsupported paths or mismatches; both traces match
`oracle/mybase.txt` byte-for-byte and all save hashes remain unchanged. Focused slices P23-024, P23-025 and
P23-026 also pass. P23-027 is the active implementation slice. ABI remains 23; do not begin ABI 24 until
the remaining lifecycle/Kill rows and P23-FINAL-C pass.

## Known warnings and non-blockers

- Rust tests currently emit five existing `unused_unsafe` warnings.
- Release library build emits one existing unused-import warning in `snapshot.rs`.
- Managed builds have many existing warnings but must have zero errors.
- ABI 23 is deliberately not marked complete; presentation-only adapters may stay managed, but all gameplay
  decisions required by the plan still have to migrate.
