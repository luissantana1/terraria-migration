# Plan: Tier 0, the pure geometry in `Collision`

> **SUPERSEDED IN PART, 2026-11-17.** Unit 1 stopped at the coverage gate: 0 calls in a 600-tick
> run. A call-site audit then showed most of this batch is unreachable on the headless oracle, and
> two units are dead code. See "Reachability audit" at the end before acting on anything above.

> For an agent with context on this project. Paths relative to
> `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Read `plans/06-step-4-scope.md` first — this is its Tier 0, broken out.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Why this batch exists

I reported the pure tier exhausted after `DamageVar`. That was wrong: `Collision.cs` holds six
methods with no tile reads, no `Main` statics and no RNG. They are Step 3 units and the existing
harness already handles that shape. They also buy something for Step 4 — float parity on the
geometry that Tier 1's slope and platform work is built from.

This batch is **not** blocked by the rng drift. The drift blocks item 4 of batch 05 because a
luck-branch mutation test cannot be read while the baseline may move; these are shadow-mode pure
functions whose acceptance rests on value comparison, which the drift has never touched.

## The six units

| # | Method | Line | Donor |
|---|---|---|---|
| 1 | `CheckAABBvAABBCollision` | `:186` | `overlaps` (`../terraria-port/engine/crates/sim/src/items.rs:29`) |
| 2 | `collisionOutcode` | `:195` | none |
| 3 | `CheckAABBvLineCollision` | `:227` | none |
| 4 | `CheckAABBvLineCollision2` | `:265` | none |
| 5 | `CheckAABBvLineCollision` (lineWidth overload) | `:275` | none |
| 6 | `DistFromSeg` (private) | `:122`, `PointOnLine` `:136`, `FindOverlapPoints` `:169` | none |

**Unit 1 has a real donor and the rest do not.** I checked: the engine's `overlaps` is the same four
strict inequalities as `CheckAABBvAABBCollision`, in a different conjunction order, which cannot
change the result for an AND of float comparisons. Everything else in this batch is **new Rust
written from the decompile**, not adapted donor Rust — unlike all four previous replacements. Treat
that as raised risk: the sweep carries more of the weight here than it did before, because there is
no second independent implementation to disagree with.

Do them in the order above. Stop and report after unit 1 passes, before starting unit 2 — it is the
only one with a donor, so it is the cheapest place to find out the harness still works end to end.

## Things already established, so you do not rediscover them

- **`Epsilon` (`:61`) is read by units 6** at `:98`, `:111`, `:129`, `:139`. It is
  `public static float`, so pass it across the boundary as an **explicit scalar parameter**; do not
  bake it into Rust as a constant.
- **Its value is genuinely `MathF.E`** (~2.7182817). Confirmed from the IL in
  `build-server/TerrariaServer.exe` — byte table in `plans/06`. Do not re-derive this.
  **Do** have the sweep assert `Collision.Epsilon == MathF.E` explicitly: a wrong constant would pass
  a shadow comparison against our own copy of the mistake.
- **`DistFromSeg`, `PointOnLine`, `FindOverlapPoints` are `private`.** The sweep needs a test-only
  accessor or reflection — the route the knockback fingerprint used.
- **`FindOverlapPoints` returns a variable-length `float[]`** (0, 1 or 2 elements, `:169`–`:184`).
  The length is semantic. It crosses as a count plus two floats, and **the shadow comparison must
  compare the count**, not only the values.
- **`DistFromSeg` takes `ref float u`** and writes it. That is a second result; compare it too.
- **`CheckAABBvLineCollision` at `:275` takes `ref float collisionPoint`.** Same: compare it.
- `CheckLinevLine` (`:69`) is **not** in this batch — it returns `Vector2[]`, which makes the
  allocation the interface. Tier 2.

## Verification, per unit

The standing bar, unchanged:

1. **Coverage probe before the port.** Mutate the C#, run, confirm the gate sees it, revert. Record
   the tick. If it survives, do not read that as unreachable — see rule 2 in `plans/05`.
2. **Shadow call count and mismatch count, stated separately per export.** A clean run with zero
   calls proves nothing.
3. **A sweep** over the input domain, with a **mutation per branch** for anything the run does not
   reach. `collisionOutcode` returns a bitmask with nine distinct outcomes; the line routines have
   early-outs. Expect most branches to need the sweep.
4. **`RUST_LIVE=1` byte identical, `rng` included**, and two live runs identical.
5. `cargo test --release` green.
6. Real saves unchanged: world `36be1e8e59558b175afd4db6303424b8`.

**New rule, read it before you interpret any disagreement.** An **rng-only** disagreement — hash and
every other field identical, `rng` alone differing — is **repeated before it is read**. Repeat
matches → it was the known intermittent, the comparison stands, say so in the report. Repeat
disagrees → a real failure, diagnose it. Any disagreement touching a hashed field is a failure
immediately and is never repeated away. Background: `LOG.md`, "closed as a known intermittent".

## Float rules

These are geometry predicates, so the comparison is exact bit equality on the result, as before.
Watch for: `DistFromSeg` returns `double` while its inputs are `float`, and `:129` compares
`num5 < (double)Epsilon` — a float widened to double. Mirror the widening exactly; do not compute in
`f32` and compare at the end. `:139` does the same thing.

Worth one sweep case each, cheap to add and the kind of thing that bites later: zero-dimension
boxes, exactly-touching boxes (the inequalities are strict, so touching is *not* a collision), and a
degenerate segment where `a1 == a2`.

## Do not

- Run the game. Console and the headless server only. The operator play-tests on their own schedule.
- Restart item 4 (`DamageVar` luck) or item 5 (`swing_damage`). Both stay as they are.
- Commit anything. The operator commits.
- Reopen the rng drift hunt. It is closed.

## Report back

Send a message when the batch is done, or when unit 1 passes if you want a check before continuing.
Per unit: the coverage probe result and its tick, call counts per export, mismatch counts, the
mutation results, whether `rng` matched, and — if any rng-only disagreement occurred — the repeat
result. Name anything you could not reach and why. The work will be independently re-run before it
is committed, so say plainly if something is uncertain rather than presenting it as settled.

## Reachability audit (2026-11-17, after unit 1 failed its coverage gate)

The execution session probed unit 1 twice — a mutation at `:188` that produced an identical run, and
then an in-memory counter that read **0 calls in 600 ticks**, which is the second line of evidence
this project's rules demand before reading a survival as unreachable. It stopped rather than porting.
It was right to, and my claim in `plans/06` that `CheckAABBvAABBCollision` "runs constantly in situ"
was **wrong for this oracle**. Corrected there and here.

I then audited every call site in the server tree. The result is worse than one unreachable unit:

| # | Method | Reached from | Verdict |
|---|---|---|---|
| 1 | `CheckAABBvAABBCollision` `:186` | `:300` only, inside unit 5. Its 7 other callers are client-only: `WaterShaderData.cs:196/236/285`, `Main.cs:43690/43702/43714` (mouse), `UIList.cs:29` | reachable **only through unit 5** |
| 2 | `collisionOutcode` `:195` | `:230`, `:235` — both inside unit 3 | **dead**: reachable only through dead code |
| 3 | `CheckAABBvLineCollision` `:227` (4-arg) | **nothing, anywhere in the tree** | **dead code** |
| 4 | `CheckAABBvLineCollision2` `:265` | `StepConveyorBelt` (`:4215`) at `:4295`/`:4299`; delegates to unit 5 at `:270` | needs a conveyor belt in the world |
| 5 | `CheckAABBvLineCollision` `:275` (lineWidth) | ~20 sites in `Projectile.cs` (lance, melee, laser), `PortalHelper.cs:130`, plus `:270`; and it calls unit 1 at `:300` | **the hub** |
| 6 | `DistFromSeg` `:122`, `PointOnLine` `:136`, `FindOverlapPoints` `:169`, `OneDimensionalIntersection` `:142` | only via `CheckLinevLine` `:69` ← `PortalHelper.cs:364` | portal-gun only |

So the batch as written has one real unit, not six. **Unit 5 is the whole batch**: it is the only
entry point with substantial reach, and units 1 and 4 come along with it for free, since one is its
callee and the other delegates to it.

### What this changes

1. **Units 2 and 3 are not ported.** Porting dead code produces a replacement with no integration
   evidence by construction — the lighting gap, but self-inflicted. If they should go anywhere it is
   the guide's Step 7 (retire C# code), as deletions, and that is a separate decision.
2. **Unit 6 is sweep-only or deferred.** Its only path is the portal gun. Same gap class as lighting:
   arithmetic provable, integration not.
3. **Unit 5's reach is a scripted-projectile question.** Its `Projectile.cs` call sites are lance,
   melee and laser code, all player-owned. The scripted player takes damage and deals scripted hits
   but fires nothing, so none of it runs.

### The conclusion that matters beyond this batch

`swing_damage` (batch 05 item 5) is blocked on scripted player input. Unit 5 is blocked on a scripted
player-owned projectile. That is the same missing mechanism, and it now blocks the only reachable
unit of this batch as well.

**Scripted player action is therefore the project's actual bottleneck, not a side quest.** It should
be the next piece of work, with its own plan and its own acceptance (a projectile exists, is
player-owned, and reaches a `Projectile.cs` hit path — observable as a non-zero counter on unit 5),
before any further unit is attempted. Recommended over both the Tier 1 copy-cost measurement and any
sweep-only work, because it unblocks two batches instead of answering one question.

## Scripted player action: seams verified (2026-11-17)

The execution session sketched the mechanism from inside the synthetic player. I verified its
citations and chased the one seam it flagged as unverified. Three results, two of which change the
design.

### Confirmed

- `Player.controlUseItem` is `Player.cs:1715`, read by `ItemCheck`. `Projectile.NewProjectile`'s
  owner overload is `Projectile.cs:10806`.
- **The luck path is real and better than a direct call.** `Projectile.cs:12971` is
  `int dmg = ((!ownedBySomeone) ? Main.DamageVar(num15) : Main.DamageVar(num15, Main.player[owner].luck));`
  So one player-owned projectile hitting a scripted NPC gives `DamageVar`'s luck branches their
  integration through the game's own path, which `ORACLE_LUCK`'s direct call never did. If the
  mechanism lands, item 4's blocker becomes answerable in a way that does not depend on a synthetic
  call site at all.

### Corrected

- "The only other server writer is the network decoder" is **not right**: `controlUseItem` has ~27
  writers — `MessageBuffer.cs:974`, four in `GameInput/TriggersSet.cs`, and the rest in `Player.cs`,
  including a cluster at `:31949`–`:31994` inside `ItemCheck_ManageRightClickFeatures` that sets it
  **true**. The substantive point survives (a scripted write occupies the same seam a packet does),
  but anything injected has to survive those writers, not just one.
- **`ResetControls()` (`Player.cs:29306`, clearing `controlUseItem` at `:29313`) does not threaten
  the injection.** Its only call site, `Player.cs:24959`, is gated on
  `i == Main.myPlayer && !isControlledByFilm`, and on a dedicated server `Main.myPlayer == 255`
  (`Netplay.cs:250`; the `myPlayer = 0` at `Main.cs:67743` is in `SelectPlayer`, a client path). So
  for slot 0 the gate is false and the reset never runs. **Assert this at runtime anyway** rather
  than trusting the read — one `Main.myPlayer` print at world entry.

### The blocker the sketch was right to flag, now located

**Aim cannot be written before `UpdatePlayers`.** `Player.Update(int i)` overwrites both aim fields
unconditionally at `Player.cs:25584`–`:25585`:

`tileTargetX/Y` are recomputed from `Main.mouseX`/`Main.mouseY` plus `Main.screenPosition`, then
clamped to `[5, maxTilesX-5]` at `:25592`/`:25600`. Verified ungated: the write sits at tab depth 2,
the body level of `Update` (declared at depth 1), and the nearest preceding `if (i == Main.myPlayer)`
is `:25487` at the same depth, so that block has already closed. It runs for **every** player every
tick, slot 0 on a dedicated server included. On a server `Main.mouseX` and `Main.screenPosition` are
whatever they default to, so the aim lands on a clamped corner tile every tick regardless of what
the script wrote.

So `controlUseItem` can be injected where the sketch proposed and aim cannot. Three options, in the
order I would try them:

1. **Set the inputs, not the output.** Write `Main.mouseX`/`mouseY` and `Main.screenPosition` in
   `Activity` so the game's own computation at `:25584` yields the target tile. No new call site, and
   the clamps and the `gravDir == -1f` branch at `:25586` are exercised as the game exercises them.
   Verify the arithmetic inverts cleanly to an integer tile first.
2. **Write the aim after the overwrite**, which means a call site inside `Update` — one more line in
   the decompile, recorded in `WIRING.md`.
3. `_tileTargetSmartSelect` (`:32195`) and the `:28744` writer. Later in the tick, but both are inside
   smart-cursor logic with their own conditions; least predictable of the three.

**Pick option 1 and prove it before writing the brief.** If the inversion does not land on an exact
tile, say so and we take option 2.

### Acceptance, adopted from the sketch

Its four conditions are right and stand: a coverage probe whose effect reaches a **hashed** field at
the first scripted hit tick, not merely a call count; geometry placed away from exact ties with a
probe showing the branch is taken; the scripted items and projectiles gated behind an env flag with
their **own** baseline, as `ORACLE_LUCK` was; and the rng-only repeat rule, since item use and spawns
both draw from `Main.rand`. Add one: **assert `Main.myPlayer == 255`** at world entry, since the
whole injection design rests on it.

Prerequisite the sketch names and I confirm is part of the mechanism, not a detail: `ItemCheck` needs
an item in the selected slot, so the script must place a weapon or pick into
`Main.player[0].inventory` first.

### Option 1 confirmed, and the residual closed

The inversion holds: `floor(S/16) == tx` for any `S` in `[16*tx, 16*tx+16)`, so aiming at the tile
centre leaves an 8-pixel margin and sub-pixel rounding cannot escape it. `screenPosition` need not be
zeroed — which is good, because zeroing it would touch readers nobody has audited.

**The residual risk is closed: `screenPosition` is never written during a server tick.** Every live
writer is on the **draw** path, and a dedicated server has none:

| Writer | Enclosing method |
|---|---|
| `Main.cs:64002`, `:64015` | `DoDraw_UpdateCameraPosition` |
| `Main.cs:63474` | `DoDraw` |
| `Main.cs:65328` | `ClampScreenPositionToWorld` (camera code) |
| `Main.cs:63956` | `StartCameraTransitionForPlayerTeleport` (teleport only) |
| `Main.cs:49335`, `:57954`, `:58037`–`:58134`, `:58318`–`:58335` | world setup, map and capture paths |
| `WorldSceneLayerTarget.cs:51/60`, `UIWorldGenDebug.cs:1297`, `Testing/StateSnapshot.cs:417` | draw, debug, test |

So it is **constant for the whole run**, which makes the inversion stabler than the sketch assumed —
it can be computed once rather than per tick. Do **not** assume `(0,0)`: `Main.cs:49335` sets
`screenPosition.Y` from `worldSurface` at world load, so read the value rather than hard-coding it.

Also confirmed: `screenHeight` is `public static int screenHeight = 864` (`Main.cs:1731`), and the
two `ForceForwardCursor` call sites (`Player.cs:32112`, `:32141`) are both inside gamepad branches,
inert headless.

**One check deliberately left to the runtime instead of more reading.** `PlayerInput.cs:918`
(`Main.mouseX = MouseX`) sits in `PlayerInput.UpdateInput()`, which should not run headless but has
not been proved not to. Rather than audit it, rely on the sketch's own proposal, which is the right
mechanism and subsumes every static audit above: **the probe asserts `tileTargetX`/`tileTargetY`
equal the intended tile at the scripted tick.** One line, and it fails loudly if any of this
reasoning is wrong.

**Verdict: option 1 is the design.** No new call site, the game's own clamps and `gravDir` branch
exercised as the game exercises them, and a single assertion covering the whole chain.

### The item prerequisite and the swing count, pinned

All of the execution session's citations verify: `ItemID.CopperPickaxe = 3509` (`ItemID.cs:8564`),
`selectedItem` is a read-only property over `selectedItemState.Selected` (`Player.cs:3835`) so
selection goes through `Select(int)` (`Player.cs:469`), and `HeldItem => inventory[selectedItem]`.
**Trap:** `CopperPickaxeOld = -13` also exists (`ItemID.cs:1520`). Use the named constant, never a
literal.

Copper pickaxe defaults (`Item.cs:31387`, `case 3509`): **`pick = 35`**, `useTime = 15`,
`useAnimation = 23`, `damage = 4`, `tileBoost = -1`.

**The swing count the acceptance needs is 3, on dirt.** Chased rather than guessed:

- `PickTile` breaks the tile when `hitTile.AddDamage(bufferIndex, damage) >= 100` (`Player.cs:54502`).
- `damage` comes from `PickTile_DetermineDamage` (`:54561`) → `GetPickaxeDamage` (`:54636`).
- For dirt (type 0) every special case in `GetPickaxeDamage` falls through — not dungeon, not
  58/25/117/203, not 85, not 48/232/clouds, not 226, not 107/221, not 108/222, not 111/223, not 211 —
  to `num += pickPower`. So **35 damage per swing**, and 35 + 35 + 35 = 105 ≥ 100.

Two assertions this makes necessary, both one line:

- **`Main.getGoodWorld == false`.** `PickTile_DetermineDamage` doubles damage in a "for the worthy"
  world (`:54569`), which would make it 2 swings and silently invalidate the count.
- **`WorldGen.CanKillTile(x, y)`** must hold, or `damage` is forced to 0 (`:54565`) and the probe
  would read a missed break as a logic failure.

**Cadence, which the sketch did not cover.** `useTime = 15` and `useAnimation = 23` mean one use per
15 ticks at best, so three breaks need **45+ ticks**. The script should therefore **hold
`controlUseItem` true across a span of ticks, not pulse it for one** — a single-tick write will set
the animation going and then be read as "nothing broke". Count real uses, as the sketch said, not
presses.

Unverified and correctly flagged: whether `SetDefaults` needs anything that only exists in a client.
It is server item code, so it probably does not, and the first call settles it. Leave it as the first
thing the implementation finds out rather than auditing it.

Not useful for unit 5: the wooden sword (ID 24) swings through the item path, not a projectile. Unit
5's reach needs `Projectile.NewProjectile` with an owner, as the sketch had it.

One more probe field, from the execution session: record **`HeldItem.type` at the scripted tick**, so
a wrong or unselected slot surfaces as a type mismatch rather than as a missed tile break. Four
failure modes — wrong slot, blocked aim, bad cadence, doubled damage — then each have their own
distinguishable signature instead of all reading as "nothing broke".
