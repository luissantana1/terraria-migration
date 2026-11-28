# Player module: roadmap (module 6 of PORT_PLAN §5)

Started 2026-11-28 at the user's request ("Start Player module"), after the NPC module (ABIs 28-31) and its play test.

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
UI, tile-interaction UI, presentation, sounds and dust, saves, netcode `SendData`, the item drop database, the housing
query (`WorldGen.StartRoomCheck`, as for town NPCs).

## Architecture (lessons from the projectile and NPC modules)

- **One record, generated.** `PlayerRecord` (`repr(C, packed)`, `player/record.rs`) holds every plain instance field
  of `Entity` and `Player`: 1,002 fields, 8,269 bytes (592 bools as bytes, 378 scalars, 17 Vector2/Point pairs, 9 fixed
  int arrays such as `buffType[44]`, `grappling[20]`, `ownedProjectileCounts[1136]`, `meleeNPCHitCooldown[200]`, 4
  Vector2 arrays, and `buffImmune` / `npcTypeNoAggro` as bit sets). With ~1,000 fields a hand-written mirror would be a
  transcription job, so `tools/gen-player-record.py` generates the Rust struct, the C# `NativePlayerRecord`,
  `PlayerBridge.Pack` / `Apply` and a (name, offset, size, kind) layout table from pristine's declarations. Re-running it
  is a fixed point (`--check`). Left out (99 declarations): reference-typed fields (Item, Mount, helper objects),
  strings, DateTime, Color, frames, nullable vectors, private fields, presentation arrays.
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
  shadow summary when `PLAYER_LIVE` is on.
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
`PLAYER_CENSUS=1`, the player's counterpart of `NPC_AI_CENSUS`. It is a deterministic scripted sequence on the
synthetic player:
- walk left and right, jump, fall from a height, stand in liquid placed by the script;
- equip batches of wings, boots, hooks and accessories; mount each mount type;
- apply each buff type in batches;
- use each item type in batches (ABI 33);
- die and respawn (ABI 35).

It counts native/managed/failures per entry and per item, buff and mount type. Being headless it is reproducible, so a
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
| N32-004 | todo | unit 1 body A (24542-25671, ~600 native) |
| N32-005 | todo | unit 2 body B (25672-26497, ~830) |
| N32-006 | todo | unit 3 body C (26498-27155, ~660) |
| N32-007 | todo | unit 4 body D (27156-27868, ~710) |
| N32-008 | todo | unit 5 body E (27869-28533, ~665); entry 16 admitted when units 1-5 are |
| N32-009 | todo | unit 6 horizontal (~557) and unit 7 jump (`JumpMovement`, ~517 left) |
| N32-010 | todo | unit 8 dash (~568) and unit 9 wings (~574) |
| N32-011 | todo | unit 10 grapple (~548), unit 11 liquid (~430 left), unit 12 tiles (~540 left) |
| N32-012 | todo | `PLAYER_CENSUS=1` scripted synthetic-player census (movement phases); client movement play test |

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

### ABI 33: ItemCheck (~15,700 native lines)

Needs a held-item record first (N33-001): `ItemCheck` reads and writes dozens of `Item` fields (use time, animation,
shoot, ammo, stack, consumption). Proposal: an `ItemRecord` generated like the player record, shared with module 7
(Item), for the held item and the slots ItemCheck touches (ammo, potions, buckets), with Apply on the managed items.
`ItemCheck_Shoot` (2,526 lines, one method) is a segment chain like `SpawnAnNPC`. Units: use flow and gate, use and
hold styles with the item location, melee hitbox and hits, shoot (3 segments), mining, placement/paint/wires/buckets,
fishing/instruments/misc tools, pets and minions, owner-only code. Census phase: every item type used in batches by the
synthetic player.

### ABI 34: buffs, equipment, regen (~8,900)

`UpdateBuffs` (2,214, a segment chain), `ApplyEquipFunctional` (1,619, a segment chain), `GrantArmorBenefits`,
`GrantPrefixBenefits`, `ResetEffects`, `UpdateEquips`, the set bonuses (`ArmorSetBonuses.cs` is data-driven: its
`Effect` delegates are a CALL until ported), luck and torch luck, `UpdateLifeRegen`, `UpdateManaRegen`. Census
phases: every buff type, every accessory and armor set in batches.

### ABI 35: hurt, death, respawn; one-call update; play test

`Hurt`, `KillMe`, dodges, `UpdateDead`, `Spawn` and the spawn-position search, ghost/spectating, `StatusFromNPC` /
`StatusToNPC` / PvP, `OnHit`, the player-side NPC collision attacks; then `trs_player_update_all` (the plan-54 walk
over `Main.UpdateWorld_Players`: snapshot, entry 16, commit per player) and the automated client play test covering
the four ABIs.
