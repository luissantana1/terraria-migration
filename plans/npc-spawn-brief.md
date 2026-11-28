# NPC spawning port (ABI 31): shared brief

NPC spawning is being ported from C# to Rust (plan 56, ABI 31): `NPC.SpawnNPC()` and the `NPC.Spawner` class
(spawn rate, tile search, the biome/type selection chain), plus the boss spawns `SpawnOnPlayer`, `SpawnBoss`,
`SpawnWOF` and `SpawnSkeletron`. Policy: port first, smoke checks only. The port must build and run without crashing
or logging native failures. Exact parity is checked later, but aim for it: the same arithmetic, the same order of
random draws, and the same host calls in the same order.

Pristine source: `/home/luis/games/Terraria-port-decomp/terraria-reference/decompiled-pristine/Terraria/NPC.cs`.
Line numbers below are pristine's. `NPC.Spawner` is the nested class at 144-6017.

**Read first:**
- `plans/npc-update-brief.md` and `plans/npc-style-brief.md`: their rules apply here unchanged (phases, draws, no
  crashes, semantics to keep, admitting, tests and build).
- The module comment, entry table and CALL table of `rust/crates/terraria_rs/src/npc/update.rs` (spawn entries
  144-176, CALLs 64-69, `select_chain`).
- `NpcSpawner`, `NpcSpawnPlayer`, `NpcSpawnWorld` and their bit constants (`SPAWN_ZONE_*`, `SPAWN_PLAYER_*`,
  `SPAWN_WORLD_*`, `SPAWN_DOWNED_*` / `SAVED_*` / `UNLOCKED_*`) in `rust/crates/terraria_rs/src/npc.rs`.
- `rust/crates/terraria_rs/src/npc/update/spawn_kit.rs`: the tables, the ported helpers and the spawn commands. Use
  them; do not re-port a helper that is there.
- `csharp/common/PortDiag/NpcSpawnBridge.cs`: the hooks, the spawn pump loop, Pack/Apply of the spawner, the spawn
  CALLs and the kit services.

## How it fits together

The rewriter mode `npc-unit-boundaries` wraps nine methods (four instance methods of `NPC.Spawner`, five statics of
`NPC`) as `NpcBridge.RunSpawn*(.., NpcEntry.X, args.., <Name>CSharp)`. Like every unit: native only under
`NPC_LIVE=1` with `NPC_UPDATE_OFF` unset and `admits(entry)` true; a native error restores and runs `<Name>CSharp`
(logged once per entry, counted in the `[NPC] update:` line as units 9-14).

- **No NPC.** A spawn entry runs on the update pump with a zero record (`who_am_i` = -1). Its working object is
  `state.spawner`:
  - the managed `Spawner`'s instance fields (`sky_mob`, `zone_*`, `water_tile`, ... with the same names). The host
    applies them to the managed `Spawner` before every command and packs them back after it. For the static entries
    the host makes a fresh `new NPC.Spawner()`; entry 144 recomputes the constructor's two fields natively.
  - the working set: `player_index`, `spawn_tile_x/y`, `ground_tile_y`, `tile_type`, `wall_type`, `x_range`,
    `spawn_rate`, `max_spawns`, `locals[16]`, `locals_f[4]`, `sub_phase`, `sub[6]`. Native only: the host never
    reads or overwrites it (except CALL 64's out values).
  - `player`: the facts of player `player_index`, repacked after every command. To read another player, set
    `player_index` and yield kit service 165003 (select player); the answer brings that player's facts. The context
    player table (`ctx.players`) has every player's position, size, active, dead and `inside_unbreakable_walls`.
  - `world`: world facts, repacked after every command. `safe_range_x/y`, `mech_queen` and the `noSpawnCycle` bit
    are written back to their managed statics before every command and at the end.
- **The peer table is re-packed** before a resume when a command invalidated it (every SPAWN_NPC and kit spawn
  does), so `spawn_kit::any_npcs` / `count_npcs` see an NPC spawned earlier in the same entry.
- **Allowed commands.** RNG, SOUND, NET_SEND, TILE_OP, PRESENTATION and SERVICE as usual. SPAWN_NPC only with
  source 2 (natural), 3 (boss: player in i6) or 4 (town). CALL only with the spawn CALL ids (64-69). KILL,
  HIT_PLAYER, SPAWN_PROJECTILE and the NPC CALLs are refused.
- **Spawning an NPC.** Pristine's `Spawner.SpawnNPC(X, Y, Type, ..)` is `spawn_kit::spawn_natural` (or
  `spawn_at_tile` for the usual `(x * 16 + 8, y * 16)`): it makes the luck draws a blue slime takes, then returns
  the kit service that runs `NewNPC` with the natural source and the dual-dungeon particle. Set your phase, set
  `state.waiting = NPC_CMD_SERVICE`, return the command; `host.int_value` is the new index on resume (200 when no
  slot was free). `spawn_frog` and `spawn_hornet` are single commands too. `lava_bait_critters` is a sub-machine
  (up to five spawns with draws in between): see its comment. Anything a branch does to the spawned NPC afterwards
  (`Main.npc[num].ai[0] = ..`, `netUpdate`, ...) is a service of your unit taking the index.
- **Calling another unit.** CALL 64 FindSpawnTile, 65 PostCheckChosenSpawnTile, 66 SetSpawnFlagsForChosenTile,
  67 SpawnAnNPC, 68 SpawnBoss, 69 SpawnSkeletron (args in update.rs). The host calls the managed method through its
  wrapper, so it comes back native once that unit is admitted. Do not re-implement another unit's entry.
- **Tiles.** `spawn_kit::cell(x, y)` reads `Main.tile` from the native grid (`active`, `nactive`, `tile_type`,
  `wall`, `liquid`, `liquid_type` 0 water / 1 lava / 2 honey / 3 shimmer, `frame_x/y`, and the live `solid` /
  `solid_top` of its type). `None` outside the grid. `solid_tile`, `solid_tile3`, `solid_tiles` and `in_world` are
  `WorldGen.SolidTile`, `SolidTile3`, `Collision.SolidTiles` and `WorldGen.InWorld`. Tile, wall and NPC sets come from
  `tile_is` / `wall_is` / `npc_bits` with the `TILE_*`, `WALL_*`, `NPC_SET_*` bits. A set that is not there is a
  service of your unit (report it if several units need it).
- **Luck.** `roll_luck`, `roll_bad_luck`, `roll_only_bad_luck`, `roll_bad_luck_extreme`,
  `roll_only_bad_luck_extreme` take the spawner's `luck` (pristine's `RollLuck(range)` is
  `roll_luck(rng, state.spawner.luck, range)`).

## Units

Entry ids are `unit * 16 + k`; ids `npc_unit_id(N, n)` = 150000 + N * 1000 + n. The kit owns 165000..=165999.

| Unit | Rust file | C# file | Entries | Pristine (NPC.cs) | Lines |
|---|---|---|---|---|---|
| 9 spawn flow | `npc/update/u9_spawn_flow.rs` | `NpcUnit9SpawnFlow.cs` | 144 `NPC.SpawnNPC()` | 81154-81163, 264-307 (constructor, player loop), 309-343 TrySpawnAnNPC, 345-364 CanSpawnEnemiesNear, 366-441 SetSpawnFlags, 443-472 ShouldSpawnInvasionEnemies, 474-930 GetSpawnRate, 5912-5976 SlimeRainSpawns | ~760 |
| 10 spawn tile and bosses | `u10_spawn_tile.rs` | `NpcUnit10SpawnTile.cs` | 160 FindSpawnTile, 161 PostCheckChosenSpawnTile, 162 SetSpawnFlagsForChosenTile, 163 SpawnOnPlayer, 164 SpawnBoss, 165 SpawnWOF, 166 SpawnSkeletron | 970-1049, 1051-1282 (+ 428-441), 81461-81623, 81650-81704, 81300-81407, 81408-81460 | ~720 |
| 11 select A | `u11_select_a.rs` | `NpcUnit11SelectA.cs` | 176 SpawnAnNPC (owner; phases 0..=999) | 1284-1296 prologue, 1297-2635 (towers .. `spawnFriendly`), SharkSpawnChance 5565, CheckToSpawnSpider 5797 | ~1,350 |
| 12 select B | `u12_select_b.rs` | `NpcUnit12SelectB.cs` | (176, phases 1000..=1999) | 2636-3622 (dungeon, meteor, Old One's Army, snow moon, pumpkin moon, eclipse) | ~990 |
| 13 select C | `u13_select_c.rs` | `NpcUnit13SelectC.cs` | (176, phases 2000..=2999) | 3623-4174, CheckToSpawnUndergroundFairy 5827, CheckToSpawnUndergroundGnomes 5754 | ~650 |
| 14 select D | `u14_select_d.rs` | `NpcUnit14SelectD.cs` | (176, phases 3000..=3999) | 4175-5250 (`surfaceSpawn` .. final `else`), CheckToSpawnRockGolem 5810 | ~1,075 |

**The select chain.** `SpawnAnNPC` is one `if / else if` chain of about 4,000 lines, split by pristine line into four
segments (update.rs `select_chain`). Entry 176 is admitted only when units 11, 12, 13 and 14 are all `ADMITTED`
(a half-native chain cannot fall back to managed mid-chain).
- Segment A runs the prologue (GetZombieSettings, GetGnomeChance, maxValue, tooWindy, the wind flag) and stores it
  in `spawner.locals` at the `spawn_kit::LOCAL_*` slots. Later segments read those slots.
- A segment that matches a branch finishes the whole entry with DONE (`done_with(0, 0.0)`).
- A segment where no branch matched calls `spawn_kit::segment_next(state, SEGMENT_B / C / D)`. The next segment
  then starts at its base phase with `host = None`. Segment D ends with DONE either way.
- The conditions are evaluated in pristine order, with their draws, across the segment boundary. Example: segment
  B's first test is `else if (ZoneDungeon)`.
- `locals[10..16]` and `locals_f` are each segment's own scratch space. So are `state.scratch`, `scratch_f` and
  `extra`.

**Stays managed (service or presentation):**
- `NPC.NewNPC` (slot choice, `SetDefaults`, `OnSpawn`): the kit spawn service and SPAWN_NPC.
- chat messages (`ChatHelper.BroadcastChatMessage`; kit 165004 for "has awoken");
- achievements (`AchievementsHelper.MechaMayhem_*`);
- netcode (`NetMessage.SendData` = NET_SEND; `SyncNewlySpawnedNPCs` = kit 165001);
- `RevengeManager.CheckRespawns` (kit 165002);
- the dual-dungeon zone scan (`NPCSpawningFlagsForDualDungeons.ScanZonesFor`);
- `IsThisAGoodPlaceForAStatueMimic`, `AnyHelpfulFairies`, `WorldGen.oceanDepths`, `WorldGen.checkUnderground`,
  `Player.HasItem`: services of the unit that needs them.

## Your files

- **Rust:** your `npc/update/uN_<name>.rs` only (already declared, routed and dispatched). It may add a directory
  `npc/update/uN_<name>/` of submodules declared from its own file.
- **C#:** your `NpcUnitN<Name>.cs` only. It holds the bodies of `PresentationUnitN` / `ServiceUnitN`, which receive
  the managed `NPC.Spawner` of the pump (its fields are current).
- **Do NOT edit** shared files: npc.rs, update.rs, spawn_kit.rs, update_all.rs, NpcBridge.cs, NpcUpdateBridge.cs,
  NpcSpawnBridge.cs, NpcUpdateAll.cs, the rewriter, `server/`, `host/`. If you need a field, a kit helper or a set
  bit, report it.

## Tests, build, report

As in `plans/npc-update-brief.md`. Rust tests start a spawn entry with `trs_npc_spawn_start(&args, &spawner,
&input, &rng, ..)` (see `spawn_entries_start_with_a_spawner_and_stubs_fail_cleanly` in update.rs). A test that reads
tiles needs its own grid: `crate::npc::ai_118::tests::grid_tiles(w, h, ..)` holds the grid lock. Tables:
`spawn_kit::trs_npc_spawn_set_tables`. The smoke runs with a synthetic player in slot 0 (`NPC_LIVE=1` exercises
entry 144 every tick).
