# Steps

One row per replaced unit, plus the groundwork steps. Status: `not started`, `in progress`,
`blocked`, `passed`, `reverted`.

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
| 6 | pick power / tile hardness | `swing_damage` (`crates/sim/src/tiles.rs:205`) | **UNBLOCKED, with a stated limit.** The mining path is now driven with real tile state via a direct `Player.PickTile` (batch 08 piece 1), deterministic across runs. Input-to-mining integration is **not** covered and cannot be headless — see "The oracle's structural limit" below. Port against that limit, and **measure** the dirt swing count rather than citing the derived 3 |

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
