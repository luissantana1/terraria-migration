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

## Invasion report counter (snapshot v59, plan 70 "8i v59"; produced by tools/rewriter/)

`Main.ReportInvasionProgress` starts with `global::Terraria.PortDiag.SimHost.InvasionReported();` in the server and the host tree. It only
counts (the report counter in the snapshot's UI section). Re-apply to a fresh decompile, then rebuild:

```
tools/rewriter/build.sh
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode invasion-report --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode invasion-report --apply
```

A second apply changes nothing.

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

## Projectile bulk boundary (ABI 24; lifecycle/Kill complete, update migration in progress)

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

P23-003 admits types 715-718. Visual recipe 71 preserves the pre-Damage Item14 sound. Rust then performs the
centered resize, imports Damage, emits command 27, and finally emits tile command 9 only for locally owned
types 716/718. A positive command-9 radius makes the host use Rust's supplied radius and center directly;
radius zero retains the older `Kill_ExplodeTiles` compatibility path. The restored laboratory replaces a
15x15 arena with disposable tiles and restores all original references after each run.

P23-004 assigns visual recipe 72 to type 589. Rust selects the exact default/red, green, purple, gold or
white variant from `ai[1]` and packs the original position and dimensions. The host preserves Item27, thirty
type-11 dust creations, one RNG multiplier per dust, and the first ten no-gravity/half-velocity operations.

P23-005 assigns visual recipe 73 to type 502. Rust admits the branch and supplies its dimensions and packed
trail length without mutating the trail. The host scans the synchronized trail in order, skips exact zero
positions, applies the half-size offset, and preserves one hue RNG draw and one no-gravity type-66 dust per
emitted entry.

P23-007 assigns visual recipes 74/75 to types 836/1092. Recipe 74 preserves three type-31 dusts with the
original alpha/color/scale, half velocity and no-gravity flag. Recipe 75 preserves six type-269 dusts along
the projectile's left four-pixel strip and their no-light flag.

P23-007S assigns visual recipe 76 and command 28 to type 510. The recipe owns Item107 and gore 704/705;
the independently rewritten `ReferenceType510Burst` service records and replays the exact owner-local 20-30
child burst. The command payload compares damage, owner, center and old velocity before live execution.

P23-007W assigns visual recipe 77 and command 29 to types 868/869/996. The recipe preserves Item107 and
fifteen type-13 dusts. The independently rewritten `ReferenceWorldRandomization` service selects tree style,
background or moon state, consumes the original RNG sequence and sends message 7. Targeted coverage is
process-isolated behind `PROJECTILE_WORLD_EFFECT_LAB=1`; ordinary baseline runs do not mutate these globals.

P23-008 assigns visual recipe 78 to type 408. The host preserves fifteen type-5 dusts centered on the
projectile with half velocity, followed by gore 584/585/586 at velocity factors 0.8/0.9/1.0 and one-tenth
lifetimes. No gameplay state or host mutation service is required.

P23-008S assigns visual recipe 79 and command 30 to type 385. Rust performs the exact clamped 100-row native
tile-grid search and packs the selected type-384/type-386 spawn. `ReferenceType385Spawn` independently records
the preserved C# decision in shadow mode; live execution consumes Rust's coordinates without repeating the
search. The `projectile-kill-type385-tape` rewrite reaches a zero-edit second pass in both private trees.

P23-008D admits types 424-426. Recipe 80 owns Item89, the first dust groups and two gore records; recipe 81
owns the five post-Damage random dusts. Rust performs the integer-centered scaled resize and routes the
owner-local mutation through the already accepted independent Damage tape between those recipes.

P23-008L assigns command 31 to the independently taped message-27 update for types 1037/1049. Recipe 82
preserves Item89 at the original position; recipe 83 runs after the native two-stage resize and Damage tape,
preserving the wet-gated dust tail. `projectile-kill-projectile-net-update-tape` is idempotent in both trees.

P23-009 assigns recipes 84-87 to types 399, 323, 378 and 1097. Command 32 invokes the independently taped
type-399/type-1097 child group after its visual recipe. `projectile-kill-legacy-child-group-tape` replaces
both preserved spawn loops atomically and reaches zero edits on its second pass in both private trees.

P23-010 assigns recipes 88-94 to types 270, 837, 265, 355, 304, 263, 261 and 928. These are host-only
presentation recipes; recipe 88 receives Rust's explicit type-837 sound gate. No additional reference rewrite
or gameplay mutation tape is required.

P23-011 assigns recipes 95-99 to types 229, 239, 245, 264, 206, 225, 227 and 120. Type 229 extends the
command-32 service with its exact two-by-sixteen child pattern. `projectile-kill-type229-child-group-tape`
replaces that preserved owner-local loop and reaches a zero-edit second pass in both private trees.

P23-012 assigns recipe 100 to types 181/189/566 and recipes 101/102 to types 178/289. The host retains the
presentation objects and consumes the exact dust/gore RNG sequence; Rust owns branch and recipe selection.
No new host mutation command or private-source rewrite is required.

P23-013V assigns recipe 103 to the curved-chain types 475/505/506/171, recipe 104 to 1124, recipe 105 to
166 and recipe 106 to 158-161. These paths are presentation-only; type 117 is deliberately deferred to the
separate P23-013S command-tape slice because its children alter projectile gameplay state.

P23-013S assigns recipe 107 and extends command 32 for type 117. The
`projectile-kill-type117-child-group-tape` rewrite replaces only its owner-local spawn loop and reaches a
zero-edit fixed point in both private trees; shadow compares the full input before consuming the original RNG.

P23-014V extends `NativeProjectileKillContext` with `ProjectileIsPet`. Recipes 108-110 retain gore/dust
allocation for types 191-194, 1024 and 93; Rust owns the source-order-sensitive dynamic pet decision.

P23-014G1 through P23-014G2C extend recipe 111 and add independent command tapes for projectile network
updates, item drops, type-1048 world spread and type-1053 lava placement. Type 1053 is resumable: Rust scans
the native tile grid, emits one ordered placement command at a time and resumes from its packed cursor. The
accepted pair emits 45 placements and terminates without resynchronizing or duplicating host effects.

P23-015V uses recipes 112 and 113 for types 1005 and 763. Rust mutates velocity before requesting the visual
service, so managed dust allocation observes the same authoritative projectile state without a per-field ABI
crossing.

P23-015G adds command 35 for type 772's owner-local geode drop. Shadow mode consumes the request recorded by
`ReferenceGeodeDrop`; live mode executes it once. Recipe 114 retains presentation RNG after Rust performs the
six velocity multiplications.

P23-015R adds command 36 for type 1078's server-side random item request and splits presentation into recipes
115/116 around Rust's exact resize and the existing independent Damage tape.

P23-015S adds command 37 for type 655. The packed command carries owner, wet state and center; shadow replay
compares those inputs before consuming the independently recorded wet-item/dry-NPC service. Recipe 117 keeps
presentation allocation after Rust's exact 30 velocity multiplications.

CP23-002C additionally makes `KillCommonSweep` restore object identities and cloned values for the 16x16
tile area touched by type 1053. This keeps independent C# command recording from leaking lava placements into
the measured liquid scheduler. The repaired 600-tick shadow/live runs have zero liquid or Projectile
mismatches and are byte-identical to `oracle/mybase.txt`.

P23-016V uses visual recipes 118/119 for types 728/729. Recipe 118 retains its screen-rectangle gore gate
and presentation RNG on the managed side; recipe 119 retains its ten dust mutations. Rust owns selection and
normal Kill completion, with no additional gameplay host command.

P23-016G1 uses recipe 120 for types 724-726, 907 and 1133. The projectile type is packed in `Ints[1]` so
managed presentation selects the original sound and dust/gore modifiers without duplicating gameplay state.

P23-016G2 uses recipe 121 and command 38 for type 723. Command 38 carries item 4143, owner and center. The
private C# reference records `RequestNewItem` through `ReferenceType723ItemDrop`; shadow compares the tape and
live executes the same host service once. Its dedicated report counter must be nonzero in targeted coverage.

P23-017V uses recipes 122-124 for the dense presentation RNG of types 967/1026/177. Type 969 passes its
packed `localAI[1]` sound slot through command 8; type 1134 emits no host command, matching the empty source
branch.

P23-018V uses recipes 127-129 for types 118/119/128/359/309/308. P23-018D uses recipe 130 for type 1120;
Rust then resizes the projectile to 112x112 around the same center, rewrites penetration and local NPC
immunity, emits the existing ordered Damage command, imports its delta, and restores the 22x22 hitbox.

P23-019 uses recipes 131-136. Rust decodes `GemStaffFeatures` directly from packed `ai[0]`, owns its AOE
hitbox/damage/immunity changes, and reuses the independent Damage tape. Type 80 adds original tile facts to
the bulk Kill context and emits command 40 only for an active type-127 tile; C# executes `WorldGen.KillTile`
as the ordered host service. The laboratory restores the original managed tile object after each arm.

P23-020 uses recipes 137-140 for compact elemental presentation roots. Type 478 remains in the previously
accepted shared owner-gated child-spawn core. Recipe 141 orders `Collision.HitTiles` for types 477/479; the
host call itself already passes through the migrated collision-effects bridge.

P23-021 uses recipes 142-149 for compact legacy sound/dust roots. These recipes allocate presentation
objects only; Rust owns exact type dispatch and leaves the projectile gameplay record unchanged.

P23-022 uses recipe 150 for falling-star presentation while Rust owns type 503's velocity halving. Type 281
uses recipe 151 before Rust conditionally centers a 128x128 hitbox, sets hostile for `ai[0] == -2`, and emits
the independently replayed Damage command. `ai[0] == -3` remains an exact no-op.

P23-023 through P23-026 use recipes 152-170. Command 41 routes `ResetStaticImmunityMatching` through an
independent reference tape before Rust resumes. Command 42 similarly routes the 761/762 returned-item
request and compares owner, no-drop flag, item type and spawn position. Both services execute only once in
live mode. CP23-004 validates 691 paired Kill calls per arm with zero unsupported paths or mismatches.

P23-027 uses visual recipes 171-175 for compact legacy types 109/39/71/179/40/21/471/532/1111/583/584.
The recipe payload retains the source projectile type so the managed presentation adapter selects dust
38/53/149/36 exactly, while recipes 174/175 preserve the green and pink color values. No new gameplay host
command is required. P23-028 is next.

P23-028 uses recipes 176-180 for compact legacy types 24/27/38/44/45/41. Recipe 180 consumes type 41's
managed presentation RNG first; Rust then applies the owner-local penetration and integer-centered 64x64
hitbox changes before issuing the existing independently replayed Damage command. CP23-005A is next.

CP23-005A/B validates this boundary with 283 Rust tests, both managed builds, fixed-point lifecycle and Kill
rewrites, and 777 paired 600-tick Kill calls per arm. Shadow, Rust-live and baseline traces are byte-identical;
all save hashes remain unchanged. P23-029 is next.

P23-029 uses recipes 181-183 for the visual tails of types 514, 306 and 183. Rust owns type 514's owner
gate, integer-centered 112x112 resize, penetration/AI state and ordered Damage request. Native command 43
carries the source state for types 306, 469 and 183 to an independently recorded/replayed managed service,
which preserves their RNG order, bee modifiers and child projectile setup. Focused shadow and live runs make
65 Kill calls and three command-43 crossings per arm with zero unsupported paths or mismatches; both traces
match baseline tick 0 and all ten save hashes remain unchanged. P23-030 is next.

P23-030 uses recipe 184 as the managed presentation adapter for the exact dust geometry of types 167-170
and 415-418. Rust independently owns the shared `aiStyle == 34` guard, non-owner lifetime reset,
integer-centered 192x192 resize, penetration mutation and ordered Damage command. Focused shadow and live
runs make 73 Kill calls per arm with zero unsupported paths or mismatches; traces match baseline tick 0 and
all ten save hashes remain unchanged. P23-031 is next.

P23-031 uses recipes 185-190 for the remaining compact legacy visuals. Rust owns the staged hitbox and
Damage changes for 1023/312/246, emits the existing child-group command for type 246, emits command 44 for
the 370/371/936 area-buff service, and emits command 45 for owner-local 69/70/621 world conversion after
the network-kill phase. The atomic `projectile-kill-final-legacy-tape` rewrite replaces five host-effect
sites and is a zero-edit fixed point in both trees. Focused runs make 89 Kill calls, one child service, three
area buffs and three conversions per arm with zero unsupported paths or mismatches; traces match baseline
tick 0 and all ten save hashes remain unchanged. P23-032 is next.

P23-032 wires commands 46-49 for type-472 webs and procedural lightning prepare/cleanup/tree-child host
work. Rust owns the ordering around Damage and optional self-hurt, plus type 1080's strict local-player buff
and early return and the 79/16/34 damage geometry. Recipes 191-198 preserve presentation through
`KillK01Presentation`, generated idempotently from the private reference bodies by
`projectile-kill-k01-tape`. The focused pair makes 80 Kill calls, one buff, one web and three lightning
prepare/clear calls per arm with zero unsupported paths or mismatches; both traces equal baseline tick 0 and
all save hashes are unchanged. P23-033 is next.

P23-033 wires visual recipes 199-231 and command 50 for the remaining K02/K03 death roots. The generated
`KillK23Presentation` method contains the exact preserved source presentation bodies; the bridge executes
them with gameplay services suppressed against a temporary packed record and restores native-owned state
afterward. `KillK23Service` retains only managed entity/world services that Rust explicitly selects. The
shadow tape compares the service id and original lifetime argument before resuming; live mode executes the
service once. Focused validation records 95 Kill calls and 11 service crossings per arm with zero
unsupported paths or mismatches and baseline-identical traces. P23-034 is next.

P23-034 adds a source-authoritative completeness check at `tools/audit-projectile-kill.py`. It reads the
untouched private `pristine/Terraria/Projectile.cs`, the checked-in projectile defaults and the Rust Kill
admission guard. The check expands numeric ranges, derives aiStyle/bobber families, and inventories
cross-entity type tests. Its nonzero result is intentional until P23-035..038 close every catalogued gap;
runtime counters alone are no longer accepted as proof that `Projectile.Kill` is complete.

P23-035 adds command 51 for the generic Seraph-arrow death presentation and command 52 for the
owner-local bobber reward. Rust reads the packed aiStyle-1 Seraph feature bit and bobber flag, validates the
runtime item range, and resets bobber `ai[1]` after the host service resumes. The generated
`KillSeraphPresentation` and `KillBobberReward` helpers contain only the exact managed services retained by
the host; shadow mode records and compares their owner, position and item payloads. Every default aiStyle-1
type and all 19 bobber defaults have focused native coverage. Paired validation makes 77 Kill calls, one
Seraph command and 19 bobber commands per arm with zero unsupported paths or mismatches, baseline-identical
tick-0 traces and unchanged saves. P23-036 is next.

P23-036 adds native commands 53-60 for the remainder of `Kill_ExplodeTiles` tile behavior. Commands 53-55
carry cracked-brick presentation, the eligible RNG/tile probe and the ordered tile kill. Commands 56-60
carry the falling-tile storage probe, forced placement result, support slope correction, placement network
message and blocked item return. Rust owns the 20-entry tile/item mapping, type-31 AI variant, type-109
distance gate, type-1081 lateral coordinate adjustment, local-owner/no-drop gates and all command ordering.
The managed bridge only observes or applies tile storage and host services and records their exact results
for replay. Focused paired validation covers every command class with zero mismatches and baseline-identical
output. P23-037 is next.

P23-037 adds command 61 for the eleven remaining `Kill_ExplodeTiles` item-request sites. The packed context
adds the remix-world bit. Rust owns item/stack/ownership/position and all gates for types 12, 155, 171, 475,
505, 506 and 861; `ReferenceHelperItemReturn` only executes and records the managed item service. The
`projectile-kill-helper-item-tape` mode wraps all source sites atomically and reaches zero edits on a second
pass. Paired validation exercises 12 emitted returns with zero mismatches and baseline-identical output.
P23-038 completes the type-587 ownership boundary. The bridge captures a packed pre-reference snapshot of
all NPC slots. Rust filters active type-1/type-16 NPCs using the original strict rectangle intersection,
computes the HSL rainbow target and 0.9 colour interpolation, and emits command 62 once per matching NPC in
slot order. Command 26 is now the sound service and command 63 is the dust service, preserving the exact
sound/colour/dust sequence. Shadow mode compares every selected NPC and final RGBA value; live mode applies
only Rust-selected colours. Focused shadow/live runs emit one command 62 and one command 63 per arm with
zero unsupported paths or mismatches and baseline-identical output.

P23-FINAL-A replaces the operational chain of incremental Projectile rewrite commands with the atomic
`projectile-lifecycle` mode. The mode runs every reviewed stage against a temporary `Projectile.cs`, checks
the exact final bridge-call-count manifest, and replaces the real file only after the complete chain succeeds.
Already transformed trees receive a one-time ABI-23 certification marker after the same manifest validation.
Server and client apply once and report zero edits on their second pass; a partial manifest aborts without a
write. P23-FINAL-B is next.

P23-FINAL-B adds `ProjectileDemo` to the client oracle and `tools/run-projectile-demo.sh`. The runner copies
the sandbox into two disposable save roots and runs visible C#-shadow and Projectile-live arms. The demo swaps
isolated projectile/dust/gore/item storage, snapshots the tile arena and lifecycle maps, exercises ordinary
expiry, a type-291 child spawn, type-249 explosion/Damage ordering and a type-80 tile mutation, then restores
every managed/native compatibility surface. Phase hashes exclude presentation pixels but all six screenshots
per arm are retained. The accepted run has identical semantic phases, four Kill calls and five spawns per arm,
zero unsupported paths/mismatches, exact restoration and unchanged canonical saves. P23-FINAL-C is next.

P23-FINAL-C1 replaces K23 service 2/4 delegation with command 64 (one bounded RNG request) and command 65
(one exact child spawn). The C# reference records independent ordered draw/spawn tapes; live mode only draws
the requested random value or creates the Rust-decided child. Types 567, 568 and 521 have identical focused
shadow/live counts (16 draws, five spawns), zero mismatches and identical traces. Command 50 remains only for
services 1, 3 and 5-11 pending P23-FINAL-C2 through C5.

P23-FINAL-C2 removes service 3 from command 50. The Kill context packs all NPC slots with active,
chaseable, friendly, immortal, life-max, position and hitbox facts plus the target-dummy debug rule. Rust
reproduces the original eligibility and 2,000-pixel distance filters, calls the internal native `CanHitLine`
reader without another ABI crossing, performs the exact 100-step target shuffle through command 64 and emits
the decided type-484 children through command 65. The preserved C# service independently records the same
RNG/spawn tape. Focused shadow/live arms each make two calls (one targeted), 261 shuffle requests, 293 total
RNG requests and ten spawns with zero unsupported paths/mismatches and identical traces. Command 50 now
retains only services 1 and 5-11 at that historical checkpoint. P23-FINAL-C3 and C4 now own services
5/10 and 1/6/7/11 respectively. P23-FINAL-C5 owns services 8 and 9, so no opaque K23 gameplay service
remains. ABI remains 23.

## P23-FINAL-C3: K23 services 5 and 10

Commands 66-70 and the cross-projectile snapshot are documented in LOG.md, "P23-FINAL-C3". Shape of the
exchange per type: type 709 runs 66 for each owner-local 1110 overlap, then 70 (spawn 1110, returns the slot),
64 (`Main.rand.Next(2, 6)`), 67 (`timeLeft = 30 * draw`), 68 (tracked sound, returns the `SlotId` bits) and 69
(`localAI[0]`). Type 442 runs 66 for each owner-local 443 overlap, then 65 (plain spawn of 443 at the centre).

The shadow reference is `ProjectileBridge.ReferenceK23Service` for services 5 and 10. It records the mutation,
exact-spawn, RNG, field and sound tapes. Its laboratory is `K23ProjectileGroupSweep`, which clears the projectile
array and restores it afterwards. The packed snapshot is built before the reference runs (see LOG.md).

## P23-LAB-001: laboratory guard

`csharp/common/PortDiag/LaboratoryGuard.cs` brackets every laboratory `Kill` (`ProjectileBridge.Kill` runs `KillRun` inside
`LaboratoryGuard.Run` while `KillCommonSweep` is active). Environment:
- `PROJECTILE_LAB_GUARD=1` turns the bracket on. Current full-laboratory measurements are roughly
  530-610 seconds guarded versus 52-59 seconds unguarded, or about 10x wall time.
- `PROJECTILE_LAB_GUARD_SELFTEST=1` dirties and restores each storage, and prints one `[LAB-GUARD] selftest` line per storage.
- `PROJECTILE_LAB_LEAK=shallow-clone|unisolated-tiles|uncleared-projectiles` reintroduces one historical leak, for the detector's proof only. Never set in a real run.
Storage inventory and survival rules: LOG.md, "P23-LAB-001: laboratory storage inventory".

## P23-FINAL-C4: K23 services 1, 6, 7 and 11

Commands: 77 pillar shield (`ints`: NPC index, static slot or -1, new value, `ai[3]` flag), 78 mount ability toggled off
(`ints[0]` owner; `floats` the projectile's position), 79 mount stop charge (`ints[0]` owner), 80 NPC area buff (`ints`:
slot, buff 25, time 3659). Service 1 and service 6 and 7 decide in Rust; service 11 decides both halves in Rust, and its
player half reuses command 6.

Packed facts, built before the reference runs (`KillRun`): `K23Shield` (type 629), `K23LocalPlayer` and `K23TownNpcs`
(type 669). The pump's context is built before the reference runs too, so shadow reads what live reads.

Fixtures and probes: `C4ServiceSweep` (in `ProjectileBridge.cs`), and `PROJECTILE_C4_PROBE=1` for the natural-world
measurements. LOG.md, "P23-FINAL-C4", has the measured facts and the reachability reasoning.

## Current ABI-23 closure boundary

P23-LAB-004 is accepted. The bridge captures pump facts before the C# reference, compares scalar context
and pointed buffers, repairs native tile-mirror state during restoration, protects valid distinct slots in
`{0, projectile.owner, Main.myPlayer}`, rejects incomplete capped runs, and separates cracked-brick search
work from certified Kills. The checked-in denominator is 509 types and is credited only after final native
commit/comparison or live application. Both guarded arms reached 509/509 with zero mismatches or leaks.

P23-FINAL-C5 is accepted. `KillContext` now carries the screen position, mouse coordinates, screen height,
owner gravity, update-loop index and pre-reference next free projectile slot. Type 444 emits command 65 after
Rust computes its gravity-aware aim and localAI-selected child. Type 639 emits command 81, which extends the
exact spawn payload with `ai[0]` and `ai[1]`; Rust computes the lifetime adjustment before managed code creates
the child. The preserved C# reference records both independent spawn tapes. Focused shadow/live arms each make
three calls per service and three command-81 spawns with zero opaque command-50 work or mismatches.

P23-FINAL-C closes ABI 23. Default, guarded shadow and guarded Rust-live server arms each produce 600 ticks
byte-identical to `oracle/mybase.txt`. Both guarded arms report 966 certified Kills, 3 search Kills, 509/509
fixed type coverage, zero command-50 opaque services, zero unsupported paths, zero mismatches and zero guard
leaks. The 313-test release suite, Rust/server/client builds, source census, both atomic fixed points and all
ten save hashes pass.

P24-000 advances the native ABI to 24 and adds `ProjectileUpdateSnapshot` plus 255 packed
`ProjectileUpdatePlayer` records. The scheduler boundary imports, validates, stores and exports them in bulk;
bad versions, flags, counts or buffers cannot partially replace the native snapshot. This slice makes no
update decision and does not iterate projectile slots. The 315-test suite, Rust/server/client builds, source
census, both rewrite fixed points, paired one-tick shadow/live traces and save checks pass.

P24-001 adds `ProjectileUpdateVisit` and a capacity-reporting native export over slots 0 through 999. It
returns slot number plus imported presence, activity and `whoAmI` facts in exact managed scheduler order,
never visits sentinel slot 1000, and performs no skip or mutation decision. Both server arms report
`iterationCalls=1 visits=1000 authoritative=0`; traces match each other and baseline tick 0. All 317 tests,
three builds, audits and save checks pass.

P24-002 adds the packed `ProjectileUpdatePlan` export. It builds all 1,000 results before writing output and
preserves the managed loop's missing, inactive and negative-extra-update exits, `extraUpdates + 1` pass count,
`numUpdates` sequence and type-640 `ai[1]` delay decrement. It is observational (`authoritative=0`) and does
not mutate a slot. Natural one-tick arms see 1,000 inactive slots; a restored five-slot native laboratory
reports `targetedSteps=4 targetedEarlyReturns=3 targetedDelayedSteps=2`. Both arms have zero Projectile
mismatches, identical baseline tick 0 and unchanged saves. All 319 tests, three builds, source audit and both
rewrite fixed points pass. P24-003 is next and is limited to lifetime, active-state and Kill ordering.

P24-003 adds packed lifetime input/result/state/command records and a resumable native checkpoint. It is
entered after the future AI/movement/damage/trail phases and preserves the inactive exit, DD2 turret
`timeLeft++` compensation, unchecked decrement, independent `timeLeft <= 0` and `penetrate == 0` Kill calls,
the projectile fields returned by each Kill, and inactive/nonlocal/local continuation. This checkpoint only
plans and resumes; it does not execute effects or mutate the live slot (`authoritative=0`). Six restored
managed fixtures cover two inactive, two local and two nonlocal completions, one time-expiry request and two
penetration requests. Shadow/live traces match baseline tick 0, saves are unchanged, and all 321 tests,
three builds, source audit and both rewrite fixed points pass. P24-004 is next and is limited to trail history.

P24-004 adds detached packed trail input/output and presentation selection for modes 0–5. Rust preserves
ordered position/rotation/direction history, mode-3 smoothing, mode-4 owner delta and mode-5 velocity angle.
Targeted arms report all six modes and one stationary presentation command with zero mismatches. CP24-001
passes with 323 tests, three builds, fixed-point rewrites, four baseline-identical 600-tick traces and
unchanged saves. P24-005 is next and is limited to liquid-contact state.

P24-005 adds a production liquid update reader over the native tile grid and a deterministic contact-fed
validation seam. Rust owns water/lava/honey/shimmer entry and exit, wet counters, type-155 exit velocity,
water-destruction/type-2 transform, type-34/type-80 rules, and ordered splash/Shimmer host decisions. Paired
arms each make 13 targeted calls, cover contact mask `0xF`, and report zero mismatches. The 325-test suite,
three builds, source audit, rewrite fixed points and ten save hashes pass. P24-006 is next.

P24-006 adds a four-phase common-update boundary around the temporary managed AI and future collision host
commands. Rust decrements immunity arrays, owns world-boundary/minion/prefix state, reproduces wind rules
(including the source's discarded Clamp return), handles owner-inactive decisions, and performs only safe
non-colliding integration plus automatic direction selection. Paired arms cover all phases and command kinds
with zero mismatches; all 328 tests, builds, audits and save checks pass. P24-007A is next.

### ABI 24 collision/network progress

The shared Projectile bridge now validates native collision setup, ordinary/wet/high-speed movement,
context-free type responses, final slope correction, ordered tile-effect candidate scans and networking
decisions. Tile scans return capacity first and never partially write; `WorldGen.CanCutTile` and mutations
remain ordered host services. Native update rules are imported once from `ProjectileID.Sets` and `Main.projPet`.
P24-007D3 adds a typed resumable response pump for the remaining context-dependent families. Packed NPC,
peer-projectile and world facts drive target/LOS selection, smart bounce, gem homing, retarget RNG, exact
spawn requests, portal placement, acorn queries, cross-projectile mutation and ordered impact/presentation
effects. The restored laboratory covers 14 fixtures, family mask `0x3FFF` and 39 commands. Focused
shadow/Projectile-live arms are byte-identical with zero mismatches; after P24-009 the Rust suite is 346 tests.
At the P24-007D3 checkpoint the managed outer scheduler was still authoritative, so that historical evidence
correctly reports `authoritative=0`; the accepted P24-FINAL boundary below supersedes that state.

P24-009 adds `trs_projectile_scheduler_start/resume`. The packed detached state composes common phases,
liquid transitions, trails, native collision responses, temporary managed AI/Damage calls, lifetime/Kill
ordering and network reconciliation. Component commands retain their source domain and payload; network
reconciliation preserves the full 256-command worst case. No live slot is committed until DONE. A failure
before any external effect returns normally, while a failure after the first effect yields command 299 and
a terminal fatal state. The focused laboratory reports one completed scheduler call, four ordered commands,
command mask `0x103` and one successful fatal-boundary proof in both arms. That checkpoint intentionally
reported `authoritative=0`; P24-FINAL later enabled authority.

CP24-002 passes the full checkpoint: default, shadow, Projectile-live and full Rust-live each produce the
600-row baseline SHA-256 `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`.
The automatic two-pass Projectile client demonstration reports PASS with identical phases, 12 screenshots,
zero unsupported paths/mismatches and exact restoration. All canonical save hashes are unchanged. The
managed scheduler remained authoritative at that checkpoint; the accepted P24-FINAL section below records
the later native-authoritative result.

### P24-FINAL production-readiness repair

The first production integration exposed an assembled-order gap hidden by isolated component fixtures: the
pump did not own `extraUpdates`, and movement/trails were on the wrong sides of Damage. The native state
machine now owns substep iteration, type-640 delay skips, exact host-service order, per-substep lifetime and
network decisions, and final server reconciliation. `projectile-update` atomically preserves `UpdateCSharp`
and installs one stable wrapper in both private trees; second passes report zero edits. During this repair
checkpoint the wrapper still delegated to C#; the accepted bulk-boundary section below supersedes it.

The executor now exists behind `PROJECTILE_ABI24_EXPERIMENTAL=1`. It packs player/NPC/peer context once,
resumes ordered host commands, imports state-changing results and commits only at DONE. The rewriter generates
narrow adapters for private update services. Integration also fixed pure D1/D2 commands being discarded and
D3-capable families being dispatched twice. A guarded no-effects production transaction reports
`authoritative=1` and matches the preserved reference. Normal live flags remain on C# until all effect-bearing
commands have exact payloads and the final acceptance suite passes.

The executor's two native scheduler-state buffers are now retained per update thread rather than allocated
and freed for every projectile call. Rust also materializes ordinary D1/D2 tile-hit and bounce-sound requests
as the same populated host commands used by D3. Broadcast, release, particle and specialized presentation
recipes remain deliberately unsupported behind the experimental gate until their pre-response context is
carried explicitly.

NPC and peer-projectile snapshots are now packed only for the collision families that consume D3 targeting
data. If the temporary managed AI service transforms a projectile into such a family, the executor detects
the resulting type and packs the snapshots before Rust resumes. Ordinary projectile updates therefore avoid
walking every NPC and all 1,001 projectile slots merely to pass unused arrays.

### P24-FINAL accepted bulk boundary

The development executor is now the ABI-24 live path. `Main.UpdateWorld_Projectiles` calls
`ProjectileBridge.UpdateAll()` once; Rust walks slots 0–999 and resumes only for active-slot capture or an
explicit host service. Inactive slots are handled inside Rust without one ABI round trip per slot. After AI,
Damage, Kill or another state-changing host command, the bridge refreshes later managed slots before resume,
preserving same-tick spawns and cross-projectile mutations. The individual `Projectile.Update` wrapper is now
only the default/reference fallback and never performs a per-projectile native call.

Rust also owns the remaining uncommon collision response selection, tile 484/cracked-brick candidate scans,
toy-break collision, RNG ordering and mode-4 pressure-switch decision. C# executes only the ordered broadcast,
NPC release, particle/presentation, tile mutation and switch services. `PROJECTILE_LIVE=1` enables isolated
Projectile authority; `RUST_LIVE=1` enables it with the other migrated systems. Default execution remains C#.

The strengthened client gate exposed and then cleared the final natural collision defect: ordinary aiStyle-1
projectiles now execute the preserved collided-position advance followed by Kill, while correct-slope
projectiles skip that fallback. Queued collision Kill, Damage and portal requests are routed directly to their
first-class scheduler commands instead of the generic component path.

Acceptance: 354 release tests; zero-error native/server/client builds; clean source census; zero-edit atomic
update rewrites in both trees; four baseline-identical 600-tick traces; 718 authoritative live transactions;
zero Projectile mismatches or unsupported Kill paths; unchanged saves; and a passing two-pass visible demo
with identical ordinary movement/collision and lifecycle phases, five paired Kill calls, six paired spawns,
120 live scheduler transactions and exact restoration. Removing inactive-slot crossings reduced the live
benchmark from 84 seconds to 76 seconds, versus 72 seconds shadow. ABI 25 AI dispatch is the next boundary.

### ABI-25 AI dispatch (in progress)

The ABI-24 scheduler still emits command 200 at the AI boundary. The bridge now resolves that command through
the ABI-25 dispatcher: accepted native styles execute without calling the preserved managed `AI()` body, while
unaccepted styles retain the managed host service. Styles 38, 41, 56, 57, 58, 74, 95, 104, 106, 146, 183,
207 and 209 are the first production-routed roots. Effect-free styles use one detached record transformation.
The shared resumable pump handles ordered RNG, Kill, sound and child-spawn commands; it applies native pre-host
state, executes the existing host service, imports the complete result when needed, and resumes without replay.
Sixteen guarded managed/native fixtures cover their non-destructive state boundaries and report zero mismatches.

Style 1 uses a resumable opaque native continuation rather than exporting its large player/NPC/projectile
snapshot on every command. Its start/resume/snapshot/destroy interface is layout-checked and transactional.
Phases A-G are implemented, but authority is intentionally disabled until typed presentation recipes reproduce
their exact RNG consumption. Calling the preserved whole style-1 method as a recipe is forbidden because it
would replay gameplay state already mutated by Rust. ABI remains 24 until all 210 styles pass P25-FINAL.

Checkpoint 135 admits 135/210 AI styles. The context pump now includes styles 13, 27, 28, 64, 89, 90 and
149; style 149 uses `GolfHelper.StepGolfBall` only as the explicit typed ABI-27 service while Rust owns its
surrounding state decisions. The 381-test release suite, both managed builds and paired baseline-identical
600-tick traces pass. Seventy-five styles remain; the generic managed AI fallback must reach zero before ABI
25 closes.
# Projectile ABI-25 checkpoint 140

The context AI record now includes the sentry equipment flags used by Huntress, Squire, Apprentice and Monk families. Styles 123, 130, 134, 137 and 138 use native targeting/LOS and ordered host commands only for presentation, spawning, and the managed sentry-reposition service. AI differential fixtures replace and restore global dust/gore arrays so presentation evidence cannot leak into the oracle world.

## Historical Projectile ABI-25 checkpoint 146 (superseded by CP150)

The dispatcher admits 146/210 styles. The context snapshot adds NPC direction and full projectile-peer
position, velocity, size and direction for Rust-owned style-32 overlap ordering. Laboratory RNG restoration
calls `trs_rng_import_state` after restoring a managed RNG root, preventing guard-only cursor divergence. The
state import is diagnostic plumbing and does not increment gameplay draw counts or change ABI 24.

## Historical Projectile ABI-25 checkpoint 150 (superseded; see the current state below)

The dispatcher now admits 150/210 styles. The post-146 context routes are style 54 (peer separation, owner
return, native-grid visibility and NPC targeting), style 12 (lava bounce, deterministic RNG state, falling
variants and presentation ordering), style 8 (lava reflection and final motion), and style 4 (initial sound,
fade state, randomized variants and child selection). C# remains the executor for explicitly requested sound,
particle and spawn services; it does not repeat Rust-owned gameplay state. Style 1 remains disabled in
production until its presentation recipes and final differential admission are complete.

Tests sharing the process-global Projectile store and native tile grid use a single projectile-then-grid lock
order. This is test-only synchronization and does not add a production lock or ABI crossing. The parallel
release suite passes 389 tests. Rust, server and client builds pass; the census reports 210 styles and 147
helpers; both `projectile-lifecycle` dry runs report zero edits. Four 600-tick modes match the baseline hash
`54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`; live completes 718 authoritative
scheduler transactions, shadow records 978 Kill calls, and mismatch/unsupported/fatal counts are zero. ABI
remains 24. `P25-AI-002` was the next row at that point; ABI 26 is not wired.

## Projectile ABI-25 current state (2026-11-25)

The dispatcher admits **152/210 styles**; 58 remain. Style 2 added the inline style-2 branch as phases A-E,
and style 3 added `AI_003_Boomerang` as seven phases; both are admitted on fixture and control evidence with
their per-phase control granularity stated rather than claimed uniformly. `P25-STACK-001` then changed how
continuation state crosses the boundary: 991 return sites now return state by reference instead of by value.
No `repr(C, packed)` layout and no FFI signature changed, so that row is not an ABI change, and the
transactional resumes still advance a copy so a failed resume leaves stored state untouched.

C# remains the executor for explicitly requested sound, particle and spawn services and does not repeat
Rust-owned gameplay state. Presentation IDs now run to 537; check the highest `case` in
`ProjectileBridge.cs` before claiming a free value rather than assuming the next integer. Style 1 remains
disabled in production until its presentation recipes and final differential admission are complete.

The release suite passes **434 tests** under the plain `cargo test`. ABI remains 24. `P25-AI-005` is the
active row; ABI 26 is not wired and must not begin before `P25-FINAL`.

## Projectile one-call update and compatibility view (P27-011, 2026-11-28)

`Main.UpdateWorld_Projectiles` still calls `ProjectileBridge.UpdateAll()` once (rewriter unchanged). Its loop
(`RunUpdateAll`) now drives one native entry point, `trs_projectile_update_all`, instead of the P24 batch
scheduler: native owns the 0..999 order, the inactive skip, each slot's scheduler and the commit points, and the
host only answers commands. Host kinds: 298 snapshot (pack the slot's record/aux/input; sets
`Main.ProjectileUpdateLoopIndex`), the unchanged scheduler services (100-117, 200-209, the D3 kinds), and new
**480 commit** (apply `state.scheduler.record/aux` once, then refresh the later slots' active flags, the only
other-slot state native reads). `Main.projectile` remains the authority between native calls; nothing native
caches projectile state across calls, so writes from NPC/player/item/net code are seen at the next pack. The sync
table, the list of outside writers and what remains are in `plans/54-projectile-one-call-update.md`. The
`[PROJECTILE-UPDATE]` line now also prints `updateAllCalls`, `updateAllSnapshots`, `updateAllCommits` and the
time spent in `UpdateAll` (`updateAllMicros`, `updateAllMicrosPerCall`).

## Save guard (plan 72, 10a.12 close-out 2a; produced by tools/rewriter/)

`Program.LaunchGame` calls `global::Terraria.PortDiag.SaveGuard.CheckStart(SavePath, LaunchParameters);` right after the `SavePath = ...`
statement (server and host tree). Re-apply to a fresh decompile, then rebuild:

```
tools/rewriter/build.sh
dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode save-guard --apply
dotnet reports/rewriter-bin/rewriter.exe --rsp build-host/refs.rsp --mode save-guard --apply
```


## Retired client drivers (plan 72, 10a.14)

`tools/run-liquid-demo.sh`, `run-collision-demo.sh`, `run-projectile-demo.sh`, `run-*-playtest-auto.sh`, `run-playtest.sh` and the client-arm
classes `LiquidDemo`, `CollisionDemo`, `ProjectileDemo`, `NpcPlaytest`, `PlayerPlaytest`, `ProjectilePlaytest` are removed (git history keeps them).
Sections above that describe them are history. The headless host and the oracle server runner replace the windowed passes.
