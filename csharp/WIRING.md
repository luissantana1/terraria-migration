# Wiring: how our C# attaches to the decompiled trees

`csharp/` holds the C# we wrote. It is tracked, and the build scripts compile it in from here
rather than from inside the decompiled trees, which are not tracked and never will be.

What cannot live here is the handful of **call sites** inside the decompile itself — a line in
`Main.cs` is a line in game code, so it is cited, not copied. This file is the recipe for
re-applying them to a fresh decompile. Each entry names the method, what to insert and why; find
the method by name rather than by line number, since lines move.

The oracle hooks (`Oracle.cs`) are inert unless `ORACLE_HASH` is set. **The Rust shadow wrappers (`Rust.cs`) are not:** they run whenever their C# method runs, and with `RUST_LIVE` unset they return the C# value, so game state is unchanged. See "Tier 0 integration" below.

## Server tree (`server/Terraria/Main.cs`)

| Where | Insert | Why |
|---|---|---|
| `DoUpdate(ref GameTime)`, as the **first** statement | `Terraria.PortDiag.Oracle.Tick();` | The per-tick hash, taken before anything else runs. |
| `DedServ()`'s loop, the condition guarding `Update(new GameTime())` | add `\|\| Terraria.PortDiag.Oracle.ForceUpdate()` to the existing `Netplay.HasFullyConnectedClients` test | A dedicated server only ticks while a client is connected, so an empty server records nothing. |
| `CalculateDamageNPCsTake` | keep the body, return `Terraria.PortDiag.Rust.CalculateDamageNPCsTake(Damage, Defense, num)` | Replacement #1, shadow mode. |
| `CalculateDamagePlayersTake` | keep the body, return `Terraria.PortDiag.Rust.CalculateDamagePlayersTake(Damage, Defense, difficulty, num)` | Replacement #2, shadow mode. |
| `Main.DamageVar` (Main.cs:67617): keep the `rand` draws and every comparison in C#, exactly where they are. Each roll becomes `int k = rand.Next(-15, 16); float num = Terraria.PortDiag.Rust.DamageVarScale(dmg, k, DamageVarScaleCSharp(dmg, k));`, and the luck branches do the same for their candidates. The return becomes `Terraria.PortDiag.Rust.DamageVarRound(num, DamageVarRoundCSharp(num))`. The helpers `DamageVarScaleCSharp` and `DamageVarRoundCSharp` sit beside `DamageVar` and hold the original arithmetic. | Replacement #4, shadow mode. Only the arithmetic moves. The draw count is the acceptance criterion: `rng` must match. |
| `DoUpdate`, immediately after `PlayerInput.SetZoom_Unscaled();` (`Main.cs:17067`, server tree) | `Terraria.PortDiag.Oracle.Aim();` | plans/08 piece 1. `SetZoom_Unscaled` restores `Main.mouseX` from a cache that is 0 headless, which wiped an aim written earlier in the tick. Writing after it and before `UpdatePlayers` lets `Player.Update` compute the target tile. Not `DoUpdate_HandleInput`: that call is inside `if (!dedServ)` (`Main.cs:17139`), so it never runs on the server. |
| `NPC.StrikeNPC_Inner`: the knockback block that begins `if (knockBack > 0f && knockBackResist > 0f)` (NPC.cs:82381 at the time of writing) is **moved verbatim** into a new `public static void ApplyKnockback(ref Vector2 velocity, float knockBack, float knockBackResist, int num, bool crit, int lifeMax, int type, bool expert, bool noGravity, bool onFire2, int hitDirection)`, placed immediately above `StrikeNPC_Inner`. Inside it, the block captures `knockVelX0`/`knockVelY0`, runs unchanged, and ends with `Terraria.PortDiag.Rust.NpcKnockback(..., expert, ..., ref velocity.X, ref velocity.Y)`. In `StrikeNPC_Inner`, the whole block is replaced by one call: `ApplyKnockback(ref velocity, knockBack, knockBackResist, num, crit, lifeMax, type, Main.expertMode, noGravity, onFire2, hitDirection);` | Replacement #3, shadow mode. The move gives the knockback sweep (Oracle.cs) the same code path as the game, without a live `NPC`. The `expert` parameter replaces `Main.expertMode` inside the method so the sweep can drive it. |

**One decompiler fix, not instrumentation.** In the server's constructor, inside the `if (!dedServ)`
block, ILSpy emits an `as` cast of `this` to XNA's `Game`. The server's `Main` derives from
`Terraria.Server.Game`, so it does not compile; cast through `object` instead. The block is
unreachable in a server build, so this only has to compile.

## Client trees (`host/`, and `pristine/` for the A/B baseline)

**The client arm now carries the Rust bridge too**, via `csharp/client/PortDiag/Rust.cs` and a
`<dllmap>` in `runtime/Terraria.exe.config`. It exists so the migration can be *watched*: the
server has the full set of replacements but no window, and before this the only thing with a window
called no Rust at all. Two replacements are wired here, not four; knockback and DamageVar are
server-only. The client remains unmaintained and nondeterministic and is **not** the oracle.

The client oracle is **not** the live one — the client cannot be made bit-deterministic, see
`LOG.md`, "Step C (final)". These stay wired so the Step B A/B remains reproducible.

| Where | Insert | Why |
|---|---|---|
| `DoUpdate(ref GameTime)`, first statement | `Terraria.PortDiag.Oracle.Tick();` | Same point in both arms, so the A/B compares code and not entry paths. |
| `DoUpdate_HandleInput()`, immediately after `PlayerInput.UpdateInput()` | `Terraria.PortDiag.Oracle.Input();` | Record or replay after the game has read real input, so a replay overrides the keyboard rather than racing it. |
| `Draw(GameTime)`, first statement | `Terraria.PortDiag.Oracle.MarkDraw();` | Draw-phase RNG sampling. This is what exposed the client's nondeterminism. |
| after `FocusHelper.UpdateFocus(out wantsToPause3)` | `if (Terraria.PortDiag.Oracle.IgnorePause()) { wantsToPause3 = false; }` | An unfocused window must not pause a recorded run. |
| `Oracle.Init()`, after `PinRandom()` | `Rust.Available();` | Brings the bridge up at world entry instead of lazily on the first damage call. |
| `CalculateDamageNPCsTake` | keep the body, return `Terraria.PortDiag.Rust.CalculateDamageNPCsTake(Damage, Defense, num)` | Replacement #1 in the client arm, shadow mode. |
| `CalculateDamagePlayersTake` | compute `int difficulty = (masterMode ? 2 : (expertMode ? 1 : 0));` first, keep the body, return `Terraria.PortDiag.Rust.CalculateDamagePlayersTake(Damage, Defense, difficulty, num)` | Replacement #2 in the client arm, shadow mode. |
| `host` only: `DoUpdate_F7_ToggleGraphicsDiagnostics()`, first statement | `Terraria.PortDiag.StressDriver.Tick();` | The scenario driver ships in that tree but nothing called it. |

## Decompiler fixes, if you re-decompile

Neither `decompiled-pristine` nor `decompiled-server` compiles as ILSpy emits them — 111 errors
across about 20 files for the client, 4 plus the cast above for the server. Those fixes already
exist in `decompiled-hookonly`, mixed in with its instrumentation, and the two separate by marker:
a file whose hookonly version mentions `REF_`, `RefHook`, `PORTDIAG`, `PortDiag`, `GapTimers`,
`StressDriver` or `refStarted` is instrumented; otherwise its only change is a decompiler fix.

`LOG.md`, "Step B", records the exact split, including the three files that are **mixed** — two of
them are sandbox-enablement changes that let the game run without Steam, which **both arms need**.
The marker list there is deliberately wider than the obvious one: an earlier pass used `REF_` with
an underscore and let a plain `"REF ..."` string through.

## Tier 0 integration, server `Collision.cs` (plans/09)

Four units, all in `server/Terraria/Collision.cs`. Each replacement is a shadow wrapper: the C# arithmetic is kept, Rust is
compared exactly, and the C# value is returned unless `RUST_LIVE=1`. The Rust side is `Terraria.PortDiag.Rust.*` (`Rust.cs`,
identical in both trees). Method names, not lines, identify the sites.

- **Unit 1, `CheckAABBvAABBCollision`.** The body is kept in place. It computes the C# `csharp` bool inline, then returns
  `Rust.CheckAABBvAABBCollision(position1, dimensions1, position2, dimensions2, csharp)`. No renamed helper.
- **Unit 5, `CheckAABBvLineCollision` (lineWidth overload).** The public method is now the wrapper. It takes `cpIn` (the
  input `collisionPoint`) and `csharpCp` (a copy the C# body writes), calls the private
  `CheckAABBvLineCollisionWidthCSharp(..., ref csharpCp)`, then returns
  `Rust.CheckAABBvLineCollisionWidth(..., cpIn, csharp, csharpCp, ref collisionPoint)`. **The original body is the private
  `CheckAABBvLineCollisionWidthCSharp`, moved unchanged except for the counters.** That helper is the place to re-apply the body.
- **Unit 4, `CheckAABBvLineCollision2`.** The body is kept. It computes the gate `Utils.RectangleLineCollision(...)` in C#,
  counts it, and on gate false calls the public unit 5 method with width 0.0001f and point 0f. It returns
  `Rust.CheckAABBvLineCollision2(gate, aabbPosition, aabbDimensions, lineStart, lineEnd, csharp)`.
- **Unit 6, `DistFromSeg`, `PointOnLine`, `FindOverlapPoints`.** All three bodies are kept, arithmetic unchanged, with counters.
  `DistFromSeg` calls `Rust.DistFromSegDegenerate` before its original throw, and otherwise returns
  `Rust.DistFromSeg(p, q0, q1, Epsilon, csharp)`. `PointOnLine` returns `Rust.PointOnLine(p, a1, a2, Epsilon, csharp)`.
  `FindOverlapPoints` returns `Rust.FindOverlapPoints(relativePoint1, relativePoint2, csharp)` on the C# float array.
  `radius` and `ref float u` are unused by the original body and are kept in the signature.

**Branch counters.** `Terraria.PortDiag.Rust.Hit(n)` is inserted at the enumerated branch points. The index space runs
1 to 36, with 24 and 25 the exact-zero boundaries of unit 5 (`num6 == 0`, `num8 == 0`), and the hit array is 40 long.
Index allocation: 1 to 23 unit 5, 24 and 25 unit 5 boundaries, 26 and 27 unit 4, 28 to 36 unit 6. **Unit 1 has no `Hit`
indices** — its five branch counts come from the sweep's own classifier in `Oracle.cs`, not from the counter array.

**Three of the 33 `Hit` sites take a computed index, so a grep for a literal will not find them:**
`Hit(xPos ? 1 : 2)` and `Hit(yPos ? 3 : 4)` in unit 5's `*CSharp` helper, and `Hit(result ? 22 : 23)`. Literal sites
therefore cover only 5 to 21 and 24 to 36; 1 to 4 and 22 to 23 exist solely in those ternaries. Checked by grep: 33 call
sites, 36 indices. **The authoritative
index-to-branch mapping lives in `LOG.md`:** the "Unit 5: correction" table (the earlier unit 5 hit table was mislabelled
and is superseded), the unit 4 enumeration, and the unit 6 enumeration.

**Instrumentation, not replacement:** `Rust.Hit`, `Rust.HitCount`, the `Hit(...)` lines, `Rust.DistFromSegDegenerate`
(which exists to make the throw comparable), and the split of unit 5 into the `*CSharp` helper, which exists so the wrapper can
compare. The sweeps in `Oracle.cs` (`AabbSweep`, `LineWidthSweep`, `TargetedBoundarySweep`, `LineCollision2Sweep`,
`UnitSixSweep`) are harness code.

**Inertness, stated plainly:** the Collision wrappers are **not** inert. `Rust.Hit` increments an in-memory array on every
run (no I/O). Each wrapper calls `Rust.Available()`, which loads the library on first use, whatever `ORACLE_HASH` is set
to. With `RUST_LIVE` unset the returned value is the C# one, so game state is unchanged, but the comparisons, the library
load and the counters run whenever the C# method they wrap executes. In the server build these methods are reached only
where server code calls them: unit 5 from the projectile path (`Projectile.cs`, owner-gated), unit 4 from the conveyor path,
unit 6 from portal code. The oracle measured 0 in-situ calls to unit 1 and to units 4 to 6 in ordinary headless runs, so the
wrappers run in ordinary headless play only through the oracle's own sweeps. The client trees do not carry these `Collision.cs`
edits, so the client build does not wire these units. The earlier replacements' wrappers already behaved this way, so the header
claim did not hold for them either; it is corrected above.

**Server `Main.cs` for the Tier 0 batch:** only the `Oracle.Aim()` row above (after `SetZoom_Unscaled`). No other Tier 0 edit
is in `Main.cs`.

## swing_damage (plans/10): Player.cs, Rust.cs, Oracle.cs

| Site | What | Inert? |
|---|---|---|
| `server/Terraria/Player.cs` `GetPickaxeDamage` | predicates resolved as booleans, then `PickChainCSharp` (C# reference, Hit 37-65) and `Rust.PickChain` (shadow) | Yes in result: the C# value is returned unless `RUST_LIVE=1`. Counters are in-memory only. |
| `server/Terraria/Player.cs` `PickTile_DetermineDamage` | `PickGateCSharp` (Hit 67-70) and `Rust.PickGate` (shadow) around `CanKillTile` and getGoodWorld doubling | Same as above. |
| `csharp/server/PortDiag/Rust.cs` (copy at `csharp/client/PortDiag/Rust.cs`, identical) | DllImports `trs_pick_chain`, `trs_pick_gate`; wrappers; counters `pickChain`, `pickGate`; hit array widened to 80 | Shadow only. |
| `csharp/server/PortDiag/Oracle.cs` | `PickSweep` in Init (chain and gate sweep, branch-reach check); `ORACLE_PICK_DRIVER=0` turns off the direct `PickTile` driver (default on) | Sweep runs only when the oracle is on. The switch is off by default. |

The walk blocks (128/269 and 334) keep their side effects in C#; only their `num = 0` outcome is passed to Rust, as `walkZero`.
Numbers and mutations: LOG.md, "swing_damage (plans/10): port, sweep, in-situ, mutations".

## DamageVar luck branches (plans/11): Main.cs, Rust.cs, Oracle.cs

| Site | What | Inert? |
|---|---|---|
| `server/Terraria/Main.cs` `DamageVar` | `Rust.Hit(71..81)` counters for L1..L11; `else` arms and a nested `if` added only for counting; `luck < 0` restructured as `else if (luck < 0f) { if (roll) }` (same draws, same order) | Yes: counting only, in memory. |
| `csharp/server/PortDiag/Rust.cs` (copy at `csharp/client/PortDiag/Rust.cs`, identical) | hit array widened to 90 | Yes. |
| `csharp/server/PortDiag/Oracle.cs` | `LuckedDamageVar` (forces L1 on scripted hit 5 via `Terraria.Testing.DebugOptions.NoDamageVar`, reads the rng cursor, classifies by moved counters, checks draws); `LuckReport` at exit; `ORACLE_LUCK` cadence 20 ticks (default stays 40) | The luck configuration only. The default baseline is unchanged (verified). |

Numbers, mutations and limits: LOG.md, "DamageVar luck branches (plans/11, 2026-11-17)".

## WorldItem layout assertion (plans/14): Rust layout.rs, WorldItemLayout.cs, Oracle.cs

| Site | What | Inert? |
|---|---|---|
| `rust/crates/terraria_rs/src/layout.rs` | the record layout table (31 entries, 97 bytes) and export `trs_worlditem_layout` | Yes: a query only; reads no game state. |
| `csharp/server/PortDiag/WorldItemLayout.cs` | `Pack = 1` mirror struct (bool as byte) and `Assert()`, which throws on any offset or size disagreement | Runs once, at oracle start, before any tick. |
| `csharp/server/PortDiag/Oracle.cs` `Init` | calls `WorldItemLayout.Assert()` after `Rust.Available()` | Oracle only. The default baseline is unaffected: verified byte-identical. |

The perturbation test (a deliberate +1 on the `shimmerTime` offset) was caught at startup. Details: LOG.md, "Step 5 subject: WorldItem".

## WorldItem snapshot and comparison (plans/14 batch 1): snapshot.rs, WorldItemSnapshot.cs, Oracle.cs

| Site | What | Inert? |
|---|---|---|
| `rust/crates/terraria_rs/src/snapshot.rs` | native store for 401 slots (presence, 97-byte WorldItem record, 27-byte Item projection); exports `trs_snapshot_put`, `trs_snapshot_get`, `trs_itemproj_layout`, `trs_snapshot_slots` | Not read by the game. Written and read only by the snapshot. |
| `csharp/server/PortDiag/WorldItemSnapshot.cs` | per-tick pack, put, get and full-field compare against the live values; report at exit | Off unless `ORACLE_WISNAP=1`. Reads only. |
| `csharp/server/PortDiag/Oracle.cs` `Tick` (after `Emit`) and exit path | calls `WorldItemSnapshot.Tick` and `Report` | Oracle only; default baseline verified byte-identical. |

Scope: a snapshot, not an ownership move. The write-interception question is deferred. Details and limits: LOG.md, "WorldItem batch 1".

## Entity field conversion (produced by tools/rewriter/)

The 14 instance fields of `server/Terraria/Entity.cs` are now properties with backing fields. Do not hand-edit
the converted call sites. Regenerate them from a fresh decompile:

```bash
tools/rewriter/build.sh
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode stageA --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode stageB --apply
```

Stage A turns struct-field mutations into copy-in/copy-out and resolves the `ref`/`out` sites. Stage B converts
the fields. Item (about 5,955 sites) is deferred and not covered here. Details: LOG.md, "Roslyn rewriter".

## Item field conversion (produced by tools/rewriter/)

The 118 instance field declarations of `server/Terraria/Item.cs` are properties over backing fields. The
conversion also rewrites one struct-member write in `MessageBuffer.cs` and the `Utils.Swap` call in
`UI/ItemSlot.cs`. Regenerate from a pristine decompile, in this order:

```bash
tools/rewriter/build.sh
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode stageA --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode stageB --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --type Terraria.Item --mode stageA --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --type Terraria.Item --mode stageB --apply
```

Details and the verification record: LOG.md, "Item conversion (plans/16)".

## UnifiedRandom and Liquid kickoff (ABI 2)

`Utilities/UnifiedRandom.cs` retains private C# reference methods and routes every instance through
`UnifiedRandomBridge`. Native handles are generation checked and released by `SafeHandle`; no handle is
serialized with the game object. Shadow advances both streams and returns C#. `RUST_LIVE=1` returns Rust.
`RNG_TAPE_RECORD` and `RNG_TAPE_REPLAY` optionally write or verify an operation tape.

`Liquid.Update` is preserved as `UpdateCSharp`. Shadow captures its 7×3 pre-region, runs that body, then
compares the native result. Live mode applies native tiles and ordered interaction/queue commands and skips
the reference body. The packed flags include both `skipLiquid` and `checkingLiquid`: Rust decides whether an
`AddWater` attempt was accepted at the original mutation point, and the bridge preserves the final skip flag
while inserting that accepted entry into the C#-owned queue. The three-cell 254-to-255 random rounding is an
ordered command so the game-owned `UnifiedRandom` advances identically. Shadow also records successful C#
queue additions and compares their order. `NEED_REGION` and output-capacity responses never partially commit.

Regenerate either decompiled tree after its response file exists:

```bash
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode unified-random --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode liquid --apply
```

Both modes refuse partial/divergent transformations; a second application reports zero edits.

## Visible automatic liquid demonstration

`LiquidDemo.Tick()` is called by the client oracle after its deterministic settle. It is inert unless
`LIQUID_DEMO=1`. The demo snapshots a disposable arena and the liquid scheduler, runs water, lava, honey,
shimmer and water/lava interaction phases, captures screenshots from `Main.OnPostDraw`, restores the exact
snapshot and exits. `tools/run-liquid-demo.sh` builds and launches a C# shadow pass followed by a Rust-live
pass from separate copies of the sandbox save. Semantic phase traces are the liquid acceptance gate; the raw
whole-client oracle is retained as a diagnostic because client draw RNG and tile frames vary independently.
The demo's conditional 254-to-255 liquid rounding uses a dedicated seeded `UnifiedRandom`; normal gameplay
still delegates that draw to `WorldGen.genRand`. This removes draw-loop RNG from the semantic phase test.

## Native tile shadow and collision readers (ABI 5)

`tile-grid` converts the nine `Tile` data fields to write-through properties and routes every semantically
identified `Tile[,]` element assignment through `TileGridBridge.Assign`. The helper binds only `Main.tile`;
temporary arrays behave normally. It preserves aliases with multiple indices, clears bindings on `Clone`,
replaces the two unsafe snapshot copies, and rewrites the one `ref` type swap. Run it on each private tree:

```bash
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode tile-grid --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode tile-grid --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode solid-collision --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode solid-collision --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode solid-tiles --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode solid-tiles --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode world-point-solid --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode world-point-solid --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode worldgen-solid-tiles --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode worldgen-solid-tiles --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode can-hit --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode can-hit --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode line-sight --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode line-sight --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode can-hit-check --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode can-hit-check --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode wall-substeps --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode wall-substeps --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode liquid-contact --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode liquid-contact --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode water-collision --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode water-collision --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode movement-collision --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode movement-collision --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode slope-collision --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode slope-collision --apply
```

The native mirror is enabled by `TILE_GRID_SHADOW=1`, `SOLID_COLLISION_SHADOW=1`,
`EMPTY_TILE_SHADOW=1`, `WORLD_POINT_SOLID_SHADOW=1`, `WORLDGEN_SOLID_TILE_SHADOW=1`,
`CAN_HIT_SHADOW=1`, `LINE_SIGHT_SHADOW=1`, or `RUST_LIVE=1`.
Without one of those, no 323 MB buffer is allocated. Both the three-argument `SolidCollision` overload and
the four-argument `acceptTopSurfaces` overload run C# and Rust in shadow and return Rust in live mode. The
latter copies `TileID.Sets.Platforms` and `TileObjectData.PlatformFrameWidth()` once, then applies the exact
ordinary solid, solid-top `frameY == 0`, and platform frame-range rules. The report keeps separate base and
top-surface call/mismatch counters so exercising only the first overload cannot satisfy acceptance.

ABI 5 also routes the integer-region `SolidTiles` overloads and `SolidFullTiles` through the native mirror.
`SolidTilesVersatile` and the `Vector2` overloads remain C# coordinate adapters and reach Rust through the
integer implementation. Shadow mode preserves the three original bodies as private reference overloads;
live mode returns Rust only after a successful native call. Base, top-surface and full-tile readers have
independent counters and first-mismatch records. The deterministic server sweep is the acceptance driver:
it made 8 base, 5 top-surface and 10 full-tile calls with zero mismatches. Neither the ordinary 600-tick
server path nor the isolated liquid demo naturally called these readers, so those runs are regression
evidence rather than additional `SolidTiles` coverage.

The visible liquid demo snapshots and then clears the shared liquid queues before constructing its arena.
This prevents unrelated world-load entries, whose count depends on client startup timing, from changing the
two arms' phase schedules. The complete original queue and scheduler state are restored on every exit path.

## Complete liquid decisions (ABI 6)

`liquid-complete` preserves `ReInit`, `StartPanic`, `UpdateLiquid`, `AddWater`, `DelWater`,
`GetLiquidMergeTypes`, `SettleWaterAt`, and both `LiquidBuffer` mutators as private C# references. Rust owns
their decisions in live mode; the bridge retains C# arrays as compatibility mirrors and invokes WorldGen,
framing, sound, progress, cleanup and network services on the host. Fast settlement is transactional against
the native tile mirror: shadow rolls native changes back and compares C#, while live commits and mirrors the
ordered deltas into `Main.tile`.

Regenerate both private trees after the entry and tile-grid modes:

```bash
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode liquid-complete --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode liquid-complete --apply
```

The mode rejects partial transformations and reports zero edits on an already complete tree. The native
algorithm remains single-threaded. See `plans/22-complete-liquid-ownership.md` for evidence and boundaries.

Rust-live uses `trs_liquid_pump_entries` over the native tile mirror. The pump journals every touched tile,
entry and cursor, returns ordered host commands, and commits nothing when either output buffer is too small.
It processes multiple entries until a host command or skipped-entry ordering boundary requires a checkpoint.
The visible demo holds the ambient WorldGen scheduler trigger and advances one explicit liquid scheduler step
per demo tick, recording queue and tile hashes before and after every step. This removes screenshot cadence
from the test. The final run produced 4,800 identical scheduler records and 194 multi-entry live batches.

## Native `Collision.EmptyTile` (ABI 7)

`empty-tile` preserves the original `Collision.EmptyTile(int, int, bool)` body as `EmptyTileCSharp` and
routes its result through `EmptyTileBridge`. Rust reads tile activity from the native mirror and receives
20-byte packed records for all players and NPCs. Player active/dead/ghost filtering, NPC activity and strict
rectangle intersection are native decisions. The buffers are stack allocated, so the bridge creates no
managed per-call arrays.

`EMPTY_TILE_SHADOW=1` enables comparison without changing authority. `RUST_LIVE=1` returns the native result
after a successful call. Regenerate either private tree with:

```bash
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode empty-tile --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode empty-tile --apply
```

The deterministic sweep covers tile, player, NPC, filtering and strict-edge behavior and restores all state.
See `plans/23-empty-tile.md` for acceptance evidence.

## Native `Collision.IsWorldPointSolid` (ABI 8)

`world-point-solid` preserves the original body as `IsWorldPointSolidCSharp` and routes each result through
`WorldPointSolidBridge`. Rust performs the `Vector2` integer-cast/arithmetic-shift conversion, the one-tile
world-margin test, tile/rule filtering, the type 380 platform exception, and exact full/half/slope geometry.

`WORLD_POINT_SOLID_SHADOW=1` compares both implementations while returning C#. `RUST_LIVE=1` returns Rust
after a successful native call. The bridge reports total calls, mismatches and the first detailed difference.
The deterministic server sweep provides nonzero coverage for every shape and filtering branch and restores
its complete 3x3 test area. See `plans/24-world-point-solid.md` for evidence and limitations.

## Native `WorldGen.SolidTile*` predicates (ABI 9)

`worldgen-solid-tiles` preserves the ten coordinate-based bodies as private C# references. One native
dispatcher evaluates the corresponding predicate against the tile mirror and the solid, solid-top, platform
and no-attach rule tables. Each C# entry point has an independent counter and mismatch total.

`Point` overloads remain thin adapters and therefore flow through the migrated integer methods. The
`SolidTile(Tile)`, `SolidTile2(Tile)` and `SolidTile3(Tile)` overloads remain C# because callers may pass
temporary objects outside `Main.tile`. The mode refuses partial transformations and is a zero-edit fixed point.
See `plans/25-worldgen-solid-tiles.md` for the exact boundary and acceptance evidence.

## Native `Collision.CanHit` and `CanHitLine` (ABI 10)

`can-hit` preserves the Point-based `CanHit` core as `CanHitPointCSharp` and `CanHitLine` as
`CanHitLineCSharp`. Entity and Vector adapters remain C# and flow into these cores. `CanHitBridge` compares
each native result, keeps independent counters and first-mismatch evidence, and returns Rust only when
`RUST_LIVE=1` and the native status is successful.

`CanHitWithCheck` is not redirected because it executes a managed callback for traversed cells. `HitLine`
also remains C# because it carries an ignore-target list and an output collision point. See
`plans/26-can-hit-line-of-sight.md` for the exact behavior, evidence, and next boundary.

## Native `HitLine` and wall-line readers (ABI 11)

`line-sight` preserves `HitLine`, `AnyWallOfTypeOnLine`, and `HitLineWall` as private C# references. Rust
receives packed ignored points, returns both the `HitLine` boolean and collision coordinate, and evaluates
wall lines using the native wall field plus a copied immutable `Main.wallHouse` table. Counters and first
mismatches are independent for all three entry points.

The deterministic sweep is the behavioral gate because neither the server scenario nor liquid laboratory
naturally exercises these Smart Cursor/laser paths. See `plans/27-hit-line-wall-readers.md`.
## Native `Collision.CanHitWithCheck` (ABI 12)

`can-hit-check` preserves the Vector2 core as `CanHitWithCheckCSharp`. A recorder invokes the caller's
managed callback exactly once and stores ordered coordinates, true/false outcomes, and thrown-callback
markers. Rust must replay the complete tape in the same order before live mode can return its result.
See `plans/28-can-hit-with-check.md` for evidence and the remaining reference-free callback boundary.

## Native wall substep helpers (ABI 13)

`wall-substeps` preserves `HitWallSubstep` and `HitSpecificWallSubstep` as private C# references and routes
the public helpers through `LineSightBridge`. It also rewrites the private ABI 11 line walkers to call those
private references, keeping their comparison path independent from Rust. The deterministic sweep covers an
exact wall match, a mismatch, no wall, an exposed ordinary wall, a house wall, and a fully enclosed wall.
See `plans/29-wall-substeps.md` for the exact boundary and acceptance evidence.

## Native liquid-contact readers (ABI 14)

`liquid-contact` preserves the five core C# bodies and routes wet, lava, drowning, and water-line decisions
through `LiquidContactBridge`. `WetCollision` compares and selects its `honey` and `shimmer` output flags as
well as the boolean. Water-line native evaluation runs before the private C# body so null-tile initialization
cannot hide a mirror difference; C# still performs those storage writes as a compatibility host service.

`LIQUID_CONTACT_SHADOW=1` enables the native tile mirror and comparison without changing authority.
`RUST_LIVE=1` selects successful native results. See `plans/30-liquid-contact-collision.md`.

## Native `Collision.WaterCollision` (ABI 15)

`water-collision` preserves the original body as `WaterCollisionCSharp` and routes the complete returned
velocity through `WaterCollisionBridge`. `WATER_COLLISION_SHADOW=1` enables the native tile mirror and
comparison; `RUST_LIVE=1` selects the native velocity after success. See `plans/31-water-collision.md`.

## Native collision composition/search helpers (ABI 17)

`collision-search` preserves six helper bodies as private `*CSharp` references and installs
`CollisionSearchBridge` wrappers. Private references call private ABI 16 bodies, preventing nested public
Rust wrappers from contaminating comparison. `COLLISION_SEARCH_SHADOW=1` enables comparison;
`RUST_LIVE=1` selects successful Rust results and final collision flags.

```bash
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode collision-search --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode collision-search --apply
```

The mode rejects partial transformations and reports zero edits after all six pairs exist. See
`plans/33-collision-composition-search.md`.

## Native Any/Advanced collision readers (ABI 18)

`any-advanced-collision` preserves three private C# references. `ANY_ADVANCED_COLLISION_SHADOW=1` enables
comparison; `RUST_LIVE=1` selects successful native results. Advanced uses `ProbeAdvanced` before the C#
reference and `FinishAdvanced` afterward to isolate null-neighbor decisions while retaining host mutations.

```bash
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode any-advanced-collision --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode any-advanced-collision --apply
```

The mode refuses partial transformations and reaches zero edits after all three pairs exist. See
`plans/34-any-advanced-collision.md`.
# Completed Collision ownership (ABI 21)

`COLLISION_COMPLETE_SHADOW=1` activates the native mirror for every remaining Collision reader.
`CollisionRemainderBridge`, `CollisionEntityBridge`, and `CollisionEffectsBridge` compare pure
results, packed entity mutations, and ordered host commands respectively. With `RUST_LIVE=1`, Rust
results and command lists are authoritative; C# still owns managed objects and executes wiring,
network, WorldGen, and visual services. `tools/run-collision-demo.sh Kingdom_of_Hoodlums` runs the
visible disposable two-pass course.

## Rust-owned tile grid (ABI 22)

`TILE_GRID_LIVE=1` makes bound `Tile` properties use the native record while leaving detached and cloned
tiles managed. `RUST_LIVE=1` enables the same ownership together with all migrated systems. Slot replacement
detaches the old handle with a snapshot; shared managed references are represented by a native alias group.

All native writes use centralized mutation helpers. C# drains the transactional change journal to update
compatibility backing fields and native presence handles without writing changes back. Startup imports the
existing grid and reconstructs alias groups. `TILE_GRID_SHADOW=1` retains C# authority and comparison.
See `plans/38-tile-grid-ownership.md` for the interface, validation, and remaining boundary.

## Projectile bulk boundary (ABI 23, in progress)

`csharp/common/PortDiag/ProjectileBridge.cs` is compiled into both targets. `PROJECTILE_SHADOW=1`,
`PROJECTILE_LIVE=1`, or `RUST_LIVE=1` activates one bulk import/export at the scheduler boundary. The packed
state covers 1,001 slots, fixed AI and immunity arrays, trails, generation/key maps, and static NPC immunity.
The deterministic server currently uses it for byte-exact storage comparison and restored lifecycle probes.

`PROJECTILE_LIVE=1` must not be treated as accepted ownership until the ABI 23 lifecycle rewrite is complete;
the current bridge deliberately leaves C# authoritative. See `plans/39-projectile-ownership.md`.
### Projectile ABI 23 lifecycle checkpoint

`ProjectileBridge` bulk-packs all 1,001 projectile slots, variable trails up to 120 entries, generation and
key tables, per-slot immunity, and static immunity. Native generated defaults are verified exhaustively for
all 1,136 types and all outcomes of the six RNG-dependent templates. `FinalizeProjectile` is independently
checked across every gem feature-bit combination. Transactional native setup covers deterministic and
randomized selection, oldest fallback, pooled reuse, keys and generation wrapping. The production bridge
entry points are present but remain unwired until the lifecycle rewriter can install the whole ABI 23 slice
atomically with `Kill`; `PROJECTILE_LIVE=1` is therefore not yet an accepted mode.

The incremental `Kill` pump currently admits 194 reviewed active types. Its explicit commands cover channel
cancellation, network destruction, presentation recipes, child spawning, `Damage`, player buffs, bomb
self-harm, tracked-sound shutdown, tile explosions, owner-local six-child liquid rings, directional scarab
digging, acorn planting probes and plant/drop application, spider-boulder spawning, and the goblin bomb's
ordered visual and second damage pass, AI-style-48 beam particle orchestration, broken-mirror player state,
adjacent tracked-sound/dust presentation, Apprentice equipment-dependent damage blasts, and ordered
pre-damage RNG draws for types 634/635,
Rainbow Crystal presentation and temporary owner-local damage geometry for type 644,
native-grid solid-tile presentation selection for type 645,
type-651 wiring/network dispatch with an independent command tape,
types 661/596 large damage hitboxes and expert-sensitive damage selection,
type 659's AI-gated 80-pixel damage blast, and owner-local type-641/type-643 cleanup of child types 642/644
through an independently recorded child-cleanup command,
type 636's randomized Frostburn child, type 619's packed randomized cloud group, and type 617's ordered
Nebula damage, keyed-child cleanup and randomized spawn groups,
ice/dirt/water/lava/honey/dry world spread, and the
type-1020 achievement. Private reference calls
record damage, self-harm, buff and achievement tapes for transactional shadow replay. The
`projectile-kill-achievement-tape`, `projectile-kill-wiring-tape`, `projectile-kill-child-tape`,
`projectile-kill-random-spawn-tape`, `projectile-kill-random-cloud-tape`, and
`projectile-kill-nebula-tape` rewrites are idempotent in both private
trees. The damage-tape rewrite also
instruments `Kill_Bombs_DoUsualKillCode`, allowing types 75 and 102 to replay their two ordered `Damage`
results independently. These accepted slices pass in
isolated `PROJECTILE_LIVE=1`, but ABI 23 as a whole remains incomplete until every `Kill` branch is owned.

The restored Kill laboratory replaces `Main.projectile`, `Main.dust`, and `Main.gore` with disposable arrays
and restores the original array objects afterward. This is required because an array clone alone preserves
mutable projectile references and allowed synthetic child spawns to affect later gameplay. The accepted
paired corpus makes 400 Kill calls with zero unsupported paths or mismatches and matches `oracle/mybase.txt`.

Type 587 uses command kind 26 for its rainbow-slime death service. Rust packs the projectile geometry,
old velocity and hue; shadow mode checks those fields against `ReferenceRainbowSlimeDeath`, while live mode
executes that service once. The laboratory supplies an intersecting inactive NPC slot, verifies the color
mutation and restores the slot. `projectile-kill-rainbow-slime-tape` is idempotent in both private trees.

Type 616 uses visual recipe 70 and the existing independently recorded `Damage` tape. Rust recenters its
80x80 hitbox before damage; the host recipe preserves its sound, dust, gore and RNG order. P23-000 accepts
194 active types, 398 targeted calls and 400 paired 600-tick calls with zero unsupported paths or mismatches,
227 passing Rust tests, clean managed builds and unchanged saves. Subsequent work follows the one-slice rule
in `plans/41-projectile-sliced-roadmap.md`.

P23-001 exposes `trs_projectile_ai147_damage_probe` only for native differential testing. It copies the
input record transactionally, preserves center while selecting 128x128 geometry for types 715/716 or
240x240 for types 717/718, and returns the existing ordered `Damage` command. No managed production bridge
calls this symbol, and these four types remain outside the Rust-live Kill allow-list. Their accepted counts
must not advance until P23-002 adds the independent `AI_147_Explosion` tape and P23-003 adds tile effects and
production admission.

P23-002 assigns command kind 27 to `AI_147_Explosion`. Its payload is type, width, height, position and
`ai[0]`. `ReferenceAi147Explosion` executes the preserved method and records exactly one invocation while a
Kill tape is active; shadow replay consumes and compares that entry without executing effects again. Live
command execution applies the staged projectile record first and calls the service once. The
`projectile-kill-ai147-tape` rewriter atomically changes the preserved service to internal and replaces the
single `KillCSharp` invocation, rejecting partial states and reaching a zero-edit fixed point. No production
path emits command 27 before P23-003 admits types 715-718.
