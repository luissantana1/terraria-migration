# Player module: roadmap (module 6 of PORT_PLAN §5)

Started 2026-11-28 at the user's request ("Start Player module"), after the NPC module (ABIs 28-31) and its play test.

## Status at the end of 2026-11-28 (work paused by the user)

**Pushed** up to `d824d10` (ABI 33). Every ABI 34 row below is committed locally only: on 2026-11-30 `master` is 41 commits
ahead of `origin/master` at `6cd518c`. Nothing after `d824d10` is pushed.

| ABI | State | Evidence |
|---|---|---|
| 32 foundation | done (`6c238dc`, `7eafb4c`) | PlayerRecord (1,043 fields), pump, hooks, `PLAYER_LIVE`, private fields internal, `PLAYER_CENSUS` scripted player |
| 32 Update + movement | done (`94baf68`) | 12 units native; 18-phase census hashes the same live and managed (`ea99d2dfc05db8b3`) |
| 33 ItemCheck | done (`1ec744c`, `d824d10`) | ItemRecord, 12 units native; 34-phase census 193,625 native calls, 0 failures; live state hash = managed (`4a8af3cc`, rng column excluded) when the flake does not strike |

| 34 scaffolding | committed `07e46f0` | 12 units; 6 partly ported with per-entry admission (20 entries after entry 566 was un-admitted), 6 stubs at the time (25-27, 31-33; all six since ported, rows below); no unit admitted as a whole; item table rows 61-100; ABI 34 census phases present |
| 34 census (step 2.1) | run `fd6726d7c8a7` | 7,000 ticks, 40/40 phases, 13 of the admitted entries called natively, 0 recorded failures; 8 unreached (CountBuffs, the three set-band entries, the four bad-luck entries; entry 566 is no longer admitted). Untested, not verified |
| 34 brief (step 2.4) | written `plans/player-abi34-brief.md` | shared brief for units 25-36 |
| 34 unit 31 (`GrantArmorBenefits`, entry 496) | phases 1-2 and the 3017/3993/5100 calls committed (`262d3c7`, `b16fdf3`, earlier `ffe1786`/`9befc5a`) | native for 188 types, 5100 via CALL 595, 3017/3993 via CALL 590 when local; per-type differential 188 of 188 on one input (the local flower path is not exercised); routing counts within one arm: 0 failures. Since step I1 every type runs native (no per-type decline) |
| 34 special CALLs 590-601 | `f74ec21`, `197a46d`, `ea9bfdb`, `6652a51`, `e45ef91` | DoBootsEffect x2, SetStats, case 5107 light, item refs 0-7, SpawnHallucination, AddLight, PlaySound (166, 60), ammoCyclingMode, local AddBuff (599), GetCurMusic (600), GetMaxMusic (601) |
| 34 item table repack | `5313442` | native item table repacked after each executed CALL; census 60 s, failures 0 (build 6f4ad5700e53) |
| 34 units 32, 33 | ported (`84fa564`, `6652a51`, `05e4505`, `e45ef91`) | all of segments A and B and ApplyWilsonBeard native or CALL. Smoke: 1064 unit tests, both builds clean. Admitted at step I1 (row above) |
| 34 integration gate, step I1 (entries 400, 496, 512) | done 2026-11-30 (this commit) | units 25-27, 31, 32, 33 `ADMITTED = true`; no decline left (unit 31 runs every armor type; CanBeRecorded[105] and a null armorPiece throw the pristine exception through CALL 630). Live census 7,000 ticks (build `37f9493a872b`, `reports/run-server-203718.log`): 42/42 phases, failures 0, declined none; 400 native 6,968, 496 native 3,185, 512 native 34,840. 600-tick default and `PLAYER_LIVE=1` arms both byte-identical to `oracle/mybase.txt`. 1,087 unit tests |
| 34 units 25, 26, 27 (buff chain, entry 400) | ported (`0942111`, `e3bfbef`, `6af48b1`); stops replaced (`2056d25`, `84e2610`, `037ca61`, `a37719a`, `7c474ba`, `6cd518c`); plan `plans/abi34-units-25-27-plan.md`, CALL inventory `plans/abi34-units-25-27-calls.md` | segments A/B/C and the post-loop epilogue ported; CALLs 602-629; **no stops remain** (the only `NOT_ADMITTED` arm per unit is the default arm for an unknown entry). Smoke at `6cd518c`: 1,087 unit tests, server and host build clean. Admitted at step I1 (row above) |
Default, `PLAYER_LIVE=1`, `NPC_LIVE=1` and `RUST_LIVE=1` all hash `mybase`; 1,035 Rust tests.

**ABI 34 scaffolding: committed locally as `07e46f0` (not pushed), 2026-11-28.** Per-unit state, both sides
reported (admitted arms and not admitted):

- **Partly ported, per-entry admission, reachable and untested:** `u28_buff_ops`, `u29_reset`, `u30_equips`,
  `u34_sets`, `u35_luck`, `u36_regen`. Each admits some entries through `admits(entry)` and dispatches them to real
  ported functions. Twenty-one distinct entries are admitted across these six. The dispatch arms for them number more
  than that (not yet reconciled).
- **Stubs, nothing admitted (at `07e46f0`):** `u25_buffs_a`, `u26_buffs_b`, `u27_buffs_c`, `u31_armor`, `u32_equip_func_a`,
  `u33_equip_func_b`. All six have since been ported (see the ABI 34 rows above and `plans/player-abi34-brief.md`).
  Of them only unit 31 has an admitted entry (496); 25-27 and 32-33 are not admitted.
- **No unit is admitted as a whole** (`ADMITTED` is false in all twelve).
- **None of the admitted entries has been exercised by census or smoke.** An admitted entry with a zero call count
  shows nothing.
- The rewriter wrappers are applied in `server/` and `host/`. The ABI version is 34 in `07e46f0` and 33 in `d824d10`.
  Mixing a host from one with a library from the other will refuse to run.
- Backup of the earlier working tree: `reports/wip-abi34-20261128-1754/`.

**Next (step 2, not started):** first, put the twenty-one admitted entries under the census and report the native call
count per entry, plus any failures. Then the item-table extension for armor, dye and misc slots, the census phases for
armor sets, accessories, buffs and low life/mana, `plans/player-abi34-brief.md`, and the ABI 34 rows in this file.

**Open issue to chase before the parity pass:** the oracle's `rng=` flake. Long census arms drift +3/+4 `Main.rand`
draws at a random tick (managed and live arms alike) and diverge at the next random event; it struck one arm in each
of four 4,200-tick pairs at ABI 33, and two runs also differ after tick ~3,720 (spear phase), which suggests something
wall-clock dependent. Details in `plans/player-validation-notes.md`.

## Policy

Same as the NPC module (memory: port now, validate later):

- Port first. Each piece must build, pass the Rust tests, keep the host and server builds at 0 errors, and survive a
  smoke run. Parity (hash equality with the managed path, sweeps, mutant controls) waits until the user asks.
- Aim for the same arithmetic and the same order of random draws anyway, so the later parity pass is cheap.
- The default arm (native player path off) must still hash `oracle/mybase.txt`. The `PLAYER_LIVE` arm only has to
  run without crashes, exceptions or native failures; its hash is recorded, not gated.
- PORT_PLAN §5 puts the player at tier C → D: it is input-driven and the server never decides player actions, so
  play-testing is the real gate. The headless server smoke still runs every tick for the synthetic player, so it
  catches crashes and gross divergences early (see "What a server smoke can exercise").
- Fix a divergence only if it is a real logic bug that is cheap to fix. Record the rest in
  `plans/player-validation-notes.md`.
- Helper agents do the porting, in parallel, after the units are pre-wired (own Rust file with `ADMITTED`/`admits`,
  own C# partial pair, own id block), as in NPC ABIs 29-31.

## Decisions

Accepted by the user on 2026-11-28 ("Finish the player"):

1. **WorldGen.** The tile-grid operations `Player` performs (`KillTile`, `PlaceTile`, paint, wires, doors, ...) are
   tile-grid code and get ported with their callers. Only `WorldGen.StartRoomCheck`, `WorldGen.StartImpendingDoom` and
   `WorldGen.spawnEye` stay managed calls.
2. **Netcode.** The 233 `NetMessage` sends in `Player.cs` stay managed services (NET_SEND). Remote players' controls
   keep arriving through the managed `MessageBuffer`; native code never parses packets.
3. **ItemCheck (ABI 33)** gets a generated `ItemRecord`, made the way `PlayerRecord` is (a generator over pristine's
   declarations, Pack/Apply, a layout table, a round-trip check), and shared with the Item module (module 7) later.
4. **Mounts** get their own roadmap row (below, "Mounts"), not mixed into the ABI 32 units. Until then mount state is
   read through `PlayerFacts` and changed through CALLs.
5. **Private fields.** `Player`'s private instance fields are reached through a rewriter mode that makes them internal
   (`player-private-fields`), not through per-unit services. Done: 47 of the 48 (the 44 counted earlier left out four
   reference-typed ones); `_channelShotCache` stays private because its type is a private nested struct. The 41 plain
   ones are in the generated record.

## Size

PORT_PLAN §5 says 35,789 lines; pristine `Terraria/Player.cs` is **57,911** lines (54,481 in 927 members; the rest is
~1,100 field declarations and blank lines). Measured with a brace-matching scan of the one-tab-deep members of
pristine, bucketed by member name; each member is counted once:

| Part | Lines | ABI | Notes |
|---|---|---|---|
| `Update(int i)` body | 3,992 | 32 | The orchestrator. Its local-input block (24957-25486, 530 lines) stays managed, moved to `Update_ReadInput` by the rewriter |
| Movement helpers | 3,900 | 32 | Horizontal 557, jump 627, dash 568, wings/carpet/wall 574, grapple/pulley/sticky 548, liquid collision/drowning/shimmer 447, tiles/borders/hitbox/floor 575 |
| `ItemCheck` family | ~17,170 | 33 | Use flow, gate, timing, mana/potions, pets and minions, owner-only code ~7,070; `ItemCheck_Shoot` and helpers 3,430 (one method of 2,526); mining 1,046; placement, paint, wires, buckets 3,038; held-item visuals 2,580 (lights, dust, instruments stay managed; hold/use style ~1,080 move the item location the melee hitbox reads, so they are simulation) |
| Buffs | 2,849 | 34 | `UpdateBuffs` alone is 2,214 (one method: a segment chain); AddBuff/DelBuff, hunger, projectile caches, pets, immunity |
| Equipment and per-tick stats | 5,394 | 34 | `ApplyEquipFunctional` 1,619, `GrantArmorBenefits` 850, `ResetEffects` 560, `UpdateEquips` 213, prefixes, set bonuses (+ `ArmorSetBonuses.cs` 547), luck and torch luck, biomes, sun scorch, `Update_*` accessory ticks |
| Life and mana regen | 701 | 34 | `UpdateLifeRegen` 450, `UpdateManaRegen` 150 |
| Hurt, death, respawn, contact | 3,313 | 35 | `Hurt` 398, `KillMe` 156, `UpdateDead` 160, `Spawn` and helpers ~450, dodges, ghost/spectating, `StatusFromNPC`/`ToNPC`/PvP, `OnHit`, NPC collision attacks (`Update_NPCCollision` is already NPC unit 8) |
| Tile interaction | 3,597 | managed | `TileInteractionsUse` 1,196 (doors, chests, signs, sitting: input-triggered), `TileInteractionsMouseOver` 1,166 (UI), smart select, chest range. Revisit with the Item module |
| Inventory and item ops | ~980 | module 7 | pickup, `GetItem`, quick heal/mana/buff/mount, buy/sell, drops |
| Loot bags and rewards | 2,987 | module 7 | `OpenFishingCrate` 1,285, `OpenBossBag` 702, angler/dye rewards: the item drop database, a managed service like `NPCLoot` |
| Presentation | 5,930 | managed | `PlayerFrame` 894, `WingFrame` 1,105, wing/boot dust, `MakeFloorDust`, armor lights, visible accessories, draw offsets, dyes, music box, hurt/death sounds. Rewritten with the renderer |
| Saves | 1,176 | managed | `Serialize`/`Deserialize`, `SavePlayer`/`LoadPlayer` |
| Netcode and input sync | 289 | managed | `TrySyncingInput`, `clientClone`, `KeyDoubleTap`/`KeyHoldDown`; the input block above |
| Other small members | 2,210 | with their users | properties (`HeightOffsetBoost`, `Zone*`, `MountedCenter`, ...), nested types |

Related files outside Player.cs: `Mount.cs` 6,730 (data tables 1,872, frames and draw ~1,500, behaviour ~2,000: a later
row of ABI 32/35 or its own unit; until then mount state is read through facts and changed through CALLs),
`DataStructures/PlayerDrawLayers.cs` 4,440 (renderer), `GameContent/SmartCursorHelper.cs` 2,950 (input aim, managed),
the sitting/sleeping helpers 605, `PlayerDeathReason.cs` 222.

What is ported: about 3,460 (body) + 3,900 (movement) + ~15,700 (ItemCheck, minus visuals) + 8,940 (buffs, equips,
regen) + ~2,900 (hurt/death minus sounds and dust) ≈ **35,000 lines** over four ABIs. What stays managed: input reading,
UI, tile-interaction UI, presentation, sounds and dust, saves, netcode `SendData` (decision 2), the item drop database,
and three WorldGen calls (decision 1): the housing query `WorldGen.StartRoomCheck`, `StartImpendingDoom` and `spawnEye`.
Player's other tile-grid operations (KillTile, PlaceTile, paint, wires, doors) are ported.

## Architecture (lessons from the projectile and NPC modules)

- **One record, generated.** `PlayerRecord` (`repr(C, packed)`, `player/record.rs`) holds every plain instance field
  of `Entity` and `Player`, private ones included (decision 5): 1,043 fields, 10,013 bytes (606 bools as bytes, 394
  scalars, 25 Vector2/Point pairs, 11 fixed int arrays such as `buffType[44]`, `grappling[20]`,
  `ownedProjectileCounts[1136]`, `meleeNPCHitCooldown[200]`, `unlitTorchX/Y[200]`, 4 Vector2 arrays, and `buffImmune` /
  `npcTypeNoAggro` / `nearbyTorch` as bit sets). Before decision 5 it was 1,002 fields, 8,269 bytes. With ~1,000 fields a hand-written mirror would be a
  transcription job, so `tools/gen-player-record.py` generates the Rust struct, the C# `NativePlayerRecord`,
  `PlayerBridge.Pack` / `Apply` and a (name, offset, size, kind) layout table from pristine's declarations. Re-running it
  is a fixed point (`--check`). Left out (105 declarations): reference-typed fields (Item, Mount, helper objects, the
  private grapple blacklist, refund and temporary item slots, ...), strings, DateTime, Color, frames, nullable vectors,
  presentation arrays.
- **Facts and statics next to the record.**
  - `PlayerFacts` (228 bytes, read-only for native code) carries what the record cannot: the held item's fields, the
    effective armor slots, the mount (type, speeds, `JumpHeight(velocity.X)`, flags, the `PlayerSize` override), the
    sitting/sleeping/petting/stool helpers and god mode. Repacked after every command.
  - `PlayerStatics` (100 bytes) are `Player`'s mutable statics, which every player shares: `jumpHeight`,
    `jumpSpeed`, `tileTargetX/Y`, `tileRangeX/Y`, `FlexibleWandCycleOffset`, ... They are packed with the record,
    written back before every command and at the end, as the NPC spawner's write-back fields were.
- **One context.** Per tick the host packs the NPC module's player rows and NPC rows once, plus a new projectile row
  (`PlayerProjectilePeer`, 1,000 slots: hooks, minions, owned projectiles). Lookups are bounds-checked.
- **One resumable pump.** `trs_player_update_start/resume` + `trs_player_update_route` over `PlayerState` (9,385
  bytes). It reuses the NPC command struct and kinds 0..=20 (same numbers; KILL is refused, SPAWN_PROJECTILE gains
  player source kinds) and the native RNG import/export. CALL is table-driven: the `PLAYER_CALL_*` ids (player.rs) map to
  `(managed name, signature kind)` in `PlayerCalls.cs`, so a CALL reaches every method `Update` calls (144 ids
  pre-numbered, mount and helper-object ops included) without a per-unit edit. Multi-valued answers come back in the
  host result's `ints[8]` / `floats[8]`. Host buffers are unmanaged, one set per nesting depth (a CALL can start a
  nested pump).
- **Private fields.** Rewriter mode `player-private-fields` turns `private` into `internal` on Player's private
  instance fields (47 edits per tree, then 0), so the generated Pack/Apply reach them. Nothing else changes.
- **Hooks.** Rewriter mode `player-unit-boundaries`:
  - It moves the local-input block of `Update` into `private void Update_ReadInput(int i)`. The move is checked to
    be pure: the block reads no `Update` local and does not return.
  - It wraps 42 entry methods as `PlayerBridge.Run*(this, PlayerEntry.X, args.., <Name>CSharp)`.
  - `PlayerBridge` runs native when `PLAYER_LIVE=1` (or `RUST_LIVE=1`) and the entry is admitted. A native failure
    restores the record, the statics and `Main.rand`, then runs the managed body (logged once per entry).
  - `PLAYER_UPDATE_OFF=1` keeps everything managed. `PLAYER_LIVE` also turns the native tile-grid mirror on.
- **Startup checks.**
  - `[PLAYER] layout ok`.
  - `[PLAYER] record self-check`: a Pack → Apply → Pack round trip on a fresh player, and a per-field mapping check. The
    mapping check fills every field with a distinct value of its kind, applies it to a fresh player and packs it back,
    so a field packed from one member and applied to another is caught.
  - `[PLAYER] pump self-check ok`: a native draw, a service echo, a CALL, a record write and a static write-back.
- **Counters.** `[PLAYER] update: native/managed/failures` per unit and the native count per entry, printed with the
  shadow summary when `PLAYER_LIVE` is on. Units 1-5 share entry 16, so they are one bucket (`1-body1-5`) plus
  `bodySegments(yielded/failed)`: a native `Update` run marks each segment (phase / 1000) it yielded a command from,
  and a failure is charged to the segment of its last phase.
- **Files.** Rust `player.rs` (module comment = entry and CALL tables), `player/record.rs` (generated),
  `player/body.rs` (the body segment chain), `player/uN_<name>.rs` per unit. C# `PlayerBridge.cs`, `PlayerCalls.cs`,
  `PlayerRecord.g.cs` (generated), `PlayerUnitN<Name>.cs` per unit. Brief: `plans/player-unit-brief.md`.

### What a server smoke can exercise

The headless oracle is a dedicated server. `Main.myPlayer` is 255, so the synthetic player in slot 0 is a *remote*
player. Every tick runs `Player.Update(0)`; every `myPlayer`-gated branch and `Update_ReadInput` are skipped; the
controls stay false. Scripted hits run `Hurt` every 40 ticks, and `ORACLE_INPUT=1` runs a scripted pick swing through
`ItemCheck`. That reaches the idle path of every ABI 32 unit (gravity, standing collision, floor flags, jump height,
hitbox) and the hurt path, but not walking, jumping, liquids, wings, grapples, mounts, items or equipment.

Because `ResetControls` only runs for the local player, a script can set a remote player's controls before
`UpdatePlayers`, which is what `ORACLE_INPUT` already does for `controlUseItem`. Row **N32-012** builds on that:
`PLAYER_CENSUS=1` (`csharp/server/PortDiag/PlayerCensus.cs`), the player's counterpart of `NPC_AI_CENSUS`. At tick 35 it
clears a box of sky beside spawn in the oracle's own world copy (never the canonical files) and builds an arena: floor,
end walls, a hook ceiling, a rope, a ramp with slopes and half bricks, plain stairs, spikes, a platform row, and pools of
water, lava, honey and shimmer. From tick 40, 18 phases of fixed length (2,190 ticks; run the arm for 2,300) each
teleport the player to a fixed spot and then set its controls every tick: walk, run (Hermes Boots), short / held /
moving jumps, slopes and stairs, platform drop, spikes, a 45-tile fall, a grappling hook, a rope, a double jump (Cloud
in a Bottle), wings, the flying carpet, a dash (Tabi), water, lava with Obsidian Skin, honey, shimmer, death and respawn.
The server cannot spawn a remote player's hook or respawn it, so the script does what a client's packets would
(`MessageBuffer` case 27 with a latched hook, `Spawn(ReviveFromDeath)`). Later ABIs add their phases: buffs and
equipment in batches (34), item types in batches (33), mounts (their own row).

It prints `[PLAYER-CENSUS]` lines at exit: native/managed/failures per entry (on both arms; without `PLAYER_LIVE` the
managed calls are counted too), the unreached entries, the per-unit totals with the body segments, and one line per
phase with what the player did (`seen=` flags such as `grapple`, `rope`, `flew`, `carpet`, `dash`, `wet`, `lava`,
`honey`, `shimmerWet`, `dead`, `respawned`). Being headless it is reproducible, so a
census with `PLAYER_LIVE=1` can later be compared with one without at tier A. The client play test (walk, jump, fly,
swim, grapple, mount, use items, die; with the unfocused-window `delayUseItem` undo of ProjectilePlaytest) stays the
real gate, at the end of each ABI.

## ABIs and rows

### ABI 32: foundation, the Update body and movement

| ID | Status | Result |
|---|---|---|
| N32-001 | done | `PlayerRecord` generated (1,002 fields, 8,269 bytes) with `Pack`/`Apply`/layout table; facts (228) and statics (100) blocks; layout check; startup `record self-check: 1002 fields, round trip same, per-field mapping same` |
| N32-002 | done | Pump `trs_player_update_start/resume/route/layout`, state version 32, NPC command kinds reused, table-driven CALL (144 ids), host-result `ints`/`floats`, native RNG sync, statics write-back, per-depth unmanaged buffers; rewriter mode `player-unit-boundaries` (input-block extraction + 42 wrappers = 43 edits) on both trees, fixed point; `PLAYER_LIVE`, `PLAYER_UPDATE_OFF`; `[PLAYER]` counters; `[PLAYER] pump self-check ok`; ABI 32 |
| N32-003 | done | Shared helpers (`player_tile_collision`, slope/wet/solid collision, step up/down, bit helpers, `HeightOffsetBoost` and friends, Mono `Math.Max/Min`), the context tables, and seven small entries ported and admitted per entry: `UpdateJumpHeight`, `RefreshDoubleJumps`, `CancelAllJumpVisualEffects`, `SlopeDownMovement`, `ResizeHitbox`, `UpdateControlHolds`, `ResetFloorFlags`. 876 Rust tests |
| N32-004 | done | unit 1 body A (24542-25671, ~600 native) |
| N32-005 | done | unit 2 body B (25672-26497, ~830) |
| N32-006 | done | unit 3 body C (26498-27155, ~660) |
| N32-007 | done | unit 4 body D (27156-27868, ~710) |
| N32-008 | done | unit 5 body E (27869-28533, ~665); entry 16 admitted when units 1-5 are |
| N32-009 | done | unit 6 horizontal (~557) and unit 7 jump (`JumpMovement`, ~517 left) |
| N32-010 | done | unit 8 dash (~568) and unit 9 wings (~574) |
| N32-011 | done | unit 10 grapple (~548), unit 11 liquid (~430 left), unit 12 tiles (~540 left) |
| N32-012 | census done; play test todo | `PLAYER_CENSUS=1` scripted synthetic-player census (18 movement phases, 31 of 42 entries reached, see below); the private-field rewriter mode and record (decision 5); body-segment counters. Client movement play test still todo |

Foundation evidence (N32-001..003):
- Rust: 876 tests pass (was 862).
- Builds: server errors=0 (702 warnings), host errors=0 (705 warnings).
- Rewriter: `player-unit-boundaries` 43 edits on each tree, then 0; `npc-unit-boundaries` still 0.
- Smoke `reports/player-abi32/foundation/`, two arms per run:
  - default, `PLAYER_LIVE=1`, `NPC_LIVE=1`, `RUST_LIVE=1` and `PLAYER_LIVE=1 PLAYER_UPDATE_OFF=1` all hash
    `54776527fc73ef34` = `mybase`;
  - `PLAYER_LIVE=1`: `native=4193 managed=11163 failures=0`. Per entry: 113:599, 114:369, 115:599, 179:599,
    200:1198, 201:599, 203:230;
  - `ORACLE_INPUT=1` with and without `PLAYER_LIVE`: the same hash (`81405c1502ba42c5`), same mining result;
  - 0 exceptions, 0 MISMATCH.
- The first default arm (`a/default`) diverged at tick 534 and matched when rerun (`b/default`). This is the
  load-dependent harness divergence already recorded for the NPC module.

N32-004..011 evidence (all 12 units ported in parallel and admitted; integration 2026-11-28,
`reports/player-abi32/units/`; details and approximations in the validation notes):
- Integration: `Collision.up/down/stair/stairFall/sloping/honey/shimmer` carried in `PlayerStatics.collision` and
  written back with the statics; `PlayerFacts.mount_type` = -1 when no mount is active; pristine's row test in
  `StepConveyorBelt` (player on a track); world input refreshed after `Update_ReadInput`; CALL 145 `MakeFloorDust`
  with its five arguments; the two shared admission tests updated (entry 16 admitted).
- Rust 959 tests; server errors=0 (702 warnings), host errors=0 (705 warnings).
- `base/`: default and `PLAYER_LIVE=1` (600 ticks) `54776527fc73ef34` = `mybase`; live native=13928 managed=0
  failures=0, every body segment 599. `npc/`: `NPC_LIVE=1` and `RUST_LIVE=1` = `mybase`.
- `census2/`: both census arms `ea99d2dfc05db8b3`, 0 exceptions, 0 MISMATCH, failures=0, same phase flags; live arm
  native=49795 managed=0. `census/`: the first live arm hit the harness flake (extra draws at tick 1195); the rerun
  matched.

N32-012 evidence (`reports/player-abi32/census/`):
- Rewriter `player-private-fields`: 47 edits on `server/` and on `host/`, then 0; `player-unit-boundaries` still 0.
  `gen-player-record.py --check` unchanged. Startup: `layout ok: record=10013 (1043 fields) ... state=11129`,
  `record self-check: 1043 fields, round trip same, per-field mapping same`.
- Rust 876 tests; server errors=0 (702 warnings), host errors=0 (705 warnings).
- `base/`: default and `PLAYER_LIVE=1` (600 ticks) both `54776527fc73ef34` = `mybase`; `PLAYER_LIVE` counters as in
  the foundation (native=4193, failures=0).
- `final2/`: `PLAYER_CENSUS=1` and `PLAYER_LIVE=1 PLAYER_CENSUS=1` (2,300 ticks) both `ea99d2dfc05db8b3`,
  0 exceptions, 0 MISMATCH, failures=0. Live arm: native=16022 managed=40331. Reached 31 entries; unreached:
  `CanBePushedByWind` (wind), `MowTheLawn`/`MowGrassTile`, `WallClimbMovement`, `RollerSkateMovement` (mounts),
  `QueenSlimeHookTeleport` (Queen Slime's hook latches only for its owner), `CheckCrackedBrickBreak`/`CheckIceBreak`
  and `ApplyTouchDamage` (inside `Main.myPlayer == whoAmI` blocks: local player only; the spikes phase still runs the
  collision side), `TryToShimmerUnstuck`/`ShimmerUnstuck` (they need `shimmering`, which the remote player never gets
  on the server). These wait for the client play test.
- `t2/`, `t3/`, `final/`: one arm each with a few extra `Main.rand` draws in one tick (1307, 2174, 1656): the
  load-dependent harness flake (validation notes); reruns match (`final2/`). `t1/`-`t3/` are earlier script versions.

### Mounts (decision 4)

| ID | Status | Result |
|---|---|---|
| NM-001 | done on the server (plans/61, ABI 42, units 43-48, gated 2026-12-03; client play test pending) | `Mount.cs` behaviour (~2,000 of its 6,730 lines: `UpdateEffects`, `UpdateFrame` simulation parts, abilities, `Dismount`/`SetMount`, the cart and track code, `JumpHeight`/`JumpSpeed`), and the mount-gated entries of ABI 32 (`MowTheLawn`, `MowGrassTile`, `WallClimbMovement`, `RollerSkateMovement`, `TryUsingDiggerCart`). Until then mount state comes from `PlayerFacts` and changes through CALLs. Census phase: mount each mount type |

### ABI 33: ItemCheck (~13,500 native lines)

Porter brief: `plans/player-itemcheck-brief.md`. The family, measured member by member from pristine (the ~17,170 above
less ~1,070 lines of held-item visuals that stay managed, the ~2,600 lines of tile interaction, item ops and dead code
that are not ItemCheck): ~13,500 lines in twelve units of 740-1,520 lines. Per decision 3 every `Item` the family touches
reaches native code as a generated `ItemRecord`; the held item is not a separate block but row `selectedItem` of an item
table.

**Design (N33-001).**
- `ItemRecord` (`tools/gen-item-record.py` → `rust/crates/terraria_rs/src/item_record.rs`, `ItemRecord.g.cs`): every
  plain instance field of pristine `Item` (in this decompile `Item` is plain data; the world copy is `WorldItem :
  Entity`): 105 fields, 258 bytes (35 bools, 4 byte, 13 sbyte, 3 short, 46 int, 4 float). Left out: `UseSound`,
  `ToolTip`, `Variant`, the strings, `Color color`, `int? shopCustomPrice`, the private price constants. The family
  reads or writes at least 52 of the 105 (a scan of `item.field` uses); the record carries all of them for module 7.
  `ItemRecord::new_item()` is `new Item()` (the declaration initializers). Startup:
  `[ITEM] record self-check: 105 fields, 258 bytes, round trip same, per-field mapping same, new Item() same` (round
  trip over six SetDefaults items, distinct-value mapping, and the Rust `new_item()` against a packed `new Item()`).
- **Item table.** Item entries (units 13..=24) get 61 `PlayerItemRow`s (298 bytes each: the record, a `u64` of 33
  `ItemID.Sets` / derived bits such as `IsAir`, `IsAKite`, `ShootsOnUseRelease`, `ForceConsumption`, three int sets,
  `present`). Rows 0..=58 are `Player.inventory` (the held item is row `selectedItem`; ammo, potions, buckets, wand
  materials are the other rows), rows 59 and 60 the call's loose `Item` arguments (an item that is not an inventory
  object). Host memory, one buffer per nesting depth, passed to `trs_player_update_start/resume` as a new pointer (empty
  for ABI 32 entries). Native code reads rows through `ctx.item(row)` and writes them only through `set_item`, which marks
  the row in `state.item_dirty`; the host `Apply`s dirty rows to their `Item` objects before every command and at DONE,
  repacks the table after every command, and on a native failure restores every row from the copy taken at the start.
  Object replacement (`inventory[k] = new Item()`), `TurnToAir`, `SetDefaults` are CALLs.
- **Hooks.** The rewriter mode `player-unit-boundaries` now also wraps 116 item entries with wrappers generated from
  their parameter types (the argument rule: int-like/bool/enum/Item row/NPC or Projectile index/ItemCheckContext → one
  int, float → one float, double → two ints, Vector2 → two floats, Point → two ints, Rectangle → four ints; outputs = the
  return value then every `ref`/`out` in order) plus `ItemCheckWrapped` with the int hook: 117 edits per tree, then 0.
  `PlayerBridge.Wants` costs one flag check in the default arm. Entry CALLs (`1000 + entry`) and 48 reflected CALLs
  (512..559: presentation and other ABIs' methods) marshal by the same rule through reflection; 11 item specials
  (147..157). Startup: `[PLAYER] item entries: 117 hooked, 48 reflected CALLs, ok` (every entry wrapped and inside the
  rule).
- **Units.** 13 `use` (208..=223), 14 `gate` (224..=238), 15 `styles` (240..=248), 16 `melee` (256..=268), 17..=19
  `shoot_a/b/c` (272..=277, 288..=291, 304..=306; `ItemCheck_Shoot` is a three-segment chain, `player/shoot.rs`,
  admitted when all three are), 20 `mining` (320..=333), 21 `place_tiles` (336..=344), 22 `place_misc` (352..=366),
  23 `tools` (368..=375), 24 `owner` (384..=388); id blocks 213000..=224999. Shared helpers in `player/item_use.rs`.
- **Census.** `PLAYER_CENSUS=1` adds 16 item phases after the movement phases (run 4,200 ticks). Owner-only code never
  runs for a remote player on a server, so during the item phases the script acts as the synthetic player's own client
  for the length of its `ItemCheckWrapped` only (`PlayerBridge.ItemUseScope`: `Main.myPlayer`, the mouse,
  `Player.tileTargetX/Y` and a client view matrix for `Main.Camera`), and reports exceptions leaving that call
  (`ItemUseScopeError`; Main swallows them).

| ID | Status | Result |
|---|---|---|
| N33-001 | done | `ItemRecord` (105 fields, 258 bytes) generated with Pack/Apply/layout/self-checks; item table (61 rows) with dirty-row write-back and restore; argument rule, `ArgReader`/`OutWriter`, entry and reflected CALLs, item specials; 117 hooks; 12 units pre-wired (Rust file with `ADMITTED`/`admits`, C# partial pair, id block); `ItemCheck_Shoot` segment chain; shared item-time helpers ported; 12 small entries ported and admitted (ApplyReuseDelay, TryAllowingItemReuse, ItemCheck_ApplyManaRegenDelay, GetWeaponKnockback, GetWeaponCrit, HasAmmo, GetSlowMagicUseTime, the four melee hit cooldown entries, ApplyAttackCooldown); census item phases; ABI 33 |
| N33-002 | done | unit 13 use: 16 entries admitted (ItemCheckWrapped, ItemCheck, HandleMount, AutoReuse, HackHoldStyles, StartActualUse, AnimateAndGetItemFrame, right-click / shield, ChangeDir, channel, Foxsparks); `item` is the pinned held object (loose row 59) |
| N33-003 | done | unit 14 gate: 15 entries admitted (TryStartUse / CanUse with CheckCanUse_Inner, CheckMana and the pay-mana helpers, potions, life/mana, weapon damage / knockback / crit, HasAmmo, PickAmmo, DD2 crystals, SummonItemCheck, mana heat, slow magic) |
| N33-004 | done | unit 15 styles: 9 entries admitted (use and hold styles, mount / head offsets, item scale, range compensation, CanVisuallyHoldItem, gravity flip, arm position); f64 libm trig (1-ulp risk, validation notes) |
| N33-005 | done | unit 16 melee: 13 entries admitted (melee hitbox, NPC / PvP hits, ProcessHitAgainstNPC and on-hit effects, hammush, critters, cooldowns, jellyfish, banner buff); NPC-side operations are services |
| N33-006 | done | units 17..=19 shoot A/B/C: segments A, B, C and entries 272..=277, 288..=291, 304..=306 admitted (`ItemCheck_Shoot` native end to end) |
| N33-007 | done | unit 20 mining: 14 entries admitted (mining tools, PickTile / PickWall, pick power, ranges, fairy / NPC proximity, lawn mower, drones, teleport rod, herbs, mining cache, reverse-gravity target); WorldGen ops are TILE_OP / services |
| N33-008 | done | unit 21 place tiles: 9 entries admitted (PlaceThing with the tile placement chain, placement preview, biome torches / campfires, torch god, flexible wand); TileObject and WorldGen placement are services |
| N33-009 | done | unit 22 place misc: 15 entries admitted (walls, lock chest, extractinator, Xmas tree, cannon ball and cannon, paint scraper / roller / brush, TryPainting, the usability checks) |
| N33-010 | done | unit 23 tools: 8 entries admitted (buckets, wiring tools, CanDoWireStuffHere, fishing bobbers and bait, critter release, PutItemInInventoryFromItemUsage, Horseman's blade pumpkin) |
| N33-011 | done | unit 24 owner: 5 entries admitted (ItemCheck_OwnerOnlyCode with the consumables, pet buffs, FreeUpPetsAndMinions, boss spawners, event items) |
| N33-012 | in progress | integration done (mid-pump context refresh, pinned held item, unit 21 cache discard on failure, CALL 147 `cutExtraTiles`; validation notes); census with every unit native: failures=0, 34/34 phases same flags, native=193,625 managed=0 (`reports/player-abi33/units/`); client play test (use every item kind) still to do |

N33-001 evidence (LOG.md "N33-001", `reports/player-abi33/scaffold/`): Rust 966 tests; server errors=0 (702 warnings), host
errors=0 (705); default and `PLAYER_LIVE=1` (600 ticks) `54776527fc73ef34` = `mybase`; census pairs (4,200 ticks) 0
exceptions, 0 MISMATCH, failures=0, identical except the `rng=` column (harness flake, validation notes); 80 of 117 item
entries reached.

N33-002..012 evidence (`reports/player-abi33/units/`): Rust 1,035 tests; server and host errors=0; default and
`PLAYER_LIVE=1` (600 ticks) `54776527fc73ef34` = `mybase`, `NPC_LIVE=1` and `RUST_LIVE=1` `mybase`; four census pairs
(4,200 ticks): 0 exceptions, 0 MISMATCH, failures=0, every item entry the script reaches runs native (79 reached on the
managed arm, as in the scaffold; 69 run native, the other 10 inlined by their native callers); without the `rng=` column one arm of each
pair is `4a8af3ccffd582cb` and the other diverged after a harness-flake `rng=` offset (validation notes, "Census with
every unit native").

### ABI 34: buffs, equipment, regen (~8,900)

`UpdateBuffs` (2,214, a segment chain), `ApplyEquipFunctional` (1,619, a segment chain), `GrantArmorBenefits`,
`GrantPrefixBenefits`, `ResetEffects`, `UpdateEquips`, the set bonuses (`ArmorSetBonuses.cs` is data-driven: its
`Effect` delegates are a CALL until ported), luck and torch luck, `UpdateLifeRegen`, `UpdateManaRegen`. Census
phases: every buff type, every accessory and armor set in batches.

### ABI 34 integration gate (before ABI 35)

Added 2026-11-30 at the user's request: a ported entry is not finished until Rust handles it in the running game. No
other ABI starts until every step below is done. Rules: no decline (`PLAYER_ERR_DECLINED`) and no `NOT_ADMITTED` stop
in an admitted entry; where pristine throws, native code throws the same exception through CALL 630 after the host has
applied the native state; each step ends with a 7,000-tick live census (failures 0, declined none) and the 600-tick
default and `PLAYER_LIVE=1` arms equal to `oracle/mybase.txt`.

| Step | Scope | State |
|---|---|---|
| I1 | Entries 400 `UpdateBuffs`, 496 `GrantArmorBenefits`, 512 `ApplyEquipFunctional`: admit units 25-27, 31-33, remove the declines | **done** (row "34 integration gate, step I1" above) |
| I2 | Unit 28 `buff_ops` remainder: 453 `UpdateHungerBuffs`, 454 `TryToResetHungerToNeutral`, 455 `UpdateStarvingState`, 460 `UpdateAbigailStatus`, 461 `UpdateStormTigerStatus` (CALLs 607-610 become native calls) | **done** 2026-11-30: all five admitted; new CALLs 631 local emote, 632 Hungry sound, 633 NewProjectile from a projectile's source, 634 projectile localAI[0]; a missing source minion throws NullReferenceException (CALL 630). Census 7,000 ticks (build `7026b9899e99`, `reports/run-server-213080.log`): 42/42, failures 0, declined none, 453 native 6,968; 454, 455, 460, 461 unreached (step I8). 600-tick arms = `mybase`. 1,090 tests |
| I3 | Unit 29 `reset`: 464 `ResetEffects` | **done** 2026-11-30: 464 ported and admitted (unit 29 `ADMITTED = true`; 465 unchanged). Managed statements are CALLs 635-639 (`PlayerResetCalls.cs`) and the reference nulls reuse CALL 594 and 598. Census 7,000 ticks (build `a1605240200d`, `reports/run-server-219653.log`): 42/42 phases, failures 0, declined none, 464 native 6,968 / managed 0 / failures 0. 600-tick default and `PLAYER_LIVE=1` arms byte-identical to `oracle/mybase.txt` (`reports/run-server-220056.log`, `reports/run-server-220145.log`). 1,096 unit tests; release build, server and host `csc exit=0 errors=0` |
| I4 | Unit 30 `equips`: 480 `UpdateEquips`, 481 `GrantPrefixBenefits`, 482 `ApplyEquipVanity`, 484-487 the Refresh helpers, 488 `CanUseStressBall`, 489 `SpawnHallucination` (CALLs 580, 581, 595 become native calls) | **done** 2026-11-30: all ten entries ported; unit 30 `ADMITTED = true`; new CALLs 640-647 (`PlayerEquipCalls.cs`); CALL 595 now runs `SpawnHallucinationCSharp`. Census 7,000 ticks (`reports/run-server-231345.log`): 42/42, failures 0, declined none, unit 30 native 285,090 / managed 0; 480 native 6,968, 482 34,840, 484 and 485 3,185; 481, 486, 487, 488, 489 unreached by entry (inlined or not on the scripted path; step I8). 600-tick default and `PLAYER_LIVE=1` arms equal `oracle/mybase.txt` (`reports/run-server-231714.log`, `reports/run-server-231806.log`). 1,100 unit tests |
| I5 | Unit 34 `sets`: 544 `UpdateArmorSets` (+ `ArmorSetBonuses.cs`), 545 `Update_TimerCrit`, 546 `Update_SnappingStone`, 550 `Update_HarpyCharm`, 551 `UpdateMaxTurrets` | **done** 2026-11-30: all five entries native (unit 34 admitted); the set effect bodies run as CALL 648 (not ported natively); new CALLs 648-651 (`PlayerSetCalls.cs`). Census 7,000 ticks (`reports/run-server-241734.log`): 42/42, failures 0, declined none; unit 34 native 13,938 / managed 0; 544 native 6,968, 551 native 2; 545, 546, 550 unreached (I8). 600-tick `PLAYER_LIVE=1` arm equal (`reports/run-server-242179.log`); default arm 2 of 3 runs equal (one run diverged at tick 565 and did not reproduce; see the brief). 1,102 unit tests |
| I5b | Set-bonus effects native (the I5 `ArmorSetBonuses.Effect` was CALL 648; that CALL is no longer used): `GetCompleteSet` (set table `player/set_table.rs`), 51 plain effects (`player/set_effects.rs`), 13 effects in `run_set_effect` with managed statements as CALLs 657-660 (`PlayerSetCalls.cs`) | **done** 2026-11-30: census 7,000 ticks (`reports/run-server-253679.log`): 42/42, failures 0, declined none; unit 34 native 13,938 / managed 0. 600-tick default and `PLAYER_LIVE=1` arms equal `oracle/mybase.txt` (`reports/run-server-253994.log`, `reports/run-server-254074.log`). 1,105 unit tests |
| I6 | Unit 35 `luck`: 560-562 `UpdateLuck` / factors / recalc, 568 `AddCoinLuck`, 569 `UpdateSunScorch`, 570 `UpdateBiomes` | **done** 2026-11-30: luck arithmetic native; torch scan CALL 652, luck sync CALL 655; `UpdateSunScorch` and `UpdateBiomes` bodies are managed CALLs 654 and 653 (see the brief). Unit 35 `ADMITTED` stays false (566 excluded). Census 7,000 ticks (`reports/run-server-246720.log`): 42/42, failures 0, declined none; unit 35 native 15,744 / managed 0; 560 and 569 native 6,968. 600-tick default and `PLAYER_LIVE=1` arms equal `oracle/mybase.txt` (`reports/run-server-247070.log`, `reports/run-server-247161.log`). 1,103 unit tests |
| I6b | `UpdateBiomes` (570) and `UpdateSunScorch` (569) bodies native (CALLs 653 and 654 retired); scene reads through CALL 661, zone writes CALL 662, managed statements CALLs 663-667 | **done** 2026-11-30: census 7,000 ticks (`reports/run-server-260697.log`): 42/42, failures 0, declined none; unit 35 native 16,335 / managed 0; 569 native 6,968; 570 unreached (I8). 600-tick default and `PLAYER_LIVE=1` arms equal `oracle/mybase.txt` (`reports/run-server-260989.log`, `reports/run-server-261087.log`). 1,106 unit tests |
| I7 | Unit 36 `regen`: 576 `UpdateLifeRegen`, 577 `UpdateManaRegen`, 579 `HurtLifeRegen` | **done** 2026-11-30: all four entries native (unit 36 admitted); scene reads CALL 668; managed statements CALLs 669-673; the debug mana estimate block has no state effect and is skipped (see the brief). Census 7,000 ticks (`reports/run-server-268743.log`): 42/42, failures 0, declined none; unit 36 native 14,061 / managed 0; 576 and 577 native 6,968, 578 native 125; 579 unreached as an entry (inline in 576; I8). 600-tick default and `PLAYER_LIVE=1` arms equal `oracle/mybase.txt` (`reports/run-server-269077.log`, `reports/run-server-269179.log`). 1,108 unit tests |
| I8 | Census reach for the entries that were only called natively (450-452, 454, 455, 460, 461, 481, 486-489, 545-550, 561, 562, 564, 565, 567, 568, 570, 579; 566 stays un-admitted): census phase `entry-reach` (80 ticks, last) calls each wrapper once per tick by reflection | **done** 2026-11-30: census 7,000 ticks (`reports/run-server-302352.log`): 43/43 phases, failures 0, declined none; every listed entry 80 native calls, managed 0. 600-tick default and `PLAYER_LIVE=1` arms equal `oracle/mybase.txt` (`reports/run-server-302743.log`, `reports/run-server-302835.log`). I9 audit fixes in the same step (see the brief). 1,108 unit tests |
| I9 | Gate close: unit `ADMITTED` true for 25-34 and 36 (35 stays false: 566, the documented exception); the whole-body audit of units 25-36 (the brief's final section) | **done** 2026-11-30: decisions 1-4 (torch luck, TorchGodsFlavor, the team loop, FindItem) native; 627 PlayerHurt is an ABI 35 dependency (nested native entry once Hurt is native). Census 7,000 ticks (`reports/run-server-341822.log`): 43/43, failures 0, declined none. 600-tick arms equal (`reports/run-server-342118.log`, `reports/run-server-342205.log`). 1,113 unit tests |

### ABI 35: hurt, death, respawn; one-call update; play test

The split and the line ranges (phase B1, 2026-11-30): plans/player-abi35-brief.md, "B1: the split".

Phase B (scaffolding, 2026-11-30): units 37..42 stubbed and routed (ids 592..677, 688 slots, ABI 35). Hurt's bools travel packed (one int, bit order in player.rs). Phase C unit 37 (2026-12-01): `Hurt` (592), `KillMe` (593), `KillMeForGood` (594, not reached by the census: it deletes the character file, see the brief), `KillMe_DustExplosion` (595) ported and admitted; 48 CALLs 720..767 (`csharp/common/PortDiag/PlayerHurtCalls.cs`). CALL 627 (PlayerHurt on another player, unit 25) calls the `Hurt` wrapper, which now runs native as a nested entry (no executor change). The static spawn helpers (628..630) are native helpers of unit 39. Units 37 hurt, 38 dodge_dead_ghost, 39 spawn, 40 teleport, 41 status, 42 onhit_contact. ABI 35 depends on unit 25's `Hurt` callers (CALL 627 becomes a nested native entry when Hurt is native, gate I9 decision 5).

`Hurt`, `KillMe`, dodges, `UpdateDead`, `Spawn` and the spawn-position search, ghost/spectating, `StatusFromNPC` /
`StatusToNPC` / PvP, `OnHit`, the player-side NPC collision attacks (starts after the ABI 34 integration gate); then `trs_player_update_all` (the plan-54 walk
over `Main.UpdateWorld_Players`: snapshot, entry 16, commit per player) and the automated client play test covering
the four ABIs.

### ABI 35 integration gate (before the play test)

Same shape as the ABI 34 gate. Status at the end of the phase D run (2026-12-01).

| Step | Scope | State |
|---|---|---|
| D1 | Every ABI 35 entry admitted: `ADMITTED = true` in units 37-42 | **done**: 37, 38, 39, 40, 41, 42 all `ADMITTED = true`. Entry 594 (KillMeForGood) and the static spawn helpers 628-630 (no entry; CALLs inline) are the documented exceptions |
| D2 | Census reaches every entry (native > 0), failures 0, declined none, managed 0 | **done** (7,000 ticks, `reports/run-server-455429.log`): 48/48, failures 0, declined none, managed 0. Native: 592 332, 593 2, 595 82, 608-613 (80 to 883), 624-627, 631-633, 640-644, 656-658 (80), 672 240, 673-676 80..160, 677 2,673. 594 unreached (it deletes the save file; the native hardcore path reaches it only on a survived-false hardcore death) |
| D3 | Audit of units 37..42 (CALLs that run whole Player bodies managed) and ports | **done** (`ead5f4b`, and CALL 750 EndOngoingTorchGodEvent ported in `a284181`: the torch machine's relight, KillMe routes into it; census 48/48, failures 0, managed 0; the torch-god path is not reached by the census). List in the ABI 35 brief, section "D: audit" |
| D4 | `trs_player_update_all` (plan-54 one-call walk) behind `PLAYER_UPDATE_ALL=1` | **done** 2026-12-01: walk validated. Census with the walk on (7,000 ticks, `reports/run-server-578380.log`): 48/48, failures 0, declined none, native 709,495, managed 0; 600-tick `PLAYER_UPDATE_ALL=1 PLAYER_LIVE=1` arm equal to `oracle/mybase.txt` (native 57,419, managed 0, no canary or abort); default and `PLAYER_LIVE=1` arms (switch off) equal mybase. Root cause of the earlier corruption below |
| D5 | Automated client play test for ABI 32-35 | **done** 2026-12-01: `tools/run-player-playtest-auto.sh` (`csharp/client/PortDiag/PlayerPlaytest.cs`, `PLAYER_PLAYTEST=1`, `RUST_LIVE=1`). Passing run `reports/player-playtest-auto-20261201-200311` (status PASS, exit 0): 50 phases in 8 groups (spawn, bed, respawn, obstructed bed; movement by real input; item use; hurt, dodges, death; teleports; luck and torches; equipment; buffs), failures 0, thrown 0, script errors 0, reflection check 46 names resolved, saves unchanged. The run before it (`-195245`) found one native failure (entry 593, KillMe deadman's-chest lookup NonPublic-only on a public field), fixed in `9d2abb5` with the reflection self-check and the anchored pgrep guard. Harness commits `1ec3bcc`, `8a7817e`. Headless after `9d2abb5`: `cargo test -p terraria_rs` 1308 passed; census failures 0, managed 0, declined none; 600-tick default and `PLAYER_LIVE` arms identical to `oracle/mybase.txt`. Rate finding (not a gate item): the native arm ran at about 22 updates/s (332 s wall, 1.36 M native entry calls, about 184 per update; hot entries 483 IsItemSlotUnlocked 276k, 451 FindBuffIndex 190k, 238 189k), the managed arm (`-200921-managed`, PASS) at about 59 updates/s (122 s). The native arm was unfocused (6,707 unfocused ticks) and the managed arm focused, a confound still to rule out. Per-entry round-trip cost is the likely driver; not optimized yet |

**The ABI 35 gate is closed (D1-D4), and D5 (the automated client play test for ABIs 32-35) passed in `reports/player-playtest-auto-20261201-200311`.** The native path runs about 2.7x slower than the managed arm in the play test; that rate question is open.

### ABI 35 phase D4: `trs_player_update_all` (the plan-54 walk for the player)

Built on the plan-54 projectile precedent (`trs_projectile_update_all`, `ProjectileBridge.RunUpdateAll`).

- **Native walk.** `trs_player_update_all(walk, result|null, active[255], input, players, npcs, projectiles, command)` and
  `trs_player_update_all_layout(size)` (rust/crates/terraria_rs/src/player/update_all.rs). The walk owns the slot order
  (0..=254) and the inactive skip. The host memory is `PlayerWalkHeader` (slot, phase, failed_slot, 12 bytes) followed by the
  entry's `PlayerState` at offset 12, so the host reads the entry state where `trs_player_update_start` writes it.
- **Per active slot.** The walk emits SNAPSHOT (490, ints[0] = slot): the host packs that player's record, facts, statics and
  RNG (RunNative's pack) and answers with the result. The walk then starts entry 16 (`Update(i)`, ints[0] = slot) through
  the same `advance` and resume code as the per-entry pump. Every entry command is returned unchanged and answered as
  before. When the entry is DONE the walk emits COMMIT (491, ints[0] = slot): the host applies the state (record, statics,
  RNG, from the walk memory), counts the segments and the player (`num`, `num2`, pristine's loop), and answers with null.
  DONE (492) ends the walk.
- **Failure.** A failed slot (a native error, an executor that could not run, or an exception in an executor) returns a
  status and sets `failed_slot`; the walk moves on to the next slot. The host restores the slot from its snapshot
  (`Apply`, statics, RNG, `trs_player_native_failed`, the once-per-entry log) and runs the managed `UpdateCSharp(i)` inside
  the pristine try (`catch { if (!ignoreErrors) throw; }`). The per-player failure contract is unchanged.
- **Command kinds.** 490..492 (new, in the NPC command struct; the pump uses 0..=23 and the CALL ids are not commands).
- **Hook.** One rewriter mode, `player-update-all` (tools/rewriter/Rewriter.cs, a copy of the NPC guard): Main.UpdateWorld_Players's
  slot loop becomes `if (!PlayerBridge.UpdateAll(ref num, ref num2)) { <the loop, unchanged> }`. The pre-loop statements
  (CheckBossIndexes, the anchor clears) and the post-loop statements (the flags, the section checks, the creative god mode)
  run unchanged in both arms. C# driver: csharp/common/PortDiag/PlayerUpdateAll.cs.
- **Switch.** `PLAYER_UPDATE_ALL=1` with `PLAYER_LIVE=1`. Default off: the hook returns false and the loop runs as before.
- **Not changed:** the record layout and its generator, the per-call pump contract (start, resume, the host result),
  the bridge's failure and restore contract, the rewriter beyond the one new mode.

**D4 resolved (2026-12-01).** Root cause: `WalkMemory` (`PlayerUpdateAll.cs`) allocated `size + 256` bytes with `size` never set (always 0), so the walk memory was the 256-byte canary alone while the walk writes its 11,160-byte header and entry state; the "12 bytes past the header" were the C# header writes themselves (slot 0, phase 0, failed slot -1 = `0xFF..`) landing on a canary at offset 0, and the entry state overran the heap (`malloc(): corrupted top size`). Fix: `CheckWalkLayout` stores the exported size and requires room for `NativePlayerState` at offset 12; `WalkMemory` allocates that size plus the canary. The bisect history below is kept for the record.

**D4 status (2026-12-01, after the bisect; superseded by the line above).** The walk is not validated. What is done: the native walk and its exports (`trs_player_update_all`, `trs_player_update_all_layout`), the C# driver `PlayerBridge.UpdateAll` (`PlayerUpdateAll.cs`), the rewriter mode `player-update-all` applied to the `server/` and `host/` trees (one edit in `Main.UpdateWorld_Players`, fixed point), the layout check (once, logged; a mismatch turns the walk off), a canary after the walk memory, and the fallback. Bugs found and fixed on the way: the layout check required an exact size (the header has tail padding; the state offset is what matters, now checked in Rust and C#); the managed fallback ran one depth too deep (fixed: it runs at the pristine loop's depth).
What is not solved: with `PLAYER_UPDATE_ALL=1 PLAYER_LIVE=1` the walk's memory canary changes on the first walk call (12 bytes past the walk header: `0xFF` then zeros), and an unbounded write elsewhere then aborts the server in glibc malloc in a later tick (core: `malloc(): corrupted top size`). The walk export is exercised by Rust tests that show no write past the header with the same arguments (`the_export_stays_inside_its_walk_memory`, `a_snapshot_starts_entry_16_natively_without_faulting`), so the writer is on the C# side between the allocation and the first call, or in memory the canary does not cover. Bisects: skipping the entry's first command, skipping its state preamble, and failing every slot at the snapshot each led to: failing at the snapshot is clean (150 ticks), starting an entry is not.
The walk never runs its entries in a validated state: the switch-on arm of `oracle/mybase.txt` equality is the fallback path, not the walk. Next step for the owner: find the writer (run the walk with an instrumented canary after each C# statement between `WalkMemory` and the begin call; check the `Buffer` and `_buffers` allocations and the `PlayerState` pointer arithmetic), then rerun the census and the 600-tick arm.
