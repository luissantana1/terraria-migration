# Steps

One row per replaced unit, plus the groundwork steps. Status: `not started`, `in progress`,
`blocked`, `passed`, `reverted`.

> **2026-12-03:** this table stops on 2026-11-28. Later steps are recorded in `plans/` (58-64), with the platform steps'
> status in `PLATFORM_ARCHITECTURE.md` §11; see LOG.md "2026-12-03: where the record continues".

## Groundwork

| Step | Name | Status | Date | Log |
|---|---|---|---|---|
| A | Migration host tree | **passed** | 2026-11-16 | [LOG](LOG.md#step-a-the-migration-host) |
| B | Stock-behaviour baseline | **PASSED** — host == stock over 600 idle ticks | 2026-11-16 | [LOG](LOG.md#step-b-concluded-the-host-behaves-like-stock) |
| 0 / C | Determinism and the oracle | **PASSED (headless)** — 600 ticks identical, mutation-tested | 2026-11-16 | [LOG](LOG.md#step-c-the-per-tick-oracle-and-run-control) |
| 1 | Hook path works | **passed**, caveat closed by Step B | 2026-11-16 | [LOG](LOG.md#step-1-hook-path-works-inherited) |
| 2 / D | Rust library loads under Mono | **PASSED** — `trs_add(2,3)=5` under Mono, oracle unchanged | 2026-11-16 | [LOG](LOG.md#step-2--d-rust-library-loads-under-mono--passed) |

### Step C status

- [x] Per-tick hash: `Terraria/PortDiag/Oracle.cs`, `ORACLE_HASH` / `ORACLE_TICKS` / `ORACLE_RECT`,
      in **both** trees (not in the `REF_*` hook — that exists in only one arm).
- [x] Run control: `ORACLE_TICKS` exits 0; `tools/run-oracle.sh` stages, runs, stops, re-checks the
      save md5s.
- [x] RNG census (90 constructions; 7 guarded `Main.rand` reassignments, all null-guards).
- [x] **Pass criterion for an idle run: two 600-tick runs identical**, 599 distinct hashes each,
      confirmed by `trace_compare.py` unmodified (exit 0).
- [x] `ORACLE_WORLD` + `ORACLE_NOPAUSE` in `Oracle.cs`: both arms enter the world the same way, with
      every `REF_*` unset. Step B A/B now **passes**.
- [x] Input log: `ORACLE_INPUT_RECORD` / `ORACLE_INPUT_REPLAY`, wired in both trees, validated with
      a synthesised walk-and-jump log that genuinely moves the player.
- [x] RNG pinning in `Oracle.cs` for both arms (the hook's pinning needs `REF_WORLD`, which the A/B
      leaves unset).
- [x] ~~The gate FAILS under input on the **client**: identical for 403 ticks, diverges at 404 in NPC
      state while the player stays exact.~~ **Superseded**: the client was abandoned for the headless
      server, where the gate passes. Kept as history, not as outstanding work.
- [x] **Root cause found and proved**: the draw path consumes the same `Main.rand` as the
      simulation (~11 numbers per frame against the update path's ~9), and the draw rate is set by
      window focus, which `Main.cs:17141` folds into `IsFixedTimeStep` (
      recomputed every update). Not fixable from inside the game — six attempts logged.
- [x] **Headless oracle built and PASSING**: `server/`, `tools/build-server.sh`,
      `tools/run-oracle-server.sh`, a server-specific `Oracle.cs`. Two 600-tick runs byte
      identical, `rng` cursor included.
- [x] **Made sensitive**: scripted activity (NPC spawns, tile breaking, liquid, strikes) takes the
      run from 224 to **599 of 599** ticks changing state, determinism intact.
- [x] **Mutation-tested**: `CalculateDamageNPCsTake` 0.5 -> 0.45 is caught at tick 120, the exact
      first strike; revert reproduces the baseline byte for byte.
- [x] **Residual closed**: `Main.ResetWindCounter` seeds `windCounter` from a GUID-seeded
      `FastRandom`, firing a `Main.rand`-consuming wind roll on a different tick each run. Counters
      pinned; five 600-tick runs now byte identical, `rng` included.
- [x] ~~Player-gated behaviour is unexercised.~~ **Closed**: the synthetic player reaches
      `Player.Hurt` and, through projectile ownership, `DamageVar`. Still unreached: **player
      input**, so `swing_damage` cannot be verified; and `DamageVar`'s **luck branches**, since the
      scripted player has no luck.
- [x] ~~Lock the clock.~~ **Moot on the server**: there is no draw path, so there is no draw-to-update
      ratio to pin. It was a client problem and the client is not the oracle.
- [x] Open RNG instances from the census: the one that mattered was the GUID-seeded wind counter
      (see above). The rest are client-side visual generators with no draw path to reach them.
- [x] Step B A/B: host with probes off vs baseline, identical on all 600 ticks (`hf` excepted).
- [x] Understood and fixed: a world cannot load before `Main.instance.TilesRenderer` exists, because
      `clearWorld()` calls `ClearCachedTileDraws()`. Gated on the renderers; zero retries now.

### Traps worth knowing

- `REF_WORLD` is a **path**, not a world name (`Main.cs:63370` → `:64002`).
- A world cannot be loaded until `Main.instance.TilesRenderer` exists; `menuMode == 0` is far too
  early. The failure is swallowed on a thread-pool thread — read `WorldFile.LastThrownLoadException`
  rather than guessing.
- Terraria **pauses when unfocused**; a run launched behind another window records one frozen state
  for every tick. `REF_IGNORE_FOCUS=1` (host only, so far).
- Tile `frameX`/`frameY` are presentation and intermittently nondeterministic; they are emitted as
  `hf=` but not hashed.

### Step D, as built

- [x] `runtime/TerrariaServer.exe.config` carries the Mono `<dllmap>` from `terraria_rs` to the
      cargo output path, so `cargo build --release` takes effect with no copying. **Not** in
      `runtime/lib64`, which is a symlink into the live Steam install.
- [x] `DllImport` plus a startup `trs_abi_version() == 1` assertion, in
      `csharp/server/PortDiag/Rust.cs`.
- [x] Passed: `trs_add(2, 3) = 5` under Mono, oracle byte identical, clean exit.

## Replacements

| Unit | Step | Status | Date | Log |
|---|---|---|---|---|
| `Main.CalculateDamageNPCsTake` | 3 / E | **PASSED** — 24 calls, 0 mismatches; live run identical | 2026-11-16 | [LOG](LOG.md#step-3--e-calculatedamagenpcstake--passed) |
| `Main.CalculateDamagePlayersTake` | 3 / F | **PASSED as arithmetic** — 121,203-call sweep, 0 mismatches; mutation caught (25,823); live identical. **Integration unverified**: no player ever reaches `Player.Hurt` | 2026-11-16 | [LOG](LOG.md#step-3--f-calculatedamageplayerstake--passed-arithmetic-only) |
| `NPC.StrikeNPC_Inner` knockback block | 3 / G | **PASSED** — in-situ: 24 calls, 0 mismatches, reached branch mutation caught 24/24, live byte identical. **Arithmetic for every branch: knockback sweep, 224,640 calls, 0 mismatches; each of 16 previously-unreached branches caught by a mutation; gate probe 30 checks.** Integration for the unreached branches comes from the sweep, not the run. | 2026-11-16 | [LOG](LOG.md#step-3--g-npc-knockback--passed-one-branch-in-situ) |
| Synthetic player (infrastructure) | — | **Built** — scripted player in slot 0, scripted hits every 40 ticks from 130. Reaches `CalculateDamagePlayersTake` (12 in-situ calls); live mutant diverges at tick 130. Default baseline changed; `SYNTH_PLAYER=0` reproduces the old one | 2026-11-16 | [LOG](LOG.md#synthetic-player-a-scripted-player-in-the-headless-oracle) |
| **Still unreached, do not rediscover** | — | **Player input**: no swing or pick input, so `swing_damage` stays unverifiable. **Spawning under the active player**: exercised by the recorded run but not measured; new coverage nobody is checking. | 2026-11-16 | [LOG](LOG.md#rule-a-surviving-mutation-is-not-evidence-of-unreachable-code) |

## Candidate units for Step 3, in the order they should be attempted

Ordered by **safety**, not by cost — the goal is completeness, and `reports/profiling/` shows the
hot paths are the RNG-heaviest and therefore the least safe starting points (the projectile × NPC
hit path makes ~75 `Main.rand` calls; fighter AI ~97).

Each already exists, pure and trace-verified, in the engine. Paths are in
`../terraria-port/engine/`.

| Order | C# unit | Engine donor | Why it is safe |
|---|---|---|---|
| ~~1~~ | ~~`Main.CalculateDamageNPCsTake`~~ | **DONE + retrofitted** | Migrated 2026-11-16 on 24 in-situ calls; retrofit sweep added the same day, 126,721 calls, 0 mismatches |
| ~~2~~ | ~~`Main.CalculateDamagePlayersTake`~~ | **DONE, arithmetic only** | Zero oracle coverage: verified by an input sweep, not by the run. Integration is deferred to the synthetic player — see [plans/02](plans/02-player-damage-taken.md) |
| ~~3~~ | ~~`NPC` knockback (`NPC.cs:82381`)~~ | **DONE** | Migrated and verified 2026-11-16. One branch in situ, the rest by a 224,640-call sweep — see [plans/03](plans/03-npc-knockback.md) |
| 4 | `Main.DamageVar` **core** | `damage_var_roll` (`:437`) | **PASSED (core)** — in situ: 2 scale and 2 round calls, 0 mismatches; sweep 12,555 scale and 12,956 round calls, 0 mismatches; `rng` identical live. **Luck branches verified by a scripted direct call; the game's own projectile path is unreachable on this oracle** (`Projectile.cs:12971` sits in `Damage_PVE`, gated on `owner == Main.myPlayer`). `ORACLE_LUCK=1` (24 hits at 20-tick spacing, 600 ticks): two runs byte-identical including `rng` (0 repeats needed); every row L1 to L11 reached (scripted hits: L1 1, L2 23, L3 2, L4 7, L5 2, L6 5, L7 1, L8 9, L9 4, L10 5, L11 4); expected vs measured rng draws match on all 24 calls; `RUST_LIVE=1` identical; default configuration identical to `mybase.txt`. Mutations: the `num2 > num` to `>=` flip is a legitimate equivalent mutant (the assignment writes the same value when equal; same category as unit 5 M01/M02), visible only through the L5/L6 counters; the `num3 < num` to `<=` flip is a legitimate equivalent mutant (at `num3 == num` the assignment writes the same value; same category as L5 and unit 5 M01/M02), visible through neither state nor counters beyond L9 hits. The L3/L4 and L7/L8 roll inversions are caught by the state hash; the Rust scale mutation is caught by the shadow gate (12,163 mismatches, C# live). See [LOG](LOG.md#damagevar-luck-branches-plans11-2026-11-17) |
| 5 | `NPC.ScaleStats` | `scaled_stats` + `sample_curve` (`crates/sim/src/npcs.rs:588`, `:557`) | **DEFERRED to Step 5, by decision 2026-11-17.** Not a Step 3 unit: it mutates NPC fields, reads `Main` statics, and its bulk is a 330-line per-type switch. A sweep over 523 NPC types would compare our copy of the table against itself and agree regardless of correctness, so it cannot be verified the way arithmetic can. Belongs with the NPC subsystem when its state moves into native memory; porting it now means porting it twice. The one genuinely pure piece inside it, `GameDifficultyData.Sample` (linear interpolation, ~5,000 calls a run, donor `sample_curve`), is the natural first unit when that step comes. Census: [LOG](LOG.md) |
| 6 | pick power / tile hardness. | `swing_damage` (`crates/sim/src/tiles.rs:205`) | **UNBLOCKED, with a stated limit.** The mining path is now driven with real tile state via a direct `Player.PickTile` (batch 08 piece 1), deterministic across runs. Input-to-mining integration is **not** covered and cannot be headless — see "The oracle's structural limit" below. Port against that limit, and **measure** the dirt swing count rather than citing the derived 3 |

Excluded by the guide's "no global state, no RNG" rule: anything touching `Main.rand` (which
`WorldGen.genRand` aliases), anything reading `Main` statics, anything that writes a `Tile`.

## The rng drift: a known intermittent

Closed 2026-11-17 without a mechanism. Signature: `rng` differs while the state hash and every other
recorded field are identical, on that tick and after. Rate 1 in 16 in the luck configuration, 0 in
22 in the default. Proved *not* to be output volume (3/3 clean with a per-tick write) and *not*
general timing pressure (4/4 clean under eight busy loops). It has never altered a hashed value.

**Standing rule.** An rng-only disagreement is **repeated before it is read**. Repeat matches → it
was this intermittent, comparison stands. Repeat disagrees → failure, diagnose it. Any disagreement
touching a hashed field is a failure immediately and is never repeated away.

Accepted exposure: if this is general oracle drift, an `rng` match is weaker evidence than this
project has been treating it as. Mitigated by every replacement also carrying a value sweep, which
does not depend on the cursor. Full reasoning in [LOG](LOG.md#batch-05-the-rng-drift-closed-as-a-known-intermittent).

## Step 4: scoped, with a blocker to measure first

[plans/06](plans/06-step-4-scope.md), written 2026-11-17.

- **Lighting is out.** `Lighting.AddLight` (`Lighting.cs:161`) is gated on `Main.netMode != 2`; the
  oracle is a dedicated server, so lighting never executes on it. The guide's own Step 4 candidate
  cannot be verified in situ by any oracle this project has.
- **Screen for every Step 4 candidate: does it run at `netMode == 2`?** Most draw-adjacent systems
  do not.
- **Recommended subject: `Collision`** (4,629 lines, no `Main`/tile writes outside the excluded
  set). Split three ways in the plan: a pure-geometry Tier 0 that is really Step 3 work (the pure
  tier is **not** exhausted — six genuinely pure methods remain), a read-only Tier 1 over tile rects,
  and an excluded Tier 2 that mutates or takes a C# delegate.
- **First piece of work is a measurement, not a port**: per-call copy cost for `SolidCollision`
  against the cost of the check itself. Step 4's pass criteria make copy cost a blocker, and a 2×3
  tile window with almost no arithmetic may well cost more to flatten than to compute. If so,
  `Collision` is Step 5 work and Step 4 has no viable subject on a headless oracle.

## In-game gate: PASSED, 2026-11-17

Operator played the client with `RUST_LIVE=1`. **85 calls, 0 mismatches**, all four replacements
non-zero: `npc_damage` 16, `players_damage` 7, `knockback` 16, `damage_var_scale` 23,
`damage_var_round` 23. Bridge up (`abi 1`), real saves unchanged, counts captured on window close via
the `ProcessExit` hook. Tier 0 counters read 0 because the client carries no `Collision.cs` edits —
not evidence about their reachability. [LOG](LOG.md#in-game-play-test-rust_live-passed)

## Step 4 has no viable subject on this oracle — go to Step 5

Concluded 2026-11-18, on architecture rather than timing. Two candidates, both ruled out:

- **Lighting** fails the `netMode == 2` screen: `Lighting.AddLight` (`Lighting.cs:161`) is a no-op on
  a dedicated server, so the lighting engine never runs on the oracle and could never be verified in
  situ. [plans/06](plans/06-step-4-scope.md)
- **`Collision`** fails the boundary test. The copy-cost measurement
  ([plans/12](plans/12-step4-copy-cost.md)) came out a **wash** — (b)+(c-floor) at or just above (a),
  inside 1.7× between-pass noise — and, more to the point, the **absolute cost is 0.17 ms per 600
  ticks**, which makes the guide's ratio criterion a test on a quantity too small to decide anything.

The decision therefore rests on **how much work actually crosses**, and the answer is: almost none.

| Formulation | What moves to Rust | What stays in C# |
|---|---|---|
| 1. Flatten a window buffer, as measured | the geometry comparison, and only for solid tiles | all tile access, the null test, `inActive()`, `active()`, `type`, and the `tileSolid`/`tileSolidTop` lookups |
| 2. Raw `type` plus native rule tables set up once | the two rule lookups and the geometry | tile access and the flag reads, per tile. Gain over (1) is two array reads per solid tile, and it adds the `ScaleStats` objection — native tables must be verified once against the C# arrays over the full type range |
| 3. The whole of `SolidCollision` over a **native tile grid** | most of the per-tile work, **and the early exit itself** | — |

**Only formulation 3 moves meaningful work, and formulation 3 is Step 5.** Under 1 and 2 the
expensive part — `Tile` object access through `Main.tile[,]`, which is a 2D array of *references*
(`Tile.cs:8`, `Main.cs:1691`) — stays in C# whatever the timing says.

**So Step 4 is closed as having no subject here, and the next step is Step 5 with the tile grid** —
which is also what the guide recommends, preferring tile-based subsystems over projectiles and NPCs.

### A second-order finding worth keeping

The copy-cost mix was unrepresentative in a specific way: **the early exit fired 0 times in 829
calls**, because the scripted player never actually collides. So the oracle's structural limit now
bites **performance measurement** as well as correctness — the synthetic player cannot produce a
representative call mix any more than it can produce a player action. Same wall, new face. A realistic
mix would need a human play-test with the recorder in the client arm; it is **not needed for this
decision**, since the boundary analysis settles it without timing.

## The oracle's structural limit: a server does not decide player actions

Established 2026-11-17 by four independent probes in the scripted-player batch
([plans/08](plans/08-scripted-player-action.md), [LOG](LOG.md)). This is a property of the oracle,
not a bug, and it should not be rediscovered a fifth time.

| Player action | Gate | Where |
|---|---|---|
| Item use succeeds | `flag2 &= lastItemUseAttemptSuccess` | `Player.cs:43173`; written only by the local branch and `MessageBuffer.cs:1052` |
| Mining | `ItemCheck_OwnerOnlyCode` behind `whoAmI == Main.myPlayer` | `Player.cs:43754` |
| Projectile creation | `Main.netMode == 0 \|\| Owner == Main.myPlayer` | `Projectile.cs:10871` — a client-side guard in front of construction; `NewProjectileSetup` bypasses it legitimately, as `MessageBuffer.cs:1733` does |
| Projectile **damage** | `if (owner == Main.myPlayer)` around `Damage_PVE` | `Projectile.cs:12521` — **not** bypassable: owner 0 never deals damage, owner 255 is not player-owned |

**A dedicated server does not decide player actions. The client decides and the server is told.**

Consequences now in force:

- **Player-driven behaviour is reachable only by writing the value a client would have sent.** Each
  such write is sound — it is the server's own entry point — but it converts coverage from
  *integration* to *arithmetic with real state*, and that must be recorded per unit rather than
  averaged away.
- **Tier 0 has no unit with in-situ coverage on this oracle.** Unit 5 is reachable only through
  `Projectile.cs` hit paths inside `Damage_PVE`; units 2 and 3 are dead code; unit 6 is portal-gun
  only; unit 1 is reachable only through unit 5. See [plans/07](plans/07-tier0-pure-geometry.md).
- **`DamageVar`'s luck branches cannot be reached through the game's own path here.** The luck branches are
  verified by the `ORACLE_LUCK` scripted direct call (STEPS row 4); the projectile path stays unreachable.

If player-driven coverage ever has to be real, the architecturally correct answer is to drive the
oracle through **`MessageBuffer` with synthetic packets** rather than through input — that is the
interface the server is built to accept decisions on. Substantial work; a separate decision.

## Scripted player action (batch 08)

| Piece | Status | Notes |
|---|---|---|
| 1 — item use and aim | **PASSED, reduced form** | Aim exact on every held tick (0 mismatches) via `Oracle.Aim()` after `SetZoom_Unscaled` (`Main.cs:17067`); pulsed use gate passes 386/386; 19 `StartActualUse` calls at `itemAnimation = 23`; mining reached by a **direct `Player.PickTile`**, not by the owner-only path. Two `ORACLE_INPUT=1` runs byte identical including `rng`; default byte identical to `mybase` (498,143 calls, 0 mismatches). **Downgrade:** this is the mining arithmetic with real tile state, not a player breaking a tile. |
| 2 — player-owned projectile | **BLOCKED (structural)** | Construction works via the `MessageBuffer` route; damage does not, per `Projectile.cs:12521`. Closure rests on the **gate line, not a measured zero** — no `Damage_PVE` counter was run. |

**Tile facts, so they are not misquoted:** grass (type 2) **transforms** to dirt rather than breaking
(`DoesPickTargetTransformOnKill`, `Player.cs:54827`). The observed "2 swings" was one transform plus
one dirt break. The **3-swing figure for dirt is derived, not measured** — measure it before relying
on it.

## Tier 0 integration (plans/09)

| Unit | Status | Reason |
|---|---|---|
| `Collision.CheckAABBvAABBCollision` (`:186`), unit 1 | **arithmetic only, unreachable in situ on this oracle** | 0 calls in 600 ticks (plans/07 probe). Sweep: 810,000 cases, 0 mismatches, all 5 branches reached, 5 mutations each caught. Not "passed". |
| `CheckAABBvLineCollision` lineWidth overload (`:275`), unit 5 | not started | Next. Reachable only through `Damage_PVE` behind `owner == Main.myPlayer` (`Projectile.cs:12521`). |
| `CheckAABBvLineCollision2` (`:265`), unit 4 | not started | Needs a conveyor belt; delegates to unit 5. |
| `DistFromSeg`, `PointOnLine`, `OneDimensionalIntersection`, `FindOverlapPoints`, unit 6 | not started | Portal-gun only. |
| Units 2 and 3 (`collisionOutcode`, the 4-arg `CheckAABBvLineCollision`) | **not in this batch** | Dead code. Not ported, not deleted (Step 7, separate decision). |
| `CheckAABBvLineCollision` lineWidth overload (`:275`), unit 5 | **arithmetic only, unreachable in situ on this oracle** | 0 in-situ calls. Reached only through `Damage_PVE` behind `owner == Main.myPlayer` (`Projectile.cs:12521`). Sweep: 1,687,500 cases, 0 mismatches, all 23 branches reached. 17 of 21 mutations killed; 2 equivalent; 2 boundary sub-cases (num6 == 0, num8 == 0) open. Not "passed". |
| `CheckAABBvLineCollision2` (`:265`), unit 4 | **arithmetic only, unreachable in situ on this oracle** | 0 in-situ calls. Reached only through the conveyor path (`StepConveyorBelt`, Collision.cs:4215, :4295, :4299), which needs a conveyor belt the oracle's world does not have. Sweep: 140,625 cases, 0 mismatches, both branches reached; reconciliation holds (lineWidth delta = aabb delta = gate-false count); M1–M3 caught, M4 equivalent. Delegates to unit 5. Not "passed". |
| `DistFromSeg` (`:122`), `PointOnLine` (`:136`), `FindOverlapPoints` (`:169`), unit 6 | **arithmetic only, unreachable in situ on this oracle** | Portal-gun only (`PortalHelper.cs:364` → `CheckLinevLine` `:69` → `OneDimensionalIntersection` `:142`). Sweep: 64 + 46,660 + 46,660 cases, 0 mismatches, all nine branches reached (F1 thinnest, 5 hits), eight mutations killed. Finding: Mono's Math.Min and Math.Max return the second argument on equal values, not the .NET Core rule. `OneDimensionalIntersection` stays in C#. Not "passed". |
| `GetPickaxeDamage` (`Player.cs:54636`) and the damage doubling, `swing_damage` (plans/10) | **arithmetic only, unreachable in situ on this oracle except through a direct driver call** | The chain (G1 to G10) and the `canKill` gate and `getGoodWorld` doubling are ported with the rule arrays as booleans. **What crosses is the arithmetic, not the predicates**: position tests, world flags and the type 137 frame value are evaluated in C# and are not verified by this unit. The position-walk blocks (128/269, 334) stay in C# with side effects; only their `num = 0` outcome is passed. Input-to-mining integration is not covered: the mining arithmetic is driven by a direct `PickTile` call with real tile state, not by a player swinging, and headless it cannot be. **Limits, stated in the row:** (1) the C# reference (`Player.PickChainCSharp`, `Player.PickGateCSharp`) is a hand transcription, checked by reading against the decompile, not a line-for-line copy; (2) the walk mutation changes both walk blocks at once, so the 128/269 and 334 paths are not separated by it. Dirt breaks in 2 calls, not 3, in two scenarios: the measured grass sequence (35 then 70, cumulative 105; the grass becomes dirt via `KillTile`'s failed hit) and fresh dirt (70 then 140). **Numbers (2026-11-17):** sweep 974,016 chain calls and 60 gate calls, 0 mismatches, every branch 37 to 65 and 67 to 70 reached (66 unused). In situ, the direct driver makes 2 chain calls per run (grass then dirt; 2 swings to break), 0 mismatches. 13 single-branch mutations all caught (`reports/swing-mutation-results.txt`). Transform check with the driver off: tile (2092,236) stays grass for 600 ticks, so the grass→dirt step is caused by the direct `PickTile` call, not by world simulation. |

## Porting kickoff: UnifiedRandom then Liquid (2026-11-19)

1. `UnifiedRandom` is class-wide, not limited to `Main.rand`: complete API, independent safe native handles,
   deterministic sweep, optional tape and shadow/live comparison.
2. `Liquid.Update` is the first stateful tile module: storage-neutral packed region, ordered commands,
   shadow comparison and Rust-authoritative execution. The outer single-threaded scheduler remains C# owned.
3. Acceptance evidence: 600 ticks, 6.5M RNG operations, 344 in-world liquid transitions plus five ABI
   scenarios, zero mismatches; shadow and live traces byte-identical to the pre-edit baseline.
4. The manual gate is replaced by `tools/run-liquid-demo.sh`: two visible automatic client passes, seven PNGs
   each, exact semantic phase comparison, byte-exact in-memory restoration and before/after save hashes.
5. The visible test exposed and closed three integration gaps that per-entry tile comparison could not see:
   accepted queue additions, `skipLiquid` ordering, and the conditional rounding RNG draw. The outer scheduler
   remains C# owned.

## Native tile shadow and first collision reader (2026-11-19)

1. **DONE:** nine-field/14-byte `Tile` layout, 16-byte native shadow slots, ABI 5.
2. **DONE:** 377 `Tile[,]` replacement hooks per tree, alias-aware binding, explicit snapshot conversion,
   and zero-edit idempotence for both new rewriter modes.
3. **PASSED:** 602 per-region comparisons, zero tile mismatches; all-nine-field known-value test restored.
4. **PASSED:** both `SolidCollision` overloads. The platform-aware overload adds 12 targeted ordinary,
   half-brick, actuated, solid-top and proper/improper platform-frame cases with zero mismatches.
5. **PASSED:** default, shadow, and Rust-live 600-tick traces all byte-identical to `oracle/mybase.txt`;
   sandbox and normal saves unchanged.
6. **PASSED:** integer-region `SolidTiles` with and without top surfaces plus `SolidFullTiles`. The
   deterministic in-engine sweep made 8/5/10 calls respectively with zero mismatches; both rewriter trees
   are zero-edit fixed points. The normal 600-tick path and liquid demo made zero natural calls, so this is
   targeted integration coverage, not representative gameplay call coverage.
7. **PASSED:** Rust has 96 release tests; server/client compile with zero errors (697/698 existing warnings);
   default, shadow and Rust-live traces remain byte-identical to `oracle/mybase.txt`; liquid regression and
   all save-hash checks pass.
8. **PASSED:** ABI 7 `Collision.EmptyTile` reads the native tile mirror and evaluates packed player/NPC
   occupancy in Rust. The deterministic sweep plus natural path made 39 calls with zero mismatches; default,
   shadow and live traces match the baseline, and the rewriter is a fixed point in both trees.
9. **PASSED:** ABI 8 `Collision.IsWorldPointSolid` owns point-to-tile conversion, world margins, platform
   filtering, full blocks, half bricks and all four slope geometries. The restored sweep made 25 calls with
   zero mismatches; default, shadow and live traces match the baseline, and both rewriter trees are fixed points.
10. **PASSED:** ABI 9 migrates all ten coordinate-based `WorldGen.SolidTile*` predicates together. The
   deterministic sweep made 99 calls with every predicate nonzero and zero mismatches; the normal server
   path made 118,672 `SolidTile` calls, all traces match the baseline, and both rewriter trees are fixed points.
11. **PASSED:** ABI 10 migrates the pure `Collision.CanHit(Point, ...)` and `CanHitLine(Vector2, ...)`
   cores. The normal 600-tick path made 1,670 and 20,173 calls respectively with zero mismatches; default,
   shadow and Rust-live traces match the baseline, saves are unchanged, and the liquid regression passes.
12. **PASSED:** ABI 11 migrates `HitLine`, `AnyWallOfTypeOnLine`, and `HitLineWall`, including packed ignored
   points, returned collision coordinates, and wall-house/exposure rules. The targeted sweep made 5/3/3 calls
   with zero mismatches; shadow/live traces match the baseline and saves are unchanged.
13. **PASSED:** ABI 12 migrates `CanHitWithCheck` with ordered callback coordinates, true/false results, and
   thrown-callback markers. Four deterministic cases pass with zero mismatches; shadow/live traces match.
14. **PASSED:** ABI 13 migrates the direct `HitWallSubstep` and `HitSpecificWallSubstep` helpers. The
   restored sweep made 4/2 calls with zero mismatches; the line-walker C# references were retargeted to
   private C# helpers so their shadow paths remain independent. Shadow/live traces match the baseline.
15. **PASSED:** ABI 14 migrates `WetCollision`, `LavaCollision`, `DrownCollision`, and both integer
   water-line readers. The 600-tick path made 12,691/12,665/2,614 natural contact calls with zero
   mismatches; the restored laboratory covers both water-line variants. All traces match the baseline.
16. **PASSED:** ABI 15 migrates `WaterCollision`, including quantized surface height, topmost-liquid rules,
   fall-through, lava-walk filtering, and honey/shimmer surfaces. The restored sweep makes 11 calls with
   zero mismatches; shadow/live traces match the baseline and saves are unchanged.
17. **PASSED:** ABI 16 migrates `TileCollision`, `noSlopeCollision`, `SlopeCollision`, and `WalkDownSlope`.
   The final shadow/live runs make 17,488/2/17,404/4,877 calls with zero mismatches, and both traces equal
   `oracle/mybase.txt`.
18. **PASSED:** ABI 17 migrates the six collision composition/search helpers. Final shadow/live counts are
   7,761/3/3/1,200/32/1 with zero mismatches; all traces match `oracle/mybase.txt`, both rewriter targets
   are fixed points, and saves are unchanged.
19. **PASSED:** ABI 18 migrates `AnyCollision`, `AnyCollisionWithSpecificTiles`, and
   `AdvancedTileCollision`. The restored lab makes 7/8/11 calls with zero mismatches; all deterministic
   traces match, both rewriter targets are fixed points, and saves are unchanged. Natural coverage is zero.
20. **COMPLETED BY STEP 21:** steps, conveyors, hazards, switches, sticky tiles, and the remaining
   ordered host-side collision effects.
21. **PASSED:** ABI 21 completes substantive `Collision.cs` algorithms. The restored lab and visible
   collision course cover geometry, hazards, steps, conveyors and ordered effects with zero mismatches.
22. **PASSED:** ABI 22 adds opt-in Rust tile ownership with managed compatibility handles, sparse aliases,
   centralized native mutation, and a transactional journal. The ownership lab has nonzero coverage for all
   paths and zero mismatches; four 600-tick modes match `oracle/mybase.txt`; saves remain unchanged.
23. **IN PROGRESS:** Projectile gameplay ownership. WorldGen, renderer, networking implementation,
   threading, Vulkan, SDL3, and WebAssembly remain separate later systems.
24. **IN PROGRESS:** ABI 23 bulk Projectile storage is wired and its round-trip/lifecycle laboratory passes.
   Complete SetDefaults, spawn/finalization, transformation, destruction, and the atomic rewriter before
   advancing the accepted ABI. ABIs 24–27 then move update/movement, AI, damage, and remaining gameplay.
25. **IN PROGRESS:** The ABI 23 lifecycle foundation now has a fixed-point rewrite and matching 600-tick
   shadow/live traces with nonzero spawn coverage. `Projectile.Kill` and its ordered host-command pump are the
   remaining lifecycle blocker; ABI 24 is still gated on their acceptance.
26. **IN PROGRESS:** The `Kill` entry point now routes through a transactional begin/resume/commit pump for
   189 reviewed active types. Both private trees are fixed points; the targeted shadow/live corpus makes 388
   calls with zero mismatches and the 600-tick traces remain baseline-identical. Type 676 also proves the first
   Rust-decided player-buff command in a disposable client pass. Port the remaining effect,
   RNG, bomb, spawn, damage and world-mutation branches before declaring ABI 23 complete.
27. **DONE:** Rust now owns the complete pure `PrepareBombToBlow` state transition for every bomb
   resize profile. Its transactional export and fixed-point rewrite pass a 75-case C#/Rust sweep with zero
   mismatches; the first production bomb family now consumes it through the ordered Kill pump.
28. **IN PROGRESS:** Eighty-two bomb types, including the standard, no-resize type-164, double-damage types
   75/102, original-size large types 108/1002, the medium explosive family, cracked-tile, type-588,
   large-radius and small-liquid families, are admitted through the complete ordered pump and pass the
   388-call targeted plus 390-call 600-tick shadow/live gates. Scarab directional digging and acorn
   plant-versus-drop selection are covered by an isolated disposable effects lab. Type 1077 and the dirt/water/lava/honey/dry
   bomb families also order exact WorldGen spread commands before tile explosion. Types 1105 and 1020 own the separate non-bomb reuse of the
   liquid-explosion presentation recipe; type 1020 also orders its achievement and tracked-sound services.
   Type 1054 orders the spider-boulder spawn service, and type 681 owns the goblin bomb's two-damage sequence.
   Types 873/1012 own their presentation decisions, and all five AI-style-48 beam deaths now order one
   exact particle-orchestra command after Rust evaluates delay and authority.
   Type 1085 owns broken-mirror motion and player-hitbox decisions; types 662/680/685/686/704 add the
   adjacent tracked-sound and dust-only death paths.
   Types 634/635 preserve their ordered discarded RNG draws before the native 50-pixel damage pass and exact
   visual recipe.
   Type 644 owns Rainbow Crystal presentation and the owner-local temporary damage hitbox with exact state
   restoration.
   Type 645 reads the native tile grid directly to select its solid-tile lighting behavior.
   Type 651 owns the wiring authority and endpoints through an exact shadow command tape.
   Types 661/596 own large damage geometry and classic/expert damage selection before presentation.
   Types 664/666/668/706 now own both Apprentice equipment-dependent blast sizes and damage ordering;
   type 614 adds its standalone dust death.
   Expand the same native decision path across
   the remaining bomb effect and WorldGen variants.
29. **IN PROGRESS:** ABI 23 now covers 192 active Kill types. Types 636, 619 and 617 add exact randomized
   Frostburn, cloud and Nebula child-spawn command tapes plus keyed-child cleanup. The restored laboratory is
   isolated with disposable projectile/effect arrays and makes 394 targeted calls; paired 600-tick runs make
   396 calls, report zero mismatches/unsupported paths, and exactly match `oracle/mybase.txt`. All 225 Rust
   tests and both managed builds pass. Continue the remaining Kill branches before ABI 24.
30. **IN PROGRESS:** Type 587 is native through an ordered rainbow-slime NPC/effect command. The restored
   lab proves and reverses a real NPC color mutation; its rewriter is fixed-point in both trees. Coverage is
   now 193 active types, 396 targeted and 398 paired 600-tick calls, with zero mismatches/unsupported paths,
   baseline-identical traces, unchanged saves, 226 passing Rust tests, and clean managed builds.
31. **PASSED (P23-000):** Type 616 is accepted with native centered 80x80 damage geometry and visual recipe
   70. Coverage is now 194 active types, 398 targeted calls and 400 paired 600-tick calls. Shadow, Rust-live
   and `oracle/mybase.txt` are byte-identical; unsupported paths and mismatches are zero; all save trees are
   unchanged; 227 Rust tests and both managed builds pass. Work is now divided by
   `plans/41-projectile-sliced-roadmap.md`; P23-001 is the only next slice.
32. **PASSED (P23-001):** Types 715-718 now have a non-production native decision probe. It preserves center,
   selects the exact 128x128 or 240x240 damage hitbox, and emits the ordered `Damage` request. Two focused
   tests cover every type and transactional failures; Rust and server release builds pass; the focused
   one-tick shadow/live regression is byte-identical with 16 Kill calls, zero unsupported paths and zero
   mismatches. The types remain outside the live allow-list. P23-002 is the only next slice.
33. **PASSED (P23-002):** Ordered command 27 now represents the independently taped
   `AI_147_Explosion` service. Rust packs the exact staged geometry and AI selector after Damage; shadow mode
   compares the recorded invocation and live mode can execute the preserved service once. Four focused tests,
   Rust and both managed builds pass; both rewrites reach zero edits on their second pass; one-tick traces are
   identical with zero mismatches/unsupported paths and an unchanged world hash. The command remains
   unreachable until P23-003 adds tile effects, restored cases and admission.
34. **PASSED (P23-003):** Types 715-718 are admitted with exact sound, centered resize, Damage and AI-147
   ordering. Rust selects radius 3/5 tile effects for locally owned 716/718; a restored 15x15 arena verifies
   destructive and non-destructive cases. Six focused tests and all three builds pass. The focused pair has
   18 Kill calls, four AI-147 commands, nonzero tile commands, zero unsupported paths/mismatches, identical
   traces and an unchanged world hash. P23-004 is next.
35. **PASSED (P23-004):** Type 589 is admitted through native red/green/purple/gold/white selection and
   visual recipe 72, preserving Item27, 30 dusts, RNG draw order and the first ten no-gravity half-velocity
   operations. Focused tests and all builds pass; shadow/live traces match with 20 Kill calls, zero unsupported
   paths/mismatches and an unchanged world hash. P23-005 is next.
36. **PASSED (P23-005):** Type 502 is admitted through native recipe selection while the host preserves the
   ordered nonzero trail-position scan, half-size offset, type-66 rainbow dust, one hue draw per emitted dust,
   and no-gravity flag. The focused Rust test and all builds pass; shadow/live traces match with 20 Kill
   calls, zero unsupported paths/mismatches and an unchanged world hash. CP23-001A is next.
37. **PASSED (CP23-001):** All 235 Rust tests and all three release builds pass; both AI-147 rewrites remain
   fixed points. The paired 600-tick runs each make 408 Kill calls with zero unsupported paths or mismatches,
   and both traces are byte-identical to `oracle/mybase.txt`. The checkpoint exposed and repaired synthetic
   tile-drop items leaking from the AI-147 laboratory; its item array is now isolated and restored. Sandbox
   and normal save trees are unchanged. P23-006 is next.
38. **PASSED (P23-006):** `plans/42-projectile-kill-census.md` inventories the complete preserved 7,630-line
   Kill body, its 345 type-bearing conditions, 390 explicit numeric references, 200 admitted active types and
   280 explicit references outside the native allow-list. Plan 41 now queues the remaining work in bounded,
   source-coherent families with five-slice checkpoints. P23-007 is next.
39. **PASSED (P23-007):** Types 836 and 1092 now select native visual recipes 74/75. The host preserves the
   exact three-dust half-velocity/no-gravity recipe and six-dust no-light strip recipe. The focused Rust test
   and all builds pass; paired runs make 22 Kill calls with zero unsupported paths or mismatches and identical
   traces. P23-007S is next.
40. **PASSED (P23-007S):** Type 510 now orders native visual recipe 76 before an independently taped random
   child-burst service. The service preserves the 20-30 count, normalized random velocities, speed range,
   child types 511-513 and spawn ordering. The focused test, all builds and fixed-point rewrites pass; paired
   runs report one burst command, 20 Kill calls, zero unsupported paths/mismatches and identical traces.
   P23-007W is next.
41. **PASSED (P23-007W):** Types 868, 869 and 996 now order visual recipe 77 before independently taped tree,
   background or moon randomization plus network message 7 outside multiplayer-client mode. The focused
   net-mode test, all builds and fixed-point rewrites pass; process-isolated paired runs report three commands,
   26 Kill calls, zero unsupported paths/mismatches and baseline-identical traces. P23-008 is next.
42. **PASSED (P23-008):** Type 408 now selects visual recipe 78 for its fifteen half-velocity dusts and gore
   584-586 with exact velocity factors and shortened lifetimes. The focused payload/state test and all builds
   pass; paired runs make 20 Kill calls with zero unsupported paths/mismatches and identical traces.
   P23-008S is next.
43. **PASSED (P23-008S):** Type 385 now selects visual recipe 79, performs its owner-local 100-row spawn
   search against the native tile grid, and emits command 30 through an independently recorded spawn tape.
   Two focused Rust tests, both managed builds and both rewriter fixed points pass. The paired one-tick runs
   emit one spawn command with 20 Kill calls, zero unsupported paths or mismatches, and identical traces whose
   tick 0 matches `oracle/mybase.txt`. P23-008D is next.
44. **PASSED (P23-008D):** Types 424-426 now preserve their integer-centered 128×scale resize and exact
   visual→Damage→tail-visual order. The accepted independent Damage tape supplies the host mutation. The
   focused Rust test and all builds pass; paired one-tick runs make 24 Kill calls with zero unsupported paths
   or mismatches and byte-identical baseline tick 0. P23-008L is next.
45. **PASSED (P23-008L):** Types 1037/1049 now preserve the early network gate, integer-centered 192×scale
   resize, final 64/112 resize, owner-local Damage, and wet-dependent visuals. The new network-update tape is
   independent and its rewrite is a fixed point. All builds pass; paired runs make 22 Kill calls and two
   network commands with zero unsupported paths or mismatches and identical baseline tick 0. P23-009 is next.
46. **PASSED (P23-009):** Types 399, 323, 378 and 1097 now select exact host recipes 84-87. Rust owns the
   owner/AI gates for the type-399 and type-1097 randomized child groups, which execute through independent
   command-32 tapes. The focused test, all builds and both rewrite fixed points pass; paired runs make 26 Kill
   calls and two child-group commands with zero unsupported paths or mismatches. P23-010 is next.
47. **PASSED (P23-010):** Types 270, 837, 265, 355, 304, 263, 261 and 928 now select recipes 88-94.
   The source audit confirms these Kill branches are presentation-only; Rust additionally owns type 837's
   penetration-dependent sound gate. The focused test and all builds pass; paired runs make 34 Kill calls
   with zero unsupported paths or mismatches and identical baseline tick 0. P23-011 is next.
48. **PASSED (P23-011):** Types 229, 239, 245, 264, 206, 225, 227 and 120 now use recipes 95-99 with
   Rust-owned velocity and alpha gates. Type 229 reuses command 32 through a dedicated independent rewrite.
   The focused test and all builds pass; paired runs make 34 Kill calls and one child-group command with zero
   unsupported paths or mismatches and identical baseline tick 0. P23-012 is next.
49. **PASSED (P23-012):** Types 181, 189 and 566 use recipe 100; types 178 and 289 use recipes 101/102 for
   their exact 85/40 and 30/15 dust/gore RNG sequences. The source branches are presentation-only. The
   focused Rust test and all builds pass; paired runs make 28 Kill calls with zero unsupported paths or
   mismatches, identical traces and baseline-identical tick 0. P23-013 is next.
50. **PASSED (P23-013V):** Types 475, 505, 506, 171, 1124, 166 and 158-161 use recipes 103-106. The host
   preserves the exact curved-chain float order and presentation effects; Rust owns all gates and recipe
   selection. Focused tests and all builds pass; paired runs make 38 Kill calls with zero unsupported paths
   or mismatches and identical baseline tick 0. P23-013S (type 117 child spawning) is next.
51. **PASSED (P23-013S):** Type 117 uses recipe 107 before Rust's owner gate emits command 32. The independent
   host tape preserves the two randomized type-1124 children and exact RNG order; its rewriter reaches a
   zero-edit fixed point in both trees. The focused test and all builds pass; paired runs make 20 Kill calls,
   one child-group command, zero unsupported paths/mismatches and identical baseline tick 0. CP23-002A is next.
52. **PASSED (CP23-002):** All 249 Rust tests, Rust build, both managed builds and both type-117 rewrite
   fixed points pass. The 600-tick shadow/live runs each make 500 Kill calls with zero unsupported paths or
   mismatches; both traces are byte-identical to each other and `oracle/mybase.txt`. Normal player/world and
   sandbox hashes are unchanged. P23-014 is next.
53. **PASSED (P23-014V):** The Kill context now packs the dynamic `Main.projPet[type]` fact. Rust applies
   that gate only to types 1024/93 and never to the preceding 191-194 range, then selects recipes 108-110.
   The focused pet-gate test and all builds pass; paired runs make 30 Kill calls with zero unsupported paths
   or mismatches and identical baseline tick 0. P23-014G1 is next.
54. **PASSED (P23-014G1):** Recipe 111 and the independent network tape cover types 99, 1013, 727, 1021,
   1054 and 1055, including exact velocity mutation and spider ordering. The focused pair makes 32 Kill
   calls, seven network and two spider commands with zero unsupported paths or mismatches.
55. **PASSED (P23-014G2A/B/C):** Independent item, world-spread and resumable lava-placement tapes cover
   types 1014, 1057, 1048 and 1053. The final type-1053 pair makes 20 Kill calls, 45 lava placements and one
   network command with zero unsupported paths or mismatches; traces are identical and match baseline tick 0.
56. **PASSED (P23-015V):** Recipes 112 and 113 cover types 1005 and 763 while Rust preserves the exact ten
   `1.6f` and four `1.9f` per-iteration velocity multiplications. Both builds and the focused test pass; the
   paired runs make 22 Kill calls with zero unsupported paths or mismatches and identical baseline tick 0.
57. **QUEUED THEN COMPLETED IN STEP 58 (P23-015G):** Port only type 772 and its independently recorded
   geode item/RNG service.
58. **PASSED (P23-015G):** Recipe 114 and command 35 cover type 772's visuals, six exact velocity
   multiplications and owner-local two-item geode drop. Both rewrites reach a zero-edit fixed point; paired
   runs make 20 Kill calls and one geode command with zero unsupported paths or mismatches.
59. **QUEUED THEN COMPLETED IN STEP 60 (P23-015R):** Port only type 1078, including its random item
   request, resize and Damage ordering.
60. **PASSED (P23-015R):** Command 36 and recipes 115/116 preserve type 1078's random item request,
   tracked-sound RNG, exact two-stage resize, owner Damage and wet-dependent visuals. The focused pair makes
   20 Kill calls and one random-item command with zero unsupported paths or mismatches.
61. **QUEUED THEN COMPLETED IN STEP 62 (P23-015S):** Port only type 655 and its wet item/dry NPC
   spawning service.
62. **PASSED (P23-015S):** Recipe 117 and command 37 cover type 655's exact velocity changes plus both wet
   item and dry NPC branches. The laboratory now isolates `Main.npc`; paired runs make 21 Kill calls and two
   spawn commands with zero unsupported paths or mismatches and identical baseline tick 0.
63. **PASSED (CP23-002C):** The complete release suite has 258 passing tests; Rust, server and client builds
   have zero errors; both private rewrites remain fixed points; paired 600-tick runs make 543 Kill calls with
   zero unsupported paths or mismatches and are byte-identical to each other and `oracle/mybase.txt`. The
   type-1053 laboratory now restores its complete 16x16 tile area, eliminating 25 leaked liquid comparisons.
   Normal and sandbox save hashes are unchanged.
64. **PASSED (P23-016V):** Recipes 118/119 cover presentation-only types 728/729. The focused Rust test,
   Rust build and both managed builds pass; paired one-tick runs make 23 Kill calls with zero unsupported
   paths or mismatches and produce identical, baseline-matching traces.
65. **PASSED (P23-016G1):** Recipe 120 covers presentation-only types 724-726, 907 and 1133, including
   type-specific sound, dust and gore scaling. The focused test and all builds pass; paired runs make 29 Kill
   calls with zero unsupported paths or mismatches and identical baseline-matching traces.
66. **PASSED (P23-016G2):** Recipe 121 and command 38 cover type 723's presentation and exact
   `owner == Main.myPlayer && ai[2] == 1f` item-request gate. The independent tape and generalized rewrite
   reach a fixed point; the focused pair makes 22 Kill calls and one item command with zero unsupported paths
   or mismatches and identical baseline-matching traces.
67. **PASSED (P23-017V):** Recipes 122-124 cover 967/1026/177, type 969 uses the existing tracked-sound
   command, and type 1134 preserves its intentional empty branch. The focused test and all builds pass;
   paired runs make 30 Kill calls with zero unsupported paths or mismatches and identical baseline traces.
68. **PASSED (P23-017S1):** Recipe 125 and command 39 cover types 91/92, including the exact owner/AI
   spawn gate. The rewriter preserves that guard and reaches a fixed point; paired runs make 26 Kill calls
   and two spawn commands with zero unsupported paths or mismatches and identical baseline traces.
69. **PASSED (P23-017S2):** Recipe 126 and the velocity-extended command 39 cover type 89's owner-gated
   two-child spawn. Both guarded rewrites are fixed points; paired runs make 25 Kill calls and three total
   legacy-magic spawn commands with zero unsupported paths or mismatches and identical baseline traces.
70. **PASSED (P23-018V):** Recipes 127-129 cover presentation-only types 118, 119, 128, 359, 309 and 308.
   Paired runs make 35 Kill calls with zero unsupported paths or mismatches and identical baseline traces.
71. **PASSED (P23-018D):** Recipe 130 and the existing Damage tape cover type 1120's centered resize,
   local-immunity rewrite, Damage ordering and final 22x22 restoration. Paired runs make 25 Kill calls with
   zero unsupported paths or mismatches and identical baseline traces.
72. **PASSED (CP23-003A/B):** All 266 Rust tests and both managed builds pass; both private rewrite targets
   are zero-edit fixed points. The paired 600-tick runs make 593 Kill calls per arm with zero unsupported
   paths or mismatches, and both 600-line traces match each other and `oracle/mybase.txt` byte-for-byte.
   Normal and sandbox save hashes are unchanged.
73. **PASSED (P23-019):** Recipes 131-136 cover the presentation and gem roots. Rust decodes gem feature
   bits, owns the AOE resize/damage/immunity decision, and uses the independent Damage tape. Type 80 carries
   original tile facts in the bulk context and emits command 40; both arms execute one tile kill and restore
   the exact tile. All focused traces are baseline-identical with zero unsupported paths or mismatches.
74. **PASSED (P23-020):** Recipes 137-140 pass for types 76-78, 55, 719, 51, 267, 2 and 82:
   43 Kill calls per arm, zero unsupported paths/mismatches and baseline-identical traces. Audit confirmed
   type 478 was already owned by the shared child-spawn core and its native test. Recipe 141 covers 477/479
   through the migrated HitTiles host effect; paired runs make 29 Kill calls with zero mismatches.
75. **PASSED (P23-021):** Recipes 142-149 cover all 12 compact legacy roots. The focused native test and
   both builds pass; paired runs make 49 Kill calls per arm with zero unsupported paths or mismatches and
   baseline-identical traces.
76. **PASSED (P23-022):** Recipe 150 covers 9/12/503/955 while Rust owns type 503's persistent velocity
   halving. Recipe 151 covers type 281 while Rust owns its skip gate, centered 128x128 damage hitbox and
   hostile flag. Focused pairs report zero unsupported paths/mismatches and baseline-identical traces.
77. **PASSED (P23-023):** Types 162, 240 and 282-287 are native. Recipes 152-158 preserve their
   presentation and damage ordering; command 41 independently records the static-immunity reset. CP23-004
   then passed 277 Rust tests, both managed builds, 691 paired Kill calls per arm, zero unsupported paths or
   mismatches, byte-identical 600-tick traces and unchanged save hashes.
78. **PASSED (P23-024):** The 22-type shared HitTiles family uses the accepted ordered host effect and
   recipe 156. Paired runs make 69 Kill calls per arm with zero unsupported paths or mismatches.
79. **PASSED (P23-025):** Recipes 159-164 cover visual tails 981/1006/660/712/638 and item-return tails
   761/762. Command 42 independently records the owner/no-drop item request; paired validation has zero
   mismatches and baseline-identical traces.
80. **PASSED (P23-026):** Recipes 165-170 cover types 15, 321, 253, 95, 96, 17, 31, 42 and 411-414.
   Paired runs make 39 Kill calls per arm with zero unsupported paths or mismatches and baseline-identical
   traces.
81. **PASSED (P23-027):** Recipes 171-175 cover types 109, 39, 71, 179, 40, 21, 471, 532, 1111, 583 and
   584 with their exact dust types, scales and colors. The focused test and both managed builds pass; paired
   runs make 50 Kill calls per arm with zero unsupported paths or mismatches, identical traces and
   baseline-identical tick 0. The sandbox hash is unchanged.
82. **PASSED (P23-028):** Recipes 176-180 cover types 24, 27, 38, 44, 45 and 41. Rust additionally owns
   type 41's owner gate, integer-centered 64x64 resize, penetration change and ordered Damage request. The
   focused test and both managed builds pass; paired runs make 57 Kill calls per arm with zero unsupported
   paths or mismatches, identical traces and baseline-identical tick 0. All ten save hashes are unchanged.
83. **PASSED (CP23-005A/B):** All 283 Rust release tests pass; Rust, server and client builds pass; the
   lifecycle/foundation and affected Kill rewrite modes are zero-edit fixed points in both private trees.
   Paired 600-tick runs make 777 Kill calls per arm with zero unsupported paths or mismatches. Shadow,
   Rust-live and `oracle/mybase.txt` are byte-identical, and all ten save hashes are unchanged.
84. **PASSED (P23-029):** Recipes 181-183 cover the managed visual tails for types 514, 306 and 183.
   Rust owns type 514's owner gate, integer-centered 112x112 resize, penetration/AI state and ordered
   Damage request. Command 43 independently records and replays the RNG and child-spawn behavior for
   types 306, 469 and 183. The focused Rust test, Rust/server/client builds and both rewriter fixed-point
   checks pass. Paired runs make 65 Kill calls and three complex commands per arm with zero unsupported
   paths or mismatches; traces match each other and baseline tick 0, and all ten save hashes are unchanged.
85. **PASSED (P23-030):** Recipe 184 preserves the eight type-specific dust patterns for 167-170 and
   415-418. Rust owns the `aiStyle == 34` guard, non-owner lifetime reset, integer-centered 192x192 resize,
   penetration change and ordered Damage request. The focused Rust test, Rust/server/client builds and the
   Damage-rewriter fixed point pass. Paired runs make 73 Kill calls per arm with zero unsupported paths or
   mismatches; traces match each other and baseline tick 0, and all ten save hashes are unchanged.
86. **PASSED (P23-031):** Recipes 185-190 cover the final legacy presentation roots. Rust owns exact
   integer-centered Damage geometry for 1023, 312 and 246, reuses the independently taped child-group
   service for type 246, selects the 370/371/936 area buffs, and orders the 69/70/621 world conversions
   after the network-kill command. The focused Rust test, all three builds and the new five-edit rewriter
   fixed point pass. Paired runs make 89 Kill calls, one child service, three area buffs and three world
   conversions per arm with zero unsupported paths or mismatches; traces match baseline tick 0 and all ten
   save hashes are unchanged.
87. **PASSED (P23-032):** Rust now owns the remaining K01 gameplay roots: type 472 web authority,
   1122/1091/1117 lightning prepare/Damage/self-hurt/cleanup/tree-child ordering, type 1080 strict local-player
   buff and early return, and the 79/16/34 resized Damage paths. Commands 46-49 capture the host-only web
   and procedural-lightning work; recipes 191-198 retain the exact original presentation bodies through an
   idempotently generated managed adapter. The 287-test Rust suite, Rust/server/client builds and both
   rewriter fixed points pass. Paired one-tick runs make 80 Kill calls, one player-buff, one web and three
   lightning prepare/clear calls per arm with zero unsupported paths or mismatches; traces match baseline
   tick 0 and all normal/sandbox save hashes remain unchanged.
88. **PASSED (P23-033):** Rust now admits all 39 remaining K02/K03 root types. Recipes 199-231 replay
   the exact preserved presentation bodies in a temporary managed view, while Rust owns persistent
   projectile geometry, penetration, immunity flags, service selection and Damage ordering. Command 50
   independently records and replays the tower, child-spawn, projectile-group, mount and area-buff host
   services. The 289-test Rust suite, both managed builds and both rewriter fixed points pass. Paired
   focused runs make 95 Kill calls and 11 K02/K03 services per arm with zero unsupported paths or
   mismatches; both traces match baseline tick 0 and all normal/sandbox save hashes remain unchanged.
89. **PASSED (P23-034):** Added `tools/audit-projectile-kill.py`, an executable census against the
   untouched `pristine` source and checked-in projectile defaults. It reviews 438 explicit projectile IDs,
   six generic families and all ten cross-entity type tests; none remain uncatalogued. The audit correctly
   fails acceptance today because it found missing generic Seraph/bobber behavior, 13 explicit helper IDs,
   the aiStyle-10/cracked-brick helper algorithms, helper item returns, and type-587 NPC colour mutation.
   These are now split into P23-035 through P23-038 instead of being hidden behind natural-call coverage.
90. **PASSED (P23-035):** Native commands 51/52 now own generic aiStyle-1 Seraph selection and the
   owner-local bobber reward/reset decision for all 19 default bobber types. The 291-test Rust suite, both
   managed builds and both rewriter fixed points pass. Paired focused runs make 77 Kill calls, one Seraph
   command and 19 bobber commands per arm with zero unsupported paths or mismatches; both traces match
   baseline tick 0 and all ten save hashes remain unchanged.
91. **PASSED (P23-036):** Commands 53-60 move all aiStyle-10 falling-tile payload, placement/drop,
   support-shape and network decisions plus types 736-738 cracked-brick RNG/removal ordering into Rust.
   The 293-test Rust suite, all builds and both rewrite fixed points pass. Paired runs make 85 Kill calls,
   exercise 20 probes, 19 placements/networks, one slope, one blocked drop and all three cracked removals
   per arm, and report zero unsupported paths or mismatches. Traces match baseline tick 0 and all ten save
   hashes remain unchanged.
92. **PASSED (P23-037):** Command 61 moves all remaining helper item-return decisions for types 12, 155,
   171, 475, 505, 506 and 861 into Rust, including item, stack, ownership, position, remix-world, owner and
   no-drop gates. The 295-test suite and all builds pass; both rewrites are fixed points. Paired runs make
   80 Kill calls and 12 helper returns per arm with zero unsupported paths or mismatches, baseline-identical
   traces and unchanged saves. The pristine-source admission audit now exits zero.
93. **PASSED (P23-038):** Commands 62/63 move type 587's packed-NPC filtering, strict overlap test,
   HSL/lerp colour decision and sound/colour/dust ordering into Rust. The 296-test suite and both managed
   builds pass. Paired focused runs each emit one colour and one dust command with zero unsupported paths
   or mismatches; their traces match baseline tick 0 and all ten save hashes remain unchanged. Every
   catalogued cross-entity test is now covered.
94. **PASSED (P23-FINAL-A):** The new transactional `projectile-lifecycle` mode composes every accepted
   lifecycle/Kill rewrite in scratch storage, validates the reviewed final bridge-call manifest, and writes
   the source only after every stage succeeds. A clean source applies once and reaches zero edits on its
   second pass; both private trees do the same, a deliberately partial manifest is rejected, and both managed
   builds pass with zero errors.
95. **PASSED (P23-FINAL-B):** `tools/run-projectile-demo.sh` runs disposable visible shadow and Rust-live
   client arms. Each demonstrates ordinary expiry, child spawning, explosion/Damage ordering and a type-80
   tile effect, makes four Kill calls and five spawns with zero unsupported paths/mismatches, captures six
   screenshots, restores all arena/storage state and leaves canonical saves unchanged. Semantic phases match.
96. **PASSED LATER AT STEP 103 (P23-FINAL-C):** Complete ABI-23 closure gate: release suite/builds, atomic
   rewrite and source audit, default/shadow/Rust-live 600-tick traces, full coverage, save hashes and records.
97. **PASSED (P23-FINAL-C1):** K23 services 2 and 4 now use Rust-owned ordered RNG and exact spawn commands.
   Types 567, 568 and 521 produced 16 RNG requests and five exact spawns per focused arm with zero
   unsupported paths/mismatches; all 297 Rust tests, both managed builds and save hashes pass.
98. **PASSED (P23-FINAL-C2):** Type 483 now uses packed NPC eligibility, distance and native line-of-sight
   state. Rust owns target selection, the exact 100-step shuffle, RNG order and type-484 child spawns. Each
   focused arm made two calls including one targeted case, 261 shuffle requests, 293 RNG requests and ten
   exact spawns with zero unsupported paths/mismatches. All 298 Rust tests, three builds, the source audit,
   both atomic rewrite fixed points, byte-identical traces and all ten save hashes pass.
99. **PASSED (P23-FINAL-C3):** K23 services 5 and 10 now use packed projectile snapshots and Rust-owned
   selection, mutation, RNG and spawn decisions. The accepted focused pairs have zero unsupported paths or
   mismatches, baseline-identical tick 0 and unchanged saves.
100. **PASSED (P23-FINAL-C4):** Services 1, 6, 7 and 11 now use packed pillar, player, mount and town-NPC
   facts with Rust-owned decisions and explicit host effects. The 311-test Rust suite, all three builds,
   guarded focused pairs, rewrite fixed points and save comparisons pass.
101. **PASSED (P23-LAB-004):** Completed the 44-field writer table and focused context audit; both historical
   ordering defects and the dynamic owner-mount restoration fault are detected by exact name. The guard now
   covers valid distinct owner/local player slots. Clean guarded shadow/live arms each report 960 certified
   Kills, 3 search Kills, fixed coverage 509/509, zero unsupported paths/mismatches/leaks, byte-identical
   traces and unchanged saves; all 311 Rust tests, three builds, source census and rewrite fixed points pass.
102. **PASSED (P23-FINAL-C5):** Rust now owns service 8's gravity-aware screen/mouse aim and localAI-selected
   child, and service 9's next-slot/update-loop lifetime adjustment plus exact type-640 spawn AI. Focused
   shadow/live arms each make three calls per service and three AI-bearing spawn commands with zero opaque
   services, unsupported paths or mismatches; traces match each other and baseline tick 0. All 313 Rust tests,
   three builds, source census, rewrite fixed points and ten save hashes pass.
103. **PASSED — ABI 23 CLOSED (P23-FINAL-C):** All 313 Rust tests, release builds, source census and both
   rewrite fixed points pass. Default, guarded shadow and guarded Rust-live each produce 600 ticks identical
   to `oracle/mybase.txt`. Both guarded arms report 966 certified Kills, 3 search Kills, 509/509 type coverage,
   zero opaque services, unsupported paths, mismatches or leaks, and all ten save hashes remain unchanged.
104. **PASSED (P24-000):** Advanced the native ABI to 24 and added transactional packed import/export for
   tick-global update facts plus all 255 owner-player records. All 315 Rust tests, three release builds,
   source audit, rewrite fixed points and paired one-tick traces pass; saves are unchanged. No update behavior moved.
105. **PASSED (P24-001):** Added the observational native 0-999 slot walk. Both focused arms report one
   iteration, exactly 1,000 ordered visits and `authoritative=0`; sentinel slot 1000 is excluded. All 317
   Rust tests, three builds, audits, trace comparisons and save checks pass.
106. **PASSED (P24-002):** Added transactional observational plans for missing/inactive/no-substep slots,
   exact extra-update pass order, `numUpdates` and type-640 delay state. Natural arms report 1,000 inactive
   slots; the restored five-slot probe covers four steps, three early returns and two delayed steps. All 319
   tests, three builds, audits, paired traces and save checks pass.
107. **PASSED (P24-003):** Added a resumable end-of-substep lifetime checkpoint covering inactive exit,
   DD2 compensation, wrapping time decrement, separate time-expiry/penetration Kill requests, returned Kill
   state and inactive/local/nonlocal continuation. Six restored cases issue three ordered requests per arm.
   All 321 tests, three builds, audits, paired traces and save checks pass; authority remains disabled.
108. **PASSED (P24-004):** Added transactional trail modes 0–5, mode-3 smoothing, mode-4 owner movement and
   mode-1 stationary presentation selection. All targeted comparisons and the 323-test suite pass.
109. **PASSED (CP24-001):** Three builds, source audit and rewrite fixed points pass; default, shadow,
   Projectile-live and Rust-live 600-tick traces match the baseline and all save hashes remain unchanged.
110. **PASSED (P24-005):** Added native-grid liquid contacts and complete water/lava/honey/shimmer state,
     cooldown, special-type and ordered command decisions. All 325 tests, builds, audits and paired evidence pass.
111. **PASSED (P24-006):** Rust owns the phase-separated immunity, pre-AI prefix/minion/boundary,
     post-AI wind/owner and non-colliding integration/direction decisions. All 328 tests and gates pass.
112. **PASSED (P24-007):** Native collision setup, ordinary/wet/high-speed movement, final slope
   correction, tile candidate scans and all response families pass focused differential tests. D3's typed
   resumable pump covers all 14 context-dependent fixtures and 39 ordered commands with zero mismatches.
113. **IMPLEMENTED, AWAITING CHECKPOINT (P24-008):** Native owner throttling and skipped-client section
   reconciliation pass focused transactional tests.
114. **PASSED (P24-007D3):** All family bits (`0x3FFF`) are covered; 344 Rust tests, three builds, paired
   focused traces and save checks pass.
115. **PASSED (P24-009):** The detached scheduler pump composes common, liquid, trail, collision, temporary
   AI/Damage, lifetime/Kill and network phases with ordered host commands and an explicit post-effect fatal
   boundary. The focused fixture issues four commands, the negative proof reaches fatal state, and all 346
   Rust tests, three builds, paired traces and save checks pass.
116. **PASSED (CP24-002A/B):** All 346 tests, three builds, audits and fixed points pass. Four 600-tick
   modes match the baseline exactly; the two-pass client demo has identical phases, 12 screenshots and exact
   restoration; save hashes are unchanged.
117. **PASSED — ABI 24 CLOSED (P24-FINAL):** Rust owns the fixed 0–999 update walk and all ABI-24 gameplay
   phases. The main loop uses one resumable bulk boundary; inactive slots add no crossing, and active slot
   capture plus later-slot refresh preserves in-tick managed effects. All collision presentation/effect,
   cutting/cracked, toy and switch work is explicit ordered host work. Normal Projectile-live and Rust-live
   flags now select native authority. The strengthened visible gate found and repaired the ordinary
   advance-then-Kill fallback and queued Kill/Damage/portal routing. All 354 tests, three builds, source audit
   and both update rewrite fixed
   points pass. Four 600-tick traces are baseline-identical; live arms report 718 authoritative transactions,
   zero mismatches/unsupported paths and unchanged saves. Projectile-live is 76 s versus 72 s shadow. The
   two-pass client demo passes with identical ordinary movement/collision phases, five paired Kill calls, six
   paired spawns, 120 live scheduler transactions, exact restoration and unchanged canonical saves.
118. **PASSED (P25-000):** Added the reproducible AI census. All styles 1–210 are present, with 147 reachable
   helpers and complete source-range, type-family and host-service metadata; missing styles are zero.
119. **IN PROGRESS (P25-AI-001):** The detached native continuation now covers phases A-G. Seventeen focused
   tests cover ordered RNG/Kill/spawn requests, native player/NPC targeting and tile-grid line-of-sight, all
   state phases, rotation and charm behavior. Its opaque handle API is transactional. Exact presentation recipes
   and paired production differential fixtures remain before style 1 can become authoritative.
120. **PROVISIONAL (P25 dispatcher roots):** Styles 38, 41, 56, 57, 58, 74, 95, 104, 106, 146, 183, 207
   and 209 now run through detached or resumable RNG/Kill/sound/spawn native paths in Projectile-live mode.
   Sixteen guarded managed/native fixtures passed with zero mismatches in a one-tick server run. The full
   release suite is 373/373 and both managed builds have zero errors. Kill/spawn fixtures and a paired 600-tick
   checkpoint remain required; ABI stays 24 and every other unaccepted style still uses managed AI.
121. **PASSED (CP25-135):** The production dispatcher now admits 135/210 styles. Styles 13, 27, 28, 64,
   89, 90 and 149 closed the latest group. The 381-test release suite and both managed builds pass; paired
   600-tick shadow/live traces equal `oracle/mybase.txt` at SHA-256
   `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`; ten save hashes are unchanged.
   ABI remains 24; 75 styles and P25-FINAL remain.

## Complete liquids (ABI 6)

1. **DONE:** Rust scheduler ranges, counters, reduced limits, panic/stuck handling, queue admission and
   buffer/deletion decisions.
2. **DONE:** Rust water/lava/honey/shimmer entry movement and merge selection with ordered host commands.
3. **DONE:** transactional native `SettleWaterAt` for existing-world load and fast settlement.
4. **PASSED:** 105 Rust tests and both C# builds with zero errors.
5. **PASSED:** shadow/live 600-tick traces match each other and `oracle/mybase.txt`; all exercised liquid
   counters are nonzero with zero mismatches; tile mirror and save hashes are unchanged.
6. **PASSED:** Rust-live uses a resumable transactional command pump and rolls back cursor, entries and tile
   changes on output-capacity failure. The server made 33 crossings with 32 multi-entry batches; the visible
   client made 19,820 crossings with 194 multi-entry batches.
7. **PASSED:** the isolated visible test advances the scheduler explicitly, making all 4,800 per-step
   queue/tile states and all seven phase hashes identical between C# and Rust. Screenshots, restoration and
   save hashes pass; evidence is `reports/liquid-demo-20261119-162316/REPORT.md`.
8. **BOUNDARY:** C# owns storage and host services. New-world dungeon classification is an explicit host
   predicate whose result is consumed by Rust.
# Collision completion

- ABI 19: remaining pure readers and hazards.
- ABI 20: step and conveyor entity-state ownership.
- ABI 21: sticky, tile-impact, and switch command ownership.
- Validate with `COLLISION_COMPLETE_SHADOW=1`, the 600-tick server oracle, and
  `./tools/run-collision-demo.sh Kingdom_of_Hoodlums`.

## Named gap: the achievement storage is never observed by any guard (P23-LAB-003)

The real achievement state, `Main.Achievements`, exists only in the **client** build (`Main.ClientInitialize`). The
dedicated server, where every laboratory run happens, never creates it. The laboratory guard protects the build where the
storage does not exist, and does not run in the build where it does. No guard, checkpoint or save check covers the real
storage. The `achievements.dat` file is not observed by any save check either.

Evidence: the server probe reports the manager null; the client logs (`reports/run-host-379412.log`,
`reports/run-host-379906.log`) show `killAchievementCommands=1`, so the path has executed once in the client arm. Neither
run left an `achievements.dat` anywhere on this machine. That is measured. Whether the completion itself ran is not
recorded, because the counter counts issued commands, not completions.

This is a limit of a server-only laboratory, not a defect in LAB-003. Closing it needs a client-build laboratory with the
guard on, which the standing rule (no client launches) does not allow here. The gap stays open until the operator decides.
# Historical Projectile ABI-25 status at checkpoint 140 (superseded by CP150)

Checkpoint 140 is accepted: 140 of 210 AI styles have native routes, 70 remain. Paired 600-tick shadow/live traces match `oracle/mybase.txt` byte-for-byte after hardening fixture dust/gore isolation. Continue the bounded post-140 AI groups; ABI 26 remains forbidden until P25-FINAL.

## Historical Projectile ABI-25 status (checkpoint 146; superseded by CP150)

146 of 210 AI styles now have native routes; 64 remain. Style 32 is the latest accepted route. The exact RNG
state-import repair makes guarded restore transactional across both C# and Rust streams. The 385-test release
suite, both managed builds, census and focused differential evidence pass. Continue ABI 25 only; do not begin
ABI 26 and do not claim Projectile completion until the managed AI fallback reaches zero and P25-FINAL passes.

## Historical Projectile ABI-25 status (checkpoint 150; superseded by the current status below)

150 of 210 AI styles now have native routes; 60 remain. Styles 54, 12, 8 and 4 add Rust-owned peer
separation/return/targeting, lava bounce and falling decisions, lava reflection/general motion, and fade/child
selection. The focused differential fixtures report zero Projectile and RNG mismatches. The complete release
suite passes 389 tests under the normal parallel harness; shared Projectile/tile tests use one consistent
projectile-then-grid lock order. Rust, server and client builds pass, the census finds all 210 styles and 147
helpers, and both private trees are lifecycle fixed points. Default, shadow, Projectile-live and full Rust-live
each record 600 baseline-identical ticks; live completes 718 authoritative scheduler transactions, shadow
records 978 Kill calls, ten save hashes are unchanged and no process survives. ABI stays 24. **NEXT:
`P25-AI-002` only**, then styles 3, 5, 6 and 7 and `CP25-155`; do not begin ABI 26.

## Active Projectile ABI-25 status (2026-11-26)

**PROJECTILE MODULE COMPLETE: ABI 25, 26 and 27 CLOSED (2026-11-28). `P25-FINAL`, `P26-FINAL` and `P27-FINAL` PASSED; exported ABI 27.** Smoke checks only since `CP25-160` (user decision); parity work waits until the user asks. Parity checks are deferred until the user asks (smoke checks only; `plans/p25-validation-notes.md`). `CP25-160` PASSED; smokes 165-212 PASSED. Styles 163, 150, 169, 206, 142, 197, 177, 100, 118, 155, 158, 29, 117, 140, 61, 147, 19, 81, 102, 53, 9, 45, 112, 22, 190, 121, 10, 92, 144, 88, 120, 204, 113, 108, 60, 99, 84, 205, 25, 15, 14, 66, 165, 16, 124, 62, 75, 67, 1 and 26 ported after the checkpoint (still in C# for now: 9 type 491, 121 the body link, 99 the counterweights, 75 the per-weapon branches, 26 the Pal held block).
**Method changed 2026-11-27 (user decision): port first, validate later.** Per style: port, `cargo build`, host build with
0 errors, route in `SchedulerAiRoute`, commit, and add the style to the unvalidated list in LOG.md ("Port first, validate
later"). Every five styles: one AI-only smoke run (no crash, exception or hang), then push. Controls, filtered sweeps
and the four guarded arms are deferred to a validation pass over the listed styles before `P25-FINAL`. Per style: implementation, `RunAi<N>Cases` on the style 7 runner, controls with
`tools/run-controls.sh <dir> <slots…>` (every passing mutant is a fixture gap or a proven equivalent), sweeps with
`PROJECTILE_SWEEP_STYLES`, route in `SchedulerAiRoute`, LOG entry (LOG.md). Styles 2, 3, 5, 6 and 7 were
admitted after CP150, and `P25-STACK-001` is closed. From style 6 on, a style row carries laboratory fixtures, controls
and filtered sweeps; the full sweeps and the four guarded arms run at each `CP25-` checkpoint, in parallel oracle slots
(LOG.md, "Checkpoint method changed" and "Oracle runs in parallel slots"). The exported native ABI is still **24**: only
`P25-FINAL` raised it to 25 on 2026-11-27; ABI 26 may begin.

**Suite: 441 tests, green under the default `cargo test`** (434 at CP150 plus seven tests added in the working tree, the last by plan 51). `P25-STACK-001` removed both stack
accommodations — `RUST_MIN_STACK` is in no config and `on_big_stack` is gone. Do not reintroduce either.

**NEXT: `P25-AI-005` (style 5).** A new session should start with "Handoff" at the end of this section. Phase A (blocks 1-6, pristine 24085-24206) passes its 8 fixtures with
`unexpected=0 result=PASS` and four classified controls. Phases B, C and D passed 2026-11-26; only the admission row remains; the plan-51 ledgers it waited on are repaired (below). Then styles 6 and 7, then `CP25-155`. Style 6 carries the only deferred
`WorldGen` dependencies in the projectile surface and its row plan must name them before any of it is written.

**What a reader must not re-derive.** The method hardened substantially during styles 2, 3 and 5, and the
rules below are not optional polish — each was paid for with a defect that reached a green result first. They
are stated in full in `plans/48-projectile-ai-dispatch.md` and `LOG.md`:

- **A control that passes means exactly one of three things, and nothing else can produce it:** the mutated
  value is not on the dependency path to any compared field (an equivalent mutant), the branch does not
  execute, or the field is not compared. Only the third devalues work already done.
- **Above that sits a precondition: the running artifact must be built from the source under test.** A
  restored source with a stale cdylib looks correct and behaves mutated. A restore is complete only when the
  source is proved clean *and* the library is rebuilt from it, with the build's own output as proof.
- **Comparisons default on for all styles.** A style-gated comparison is a defect waiting for the next style.
  Two were found this way: the phase-A comparator masking position, direction, spriteDirection and `ai[2]`
  across every style 3 phase, and the RNG-tail comparison gated to styles 2 and 3 so style 5's draws went
  uncompared. Masks are opt-in per phase, never inherited.
- **Unconditional writes belong in the first phase.** A split that defers a write executed on every path
  forces every earlier phase to mask the fields it touches. This includes an `if`/`else` that writes the same
  field on both branches, which disguises itself as type-specific.
- **A case name is a claim and needs checking like any other.** Three cases so far did not test what their
  names said.
- **Boundary and range constants need a case at the boundary**, or the mutation is an equivalent mutant.
- **Presentation slices create before the draws and finish after**, because `Dust.NewDust` consumes
  `Main.rand` before it returns.

**Open finding, 2026-11-25: twelve admitted styles have void kill evidence.** The laboratory's
command-kind-2 handler routed only a whitelist of styles to the native-copy path; every other style fell into
an `else` that set the native result to *the managed final record*, so the kill comparison agreed by
construction and could not fail. Styles **42, 69, 73, 76, 85, 101, 110, 114, 119, 148, 175 and 176** have
fixtures that issue kills and took that path, all admitted at or before CP150. Styles **36 and 145** take a
separate shortcut that forces `Active=0` and `TimeLeft=0` into the native record, so the two fields that
matter most for a kill are the ones left unverified.

**Where the finding stands (2026-11-26, after plans 49 and 50; detail in LOG.md from "P25-KILL-AUDIT-001
closure" onward).** The whitelist is removed, so the native-copy path is the kill path for every style.

- **Closed:**
  - The AI-only kill comparison is real for every style. The four fixtures that set no `Type` now use real
    types: `style-85-beam*` → 456, `style-69-tether` → 404, `style-110-invalid-town-target` → 584.
  - Types 456 and 404 are in the native kill gate, each with a failing-then-passing test and a mutation control.
  - killUnsupported is **9** in shadow and live (was 15).
  - Shadow/live handoff checkpoints at kill kinds 5 (damage, site ~2236), 7 (self-hurt, ~2244) and 47
    (lightning prepare, ~2362). Each compares the native record against the managed record captured before
    the managed service runs, and each has a mutation control that fires. Kind 7 is exercised by the fixture
    `style-1117-selfhurt-liquid-center`.
  - The kind-5 checkpoint found a real Rust defect: centre resizes that pristine writes as the inline
    integer-half idiom (`Kill()`, `Kill_Bombs_DoUsualKillCode`) used a float half. They now use
    `resize_projectile_record_mode(.., IntHalf)`. All 62 Rust resize sites are mapped in LOG.md "Part B
    resize table". Everything else correctly stays float half (pristine `Resize`/`Center`), and no Rust-only
    resize was found.
- **Closed by plan 51 (2026-11-26; the user chose to fix rather than accept; LOG.md "Plan 51"):**
  - 812/1467 (and the 145/192 pumps): laboratory AI kill checkpoint, managed record at `Kill()` entry against the
    native staged record, plus an AI kill sweep. 131 checkpoints in 57 styles, all agree. A Rust mutation control
    (style 76 `time_left`, which `Kill()` resets) fires the checkpoint and nothing else.
  - 1851: the census now requires KillRun's kind-5 checkpoint on the same kill (126 of 126 covered); its own
    comparison was by construction. A harness control fires.
  - 719: update-boundary sweep (managed `AI()`/`Damage()`/`Kill()` entries against scheduler commands 200/201/203
    on the production batch path); 144,344 boundaries agree. Commands with no managed method boundary (202,
    204-207, 101-117) are a stated limit.
  - Two production defects fixed on the way: style 11 was routed to a pump that cannot run it (live crash for light
    pets), and non-tile-colliding projectiles moved twice per update in live (ABI-24 scheduler phase 22).
- **Ledger repair done (the user chose to repair, 2026-11-26; LOG.md "Plan-51 ledger repair, round 1" and "round 2"):**
  the AI kill sweep is clean (0 divergences) and the update sweep has one boundary failure, type 535 (style 100), which
  the `managed-twice` control reproduces exactly (harness noise floor). Round 2 also fixed a server-tree defect: Stage B's
  properties made 25 `velocity.Normalize()` calls no-ops (rewriter mode `entity-struct-calls`; apply it after Stage B on
  a restored tree). Admissions can resume: next is style 5's admission row. Admission of 73 and 85 is unchanged (the
  user decided to keep both).
- **Known noise, not a defect:** shadow and live print 23 "Invariant Failed" lines (13 SyncProjectile, 10
  ReserveForLocalPlayer). All of them come from the startup kill sweep's own fixtures, never from Rust (LOG.md
  "The 23 'Invariant Failed' lines"). A fixture fix was tried and reverted: placing fixtures in
  `Main.projectile` collides with `LaboratoryGuard`'s slot restore and gives 396 false mismatches. The
  suggested redo is in LOG.md. It is parked, not owed for admission.

**Two known ceilings, which are not owed work.** Sound is uncompared method-wide: a sound is presentation,
not state, so no mutation can make the comparator fail on it, and every sound call is covered by trace only.
And the guarded arms are a regression net, not proof of production behaviour — they carry a projectile in
only 29 of 600 ticks, so they cannot distinguish a correct native route from one that is never called.
Production exercise is deferred to `P25-FINAL`, which must deliberately spawn every style and assert a
per-style live dispatch count above zero.

### Handoff: picking this up in a new session (2026-11-26)

**Working tree.** Plans 48-51, style 5 phases B-D and the plan-51 ledger repair (rounds 1 and 2) are committed.
The user's standing authorization (2026-11-25) covers driving ABI 25 to completion: commit at each `CP25-` checkpoint
and at the end, then push. (Superseded: ABI 25 closed 2026-11-27.)

**Read, in order:**
1. This section.
2. `plans/48-projectile-ai-dispatch.md`: the admission method, and from about line 446 the style-5 phase
   split (phase B owns type 503 end to end).
3. `plans/49-kill-audit-closure.md` "Ground rules". They apply to every row. Then `plans/51-kill-site-closure.md`.
4. The LOG.md entries from "P25-KILL-AUDIT-001 closure" to the end.
5. The header comments of `tools/run-oracle-server.sh`.

**Verified state at handoff:**
- `cargo test -p terraria_rs`: 448 passed (after the plan-51 ledger repair).
- AI-only repro: `result=PASS`, 0 MISMATCH.
- Guarded arms (default, shadow, live; 600 ticks; `PROJECTILE_LAB_GUARD=1`) all hash
  `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`, which is `oracle/mybase.txt`.
- killUnsupported is 9 in shadow and live.
- The sandbox saves match `reports/projectile-abi25/kill-audit/saves-before.sha256`.

**Run hygiene, learned the hard way:**
- One TerrariaServer at a time. The script refuses to start a second.
- Stop a server only by PID, never `pkill -f`.
- Set `ORACLE_WAIT_CAP=900` for guarded arms. Shadow and live take about 600-650 s, and the output file stays
  empty until the very end, so an empty file mid-run is not a hang.
- This is a laptop. After each run, check `journalctl --since "<start>" | grep "PM: suspend"`, and discard any
  run that a suspend overlapped.
- Rebuild both the cdylib and the server after any source change, and quote the build output.

**NEXT:**
1. `P25-AI-005` phase B: **passed** 2026-11-26 (LOG.md "P25-AI-005 phase B").
2. Phases C and D: **passed** 2026-11-26 (LOG.md). All four style-5 phases are done; only the admission row remains.
3. Then the admission row (the plan-51 ledgers are repaired; LOG.md "Plan-51 ledger repair, round 2").
