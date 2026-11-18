# Plan: scripted player action

> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> The seam analysis behind every choice here is in `plans/07-tier0-pure-geometry.md`, sections
> "Scripted player action: seams verified", "Option 1 confirmed", and "The item prerequisite and the
> swing count, pinned". Read those; this brief does not repeat the derivations.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Why this is the next piece of work

Three things are blocked on one missing mechanism:

- **`swing_damage`** (batch 05 item 5) — needs a pick swinging at a tile.
- **Tier 0 unit 5** (`CheckAABBvLineCollision` lineWidth overload) — its ~20 `Projectile.cs` call
  sites are lance, melee and laser, all player-owned, and the scripted player fires nothing.
- **`DamageVar`'s luck branches** (batch 05 item 4) — currently blocked behind the rng drift *and*
  reachable only through a synthetic direct call. `Projectile.cs:12971` passes
  `Main.player[owner].luck` for any player-owned projectile, so this mechanism reaches them through
  the game's own path instead.

This is infrastructure, not a replacement. **Nothing is ported in this batch.** It ends when the
mechanism is proved to work and the three blockers are measurably unblocked.

## Two pieces, in this order

### Piece 1: item use and aim (unblocks `swing_damage`)

Build it in `csharp/server/PortDiag/` — `SyntheticPlayer.cs` and `Oracle.cs` — behind a new env flag,
**`ORACLE_INPUT=1`**, off by default.

**Setup, once, at tick 0, right after `SyntheticPlayer.Activate()` in `Oracle.Activity`:**

1. Assert `Main.myPlayer == 255`. The whole injection design rests on it: `ResetControls()`
   (`Player.cs:29306`) clears `controlUseItem`, and its only call site (`:24959`) is gated on
   `i == Main.myPlayer`. Fail loudly, do not warn.
2. Assert `Main.getGoodWorld == false`. It doubles pick damage (`Player.cs:54569`) and would change
   the swing count from 3 to 2.
3. `Main.player[0].inventory[0].SetDefaults(ItemID.CopperPickaxe)` — the named constant, never 3509
   as a literal, because `CopperPickaxeOld = -13` exists (`ItemID.cs:1520`). Slot 0 is already a
   non-null `Item` from the `Player` constructor.
4. `Main.player[0].selectedItemState.Select(0)`. `selectedItem` is a read-only property
   (`Player.cs:3835`), so it cannot be assigned.
5. Pick the target tile and assert `WorldGen.CanKillTile(x, y)`. Without it `damage` is forced to 0
   (`Player.cs:54565`) and a working injection looks like a logic failure.

**Per tick, in `Oracle.Activity`, immediately before `UpdatePlayers`:**

6. `Main.player[0].controlUseItem = true`, **held across a span of ticks, not pulsed**. `useTime = 15`
   and `useAnimation = 23` mean one use per 15 ticks at best, so three breaks need 45+ ticks. A
   one-tick write starts the animation and then reads as a failed injection.
7. Aim by **setting the inputs, not the output** — write `Main.mouseX`/`mouseY` so the game's own
   computation at `Player.cs:25584`–`:25585` lands on the target tile:
   `mouseX = round(16*tx + 8 - screenPosition.X)`, and for the `gravDir == -1f` branch
   `mouseY = round(screenPosition.Y + screenHeight - (16*ty + 8))`.
   The 8-pixel margin absorbs sub-pixel error. **Read `Main.screenPosition`; do not assume `(0,0)`**
   — `Main.cs:49335` sets its `Y` from `worldSurface` at world load. It is constant for the run (every
   live writer is on the draw path, which a headless server never runs), so compute once.
   Do **not** write `tileTargetX/Y` directly: `Player.Update` overwrites them unconditionally.

**Acceptance for piece 1** — all of these, separately stated:

- A probe asserts `tileTargetX`/`tileTargetY` equal the intended tile at the scripted tick. This one
  line covers every seam audit in `plans/07`, including writers nobody found.
- A probe records `HeldItem.type` at the scripted tick, so a wrong slot shows as a type mismatch
  rather than a missed break.
- **Real uses counted, not presses.**
- A dirt tile actually breaks, in **3 swings**, visible in the tile sub-hash.
- Four failure modes stay distinguishable: wrong slot, blocked aim, bad cadence, doubled damage.

### Piece 2: a player-owned projectile (unblocks unit 5 and item 4's luck)

`Projectile.NewProjectile`, the owner overload at `Projectile.cs:10806`, called from `Activity` at a
fixed tick, placed on a scripted NPC. That takes the `ownedBySomeone` branch at `Projectile.cs:12971`,
which calls `Main.DamageVar(num15, Main.player[owner].luck)`.

**Acceptance for piece 2:**

- A **coverage probe whose effect reaches a hashed field** (NPC life or projectile position) at the
  first scripted hit tick — not merely a call count.
- Geometry placed **away from exact ties** (rule 3 in `plans/05`), with a probe showing the branch is
  taken.
- Unit 5's call counter is **non-zero**, stated with the number.
- `DamageVar` is reached with non-zero luck through this path, with the call count.

## Rules for this batch

1. **Its own baseline.** The scripted items and projectiles change the recorded state, so everything
   is gated behind `ORACLE_INPUT=1` with its **own** baseline, exactly as `ORACLE_LUCK` was. The
   default baseline must stay byte identical to `oracle/mybase.txt` — verify that and state it.
2. **The rng-only rule applies**, with force: item use and projectile spawns both draw from
   `Main.rand`. An rng-only disagreement is repeated before it is read; a repeat that also disagrees
   is a failure; anything touching a hashed field is a failure at once.
3. **Determinism before anything else is believed.** Once the mechanism works, two 600-tick runs of
   the new configuration must be byte identical, `rng` included, before any acceptance number is
   reported.
4. Console and headless server only. **No game runs.**
5. No commits. Never from `server/`, `host/`, `pristine/`, `runtime/`, `oracle/`.
6. Reference runs use `-savedirectory /home/luis/.cache/ref-sandbox-1`. **Never `pkill -f`.**
   Real saves unchanged: world `36be1e8e59558b175afd4db6303424b8`.
7. **Stop and report rather than pressing on.** If `SetDefaults` turns out to need client state, or
   the aim inversion does not land on an exact tile, or the cadence will not hold — say so and stop.
   Any of those three is a redesign, not a debug.

## Do not

- Port anything. Not unit 5, not `swing_damage`, not the luck branches. This batch builds the
  mechanism and proves it; the ports are separate batches with their own acceptance.
- Reopen the rng drift hunt.
- Touch units 2 or 3 of Tier 0 — they are dead code.

## Report back

Per piece: which assertions passed, the probe values at the scripted tick (`tileTargetX/Y`,
`HeldItem.type`), real use count, swings to break and whether the tile broke, unit 5's call count,
`DamageVar` luck call count, the determinism result for the new configuration, and confirmation the
default baseline is unchanged. Name anything you could not reach and why. Say plainly if something is
uncertain rather than presenting it as settled — this will be independently re-run before it is
committed.

## Correction: the aim write is in the wrong place in the tick (2026-11-17)

Piece 1 stopped at the aim stop condition: 300 mismatches over 300 held ticks, 0 real uses, no
break, `tileTarget` pinned at the clamp corner `(5,5)` and `Main.mouse` at `(0,0)` every tick. The
`tileTargetX/Y` assertion caught it on the first run, which is what it was for.

**The cause is an ordering error in this brief, not a wrong seam.** `Oracle.Activity()` is called
from `Oracle.Tick()` (`csharp/server/PortDiag/Oracle.cs:74`, `Activity()` at `:98`), and `Oracle.Tick()`
is the **first statement of `DoUpdate`** (`Main.cs:17023`). `DoUpdate_HandleInput()` — which calls
`PlayerInput.UpdateInput()`, which calls `UpdateMainMouse()` (`PlayerInput.cs:904`, `:914`), which
copies the static `PlayerInput.MouseX` into `Main.mouseX` — is at `Main.cs:17350`, **327 lines
later**. So the brief's "immediately before `UpdatePlayers`" described somewhere `Activity` does not
run: every aim write happened at the top of the tick and was overwritten before `Player.Update` read
it. (`Main.cs:63069`'s `UpdateMainMouse` is in `DoDraw` and is irrelevant headless.)

My claim in `plans/07` that `PlayerInput.UpdateInput()` "should not run headless" was also wrong, and
I had explicitly left it to the runtime instead of auditing it. That was the right call for the wrong
reason: the assertion found it in one run, where reading would have cost longer and might have missed
it.

### The fix: move the write, do not redesign

**Add a second hook after the input phase**, mirroring what the client arm already does. `WIRING.md`
records, for the client trees: `DoUpdate_HandleInput()`, immediately after `PlayerInput.UpdateInput()`
→ `Terraria.PortDiag.Oracle.Input();`. Do the same in the server tree: a new `Oracle.Aim()` (or reuse
`Input()`) called immediately after `PlayerInput.UpdateInput()`, and move the `Main.mouseX`/`mouseY`
write there. `controlUseItem` can stay in `Activity`, since `ResetControls()` is gated off for slot 0.

Record the new call site in `csharp/WIRING.md` under the server tree.

**Do not take the `PlayerInput.MouseX` redesign.** It would probably work — `PlayerInput.cs:1414`
only assigns `MouseX` when `MouseInfo.X`/`Y`/scroll actually change, and headless `Mouse.GetState()`
is constant, so a write would persist after the first tick — but it is a workaround for a mistake in
this brief rather than a fix for it, and it reaches one level further into input code for no gain.
Keep it as the fallback if the hook does not hold.

### Two findings from the stopped run, both adopted

1. **Target tile.** The only dirt is 4 tiles down, past the ~3-tile reach, so grass was used. Grass
   has no case in `GetPickaxeDamage` and `tileNoFail` covers only 81/481/482, so it should take the
   same `num += pickPower` path as dirt — but **the 3-swing count is unverified for grass**. Do not
   assume it: **measure and report the swing count** rather than asserting 3, and state the tile type
   with it.
2. **Harness rule, now standing.** An oracle exception does not end the process: other server threads
   keep it alive, the launcher has already returned, and the survivor holds the port, so every later
   run binds to a taken port and records 0 ticks. **After any oracle exception, check for surviving
   `TerrariaServer.bin.x86_64` processes** and clear them with the sanctioned pattern
   (`ps -eo pid,args | awk '/Terraria\.bin\.x86_64/ && !/awk/ {print $1}' | xargs -r kill`), never
   `pkill -f`. This cost a sequence of silently empty runs.

Default baseline on the piece-1 build with the flag off: byte identical to `oracle/mybase.txt`,
498,143 calls, 0 mismatches. Sandbox world `af696f24`.

## Correction to the correction: there was no overwriter (2026-11-17)

The moved hook measured `Aim calls=0 writes=0` with `dedServ=True`. That settles it, and it
invalidates both of our diagnoses:

**`DoUpdate_HandleInput()` is unreachable on a dedicated server.** It sits at `Main.cs:17350`,
depth 3, inside `if (!dedServ)` at `Main.cs:17139`, in the block of client animation and F-key
handlers. So `PlayerInput.UpdateInput()` never runs headless, `UpdateMainMouse()` is never called
from the update path, and **nothing overwrites `Main.mouseX` during a server tick**.

- My `plans/07` claim that `PlayerInput.UpdateInput()` "should not run headless" was **right**.
- My `plans/08` ordering diagnosis — that `Activity` ran too early and the input phase wiped the
  write — was **wrong**. There is no input phase to wipe it.
- The execution session's attribution to `UpdateMainMouse` was also wrong: it was inferred from the
  symptom, not measured.
- The hook I asked for is at a site that never executes, which is exactly what `calls=0` reports.

**So the original failure was not an overwrite: the aim write never happened.** `Main.mouseX` is `0`
by default, `Player.Update` (`:25584`) computes `tileTargetX = (0 + screenPosition.X)/16` → `0`, and
`:25600` clamps it to `5`. The observed `tileTarget=(5,5)` and `Main.mouse=(0,0)` are precisely the
signature of **no write at all**, not of a write that was reverted. Had `Activity` written
`mouseX = 16*2092 + 8 = 33480`, `tileTargetX` would have read `2092`.

### What to do

**Move the write back into `Oracle.Activity`** — it is reachable, it runs before `UpdatePlayers`, and
nothing headless overwrites it. Then instrument `Activity` itself to find why it produced nothing:

1. A counter incremented **at the aim block**, plus the computed `mouseX`/`mouseY` values, printed at
   exit. If the counter is 0, the block is not being reached — look for an early `return` in
   `Activity` above it, or the `ORACLE_INPUT` gate evaluating false.
2. If the counter is non-zero but `tileTarget` is still `(5,5)`, print `Main.mouseX` immediately
   after the write **and** immediately before `UpdatePlayers`, which brackets any remaining writer.
3. Confirm the write targets player index **0**, the same slot `SyntheticPlayer` activates.

Remove the unreachable `DoUpdate_HandleInput` hook and do not record it in `WIRING.md`.

**Lesson, worth more than the bug.** Three diagnoses were offered from reading — two by me, one by
the session — and all three were wrong. One counter settled it. For a question of the form "does this
code run", instrument first and read second; reading produced a confident wrong answer three times in
a row here.

## Resolved: the overwriter is `SetZoom_Unscaled` (2026-11-17)

The bracket probe settled it, and it corrects my previous section. Measured:

    aim writes=300  last mouse=33480,3784  read back=33480,3784
    bracket pre-UpdatePlayers:  n=300 nonzero=0 last mouseX=0
    bracket pre-Player.Update:  n=300 nonzero=0 last mouseX=0

So the write in `Activity` **did** happen and read back correctly, and `Main.mouseX` was 0 again by
the time the player updated. There *is* an overwriter after all — my "Correction to the correction"
above was wrong to conclude there was none; I over-generalised from `Aim calls=0`, which only showed
that one unreachable hook site never ran.

**The overwriter is `PlayerInput.SetZoom_Unscaled()` at `Main.cs:17067`.** Verified independently:
it is at tab depth 2 with no enclosing `if` above it in `DoUpdate`'s body, so it runs unconditionally
on the server, 44 lines after `Oracle.Tick()` at `:17023`. Its body (`PlayerInput.cs:2541`) restores
`Main.lastMouseX/Y`, `Main.mouseX/Y`, `Main.screenWidth` and `Main.screenHeight` from `_original*`
caches, all 0 or default headless.

**Fix: hook immediately after `:17067`**, with the aim write in an `Oracle.Aim()`. Recorded in
`csharp/WIRING.md` as a server call site.

### Consequence that is easy to miss

`SetZoom_Unscaled` also restores `Main.screenHeight`. The `gravDir == -1f` branch of the inversion
uses `screenHeight`, so the write must **read `Main.screenHeight` at write time** rather than assume
the 864 default — after the restore it is whatever `_originalScreenHeight` holds.

### Residual sites, if the assertion still fails

Two further pairs write the mouse before the player update, both gated on UI conditions that should
be false headless. Check these before looking anywhere else:

| Lines | Gate |
|---|---|
| `:17233`, `:17235` (`SetZoom_UI`, `SetZoom_Unscaled`) | inside `if (!dedServ)` (`:17139`) — inert |
| `:17618`, `:17630` (`SetZoom_UI`, `SetZoom_World`) | `if (PipsUseGrid)` (`:17613`) |
| `:17637`, `:17651` (`SetZoom_UI`, `SetZoom_World`) | `if (LocalPlayer.chest != -1 && …)` (`:17632`) |
| `:18577`, `:18580` | inside `DoUpdate_HandleInput` — unreachable headless |

The `tileTargetX/Y` assertion covers all of them; this table is only so the search is ordered rather
than open.

## Resolved: "hold, not pulse" was wrong — the gate needs a release edge (2026-11-17)

Aim now works (`tileTarget=2092,236` on all 300 held ticks, 0 mismatches), and `itemAnimation`
stayed 0 because **holding `controlUseItem` true can never start a swing**. My cadence instruction
was backwards. The two lines that settle it:

- **The gate**, `Player.cs:43150`:
  `if (controlUseItem && releaseUseItem && itemAnimation == 0 && item.useStyle != 0 && !selectedItemState.HasBufferedChange)`
  — it is the only path to `ItemCheck_StartActualUse` (`:43201`, via `if (!flag4 & flag2)` at
  `:43199`), which is the only caller of `ItemCheck_StartActualUse` in the file.
- **The latch**, `Player.cs:43246`, further down the same `ItemCheck`:
  `releaseUseItem = !controlUseItem;`

So while `controlUseItem` is held true, `releaseUseItem` is driven **false every tick**. It starts
false by default, so the gate fails on the first tick and can never pass afterwards. `releaseUseItem`
is the fresh-press edge, and a hold destroys it. `Player.cs:17540`
(`controlUseItem = (releaseUseItem = true)`) shows the pair being set together on a real press.

### The fix: pulse with a release gap

The script must release before each swing:

1. One tick with `controlUseItem = false`. `:43246` then sets `releaseUseItem = true`.
2. Next tick `controlUseItem = true`. The gate sees both true with `itemAnimation == 0`, and
   `ItemCheck_StartActualUse` runs. `:43246` immediately latches `releaseUseItem` back to false.
3. The swing occupies `useAnimation = 23` ticks, so the cycle must be **at least 24 ticks** long.

A period of 30 with the "off" tick at `tick % 30 == 0` gives margin. Three breaks then need ~90
ticks, not 45 — **so the 45-tick figure in this brief is also wrong**; budget 120 and measure.

Do not rely on `autoReuse` (`Item.cs:187`; set in some `SetDefaults1` branches, and
`Player.cs:53613`/`:53647` set `releaseUseItem = true` on paths that may be the autoReuse ones).
The explicit release cycle does not depend on it, so use that and leave autoReuse unexamined.

### Scoreboard of this episode, since it is the useful part

Five diagnoses by reading, four wrong: the mouse overwriter (wrong twice — mine and the session's),
"no overwriter at all" (mine, wrong), "`DoUpdate_HandleInput` is unconditional" (the session's,
wrong), and the hold-not-pulse cadence (mine, wrong). Every correct answer came from a counter or a
bracket probe. **For "does this run" and "why didn't this fire", instrument first and read second.**
The reading was not useless — it generated the candidates — but it was never the evidence.

## Decision: mining is client-authoritative — call `PickTile` directly (2026-11-17)

Piece 1's machinery works. Measured: aim correct on every held tick (0 mismatches), the pulse passes
all five gate terms on 386/386 on-ticks, and with the attempt seam set,
`ItemCheck_StartActualUse` runs 19 times with `itemAnimation = 23` each. The tile still never
breaks, because `PickTile` is called 0 times.

**Cause, and it is structural.** `ItemCheck_UseMiningTools` is reached only from
`ItemCheck_OwnerOnlyCode`, whose call site (`Player.cs:43754`) is gated on `whoAmI == Main.myPlayer`.
On a dedicated server `Main.myPlayer == 255`, so slot 0 is never the owner. This is the same shape as
`lastItemUseAttemptSuccess` (`Player.cs:43173`, written only by the local branch and the network
decoder at `MessageBuffer.cs:1052`): **a dedicated server does not decide player actions — the
client decides and the server is told.**

It is not a gap that a cleverer route closes. Of the live `PickTile` callers, `Projectile.cs:39482`
(`AI_204_Digtoise`) sits behind `if (owner != Main.myPlayer)` at `:39453`, and `Mount.cs:3115` is
mount code with the same ownership premise. Mining is owner-authoritative essentially everywhere.

### Rejected: changing `Main.myPlayer`

Giving slot 0 ownership means setting `Main.myPlayer = 0`. **Do not.** It would switch on every
`whoAmI == Main.myPlayer` branch across `Player.Update` and `ItemCheck` at once — including
`ResetControls()` (`Player.cs:24959`), which this injection design depends on *not* running — and a
large amount of other client-only code nobody has enumerated. That is precisely the kind of broad,
unenumerable behavioural change this project has spent days avoiding, and it would make the scripted
configuration incomparable to the recorded baseline in ways no probe could bound.

### Adopted: call `PickTile` directly, and re-scope what piece 1 proves

The mining arithmetic `swing_damage` needs is `GetPickaxeDamage` (`Player.cs:54636`) plus the
`hitTile.AddDamage(...) >= 100` threshold (`:54502`). A direct
`Main.player[0].PickTile(x, y, item.pick)` from the scripted driver reaches all of it with **real
tile state, real `HitTile` accumulation and a real `KillTile`** — genuine in-situ coverage for the
unit that is actually going to be ported. `PickTile` is `public` (`:54489`).

**The honest downgrade, recorded rather than glossed:** this is *"the mining path is driven with
real tile state"*, not *"a player swings and breaks a tile"*. The input-to-mining integration is
**not** covered, and on a dedicated server it cannot be, because that integration lives in the
client. Anything verified through this path inherits that limit, and the limit belongs in `STEPS.md`
beside the unit when it is ported.

### What this means for the batch

My scoping of piece 1 was wrong: I made "a tile breaks via scripted input" the acceptance, when what
the blocked work actually needs is the mining arithmetic reached with real state. Neither blocked
item required the input machinery:

- **`swing_damage`** needs `PickTile` reached — a direct call does it.
- **Tier 0 unit 5** needs a player-owned projectile — `Projectile.NewProjectile` is a direct call and
  is not owner-gated. **Piece 2 is unaffected by any of this** and should proceed.

Keep the input machinery: it is built, it works, it produces a real `itemAnimation` and a realistic
use cadence, and it is the only honest way to exercise the item path at all headless. But the batch
is no longer gated on it.

## Open: the grass "break" in 2 calls is unexplained

Piece 1 reduced form passed everything else — two `ORACLE_INPUT=1` runs byte identical including
`rng`, default still byte identical to `mybase`, aim and held-item 0 mismatches, 19
`StartActualUse` calls at `itemAnimation = 23`. One number does not add up and must not be recorded
as a swing count until it does.

**Measured: grass (2092,236) "broke" in 2 direct `PickTile` calls. The arithmetic says 3, and the
transform path says it should never break this way at all.**

- `GetPickaxeDamage` gives grass the default `num += pickPower` = **35**, so two calls reach 70,
  below the `>= 100` threshold in `PickTile` (`Player.cs:54502`).
- `DoesPickTargetTransformOnKill` (`Player.cs:54827`) lists **`tileTarget.type == 2`** — grass —
  among the transforming types. When the cumulative damage would reach 100 it returns true, and
  `PickTile_DetermineDamage` then sets `damage = 0` (`:54573`). So the `>= 100` branch should not be
  taken for grass at all.

**Most likely explanation: what was observed is the grass → dirt transform, not a tile removal.** A
type change alters the tile sub-hash exactly as a break does, so `ht` cannot tell them apart.

**Required before the number is used:** per call, record the tile `type` before and after and the
value `hitTile.AddDamage` returns. If the type goes 2 → 0 with the tile still active, it transformed.
Then either pick a non-transforming tile (plain dirt, type 0, if a reachable one exists) and
re-measure, or state the acceptance in terms of the transform and say so explicitly.

This is the project's own rule applied to our own result: an unexplained number is not evidence, and
"2 instead of 3" is exactly the kind of discrepancy that has twice turned out to be the interesting
thing.

## Grass: recorded as "transform then break" (2026-11-17)

Measured per call: tick 151, type **2 (grass) active → type 0 (dirt) active** — a transform; tick
181, type **0 active → inactive** — the dirt broke. So "2 swings" was one grass transform followed
by one dirt break, exactly as `DoesPickTargetTransformOnKill` (`Player.cs:54827`, which lists type 2)
predicts. The grass swing count is **withdrawn**; it was never a swing count.

**Acceptance is recorded as the transform sequence**, not as a swing count, and the 3-swing dirt
figure stays explicitly **derived, not measured** — there is no reachable plain dirt tile in the
current window. Anyone porting `swing_damage` must measure it rather than cite the 3.

## Piece 2: `NewProjectile` refuses, but it is not the server's own seam

`Projectile.cs:10871`: `bool num = Main.netMode == 0 || Owner == Main.myPlayer;` followed by an
`Invariant.Assert` and `if (!num) return 1000;`. On the dedicated server `netMode == 2` and
`myPlayer == 255`, so any owner other than 255 is refused — and owner 255 is not slot 0, so the
owned branch at `Projectile.cs:12971` stays unreachable. Measured: `NewProjectile` returned 1000 and
the NPC's life never moved.

**This is not yet a wall, because `NewProjectile` is the client-side helper.** The server's own path
for a player-owned projectile is the one it uses when a client tells it one exists:
`MessageBuffer.cs:1733` calls **`Projectile.NewProjectileSetup(key)`** directly and then assigns the
fields from the packet. `NewProjectile` does the same thing immediately after its gate
(`NewProjectileSetup()`, `SetDefaults(Type)`, then `position`, `owner`, `velocity`) — the gate is a
client-side guard, not part of construction.

So the correct move is the one already taken for `lastItemUseAttemptSuccess`: **occupy the seam the
packet occupies.** Build the projectile through `NewProjectileSetup` plus the field assignments
`MessageBuffer` makes, rather than through `NewProjectile`. That is the server's designed route for
a player-owned projectile, not a bypass of a safety check.

**Try this before closing piece 2.** If it also fails, close as blocked with the evidence.

**The same downgrade applies and must be stated:** this emulates the client's decision that a
projectile exists. It does not cover client-to-server integration, and headless it cannot.

## The oracle's structural limit, for `STEPS.md`

Three independent probes in this batch found the same thing:

| Player action | Gate | Where |
|---|---|---|
| Item use succeeds | `flag2 &= lastItemUseAttemptSuccess` | `Player.cs:43173`; written only by the local branch and `MessageBuffer.cs:1052` |
| Mining | `ItemCheck_OwnerOnlyCode` behind `whoAmI == Main.myPlayer` | `Player.cs:43754` |
| Player-owned projectile | `Main.netMode == 0 \|\| Owner == Main.myPlayer` | `Projectile.cs:10871` |

**A dedicated server does not decide player actions. The client decides and the server is told.**

This bounds what the headless oracle can verify in situ: any player-driven behaviour is reachable
only by writing the value a client would have sent. Each such write is sound — it is the server's
own entry point — but each one moves a little coverage from "integration" to "arithmetic with real
state", and that must be recorded per unit rather than averaged away.

The architecturally clean long-term answer, if player-driven coverage ever has to be real, is to
drive the oracle through **`MessageBuffer` with synthetic packets** instead of through input: that is
the interface the server is actually built to accept decisions on. It is a substantial piece of work
and a separate decision, not part of this batch.

## Piece 2: closed as blocked — the damage path is owner-gated (2026-11-17)

The `MessageBuffer` route worked for **construction**: `NewProjectileSetup(default(ProjectileKey))`
plus `SetDefaults`, field assignments and `FinalizeProjectile` produces a live projectile in slot 0
with `owner = 0`, active from tick 401 to 429. (An earlier report of owner 255 was a misread of the
exit report, taken after the projectile had died.) So the gate at `Projectile.cs:10871` is indeed a
client-side guard in front of construction, and it can be legitimately bypassed.

**But the projectile can never hit.** `Projectile.Damage()` (`:12503`) runs the whole PvE path
inside `if (owner == Main.myPlayer)`:

    if (owner == Main.myPlayer)
    {
        float projectileSpecificDamageMultiplier = Damage_GetProjectileSpecificDamageMultiplier();
        Damage_PVE(projRectangle, projectileSpecificDamageMultiplier);
        Damage_PVP(projRectangle, projectileSpecificDamageMultiplier);

On a dedicated server `Main.myPlayer == 255`, so a projectile with `owner = 0` never enters
`Damage_PVE`, and `Projectile.cs:12971` — the `ownedBySomeone` call to
`Main.DamageVar(num15, Main.player[owner].luck)` — is inside that path. The dilemma is closed in both
directions: **owner 0 never deals damage; owner 255 deals damage but is not player-owned**, so the
luck branch is unreachable either way.

This is the **fourth** instance of the same fact, and the decisive one for this batch.

### Consequences, which reach past this batch

- **Piece 2 is blocked**, structurally. Not for want of an isolation run.
- **Tier 0 unit 5** (`CheckAABBvLineCollision` lineWidth overload) is reachable in situ only through
  `Projectile.cs` lance/melee/laser hit paths, all inside `Damage_PVE`. So it is **unreachable on
  this oracle** — the same class of gap as lighting. With units 2 and 3 dead code and unit 6
  portal-gun only, **Tier 0 has no unit with in-situ coverage.**
- **`DamageVar`'s luck branches** cannot be reached through the game's own path on this oracle. Item
  4 stays blocked, and the `ORACLE_LUCK` direct call remains the only route — which was always the
  weaker evidence.

### What piece 1 still delivers

Not nothing: the mining arithmetic (`GetPickaxeDamage`, `HitTile.AddDamage`, `KillTile`) is now
driven with real tile state and is deterministic across runs, which is what `swing_damage` needs.
The item path runs for real (19 `StartActualUse` calls at `itemAnimation = 23`). The default
baseline is untouched throughout.
