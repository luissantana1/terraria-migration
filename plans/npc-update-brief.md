# NPC update / strike / death port (ABI 30): shared brief

The rest of the NPC tick is being ported from C# to Rust (plan 56, ABI 30): the `UpdateNPC` body and its helpers,
`StrikeNPC`, `checkDead` / `DoDeathEvents` and the contact damage loops. Policy: port first, smoke checks only. The
port must build and run without crashing or logging native failures. Exact parity is checked in a later pass, but
aim for it: the same arithmetic, the same order of random draws, and the same host calls in the same order.

Pristine source: `/home/luis/games/Terraria-port-decomp/terraria-reference/decompiled-pristine/Terraria/NPC.cs`
(and `Player.cs` for unit 8). Line numbers below are pristine's.

**Read first:**
- the module comment and the entry / CALL tables of `rust/crates/terraria_rs/src/npc/update.rs`;
- the record (`NpcRecord`, including its ABI 30 tail), the input (`NpcAiInput`, including its ABI 30 tail and the
  `NPC_TYPE_*` / `NPC_WORLD_*` bits), the command kinds, the id ranges and the helpers in
  `rust/crates/terraria_rs/src/npc.rs`;
- `csharp/common/PortDiag/NpcUpdateBridge.cs` (the hooks, the pump loop, `ExecuteCall`) and the command loop in
  `NpcBridge.cs` (`Execute`);
- `plans/npc-style-brief.md`: the AI-style rules apply here unchanged.

## How it fits together

The rewriter mode `npc-unit-boundaries` turned each entry method `M` into a wrapper that calls
`NpcBridge.RunUnit*(this, NpcEntry.X, args.., MCSharp)`. `MCSharp` is the untouched managed body. The bridge runs your
unit natively only when `NPC_LIVE=1` (or `RUST_LIVE=1`), `NPC_UPDATE_OFF` is unset, and your unit's `admits(entry)` is
true. Otherwise it calls `MCSharp`. A native error restores the NPC record and `Main.rand`, logs once per entry and
runs `MCSharp`. So an unported or broken entry always has a managed fallback.

- **State.** The pump is the AI pump's twin, on the same `NpcAiState`:
  - `state.args.kind` is the entry id;
  - `state.args.ints` / `floats` are the arguments (table in update.rs);
  - `state.ai_style` is the NPC's `aiStyle`;
  - phase, waiting, scratch, scratch_f and extra are yours, as in a style.
- **Return value.** A non-void entry returns through DONE: `update::done_with(int_value, float_value)` puts the
  value in `ints[0]` / `floats[0]`. A bool is 0 or 1.
- **Calling managed code you do not own.** Yield `NPC_CMD_CALL` with an `NPC_CALL_*` id (`update::call(id)`, args in
  `ints[1..]`). The host calls the managed method by name. A hooked method goes back through the bridge, so it
  runs native once its unit is admitted.
  - Calls with a result: `bool_value` / `int_value` for bools, `float_value` for UpdateGravity.
  - A CALL is how the body runs AI (`NPC_CALL_AI`), how collision asks water (`NPC_CALL_WATER_COLLISION`), and how
    strike runs HitEffect (`NPC_CALL_HIT_EFFECT`, the f64 as two ints via `update::f64_to_ints`).
  - Do not re-implement another unit's entry; CALL it.
- **Shared services.** Service 1 sets `NPC.gravity = f0` (a private static that AI styles read), and service 2 gets
  it. `input.gravity` already holds the value at the start of the call.
- **No NPC in the contact entry.** `Player.Update_NPCCollision` (entry 128) has no NPC record:
  - the record is zero and `who_am_i` = -1;
  - the host applies nothing;
  - KILL / SPAWN / HIT_PLAYER / CALL are refused;
  - the player's state is in the args (update.rs, `NPC_ENTRY_PLAYER_CONTACT`);
  - your C# partial gets `npc == null`.
- **Peers** are packed once per tick and refreshed after each native AI call. They are not refreshed after a unit (see
  the N30-001 row of the roadmap).
  - The ABI 30 peer fields are damage, coldDamage, spriteDirection and netOffset.
  - Anything fresher, or another NPC's write (`immune[255]`, `life`), is a service.

## Units

Ids: `npc_unit_id(N, n)` = 150000 + N * 1000 + n, with n in 0..=999. Use your own block only.

| Unit | Rust file | C# file | Entries | Pristine (NPC.cs unless noted) | Lines |
|---|---|---|---|---|---|
| 1 body | `npc/update/u1_body.rs` | `NpcUnit1Body.cs` | 16 `UpdateNPC(i)` | 91548-91798 UpdateNPC, 92175-92254 UpdateGravity (inline it; publish gravity with service 1 before CALL AI), 91814-91838 catchable immunity (CALL 30, private counter) | ~360 |
| 2 buffs | `u2_buffs.rs` | `NpcUnit2Buffs.cs` | 32-38 (FlagsReset, SetFlags, SoulDrain, ClearExpired, BloodMoon, ApplyDOTs, CheckLifeRegen) | 93454-93496, 93268-93453, 92255-92284, 93193-93267 (+ AttemptToConvertNPCToEvil), 92895-93192 (+ DryadsBane, EelWhip, GetHurtByDebuff), 93803-93830; helpers 91184-91298 (FindBuffIndex/AddBuff/DelBuff) | ~780 |
| 3 collision | `u3_collision.rs` | `NpcUnit3Collision.cs` | 48 `UpdateCollision()` | 93846-94206 (UpdateCollision, ConveyorBelt, MoveWhileDry, ApplyTileCollision, slopes/stair fall, Snail/Normal/Sandshark/SolarSroller/StardustCell/BlazingWheel movers, MoveWhileWet, GetTileCollisionParameters), 94241-94375 DecideFallThroughPlatforms, 94666-94675 WalkDownSlopes; the water/lava checks are CALL 10/11 | ~510 |
| 4 water | `u4_water.rs` | `NpcUnit4Water.cs` | 64 WaterCollision(lava)->bool, 65 LavaCollision()->bool, 66 CheckDrowning, 67 TryRemovingWaterPerishableEffects(isInLava) | 94376-94665, 94207-94240 FishTransformationDuringRain, 96553-96599 CheckDrowning | ~370 |
| 5 despawn | `u5_despawn.rs` | `NpcUnit5Despawn.cs` | 80 `CheckActive()`; 81 trails (**done**, admitted) | 78849-78986 CheckActive (+ worm segments), 78738-78848 DoesntDespawnToInactivity | ~250 left |
| 6 strike | `u6_strike.rs` | `NpcUnit6Strike.cs` | 96 `StrikeNPC_Inner(..)`->int, 97 `checkDead()` | 82228-82567 StrikeNPC_Inner, 82137-82162 checkArmorPenetration, 82602-82656 LadyBugLuck/NPCLuck, 78995-79232 checkDead, 79233-79260 DropTombstoneTownNPC (service), 79378-79395 DropEoWLoot, 78987-78994 PrepareForDeathAnimation | ~710 |
| 7 death | `u7_death.rs` | `NpcUnit7Death.cs` | 112 `DoDeathEvents(p)`, 113 `DoDeathEvents_BeforeLoot(p)` | 80164-80497, 79882-79891, 79912-80064 (boss potions/hearts, celebrate, WoF brick box, dungeon spirit, slime rain), 79396-79685 (moon event points, frost/pumpkin moon progress) | ~790 |
| 8 contact | `u8_contact.rs` | `NpcUnit8Contact.cs` | 128 `Player.Update_NPCCollision()`, 129 `GetHurtByOtherNPCs(set)` | Player.cs 31624-31750 (+ CanParryAgainst); NPC.cs 96608-96794 GetMeleeCollisionData, 93736-93802 GetHurtByOtherNPCs/BeHurtByOtherNPC | ~380 |

**Stays managed (CALL or presentation id):**
- presentation: FindFrame, GetAlpha, UpdateNPC_BuffApplyVFX (CALL 6), CastLights, TeleportVisuals, CritterSounds,
  IdleSounds, CheckDialogue, UpdateAltTexture, HitEffect (8,449 lines of dust and gore), CombatText, hit and death
  sounds;
- NPCLoot and the NPCLoot_Drop* item drops (CALL 29, the drop database);
- netcode: UpdateNetworkCode (CALL 18), TrySyncingUniqueTownNPCData (CALL 27), the outer `StrikeNPC` (SendData 28,
  pending damage);
- town housing.

## Your files

- **Rust:** your `npc/update/uN_<name>.rs` only. It is already declared, routed and dispatched. A big unit may add
  a directory `npc/update/uN_<name>/` of submodules declared from its own file.
- **C#:** your `csharp/common/PortDiag/NpcUnitN<Name>.cs` only: the bodies of `PresentationUnitN` / `ServiceUnitN`.
  - Check `c.Ints[0]` against your ids, run the id, set `handled = true`.
  - An id nobody handles is a native failure.
- **Do NOT edit** any shared file: npc.rs, update.rs, NpcBridge.cs, NpcUpdateBridge.cs, NpcCensus.cs or the rewriter.
  Never edit the generated trees `server/` and `host/`. Several porters work in parallel.
  - A helper you need goes in your own file.
  - A missing input becomes a service id of your own.
  - If you truly need a record or input field, report it; do not add it.

## Rules

- **Entry functions.** `advance(state, host, ctx, rng)` matches on `state.args.kind` and runs that entry as a phase
  machine.
  - Pristine logic, on the record.
  - Yield a command whenever pristine needs the host (dust/sound/light, spawning, SendData, other entities beyond
    the tables, world facts, managed code of another unit).
  - Locals that survive a yield go in scratch/extra.
- **Draws.** `Main.rand` draws come from the native RNG; draws inside host commands happen in C#, in order.
- **No crashes.** An unexpected state returns an error code. Index arrays with bounds checks: `trail_length` ≤ 64,
  `immune[256]`, the buff bit sets (`buff_immune()` / `set_buff_immune()`, `player_interaction()`).
- **Semantics to keep:** as in the style brief.
  - `Center` is position plus the float halves.
  - FNA `Vector2 / float` is `fna_div`.
  - `Math.Sqrt` is computed in double.
  - `(double)x < c` comparisons stay in double.
  - Integer casts truncate.
- **Admitting.**
  - `admits(entry)` may admit a finished entry while the rest of the unit is still a stub (see u5_despawn.rs).
  - Set `ADMITTED = true` only when every entry of the unit is ported.
  - Admitting changes the NPC-live arm, so the smoke must stay at 0 failures.

## Tests and build

- Rust tests in your file: `super::super::tests::run_entry(entry, args, record, input)` starts an entry on empty
  tables and returns `(status, state, first command)`. To resume, use `trs_npc_update_resume` with an
  `NpcHostResult` (see u5_despawn.rs).
- Run `cd rust && cargo build --release && cargo test --release -p terraria_rs`.
- Run `flock /tmp/claude-1000/-home-luis-games-Terraria-port-decomp/5726d07d-f77e-4464-b95f-cfab9cdc28a3/scratchpad/build.lock tools/build-server.sh`
  and `tools/build-host.sh`. Both must report errors=0. If the errors are in other porters' files, wait a minute and
  rerun.
- Do not run the game, do not commit, and do not touch other porters' files.

## Report

Report concisely:
- the entries ported and admitted;
- the phases;
- each presentation, service and CALL id you use, with what it does;
- anything approximated, skipped or still managed, and any field you wish the record had.
