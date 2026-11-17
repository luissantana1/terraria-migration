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
| 4 | `Main.DamageVar` **core** | `damage_var_roll` (`:437`) | **PASSED** — in situ: 2 scale and 2 round calls, 0 mismatches; sweep 12,555 scale and 12,956 round calls, 0 mismatches; `rng` identical live. The luck branches are **unreached** (both in-situ calls have luck 0). See [LOG](LOG.md#step-4--damagevar-core--passed-luck-branches-unreached) |
| 5 | `NPC.ScaleStats` | `scaled_stats` + `sample_curve` (`crates/sim/src/npcs.rs:588`, `:557`) | **DEFERRED to Step 5, by decision 2026-11-17.** Not a Step 3 unit: it mutates NPC fields, reads `Main` statics, and its bulk is a 330-line per-type switch. A sweep over 523 NPC types would compare our copy of the table against itself and agree regardless of correctness, so it cannot be verified the way arithmetic can. Belongs with the NPC subsystem when its state moves into native memory; porting it now means porting it twice. The one genuinely pure piece inside it, `GameDifficultyData.Sample` (linear interpolation, ~5,000 calls a run, donor `sample_curve`), is the natural first unit when that step comes. Census: [LOG](LOG.md) |
| 6 | pick power / tile hardness | `swing_damage` (`crates/sim/src/tiles.rs:205`) | **Blocked on scripted player input** — the synthetic player presses no keys. The input mechanism is the work; see [plans/05](plans/05-finish-the-pure-tier.md) item 5 |

Excluded by the guide's "no global state, no RNG" rule: anything touching `Main.rand` (which
`WorldGen.genRand` aliases), anything reading `Main` statics, anything that writes a `Tile`.
