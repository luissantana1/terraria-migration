# Wiring: how our C# attaches to the decompiled trees

`csharp/` holds the C# we wrote. It is tracked, and the build scripts compile it in from here
rather than from inside the decompiled trees, which are not tracked and never will be.

What cannot live here is the handful of **call sites** inside the decompile itself — a line in
`Main.cs` is a line in game code, so it is cited, not copied. This file is the recipe for
re-applying them to a fresh decompile. Each entry names the method, what to insert and why; find
the method by name rather than by line number, since lines move.

Everything inserted is inert unless `ORACLE_HASH` is set.

## Server tree (`server/Terraria/Main.cs`)

| Where | Insert | Why |
|---|---|---|
| `DoUpdate(ref GameTime)`, as the **first** statement | `Terraria.PortDiag.Oracle.Tick();` | The per-tick hash, taken before anything else runs. |
| `DedServ()`'s loop, the condition guarding `Update(new GameTime())` | add `\|\| Terraria.PortDiag.Oracle.ForceUpdate()` to the existing `Netplay.HasFullyConnectedClients` test | A dedicated server only ticks while a client is connected, so an empty server records nothing. |
| `CalculateDamageNPCsTake` | keep the body, return `Terraria.PortDiag.Rust.CalculateDamageNPCsTake(Damage, Defense, num)` | Replacement #1, shadow mode. |
| `CalculateDamagePlayersTake` | keep the body, return `Terraria.PortDiag.Rust.CalculateDamagePlayersTake(Damage, Defense, difficulty, num)` | Replacement #2, shadow mode. |
| `NPC.StrikeNPC_Inner`, the knockback block that begins `if (knockBack > 0f && knockBackResist > 0f)` (NPC.cs:82381 at the time of writing): capture `knockVelX0`/`knockVelY0` from `velocity` as the block's first statements, and after the block's closing `}` of the `else` but before the gate's `}`, call `Terraria.PortDiag.Rust.NpcKnockback(knockVelX0, knockVelY0, knockBack, knockBackResist, crit, num, lifeMax, Main.expertMode, noGravity, onFire2, hitDirection, type, ref velocity.X, ref velocity.Y)` | Replacement #3, shadow mode. The block itself is unchanged. The call takes `ref` so `velocity` ends as the game uses it. |

**One decompiler fix, not instrumentation.** In the server's constructor, inside the `if (!dedServ)`
block, ILSpy emits an `as` cast of `this` to XNA's `Game`. The server's `Main` derives from
`Terraria.Server.Game`, so it does not compile; cast through `object` instead. The block is
unreachable in a server build, so this only has to compile.

## Client trees (`host/`, and `pristine/` for the A/B baseline)

The client oracle is **not** the live one — the client cannot be made bit-deterministic, see
`LOG.md`, "Step C (final)". These stay wired so the Step B A/B remains reproducible.

| Where | Insert | Why |
|---|---|---|
| `DoUpdate(ref GameTime)`, first statement | `Terraria.PortDiag.Oracle.Tick();` | Same point in both arms, so the A/B compares code and not entry paths. |
| `DoUpdate_HandleInput()`, immediately after `PlayerInput.UpdateInput()` | `Terraria.PortDiag.Oracle.Input();` | Record or replay after the game has read real input, so a replay overrides the keyboard rather than racing it. |
| `Draw(GameTime)`, first statement | `Terraria.PortDiag.Oracle.MarkDraw();` | Draw-phase RNG sampling. This is what exposed the client's nondeterminism. |
| after `FocusHelper.UpdateFocus(out wantsToPause3)` | `if (Terraria.PortDiag.Oracle.IgnorePause()) { wantsToPause3 = false; }` | An unfocused window must not pause a recorded run. |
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
