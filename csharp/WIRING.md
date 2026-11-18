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
