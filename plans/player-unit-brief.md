# Player unit port (ABI 32): shared brief

`Player.Update` and the movement helpers are being ported from C# to Rust (plan 58, ABI 32). Policy: port first, smoke
checks only. The port must build and run without crashing or logging native failures. Exact parity is checked in a
later pass, but aim for it: the same arithmetic, the same order of random draws, and the same host calls in the same
order.

Pristine source: `/home/luis/games/Terraria-port-decomp/terraria-reference/decompiled-pristine/Terraria/Player.cs`
(and `Mount.cs`, `Collision.cs` for reference). Line numbers below are pristine's.

**Read first:**
- the module comment, the entry table, the CALL table and the helpers of `rust/crates/terraria_rs/src/player.rs`:
  `PlayerFacts`, `PlayerStatics`, `PlayerWorldInput` and their bit constants, the collision wrappers,
  `cs_max_f32` / `cs_min_f32`, the `HeightOffsetBoost` family, and `yield_at` / `finish` / `call` / `service` /
  `presentation`;
- the generated record `rust/crates/terraria_rs/src/player/record.rs`. Field names are pristine's in snake_case
  (`isPerformingJump_DownDash` → `is_performing_jump_down_dash`); a Vector2 `position` is `position_x` / `position_y`;
  bools are `u8` 0/1;
- `player/body.rs` if you own a body segment;
- `csharp/common/PortDiag/PlayerBridge.cs` (hooks, pump loop, `Execute`, facts, statics) and `PlayerCalls.cs` (the
  CALL table);
- a ported example: `player/u7_jump.rs`, `player/u12_tiles.rs` (one-phase entries) and the NPC units for multi-phase
  ones (`npc/update/u5_despawn.rs`). `plans/npc-update-brief.md` and `plans/npc-style-brief.md` describe the same
  conventions; their rules apply here.

## How it fits together

The rewriter mode `player-unit-boundaries` turned each entry method `M` of `Player` into a wrapper that calls
`PlayerBridge.Run*(this, PlayerEntry.X, args.., MCSharp)`. `MCSharp` is the untouched managed body. The bridge runs your
entry natively only when `PLAYER_LIVE=1` (or `RUST_LIVE=1`), `PLAYER_UPDATE_OFF` is unset and your unit's
`admits(entry)` is true. Otherwise it calls `MCSharp`. A native error restores the record, the statics and `Main.rand`,
logs once per entry and runs `MCSharp`, so an unported or broken entry always has a managed fallback.

- **State.**
  - `state.args.kind` is the entry id;
  - `state.args.ints` / `floats` are the arguments (table in player.rs);
  - `state.record` is the player;
  - `state.facts` is read-only: the held item, armor, mount and helpers, repacked after every command;
  - `state.statics` holds `Player`'s statics: `jumpHeight`, `jumpSpeed`, `tileTargetX/Y`, `tileRangeX/Y`, ... Read
    and write them like record fields; the host writes them back;
  - `phase`, `waiting`, `scratch`, `scratch_f` and `extra` are yours.
- **Return value.** A non-void entry returns through DONE: `done_with(int_value, float_value)`; a bool is 0 or 1.
- **Calling managed code you do not own.** Yield `call(PLAYER_CALL_X)` with args in `ints[1..]` / `floats[0..]`.
  - The host calls the method by name through its wrapper, so a hooked method runs native once its entry is admitted.
  - Answers come back in `host.bool_value` / `int_value` / `float_value`, and for multi-valued CALLs in `host.ints` /
    `host.floats` (see each constant's comment).
  - Do not re-implement another unit's entry: CALL it.
  - The table covers every method `Update` calls, the mount operations and the helper objects (`sitting`,
    `sleeping`, `eyeHelper`, `TagEffectStack`, ...).
- **Not in the CALL table.** Dust, gore, light, combat text and sound styles are presentation ids of your unit; other
  facts are service ids of your unit. Both are in your id block.
- **Spawning.** SPAWN_PROJECTILE takes a player source in `ints[3]` (`PROJ_SOURCE_*`).
- **Context.** `ctx.players` (the NPC module's player rows), `ctx.npcs` (NPC rows) and `ctx.projectiles` (hooks,
  minions, owned projectiles) are packed once per tick and repacked after commands that change other entities. Your own
  player is `state.record`, not the table row.
- **The server smoke** runs the synthetic player as a remote player (`input.my_player` = 255) every tick with all
  controls false. Your idle path runs; the rest is covered by the census row and the client play test.

## Units

Entry ids: `unit * 16 + k`. Ids: `player_unit_id(N, n)` = 200000 + N * 1000 + n, n in 0..=999. Use your own block only.

| Unit | Rust file | C# file | Entries | Pristine Player.cs | Lines |
|---|---|---|---|---|---|
| 1 body A | `player/u1_body_a.rs` | `PlayerUnit1BodyA.cs` | 16 `Update(i)`, phases 0..=999 | 24542-25671 (the input block 24957-25486 is one CALL 64) | ~600 |
| 2 body B | `u2_body_b.rs` | `PlayerUnit2BodyB.cs` | 16, phases 1000..=1999 | 25672-26497 | ~830 |
| 3 body C | `u3_body_c.rs` | `PlayerUnit3BodyC.cs` | 16, phases 2000..=2999 | 26498-27155 | ~660 |
| 4 body D | `u4_body_d.rs` | `PlayerUnit4BodyD.cs` | 16, phases 3000..=3999 (3000 mid-branch, 3500 after it) | 27156-27868 | ~710 |
| 5 body E | `u5_body_e.rs` | `PlayerUnit5BodyE.cs` | 16, phases 4000..=4999 | 27869-28533 | ~665 |
| 6 horizontal | `u6_horizontal.rs` | `PlayerUnit6Horizontal.cs` | 96-100 | HorizontalMovement 19897, CanBePushedByWind 19876, TryUsingDiggerCart 20326, MowTheLawn 20445, MowGrassTile 20501 | ~557 |
| 7 jump | `u7_jump.rs` | `PlayerUnit7Jump.cs` | 112 (113-115 done) | JumpMovement 20689-21205 | ~517 |
| 8 dash | `u8_dash.rs` | `PlayerUnit8Dash.cs` | 128 | DashMovement 21207, DoCommonDashHandle 21722 (a helper) | ~568 |
| 9 wings | `u9_wings.rs` | `PlayerUnit9Wings.cs` | 144-149 | WingMovement 22201, WingAirLogicTweaks 29558, CarpetMovement 22020, WallClimbMovement 21783, WallslideMovement 21928, RollerSkateMovement 28760 | ~574 |
| 10 grapple | `u10_grapple.rs` | `PlayerUnit10Grapple.cs` | 160-164 | GrappleMovement 22793, GetGrapplingForces 22939 (a helper), DoQueenSlimeHookTeleport 22922, StickyMovement 23092, FindPulley 19769, CanMoveForwardOnRope 24437 | ~548 |
| 11 liquid | `u11_liquid.rs` | `PlayerUnit11Liquid.cs` | 176-183 (179 done) | WetCollision 23620, TryFloatingInFluid 23637, DryCollision 23684, SlopingCollision 23866, CheckDrowning 23375, TryToShimmerUnstuck 29096, ShimmerUnstuck 29110, TryFindingShimmerFreeSpot 29141 | ~430 |
| 12 tiles | `u12_tiles.rs` | `PlayerUnit12Tiles.cs` | 192-203 (200, 201, 203 done) | UpdateTouchingTiles 57879, TryBouncingBlocks 35169, CheckCrackedBrickBreak 23503, CheckIceBreak 23576, GetHurtTile 29204, ApplyTouchDamage 29227, BordersMovement 24234, TryLandingOnDetonator 35155, UpdateNetOffset 28964, FloorVisuals 23897 + GetFloorTile 23944 | ~540 |

**The body chain.** `Update` is one entry split in five segments by pristine line (`player/body.rs`, like the NPC
`SpawnAnNPC` chain).
- Entry 16 is admitted only when units 1-5 are all `ADMITTED`.
- A segment that reaches the end of its range returns `body::segment_next(state, <next phase>)`. The next segment
  then starts at once with `host = None`.
- Segment C hands over at `D_MID_BRANCH` (3000) when it reached `else if (!flag19)` inside the `CCed`-else branch, and
  at `D_AFTER_BRANCH` (3500, pristine 27600) otherwise.
- Only `flag19` and `flag20` cross a boundary (`locals[BODY_FLAG19]`, `locals[BODY_FLAG20]`). Each segment has its own
  `locals` / `locals_f` slots for its locals that live across a yield (body.rs). `scratch` / `scratch_f` / `extra` are
  cleared at every hand-over.
- The body calls the helpers and everything else by CALL: `HorizontalMovement` is CALL 1, `ResetEffects` CALL 65,
  `UpdateBuffs(i)` CALL 67, `ItemCheckWrapped(i)` CALL 88, ...
- The local-input block is CALL 64 (`Update_ReadInput(i)`).
- Early returns (`ghost`, `dead`, ...) finish the entry with DONE from the segment that has them.

**Stays managed (CALL, presentation id or service):**
- input: `Update_ReadInput`, `ResetControls`, `KeyDoubleTap` / `KeyHoldDown`, quick grapple / mount / heal / mana /
  buff;
- presentation: `PlayerFrame`, `WingFrame`, `WingAirVisuals`, `RocketBootVisuals`, `DoubleJumpVisuals`,
  `SpawnFastRunParticles`, `MakeFloorDust`, armor lights, particles, hair dye dust, shadows, dust, sounds;
- later ABIs, until they are ported: `ResetEffects`, buffs, equips, armor sets, regen, `ItemCheckWrapped`, `Hurt`,
  `KillMe`, `UpdateDead`, `Ghost`;
- the item drop database, `NetMessage.SendData` (NET_SEND), `WorldGen.StartRoomCheck` (housing).

## Your files

- **Rust:** your `player/uN_<name>.rs` only. It is already declared, routed and dispatched. A big unit may add a
  directory `player/uN_<name>/` of submodules declared from its own file.
- **C#:** your `csharp/common/PortDiag/PlayerUnitN<Name>.cs` only: the bodies of `PresentationUnitN` / `ServiceUnitN`.
  Check `c.Ints[0]` against your ids, run the id, set `handled = true`. An id nobody handles is a native failure.
- **Do NOT edit** any shared file: player.rs, body.rs, record.rs (generated), PlayerBridge.cs, PlayerCalls.cs,
  PlayerRecord.g.cs, the generator, the rewriter, or the trees `server/` and `host/`. Several porters work in parallel.
  A helper you need goes in your own file; a missing fact becomes a service id of your own. If you truly need a
  record, facts or statics field or a new CALL, report it; do not add it.

## Rules

- **Entry functions.** `advance(state, host, ctx, rng)` matches on `state.args.kind` and runs the entry as a phase
  machine: pristine logic on the record; yield a command whenever pristine needs the host; locals that survive a yield
  go in `scratch` / `scratch_f` / `extra` (body segments: their `locals` block).
- **Draws.** `Main.rand` draws come from the native RNG (`rng`); draws inside host commands happen in C#, in order.
- **No crashes.** An unexpected state returns an error code. Index arrays with the bounds-checked helpers
  (`buff_type_at`, `grappling_at`, `owned_projectile_count`, `buff_immune_bit`, `ctx.player(i)`, `ctx.projectile(i)`, ...).
  A collision helper without a native grid returns `PLAYER_ERR_GRID` (the host runs managed): propagate it with `?`.
- **Semantics to keep:**
  - `Center` is position plus the float halves;
  - FNA `Vector2 / float` is `vector_div` (`fna_div`);
  - `Math.Sqrt` is computed in double;
  - `(double)x < c` comparisons stay in double;
  - integer casts truncate;
  - `Math.Max/Min` on floats are `cs_max_f32` / `cs_min_f32`;
  - `Player.TileCollision` is `player_tile_collision` (track height, hoik).
- **Admitting.** `admits(entry)` may admit a finished entry while the rest of the unit is still a stub. Set
  `ADMITTED = true` only when every entry of the unit is ported. Admitting changes the `PLAYER_LIVE` arm, so the smoke
  must stay at 0 failures.

## Tests and build

- Rust tests in your file: `crate::player::tests::run_entry(entry, args, record, facts, input)` starts an entry on empty
  tables and returns `(status, state, first command)`; `crate::player::tests::resume(&state, host)` resumes it (see
  u12_tiles.rs). A test that reads tiles needs a grid: `crate::player::tests_grid::grid_tiles(w, h, ..)` holds the grid
  lock.
- Run `cd rust && cargo build --release && cargo test --release -p terraria_rs`.
- Run `flock /tmp/claude-1000/-home-luis-games-Terraria-port-decomp/5726d07d-f77e-4464-b95f-cfab9cdc28a3/scratchpad/build.lock tools/build-server.sh`
  and `tools/build-host.sh`; both must report errors=0. If the errors are in other porters' files, wait a minute and
  rerun.
- Do not run the game, do not commit, and do not touch other porters' files.

## Report

Report concisely:
- the entries ported and admitted;
- the phases;
- each presentation, service and CALL id you use, with what it does;
- anything approximated, skipped or still managed;
- any field you wish the record, facts or statics had.
