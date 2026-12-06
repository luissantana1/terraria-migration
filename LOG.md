# Migration log

One entry per step, in the format `../RUST_MIGRATION_GUIDE.md` specifies.

---

## Step 1: Hook path works (inherited)

Date: 2026-11-16
Replaced: nothing. This records that the guide's Step 1 question is already answered, so it is not
re-run from scratch.

Reads and writes (from decompile): `Terraria.Main.RefHookUpdate`, called from `Main`'s update path
in `../terraria-reference/decompiled-hookonly/Terraria/Main.cs`. It reads `Main` statics and writes
only its own output files, gated on `REF_*` environment variables.

Inputs and outputs: environment variables in, text and TSV dumps out. Inert when unset.

Shadow result: n/a — no replacement.

Oracle hashes before / after: **not measured.** The probes are env-gated and inert by default, but
no oracle exists yet to prove the build without them matches the stock `Terraria.exe`. Step 0 must
establish this; until it does, treat "the hook build behaves like the original" as assumed, not
shown.

Tolerance: n/a.

Decision: **accepted, with the caveat above.** The guide offers two paths — runtime hooking with
Harmony/MonoMod, or editing the decompiled source — and lists the first as unverified under this
Mono build. The project took the second, which is the guide's documented fallback
(`RUST_MIGRATION_GUIDE.md` Step 1, "If the hook fails"). It builds with Roslyn `csc` offline
against the Mono BCL and runs under the game's bundled Mono, and **89** distinct `REF_*` probes have
been driven through it (6 setup, 13 one-shot dumps, 40 state controls, 12 per-tick traces,
5 capture) -- an earlier draft of this file said "roughly forty", which was an undercount. Harmony and MonoMod remain untested and are not needed.

Consequence for later steps: method replacement happens by editing `decompiled-hookonly/` and
rebuilding, not by runtime patching. That makes "keep the C# method disabled, not deleted"
(Step 7) a source edit, and it means every replacement costs a full rebuild.

---

## Step 2: Rust library loads under Mono

Date: 2026-11-16
Replaced: nothing yet — this proves C# can call Rust.

Reads and writes: n/a.

Inputs and outputs: `trs_add(i32, i32) -> i32`, pure, wrapped in `catch_unwind`.

Shadow result: pending.

Oracle hashes before / after: pending Step 0.

Progress:

- `rust/` created as a cargo workspace with crate `terraria_rs`, `crate-type = ["cdylib"]`,
  toolchain pinned in `rust-toolchain.toml`.
- `trs_add` exported with the C ABI and `catch_unwind`, plus `trs_abi_version` so a stale `.so`
  beside a fresh host fails loudly rather than silently.
- Built: `target/release/libterraria_rs.so`, 411208 bytes. `nm -D --defined-only` shows both
  `trs_add` and `trs_abi_version` as `T`, so the symbols are exported and undecorated.
- Unit tests pass: integer overflow wraps rather than panicking (C#'s `int` arithmetic is unchecked
  by default, so Rust must wrap to match), and a panic inside an export comes back as the failure
  value instead of unwinding.

Still to do, and none of it is proven yet: the `DllImport` on the C# side, placing the `.so` where
the bundled Mono finds it (**not** in the game install — likely `LD_LIBRARY_PATH` or beside
`runtime/`), and a startup log line verified in a real run. The guide's pass criterion is the call
returning the expected value *under Mono*, which a host-side `cargo test` does not show.

Decision: pending.

---

## Step A: the migration host

Date: 2026-11-16
Replaced: nothing. This creates the tree that every later replacement edits.

What was done:

- `../terraria-reference/decompiled-hookonly/` copied to `host/` (45 MB, 1551 `.cs` files). Chosen
  over `decompiled-pristine` because it is the only tree with both a build script and a known-good
  binary, and it carries the 89 `REF_*` probes plus `PortDiag/`.
- `tools/build-host.sh`: a copy of the reference's `build-hookonly.sh` with only the four path
  variables changed (`MIG_ROOT`/`REF_ROOT` split, `SRC=host`, `OUT=build-host`,
  `REPORTS=reports`). Verified line-by-line identical from the reference list onward, so the
  compiler flags, the Mono BCL reference set and the 100 embedded resources are unchanged.
- `Terraria.PortDiag.StressDriver.Tick()` wired into `host/Terraria/Main.cs:18628`, the first
  statement of `DoUpdate_F7_ToggleGraphicsDiagnostics`. It ships in the hookonly tree but nothing
  called it there; the live call site is `decompiled/Terraria/Main.cs:18622`. Only the `Tick()` call
  was taken, not the `PORTDIAG_TIMELOG_DELAY` auto-capture block beside it, to keep the divergence
  minimal. Inert unless `PORTDIAG_STRESS=1`.

Build: `csc exit=0 errors=0 warnings=698`, `build-host/Terraria.exe` 28,116,480 bytes (the
reference's is 28,115,968 — the 512-byte growth is the one added call).

Decision: **accepted.**

Caveat, unchanged from Step 1: the host inherits ~1,273 changed `Main.cs` lines versus pristine, so
behaviour is preserved *relative to the hook build*. Step B builds the apparatus to test that.

---

## Step B: a stock-behaviour baseline

Date: 2026-11-16
Replaced: nothing. This is the control the host is measured against.

**The plan's estimate was wrong.** It assumed making `decompiled-pristine` build was a two-line
change because `build.sh` and `build-hookonly.sh` differ only in `SRC`/`OUT`. In fact pristine does
not compile at all: **111 errors across ~20 files** (CS0246 36, CS1620 35, CS0571 19, CS0030 9,
CS0266 5, CS1540 4, CS0269 2, CS1061 1), all ILSpy decompilation artifacts — the `DECOMPILE_GUIDE.md`
Check 5 fixes. The first four surface in `Social/Steam/Lobby.cs`, where the nested type
`CallResult<T>.APIDispatchDelegate` is rendered as `APIDispatchDelegate<T>`; that file's
`.orig` backup in the hookonly tree is byte-identical to pristine's, which confirms the pattern.

**The fix, mechanically.** Every one of those fixes already exists in `decompiled-hookonly`, mixed
in with the instrumentation. The two are separable by marker: a file whose hookonly version mentions
`REF_`, `RefHook`, `PORTDIAG`, `PortDiag`, `GapTimers`, `StressDriver` or `refStarted` is
instrumented; otherwise its only change is a decompiler fix.

- **39 files** taken from hookonly (pure compile fixes).
- **11 files** left at their pristine contents (stock behaviour): `Main.cs`, `Player.cs`, `NPC.cs`,
  `Mount.cs`, `Cloud.cs`, `Liquid.cs`, `WorldGen.cs`, `TimeLogger.cs`,
  `WorldBuilding/WorldGenerator.cs`, `GameContent/Liquid/LiquidRenderer.cs`,
  `GameContent/Drawing/NextHorizonRenderer.cs`.
- `PortDiag/` is absent from the baseline (it has no pristine counterpart).

Result: `pristine/` + `tools/build-pristine.sh` → `csc exit=0 errors=0 warnings=698`,
`build-pristine/Terraria.exe` 28,063,232 bytes. The matching warning count is a weak but welcome
signal that the two builds saw the same code modulo instrumentation.

**Status: apparatus ready, comparison NOT yet run.** The A/B needs the Step C oracle. Until it is
run, "the host behaves like stock" remains assumed.

---

## Step C (partial): the RNG census

Date: 2026-11-16

The hook pins four generators at `refStarted` (`host/Terraria/Main.cs:63955-63965`): `Main.rand`
(12345), `Cloud.rand` (12346), `TileDrawing._rand` (12347) and `TileFrameSeed`. The census finds
**90 RNG constructions** in the tree, so that is not the whole picture.

**Not a hazard — guarded reassignments of `Main.rand`.** Seven sites assign `Main.rand` a
clock-seeded generator: `Dust.cs:83`, `Gore.cs:1376`, `Item.cs:509`, `Item.cs:49678`,
`Netplay.cs:248`, `Netplay.cs:432`, `Graphics/Light/TileLightScanner.cs:3185`. All are
`if (Main.rand == null)` null-guards (checked individually), so none fires once the hook has
assigned it. Worth a startup assertion anyway, because one firing would silently discard the pin
and void the oracle.

**A real hazard — the pin happens late.** `refStarted` runs after world load, so any draw during
load or worldgen comes off a clock-seeded stream. Acceptable only because the oracle uses a
pre-generated, fixed world; it must never be used with a generated one.

**Open, and to be resolved before the Step C pass criterion:**

- Per-effect instances constructed with the parameterless (clock-seeded) ctor: the sky classes
  (`MoonLordSky`, `SlimeSky`, `VortexSky`, `BlizzardSky`, `MartianSky`), `Audio/SoundStyle.cs:8`,
  `GameContent/RGB/EyeballShader.cs:42`. Mostly presentation, and excluded if the hash follows
  `Sim::state_hash` in omitting visual effects — but that has to be a decision, not an oversight.
- `GameContent/FishDropRules/FishingContext.cs:8` — clock-seeded and **gameplay-affecting**.
- `HitTile.cs:38` and `:115` — tile-damage state, gameplay-affecting.
- `Utilities/FastRandom.cs:39` — seeded from `Guid.NewGuid()`.
- `Utilities/WeightedRandom.cs` — 4 constructions, needs reading.

Decision: pending the rest of Step C.

---

## Step C: the per-tick oracle and run control

Date: 2026-11-16
Replaced: nothing. This is the instrument every later step is judged with.

**Design decision, departing from the plan.** The plan put the hash in the `REF_*` hook. That is
wrong: the `REF_*` family exists only in the instrumented tree, but the oracle has to run in **both**
arms of the Step B A/B. So it is a self-contained file, `Terraria/PortDiag/Oracle.cs`, added
unchanged to `host/` and `pristine/`, with its own `ORACLE_*` prefix and one call site each
(`Main.DoUpdate`, before anything else runs). It is the thermometer, not the experiment.

- `ORACLE_HASH=<path>` records one line per update tick; unset, the file does nothing.
- `ORACLE_TICKS=<n>` flushes and exits 0. Vanilla never exits on its own.
- `ORACLE_RECT=x,y,w,h` picks the hashed tile rectangle (default 64x64 on spawn).
- Output is the project's existing trace format, so `trace_compare.py` reads it unmodified:
  `ORACLE tick=0 hash=0x… he=0x… ht=0x… hw=0x… hl=0x… hh=0x… hf=0x… px=… py=… vx=… vy=… life=… npcs=… projs=…`
- `tools/run-oracle.sh host|pristine <world> <out> [ticks]` stages the build, runs it in the
  sandbox, waits for it to exit, and re-checks the real saves' md5s.

### PASS CRITERION MET

Two runs, same world, 600 ticks: **identical hashes on all 600**, verified both by `diff` and by
`trace_compare.py` (exit 0, 14 fields, "ok over 600 values" each). Each run produced **599 distinct
hashes of 600**, so the run is non-trivial — state genuinely evolves, the same guard the engine's
determinism test applies (`crates/sim/tests/determinism.rs:595`).

### What it took: six defects, in the order they appeared

1. **Relative output path.** The launcher `cd`s into `runtime/`, so `oracle/x.txt` resolved under
   `runtime/`. The game died with `DirectoryNotFoundException` out of `Oracle.Init`. Absolutised in
   the script, and `Init` now catches and *disables itself* rather than taking the run down — an
   instrument must never be able to kill the experiment.
2. **`Init` ran before the world loaded.** `Main.spawnTileX` was still 0, so the default rectangle
   came out `-32,-32,64x64` — entirely out of bounds. Initialisation now waits for the first
   non-menu tick.
3. **`REF_WORLD` is a path, not a name.** It goes straight to `WorldFile.GetAllMetadata()`
   (`host/Terraria/Main.cs:63370` → `:64002`), which threw `FileNotFoundException:
   Kingdom_of_Hoodlums`. The script now resolves a bare name against the sandbox's `Worlds/`.
4. **Focus pausing.** One 600-tick run recorded **1 distinct hash** while its pair recorded 599:
   Terraria pauses when its window loses focus, and a run launched behind another window records
   the same frozen state every tick. Fixed with the hook's existing `REF_IGNORE_FOCUS=1`
   (`Main.cs:17314`). This one is a trap for anyone running two arms back to back.
5. **Unallocated tiles hashed as distinct from empty ones.** `Main.tile` is lazily allocated; a
   null means "not touched yet", which is memory management, not game state. Now hashed as zeros.
6. **Tile framing is presentation, not state — the decisive one.** After (5) two identical runs
   still disagreed on every tick while every *printed* field matched exactly. Rather than guess
   again, the hash was split into per-component sub-hashes in one rebuild. The result was
   unambiguous: `he` (entities), `ht` (type), `hw` (wall), `hl` (liquid) and `hh` (header) all
   matched over 300 ticks and **only `hf` diverged**. `frameX`/`frameY` are the tile's visual
   sprite variant, computed lazily by `WorldGen.TileFrame` as tiles come into view, so they follow
   draw order. They are excluded from the hash on the same principle that makes the engine's
   `state_hash` exclude visual effects, and still emitted as a diagnostic column. The divergence is
   intermittent — a later pair agreed on `hf` — which is itself evidence it is timing-dependent.

### What this does NOT yet show

- **The run is idle.** There is no input log yet, so the player stands at spawn for 600 ticks
  (`px`/`py` constant, `npcs` 2→3, `projs` 0). Determinism under motion, combat and tile edits is
  unproven and is the next thing to establish.
- **The clock is still not locked.** `IsFixedTimeStep` and vsync are untouched; determinism held
  anyway at 600 idle ticks. Do not read that as "the clock work is unnecessary" — read it as
  "untested under load".
- **The Step B A/B still cannot run.** The baseline tree has no hook, so it has neither `REF_WORLD`
  to load a world nor `REF_IGNORE_FOCUS` to stay unpaused, and `Oracle.Tick` therefore never leaves
  the menu check. The baseline needs its own minimal world-entry and focus override — `ORACLE_WORLD`
  and `ORACLE_NOPAUSE`, in `Oracle.cs` so both arms share one mechanism. **That is the next task,
  and until it is done "the host behaves like stock" remains assumed, not shown.**

Decision: **accepted** for the idle case; reopened as soon as inputs exist.

---

## Step B (concluded): the host behaves like stock

Date: 2026-11-16

**Result: PASS.** Instrumented host vs stock baseline, 600 ticks, same world, same entry path:
`hash` identical on all 600, and so are `he`, `ht`, `hw`, `hl`, `hh` and every printed field
(`px`, `py`, `vx`, `vy`, `life`, `npcs`, `projs`). Verified with `trace_compare.py` unmodified.

The one mismatch is `hf`, tile framing — the field already excluded from the hash as presentation,
and already shown to differ intermittently between two runs of the *same* build. Expected, not a
failure.

This closes the caveat carried since Step 1. "The hook build behaves like the original" is now
**shown** rather than assumed, for an idle 600-tick run.

### Unblocking it: both arms now share one entry path

The baseline has no `REF_*` hook, so it had no way to load a world or stay unpaused. Rather than
give it a second mechanism, both arms now enter through `Oracle.cs`:

- `ORACLE_WORLD=<path>` — loads the first `loadStatus == Ok` character and plays the world,
  mirroring the hook's sequence (`host/Terraria/Main.cs:63986-64003`).
- `ORACLE_NOPAUSE=1` — forces `wantsToPause = false`, called from `Main.DoUpdate` in both trees.
- `ORACLE_WARMUP` — ticks to settle on the menu first (default 120).

`run-oracle.sh` leaves **every** `REF_*` unset, so in the host arm `RefHookUpdate` returns at its
master gate and all 89 probes are inert. That is the condition the A/B needs, and it means the two
arms differ only in the presence of instrumentation, not in how they start.

### Three things found while doing it

1. **`WorldGen.playWorld()` fails if called too early, silently.** The load runs on a thread-pool
   thread, so the failure surfaces only as `menuMode=200` and `WorldGen.loadFailed=true`. Gating on
   `Main.menuMode == 0` was not enough on its own: **the first attempt still fails and a retry
   succeeds**, every time, in both arms. The retry (bounded at 5) makes runs reliable, but the
   underlying readiness condition is *masked, not understood*. Worth revisiting before anything
   depends on first-attempt timing.
2. **The marker-based split in the earlier Step B entry was too narrow.** It matched `REF_` with an
   underscore, so a plain `"REF ..."` string slipped through and three files were taken from
   hookonly that mention it: `Program.cs`, `Social/SocialAPI.cs`, `Social/Steam/CoreSocialModule.cs`.
   Inspecting them changes the picture — the hookonly tree diverges from pristine in **three**
   categories, not two:
   - *decompiler fixes* (the bulk),
   - *sandbox enablement* — `CoreSocialModule.cs` replaces a `MessageBox` + `Environment.Exit(1)`
     when Steam is not running, and `SocialAPI.cs` skips the social modules. **Both arms need
     these**; without them neither build runs offline at all,
   - *measurement instrumentation* — the `REF_*` hook and `PortDiag`, host only.
   So the baseline correctly keeps the first two. The only instrumentation in it is one
   `Console.WriteLine("REF main.Run returned")` in `Program.cs`, which is behaviourally inert.
   **"Stock" here therefore means "stock behaviour with the minimum changes needed to compile and
   run offline", not literally ILSpy output.** That is the honest claim and the A/B supports it.
3. The oracle's own entry path is now the one both arms use, so a future change to it changes both
   arms together — which is the property that makes the comparison meaningful.

### Still not shown

The run is idle: no input log yet, so the player stands at spawn for 600 ticks. Determinism and
equivalence under motion, combat and tile edits remain unproven, and that is the next gate.

Decision: **accepted.**

---

## Step C (addendum): why the first world load always failed

Date: 2026-11-16

The previous entry recorded that the first `playWorld()` attempt always failed and a retry always
succeeded, and flagged it as **masked, not understood**. It is now understood and fixed; the retry
no longer fires.

**The cause.** `WorldFile.LoadWorld` catches everything and stores the exception in
`WorldFile.LastThrownLoadException` (`pristine/Terraria/IO/WorldFile.cs:148`, set at `:792`),
which nothing prints. Logging it gave the answer immediately:

```
System.NullReferenceException
  at Terraria.Main.ClearCachedTileDraws ()
  at Terraria.WorldGen.clearWorld ()
  at Terraria.IO.WorldFile.LoadHeader (BinaryReader)
  at Terraria.IO.WorldFile.LoadWorld_Version2 (BinaryReader)
  at Terraria.IO.WorldFile.LoadWorld ()
```

`Main.ClearCachedTileDraws` (`pristine/Terraria/Main.cs:21985`) dereferences `TilesRenderer`
(`:2385`). Loading a world calls `clearWorld()`, which calls it — so **a world cannot be loaded
until the tile renderer has been constructed.** Before that it throws, on the thread-pool thread
running `playWorldCallBack`, where the exception is swallowed and surfaces only as `menuMode=200`
with `WorldGen.loadFailed=true`. `Main.menuMode == 0` was never the right gate: the main menu is up
well before the renderers exist.

**The fix** is the condition the `REF_*` hook already uses (`host/Terraria/Main.cs:63964`):

the hook's own readiness condition: `Main.instance`, its `TilesRenderer` and its `WallsRenderer`
must all be non-null, and `TextureAssets.Item[0]` must be loaded.

The background-stability half of the hook's gate (`refLoadStable >= 60`) is deliberately **not**
copied: that exists for visual capture repeatability and has nothing to do with loading a world.

**Result.** First attempt succeeds, in both arms: `retries: host=0 base=0`. The Step B A/B re-run
after the change still passes — `hash` identical over 600 ticks, `hf` differing as expected.

The bounded retry is kept as insurance but should now never fire; if it does, the readiness
condition has changed and the diagnostic line will say so.

**Worth carrying forward:** `LastThrownLoadException` is the pattern here. Terraria swallows
exceptions on background threads in several places, so any future "it just silently does nothing"
should start by looking for a stored exception rather than by adding retries.

---

## Step C (continued): input record/replay, and the gate FAILS under input

Date: 2026-11-16

### What was built

`Oracle.Input()`, called from `DoUpdate_HandleInput` immediately after `PlayerInput.UpdateInput()`
in **both** trees — the same point the hook injects at, so a replay overrides the keyboard instead
of racing it.

- `ORACLE_INPUT_RECORD=<path>` writes the triggers the game just read.
- `ORACLE_INPUT_REPLAY=<path>` overwrites them from a file.
- Format, matching the project's other traces:
  `INPUT tick=0 u=0 d=0 l=0 r=1 j=1 t=0 g=0 ml=0 mr=0 mx=512 my=300`
  (Up, Down, Left, Right, Jump, Throw, Grapple, MouseLeft, MouseRight, mouse position.)

Nothing like this existed anywhere: the hook's `RefScriptInput` (`host/Terraria/Main.cs:63075`) is
procedural (hold Right for N frames, jump every P), and the engine's determinism test hardcodes
Rust const tables. Past the end of a log the player stops rather than repeating the last frame,
which would be a silent divergence.

Validated with a synthesised log (`oracle/walk-jump.input`): hold Right for 600 ticks, jump 12
ticks in every 90. The player moves — `px` 33518 → 35244.6, with falls and tile collision — where
every earlier gate had it standing still.

### RESULT: the determinism gate FAILS under input

Two host runs, same input log, same world: **identical for 403 ticks, diverging at tick 404.**

Everything printed matches at the point of divergence, in both runs:

```
tick=404 px=34667.62 py=3830 vx=2.97998643 vy=0 life=100 npcs=3 projs=0
```

Only `he` (the entity sub-hash) differs, and the tile sub-hashes `ht`/`hw`/`hl`/`hh` match over all
600 ticks. So **the player is fully deterministic under replay** and the divergence is in NPC
detail — one of the three active NPCs differs in position, velocity, type or life.

The two outcomes are *stable*: across six runs the tick-404 hash is always one of exactly two
values (`0xeca349dd7fb00aba` or `0xfe91146d836db169`). This is a bimodal race, not drift.

### What was ruled out

- **RNG seeding.** `PinRandom()` was added to `Oracle.cs` — `Main.rand`, `Cloud.rand`,
  `TileDrawing._rand` by reflection, and `TileFrameSeed` — mirroring the hook
  (`host/Terraria/Main.cs:63975-63984`), because the hook's pinning only runs when `REF_WORLD` is
  set and the A/B deliberately leaves every `REF_*` unset. **It changed nothing**: the same two
  hashes, at the same tick. Worth keeping regardless; the hole was real even if it is not this bug.
- **Pinning too early.** Moved from before `playWorld()` to the first in-world tick, so world
  loading's own draws (`checkXMas`, slime rain, world-specific monsters) cannot leave the stream at
  a varying position. **No change.**
- **Persisted sandbox state.** World and player md5s are byte-identical before and after a run, and
  `config.json` has not been written since 7 November. Nothing carries over between runs.
- **Run ordering.** Not simply "first run vs second": two runs launched alone landed in different
  clusters.

### Leading hypothesis, NOT yet tested

`Main.rand` is shared between update logic and **draw-time** effects — dust and gore draw from it —
and draws-per-update is not fixed: vsync is still on (`Main.cs:17140`, re-forced at `:69192-69195`)
and `IsFixedTimeStep` is untouched. If a run renders a different number of frames per update, the
shared stream advances by a different amount, and the first NPC behaviour that consults it diverges
while the input-driven player does not. That matches every observation: player exact, NPCs not,
bimodal, insensitive to seeding.

**This makes the deferred "lock the clock" item a prerequisite rather than a nicety.** It was
previously deferred on the grounds that determinism held without it — true only because the run was
idle. The next test is `IsFixedTimeStep = true`, `TargetElapsedTime` 1/60, vsync off, then re-run
this exact gate.

Decision: **Step C reopened.** The idle pass stands; the gate that matters does not pass yet, and no
replacement should be measured against the oracle until it does.

---

## Step C (root cause): why the windowed client cannot be bit-deterministic

Date: 2026-11-16

The input gate's tick-404 divergence is fully explained. The answer is not RNG seeding, not world
phase, not threading, and not the clock — it is that **the draw path consumes the same `Main.rand`
as the simulation, at a rate the compositor controls.**

### The chain of evidence

1. **Narrowed to one NPC.** Dumping every active NPC per tick (`ORACLE_NPC_FROM`/`_TO`): the first
   differing line is tick 404, slot 2, a **Demon Eye**. `x` identical, `vy` 1.5 vs 1.49 — exactly
   one AI step. It releases from its velocity cap two ticks apart between runs.
2. **Ruled out phase and clock.** `Main.GameUpdateCount` and `Main.time` are identical on every
   tick of both runs. The world is the same age; the player, tiles, walls and liquids all match.
3. **Measured the RNG cursor directly.** `UnifiedRandom` keeps a private `inext`
   (`pristine/Terraria/Utilities/UnifiedRandom.cs:14`); reading it by reflection reports the stream
   position without disturbing it. At tick 404 four runs of identical input read **33, 14, 4 and
   25**. Two runs with the *same* state hash had different cursors, so the drift is continuous and
   the apparent "two clusters" were an artifact of one sample point.
4. **Located the first divergence.** All runs agree for three ticks (`0 → 8 → 17`), then split at
   tick 3: one consumed 9 further draws, the others 20.
5. **Attributed the extra draws to a phase.** Sampling the cursor at the top of `Main.Draw` as well:
   a tick with `draws=1` advances the cursor by ~20, a tick with `draws=0` by exactly **9**. The
   ~11 extra are the draw path. Dust and gore draw from `Main.rand`.
6. **The draw rate is not constant and not controllable.** 19-22 ticks out of 300 had no draw at
   all, varying run to run.

### The mechanism

`Main.cs:17141`, inside `DoUpdate` and therefore **recomputed every update**:

it assigns `IsFixedTimeStep` from `ThrottleWhenInactive && !IsActive`.

`IsActive` is window focus. Lose focus, `IsFixedTimeStep` becomes true, FNA starts catching up with
several updates per draw, and the shared stream advances by a different amount. Eventually an NPC
AI call lands on a different number and the state diverges.

### What was tried, and failed

| Attempt | Result |
|---|---|
| Pin `Main.rand`, `Cloud.rand`, `TileDrawing._rand`, `TileFrameSeed` | No change — the hole was real but is not this bug |
| Pin after world load rather than before | No change |
| `IsFixedTimeStep = false` once at startup | Silently undone; 96 draws per 120 updates |
| `IsFixedTimeStep = false` every tick | Better (119/120) but still drifting — the assignment is overwritten later in the same method |
| `FastParallel.ForceTasksOnCallingThread = true` | No change |
| `FrameSkipMode.Off` + `ThrottleWhenInactive = false` every tick | **Worse and wildly unstable**: 241, 65 and 1 no-draw ticks across three runs |

### Conclusion

On this setup the windowed client **cannot** be made bit-deterministic from inside the game. The
draw rate is set by the window manager and the compositor; the draw path consumes the shared
generator; and the migration forbids giving it a separate one, because that would change behaviour.

### The way forward: run the oracle headless

`TerrariaServer.exe` is "the same game logic without the window", and the whole frame-skip block is
inside `if (!dedServ)` (`pristine/Terraria/Main.cs:17135`). A dedicated-server oracle has **no draw
path at all**, so the entire class of nondeterminism disappears rather than being suppressed. It is
also the right scope: the first replacements are simulation, not rendering.

`decompiled-server/` already exists (1548 `.cs` files) but has never been built here — it needs its
own build script and its own `Oracle.cs` call sites, and the client-side input replay has to be
reworked, since the server has no local player.

The alternative, if the client oracle is wanted, is a virtual display (Xvfb) so the draw rate is
fixed and unoccluded. **Xvfb is not installed on this machine** (`Xvfb` and `xvfb-run` both absent).

Decision: **Step C blocked on a decision about the headless route.** The idle client gate and the
Step B A/B both stand; the input gate cannot pass on the windowed client.

---

## Step C (final): the elimination, under controlled conditions

Date: 2026-11-16

The previous entry blamed window focus and dropped frames. That was **partly wrong**, and the
controlled re-test corrected it. The operator left the windows untouched for the runs below.

### What the controlled runs showed

`active=` (Terraria's `IsActive`) was recorded per tick. It is **0 on every tick of every run** —
the window never becomes active in FNA's view even when nobody touches it. That does not matter,
because `ThrottleWhenInactive = false` makes the focus term of `IsFixedTimeStep` irrelevant: two of
three runs dropped exactly **one** frame out of 450, at tick 0, identically.

And they still diverged. With `draws` identical on all 120 compared ticks, `GlobalTimeWrappedHourly`
identical, `Main.time` identical, `GameUpdateCount` identical and the **state hash identical for
120 ticks**, the RNG cursor still differed from **tick 1** (8 vs 10) and stayed offset.

So the draw *ratio* was never the whole story. Something consumes a sporadic extra ~2 random
numbers, throughout the run, under conditions that are otherwise bit-identical.

### Everything tried, and the result

| # | Attempt | Result |
|---|---|---|
| 1 | Pin `Main.rand`, `Cloud.rand`, `TileDrawing._rand`, `TileFrameSeed` | no change |
| 2 | Pin after world load instead of before | no change |
| 3 | `IsFixedTimeStep = false` once at startup | undone by `Main.cs:17141`; 96 draws/120 updates |
| 4 | `IsFixedTimeStep = false` every tick | 119/120, still drifting |
| 5 | `FastParallel.ForceTasksOnCallingThread = true` | no change |
| 6 | `FrameSkipMode.Off` + `ThrottleWhenInactive = false` every tick | draw ratio fixed (1 drop in 450), **still diverges** |
| 7 | Settle 120 in-world ticks, *then* pin and start recording | **still diverges** (tick 3, tick 129) |

### Verified identical between runs, and therefore not the cause

`draws` per tick · `GlobalTimeWrappedHourly` · `Main.time` · `Main.GameUpdateCount` · `active` ·
the player's full state · tile type, wall, liquid and header sub-hashes.

### Conclusion

The remaining consumer is sporadic, small (~2 draws) and survives a fixed draw ratio, a settled
re-seed, single-threaded `FastParallel` and an identical real-time profile. The most likely
explanation left is a consumer that is genuinely concurrent — `UnifiedRandom` is not thread-safe,
and a worker drawing from `Main.rand` alongside the main thread interleaves nondeterministically
(note the `Main.rand == null` guard in `Graphics/Light/TileLightScanner.cs:3185`, which only makes
sense if that code can run where `Main.rand` is not yet set).

Pinning that from inside would mean giving those consumers their own generator — a behaviour
change, which the migration forbids.

**The recommendation is unchanged but now rests on elimination rather than a single hypothesis:
run the oracle headless.** `TerrariaServer` has no draw path, no dust, and no visual lighting
work — the whole block is inside `if (!dedServ)` (`pristine/Terraria/Main.cs:17135`). The class of
nondeterminism stops existing instead of being suppressed, and it is the right scope: the first
replacements are simulation, not rendering.

Honest limit of this conclusion: it is "every in-client lever I could find, tried and measured",
not a proof of impossibility. A reader who finds the concurrent consumer could reopen it.

---

## Step C: PASSED, headless

Date: 2026-11-16

**Two 600-tick runs of `TerrariaServer`, byte identical.** `trace_compare.py` reports every field
ok over 600 values — `hash`, `he`, `htile`, `guc`, `time`, `players`, `npcs`, `projs`, and
critically **`rng` with max error 0**: the RNG stream cursor, the thing that could never be pinned
on the client, is now identical tick for tick. Three earlier 300-tick runs agreed pairwise as well.

The guide's Step 0 criterion is met.

### What it took

1. **`server/`** — `decompiled-server` copied in, then the 38 decompiler fixes transferred
   automatically from the already-fixed client tree (for each file the server shared verbatim with
   the raw decompile). Two server-specific files were left alone.
2. **One server-only fix**: `Main.cs:6500` casts `this as Microsoft.Xna.Framework.Game`, but the
   server's `Main` derives from `Terraria.Server.Game`. The line sits inside `if (!dedServ)` and is
   unreachable in a server build, so it only has to compile.
3. **`tools/build-server.sh`** — the host script with `-target:exe`, no icon or manifest,
   `TerrariaServer.csproj` (95 resources, not 100). **This tree had never been built here before.**
4. **A smaller `Oracle.cs`** for the server: no input replay (no local player), no draw-phase
   sampling (no Draw), no renderer gate (no renderers), no world entry (the server takes `-world`).
   It keeps the hash, the settle-then-pin, the run control and — deliberately — the `rng` cursor,
   as a permanent health check.
5. **`tools/run-oracle-server.sh`**, using the install's own `TerrariaServer` MonoKickstart
   launcher (copied into `runtime/`; the launcher loads the assembly matching its own name).
6. **The one real surprise**: `Terraria.Server.Game.Run()` is **empty**, so the server never passes
   through the XNA loop at all. Its loop is hand-written in `DedServ`, and at `Main.cs:5868` it
   calls `Update()` **only while `Netplay.HasFullyConnectedClients`** — an empty server idles and
   records nothing. `Oracle.ForceUpdate()` lifts that gate when recording.

### Harness deviations, stated plainly

- **Forced updates with no clients.** Changes *when* the simulation runs, not what it computes, and
  both arms of any comparison run with it. Same category as pinning seeds.
- **The RNG is pinned after a settle**, discarding whatever world loading consumed.

### The real limitation: the oracle is reproducible but not very sensitive

**225 distinct hashes out of 600**, against the client's 599/600. With no players connected,
anything gated on a nearby player does not happen — enemy spawning above all. So this oracle
currently covers world simulation (liquids, tiles, the clock, existing NPCs) and **not**
player-driven behaviour.

That is enough to accept or reject a replacement in those areas, and not enough for the rest. Before
replacing anything player-driven, the harness needs server-side activity — scripted NPC spawns, or
a synthetic player — and that should be its own step with its own gate.

Decision: **accepted.** Step C passes headless. The client oracle stays as it is: good for the idle
case and the Step B A/B, unusable under input, with the reason recorded.

---

## Step C: made sensitive, and proved so by mutation

Date: 2026-11-16

A reproducible oracle is not yet a useful one. The headless run had **375 of 600 ticks with no
state change at all**, 0 players, 2 idle NPCs and nothing ever taking damage — so
`Main.CalculateDamageNPCsTake`, the first intended replacement, was never called. Replacing it with
`return 0;` would have passed the gate.

**`Oracle.Activity()`** adds scripted server-side activity, keyed to the tick number only:

| Tick | What happens | What it exercises |
|---|---|---|
| 30 | spawn 6 NPCs (types 1, 2, 3) at fixed offsets from spawn | NPC AI, movement, collision |
| 60-75 | `WorldGen.KillTile` along a row below spawn | tile breaking, item drops |
| 90 | fill the hole with water, `Liquid.AddWater` | the liquid simulation |
| 120 onward, every 20 | `StrikeNPC(12, 3f, 1, crit every 40)` | **`CalculateDamageNPCsTake`, knockback, death and drops** |

Dropped items were added to the hash too, so tile breaking is visible. `Main.autoSave` is turned
off whenever activity is on: these edits must never reach the world file.

### Result

| | before | after |
|---|---|---|
| ticks that change state | 224 of 599 | **599 of 599** |
| distinct hashes | 225 of 600 | **590 of 600** |
| two 600-tick runs | identical | **identical** |

The run now changes on every single tick, which is the standard the engine's own determinism test
enforces (`crates/sim/tests/determinism.rs:595`), and determinism survived the change.

### The mutation test

Sensitivity is a claim, so it was measured rather than asserted. `CalculateDamageNPCsTake`'s defense
factor was changed from `0.5` to `0.45` in the server tree, rebuilt, and re-run:

```
hash:  MISMATCH first at tick 120
he:    MISMATCH first at tick 120
htile: ok over 600 values
items: ok over 600 values
```

**Tick 120 is exactly the first scheduled strike.** The gate caught a sub-integer arithmetic change
at the first tick the code was exercised, and localised it to entities while leaving tiles and
items clean. Reverting the mutation reproduced the baseline byte for byte.

That is the standard every future replacement should be held to: break it deliberately first, watch
the gate fail, then replace it.

### Scope, still

Zero players are connected, so player-gated behaviour is still unexercised. The schedule covers NPC
AI, combat arithmetic, knockback, tile breaking, item drops and liquids — the areas the first
replacements target — and not player movement, inventory or anything requiring a client.

---

## Step 2 / D: Rust library loads under Mono — PASSED

Date: 2026-11-16

```
[RUST] bridge up: abi 1, trs_add(2, 3) = 5
```

All three of the guide's criteria met: the call returns the expected value **under Mono** (which a
host-side `cargo test` cannot show), the oracle hashes are **byte identical** to the run before the
bridge existed, and the process exits cleanly.

- **`server/Terraria/PortDiag/Rust.cs`** — the bridge. Every replaced function will be called from
  here. It is lazy and failure-tolerant on purpose: if the library is missing or its ABI does not
  match, it logs and the host stays on the C# path, because a host that will not boot without Rust
  cannot be compared against C#.
- **`runtime/TerrariaServer.exe.config`** — a Mono `<dllmap>` from the `DllImport` name
  `terraria_rs` to the cargo output path, so `cargo build --release` takes effect with no copying.
  Deliberately **not** `runtime/lib64`, which is a symlink into the live Steam install.
- **`trs_abi_version()`** is checked against a constant in the C# side, so a stale `.so` beside a
  fresh host fails loudly rather than silently.

Decision: **accepted.** Step E — the first real replacement, `CalculateDamageNPCsTake` in shadow
mode — is now unblocked, with a gate already proven to catch a change to exactly that function.

---

## Step 3 / E: CalculateDamageNPCsTake — PASSED

Date: 2026-11-16
Replaced: `Main.CalculateDamageNPCsTake(int Damage, int Defense)`
(`server/Terraria/Main.cs:67646`) → `trs_calc_damage_npcs_take`
(`rust/crates/terraria_rs/src/lib.rs`).

**This is the first C# function in the project actually running as Rust.**

Reads and writes (from decompile): none. Pure arithmetic on its two arguments — no globals, no
RNG, no side effects. That is what makes it a legitimate Step 3 unit, and it is also why it was
chosen first: the safest thing in the queue, not the slowest code.

Inputs and outputs: `(int Damage, int Defense) -> double`. The C# is
`num = Damage - Defense * 0.5; if (num < 1) num = 1; return num;`. The Rust reproduces the
operation order exactly — multiply, then subtract, in f64, no `mul_add`, because the C# does not
fuse and fusing would change the last bit.

**Shadow result: 24 calls, 0 mismatches.** Comparison was **exact** (`double.Equals`), not
tolerant: both sides perform the same two operations in the same order on the same values, so
anything but bit equality would be a real difference. The 24 calls are the scheduled strikes —
every 20 ticks from 120 to 600 — which is why the activity schedule had to exist first. *A shadow
pass with zero calls proves nothing, so the call count is reported as prominently as the mismatch
count.*

**Oracle hashes before / after: match.** With `RUST_LIVE=1`, so Rust computes the value the game
uses, the run is identical to the C# baseline across all 600 ticks on every field — `hash`, `he`,
`htile`, `items`, and `rng` at max error 0. Two live runs are byte identical.

Tolerance: none. Exact equality.

Decision: **accepted.** The C# body is kept in place and still computes `num`, which is handed to
the wrapper — Step 7's "disabled, not deleted, for one full verification cycle". `RUST_LIVE`
selects which result the game uses, so reverting is an environment variable, not a rebuild.

### A residual worth carrying forward

Across these runs the **state hash was identical in every comparison**, but the `rng` cursor
differed by one at tick 534 between two otherwise identical shadow runs (shadow-2 and shadow-3 were
byte identical; shadow-1 differed only there). So the headless oracle has a rare one-draw wobble
that has not yet affected state.

It is left visible rather than suppressed: `rng` is an emitted column, so `trace_compare.py`
reports it on every comparison. Treat a `rng`-only mismatch as a warning, not a pass — on some run
that extra draw could land somewhere that matters. If it starts appearing often, it needs its own
investigation before more replacements land.

---

## Step C (residual closed): the wind counter

Date: 2026-11-16

The one-draw wobble recorded at the end of Step 3/E is found and fixed. **Five 600-tick runs are
now byte identical, RNG cursor included.**

### The hunt

1. **It was not random, it was bimodal.** Five runs: the first differed from the other four at
   tick 518 with identical values on both sides, and the four agreed with each other exactly. The
   earlier batch showed the same shape at tick 534. One run out of a batch takes a different path.
2. **Not leftover state.** The sandbox world, its backups and `config.json` all predate the runs by
   more than a week, and the world md5 is unchanged.
3. **Narrowed to a single draw.** At tick 517 both runs sat at cursor 37; at 518 one advanced by 7
   and the other by 6. Entity counts were identical throughout (2 NPCs, 0 projectiles, 1 item), and
   the **state hash matched on every one of the 600 ticks**. So the branch doing the extra draw had
   to depend on something outside the hash.

### The cause

`Main.ResetWindCounter` (`server/Terraria/Main.cs:59990`):

it builds a `FastRandom` via `CreateWithRandomSeed()` and takes `windCounter` from it, in the
range 900 to 2700.

`FastRandom.CreateWithRandomSeed()` is `new FastRandom((ulong)Guid.NewGuid().GetHashCode())`
(`Utilities/FastRandom.cs:37-40`) — **GUID-seeded, and pinned by nothing.** `windCounter` ticks
down every update, and on reaching zero the wind roll draws from `Main.rand`
(`Main.cs:60158-60180`, `rand.Next(4)` then one of several follow-ups). A different starting value
fires that roll on a different tick: one stray draw, at a run-specific moment, invisible to the
state hash because wind is not hashed and, with no players, changes nothing observable.

This is exactly the `FastRandom.cs:39` entry from the Step C RNG census, which was listed as open
and never closed. The census was right; it just was not finished.

### The fix

`Main.windCounter = 1200` and `Main.extremeWindCounter = 20`, pinned alongside the generators. Fixed
values keep the same code running at a predictable time rather than skipping the draws altogether,
which keeps the stream faithful.

### Re-verification

- Five consecutive 600-tick runs: **byte identical**, `rng` included.
- Step 3/E re-run against the new baseline: shadow **24 calls, 0 mismatches**; `RUST_LIVE=1`
  **byte identical** to the C# baseline, `rng` included.

### The lesson worth keeping

The state hash matched on all 600 ticks while the stream silently drifted. Had the `rng` cursor not
been an emitted column, this would have sat undetected until some later replacement happened to
consume a draw at the wrong moment — and would then have looked like a bug in that replacement.
**Keep the cursor in the output, and treat an `rng`-only mismatch as a failure, not a curiosity.**

---

## Step 3 / F: CalculateDamagePlayersTake — PASSED (arithmetic only)

Date: 2026-11-16
Plan: [plans/02-player-damage-taken.md](plans/02-player-damage-taken.md)
Replaced: `Main.CalculateDamagePlayersTake(int Damage, int Defense)`
(`server/Terraria/Main.cs:67671`) → `trs_calc_damage_players_take`
(`rust/crates/terraria_rs/src/lib.rs`), with `difficulty` passed explicitly (0 classic, 1 expert,
2 master).

**This function is never reached by the recorded run.** It is called only from `Player.Hurt`
(`server/Terraria/Player.cs:38606`), and the headless oracle has no connected player, so no one is
ever hurt. What this step verifies is the arithmetic, and the integration is **not verified**.

### Step 1: the coverage gap, measured

The defense factor in `CalculateDamagePlayersTake` was changed from `0.5` to `0.45`, rebuilt, and
run for 600 ticks against the clean baseline. Result: **byte identical**, and
`trace_compare.py` reports `ok` on every field (`hash`, `he`, `htile`, `items`, `npcs`,
`players`, `projs`, `rng`, `time`) at max error 0. The change was then reverted. A mutation of this
function is invisible to the state oracle, which is the reason for Step 2.

### Step 2: an exhaustive input sweep, before tick 0

`Oracle.DamagePlayersTakeSweep()` runs at the end of `Oracle.Init()`, after `PinRandom()` and
`Rust.Available()`, so it cannot perturb the recorded run. It calls
`Main.CalculateDamagePlayersTake` over damage `0..=200` × defense `0..=200` for each difficulty,
which is driven through `Main.GameMode`. The setter is the settable source behind `Main.Difficulty`.
The sweep checks that `masterMode` and `expertMode` actually take the intended values before each
pass, and it throws if `GameMode` is not restored afterwards.

| Measure | Result |
|---|---|
| Sweep calls | **121,203** (201 × 201 × 3) |
| Sweep mismatches | **0**, exact `double.Equals` |
| `GameMode` after the sweep | restored to 0, asserted |
| Shadow run, total calls | 121,227 = 121,203 sweep + 24 NPC strikes |
| Shadow run, mismatches | **0** |
| Shadow run vs baseline | byte identical, `trace_compare` exit 0 |

### Mutation: the sweep is a real gate

The Rust expert branch's `0.75` was changed to `0.7`, rebuilt, and run in shadow mode. The sweep
reported **25,823 mismatches** out of 121,203 (the expert branch, as expected), and the first logged
mismatch was `damage=2 defense=1 difficulty=1 csharp=1.25 rust=1.3`. Reverting restored zero
mismatches. The C#-side behaviour was unchanged throughout, since the shadow run keeps the C# value
live.

### Port

The original, in order: `num = Damage - Defense * 0.5` in f64. Then `masterMode` → `num = Damage -
Defense` in **int**, widened after, and `expertMode` → `num = Damage - Defense * 0.75` in f64. Then
the floor at 1.0. The Rust reproduces this order. Master is checked first and wins. The master
branch uses `wrapping_sub`, because C# integer arithmetic is unchecked by default. Unit tests cover
each branch, master winning over expert, the floor, negative defense, and the `int` wrap
(`i32::MIN - 1`). `cargo test --release`: 9 passed.

### Live result

`RUST_LIVE=1`: **byte identical** to the baseline across all 600 ticks, and the sweep still reports
0 mismatches. The live run is not evidence about this function's effect on play, because it never
reaches `Player.Hurt`. It only shows that routing the function through the bridge changes nothing
in the recorded state.

### What this proves, and what it does not

**Proved:** the Rust arithmetic equals the C# arithmetic bit for bit over the realistic input range
and all three difficulties, and a deliberate change to one branch is caught.

**Not proved:** that `Player.Hurt` calls this function correctly, or that anything it returns
affects the game. Nothing in the headless run calls `Player.Hurt`. Integration stays unverified
until a synthetic connected player exists (see plans/02, "Deferred"). Every player-gated unit after
this one has the same gap.

Decision: **accepted, as arithmetic.** The C# body is kept and still computes `num`, which is handed
to the wrapper, per Step 7's "disabled, not deleted" rule.

---

## Step 3 / G: NPC knockback — PASSED, one branch in situ

Date: 2026-11-16
Plan: [plans/03-npc-knockback.md](plans/03-npc-knockback.md)
Replaced: the knockback block of `NPC.StrikeNPC_Inner` (`server/Terraria/NPC.cs`, the block that
begins `if (knockBack > 0f && knockBackResist > 0f)`, method at NPC.cs:82228) → `trs_npc_knockback`
(`rust/crates/terraria_rs/src/lib.rs`). The C# block is unchanged; the Rust result is compared
exactly and used only under `RUST_LIVE=1`.

### Step 1: the coverage probe — reachable

The crit multiplier (`num3 *= 1.4f` under `if (crit)`, NPC.cs:82418) was changed to `1.5f`, the
server rebuilt, and 600 ticks run against the clean baseline (`oracle/k-base.txt`, reproduced
byte for byte before the probe).

- `hash`: **MISMATCH first at tick 120** (ref `0x2a69ece4ed517050`, engine `0x2d48b8c5e51c6e6d`).
- `he`: **MISMATCH first at tick 120**.
- `npcs`, `rng`, `items`, `players`, `projs`, `htile`, `time`: ok, max error 0.

Tick 120 is the first scheduled strike, and the first crit. Knockback is reachable. A note for the
oracle: the velocity change is visible in `hash` and `he`, but not in the `npcs` column, so the
`npcs` column does not cover NPC velocity. Reverted; the revert reproduces the baseline.

### Coverage: what the schedule actually reaches

The probe proved the block runs. It did not prove every branch in it runs. The shadow run emits one
line per call with its inputs (`SHADOW_TRACE=1`), and those 24 lines were checked by hand against
the decompile:

| Input or branch | Reached? | Why |
|---|---|---|
| Gate open (`knockBack > 0`, `resist > 0`) | yes, all 24 | strike is `StrikeNPC(12, 3f, 1, crit)` |
| `crit` true / false | yes, 12 / 12 | `t % 40 == 0` among ticks 120–560 |
| `num8 = damage * 10 > lifeMax` (branch A) | **no** | every call has `lifeMax 250`, damage 4 or 9, so `num8` is 40 or 90 |
| Branch B (the `else`) | yes, all 24 | the same reason as above |
| Branch B, `noGravity` false | yes, all 24 | the target NPC is not flagged `noGravity` |
| Branch B, `noGravity` true | no | as above |
| Diminishing stages (8, 10, 12, 14) and cap 16 | **no** | `num3 = knockBack * resist = 3 * 0.5 = 1.5`, below 8 |
| `onFire2` | no | the target is not on fire |
| `expert` (`num8` times 15) | no | classic world |
| `hitDirection` +1 | yes, all 24 | the strike passes `1` |
| `hitDirection` −1 or 0 | no | the strike passes `1` |
| Branch A's X arms and Y overwrite | **no** | depends on branch A |
| `type == 185` scaling | no | the target is type 37 |

**Why the reach is this narrow.** The target is the lowest-index active NPC with `life > 0`. The six
NPCs spawned at tick 30 are not the target. The one that is, type 37 with `lifeMax 250`, has
`knockBackResist 0.5`, so every strike is in branch B with `num3 = 1.5`. The trap the plan
flagged is real: at 12 damage against 250 life, branch B is the one that runs, which is the
branch the plan did not expect.

**Unreached in situ, so they are verified only by unit tests:** the four stages, the cap, the
expert multiplier, branch A (both X arms and the Y overwrite), `noGravity` true, `onFire2`,
`hitDirection` −1 and 0, and `type 185`. Widening the activity schedule to reach them would change
every future baseline, so it was **not** done. It is the next decision; see the recommendation at
the end of this entry.

### Shadow result

| Measure | Result |
|---|---|
| Knockback calls, shadow run | **24** |
| Knockback mismatches | **0**, exact on both components |
| Whole shadow line | 121,251 calls = 121,203 sweep (Step 3/F) + 24 knockback + 24 NPC damage (Step 3/E), 0 mismatches |
| Shadow run vs baseline | byte identical over 600 ticks |

### Mutation: the reached branch is caught; the unreached one is not

| Mutation (Rust side) | Shadow mismatches | State vs baseline |
|---|---|---|
| Branch B vertical term `0.75` → `0.7` | **24 of 24** caught | identical (C# still live) |
| Stage one scale `0.9` → `0.85` (unreached) | **0 of 24** | identical |

The second row is the finding that matters. A stage-one error goes through the gate silently, the
same class of gap as Step 3/F's zero-coverage function. Both were reverted; the shadow and `cargo
test` results above are from the reverted tree.

### Live result

`RUST_LIVE=1`, 600 ticks: **byte identical** to the baseline on every field, including `hash` and
`rng`. Two live runs byte identical to each other. The world md5 stayed `36be1e8e59558b175afd4db6303424b8`.

### Unit tests

`cargo test --release`: **27 passed**. The knockback tests cover the gate, the linear case, each of
the four stages individually and compounded, the cap, crit after the stages, expert, `noGravity`
on the vertical term, both hit directions, velocity stacking and clamping, a zero direction, type
185, and the export's null-pointer and status contract. Expected values come from reading the
decompile by hand, not from running the engine's Rust.

### Decision, and what it leaves open

**Accepted for the reached branch.** The unreached branches are *verified by unit tests only*, and
this entry says so rather than letting "PASSED" read as more. Someone needs to decide how to reach
them. The options, in the order the project should prefer:

1. Add a schedule strike with a higher `knockBack` (about 9 or more, so `num3` crosses 8) and a
   second strike on a low-`lifeMax` NPC, so branch A runs. This changes every future baseline and
   needs its own LOG entry.
2. Sweep the block over its inputs at settle time, as Step 3/F did for damage. This is not
   straightforward: the block lives inside `StrikeNPC_Inner` on a live `NPC`, so a sweep needs an
   instance and would run the rest of `StrikeNPC`, with its side effects and `Main.rand` draws. It
   would need its own design.

---

## Step 3 / G (sweep): the knockback arithmetic, every branch

Date: 2026-11-16
Follows Step 3 / G above, which verified one branch in situ and left the rest to unit tests. This
entry closes that gap with a sweep, and proves the closure by mutation rather than by the sweep
running.

### The structural change that made the sweep possible

The sweep cannot call the C# block where it sits, because the block is inside `StrikeNPC_Inner`
on a live `NPC`. Running `StrikeNPC` for a test would run its side effects and its `Main.rand`
draws. So the block was **moved verbatim** into `NPC.ApplyKnockback(ref Vector2 velocity, ...)`,
which `StrikeNPC_Inner` calls with the same arguments it uses in play. The sweep calls that same
method. Two changes made it take parameters: `expert` replaces `Main.expertMode` inside the block,
so the sweep can drive it, and `velocity` became a `ref` parameter. The block's text is otherwise
unchanged.

The move is inert. The recorded 600-tick run is **byte identical** to the pre-move baseline on
every field (`hash`, `rng`, `npcs`, `time`, all others).

### The sweep

`Oracle.KnockbackSweep()` runs in `Oracle.Init()` after the damage sweep, before tick 0. It draws
no RNG and writes only the local velocity it is handed, so the recorded run is untouched.

The grid is chosen rather than crossed blindly:

| Axis | Values | What it covers |
|---|---|---|
| knockback | 0.5, 3, 7.9, 8.5, 9.5, 10.5, 11.5, 12.5, 13.5, 14.5, 16.5, 25, 60 | both sides of each stage threshold (8, 10, 12, 14) and the cap (16), given resist 1 |
| resist | 0, 0.5, 1, 2 | 0 closes the gate |
| damage × life | damage 4, 6, 12 × life 39, 59, 60, 120 | both sides of the clamp test, including equality, and a boundary for the expert multiplier |
| NPC type | 37, 185 | the type-specific scale |
| hit direction | −1, 0, +1 | every arm of the direction logic |
| start velocity | (0,0), (2,−1), (−2,1), (5,0), (−5,0) | both signs, zero, and past the clamp |
| flags | crit, expert, noGravity, onFire2, all 16 combinations | the full cross of the booleans |

Total combinations: 299,520. **Calls: 224,640** (the gate-open combinations). **Mismatches: 0**,
compared exactly on both components. The 74,880 gate-closed combinations make no call, as they
should.

The sweep also probes the gate directly with `Rust.KnockbackGate`: 30 checks over knockback and
resist values including zero, negative, and every grid value. **Mismatches: 0.** The gate needs
its own probe because `ApplyKnockback` only calls Rust with the gate open, so without the probe a
wrong gate in Rust would go unseen (see the mutation table).

The sweep throws if it makes zero Rust calls, so a missing bridge cannot pass as a clean sweep.

### Shadow and live totals

| Run | Result |
|---|---|
| Shadow, clean | 345,891 calls = 121,203 damage sweep + 224,640 knockback sweep + 24 NPC damage + 24 in-situ knockback, **0 mismatches** |
| Shadow, clean, vs baseline | byte identical over 600 ticks |
| `RUST_LIVE=1` | byte identical to baseline; `hash` and `rng` ok at max error 0 |

### Mutation: each previously-unreached branch, one at a time

Each mutation changed one constant or condition in `rust/.../lib.rs`, rebuilt the library, and ran
the whole server, so the sweep ran in full. Each target string was checked to occur exactly once
before the mutation. The clean sweep is 0 mismatches; a mutant that gives 0 would have passed the
gate.

| Branch | Mutation | Mismatches of 224,640 |
|---|---|---|
| stage 1 | scale 0.9 → 0.85 | 86,400 |
| stage 2 | scale 0.8 → 0.75 | 69,120 |
| stage 3 | scale 0.7 → 0.65 | 48,960 |
| stage 4 | scale 0.6 → 0.55 | 25,920 |
| cap | 16 → 15.5 | 54,720 |
| onFire2 | 1.1 → 1.2 | 82,890 |
| expert | multiplier 15 → 14 | 8,502 |
| clamp, left (branch A, hit < 0) | −num3 → −num3 × 0.9 | 32,760 |
| clamp, right (branch A, hit > 0) | num3 → num3 × 0.9 | 32,760 |
| Y clamp (branch A) | num3 → num3 × 0.9 | 26,190 |
| double-subtract guard | `vel_x > 0.0` → `> 3.0` | 9,360 |
| hit > 0 arm | admits direction 0 (`>= 0`) | 44,460 |
| type 185 | scale 1.5 → 1.6 | 69,390 |
| noGravity, branch A | −0.5 → −0.4 | 69,120 |
| noGravity, branch B | 0.5 → 0.4 | 42,120 |
| Y guard (branch A) | `vel_y > num3` → `> num3 + 1.0` | 6,705 |
| **gate (Rust)** | `>` → `>=` in the gate | **0 from the sweep; 8 from the gate probe** |

Sixteen of sixteen unreached branches are caught. The gate row is the one the sweep alone misses,
and the gate probe catches it. It is a separate counter, so the knockback line in the harness's
output shows 0 and the gate line shows 8.

**A harness mistake, and what it cost.** The first batch's harness restored the source after each
mutant but did not rebuild the library, so the server loaded the last mutant's `.so`. The baseline
read 32,760 mismatches and looked like a catch. It was caught by the clean-baseline run, not by the
mutation table. The harness was fixed to rebuild after restoring, the source was restored to the
committed version, and the table above comes from the fixed harness. Every mutant's build was
checked after the fix.

**Another grid gap, found by a mutant.** The first grid had lives 39, 60, 120. The expert
mutant (15 → 14) gave **0** mismatches there, because the expert product 60 for damage 4 never
fell on the other side of a life value from its 14-multiplier counterpart 56. Adding life 59 closed
it. The same reasoning applies to any future grid: a mutant returning 0 means the grid has no
point that separates the two constants, so the grid needs one.

### Blind spots that remain

- **The Rust gate is caught only by the probe**, which asks for the status with fixed inputs. A
  real call with a closed gate never happens, so this is a probe, not an in-situ check.
- **Integration of the unreached branches is still not in situ.** The sweep verifies their
  arithmetic exhaustively over the grid. The in-situ run reaches one branch, so the call site and
  marshalling are verified only through that one branch. The argument is that the call site is
  the same for all branches, which the 24 in-situ calls verify.
- **The schedule is unchanged.** The plan's recorded-tick numbers in earlier entries are not
  affected. Widening the schedule is deferred to the synthetic-player work, when baselines are
  already shifting. That is documentation drift for old entries, not a correctness problem.

### Verification summary

| Check | Result |
|---|---|
| `cargo test --release` | 27 passed |
| Clean sweep | 224,640 calls, 0 mismatches; gate probe 30 checks, 0 mismatches |
| Recorded run vs baseline, sweep present | byte identical, `hash` and `rng` included |
| Mutants | 16 of 16 caught; the gate caught by the probe |
| `RUST_LIVE=1` | byte identical to baseline |
| World md5 | `36be1e8e59558b175afd4db6303424b8`, unchanged on every run |

### Re-run on the final grid, with a control step

The table above was re-measured on the **final grid** (lives 39, 59, 60, 120; 224,640 calls), so
every row shares one grid. The harness now runs a **control before and after** the mutants: it
restores `lib.rs` from `HEAD`, rebuilds, runs the clean sweep, and asserts 224,640 calls, 0 knockback
mismatches, 0 gate mismatches, and `lib.rs` identical to `HEAD`. A mutant table is only trusted
between two clean controls.

All 16 knockback rows and the gate row reproduced to the unit. The cap row needs a precise
label, because two different edits both call themselves "cap 16 -> 15.5":

| Cap edit | Mismatches of 224,640 |
|---|---|
| Assignment only: `num3 = 16.0` → `num3 = 15.5`, with the test still `num3 > 16.0` | **54,720** (the row in the table above) |
| Threshold and assignment: `num3 > 16.0` and `num3 = 16.0` both → 15.5 | **60,480** |

The 60,480 that a peer session reported comes from the second edit. The assignment-only edit cannot
change a value between 15.5 and 16, because the threshold is still 16 and never fires there. The
second edit caps every post-stage value above 15.5, so it also catches the 10.5 and 11.5 knockback
rows that land in (15.5, 16].

Diffing the first 20 rows confirms it. The peer's first row, knockback 10.5, resist 2, hitDirection
−1, reads `csharp=(-15.8542395,-11.8906794) rust=(-15.5,-11.625)`. That is the first row of the
threshold edit's trace. The assignment-only trace has the same C# value and an identical Rust value
for that cell, over all 17,280 of its 10.5 rows.

The difference between the two counts is 5,760, which is **two knockback values** (10.5 and 11.5)
across three directions, not one cell: 10.5 adds 2,880 and 11.5 adds 2,880. An earlier explanation
in a peer message said "exactly one (knockback, direction) cell". That was arithmetic that happened
to match, not a diagnosis.

The table's row is the assignment-only edit. The threshold edit is recorded as a separate row
here, and both were measured on the final grid.

**Control runs and the fingerprint.** The mutation harness restores `lib.rs` from `HEAD`, rebuilds,
and asserts 224,640 calls, 0 mismatches and `lib.rs == HEAD` before and after the mutants. Each
run also prints `knockback block IL md5`, an MD5 of the compiled `NPC.ApplyKnockback` IL, so a
change to the C# half announces itself in the run log. It is a fingerprint of compiled IL rather
than of source, because the source is gitignored and not available to the running game. The
recorded run is identical to the baseline with the fingerprint in place.

**Where the gate probe's 8 comes from, derived rather than observed.** The probe's 30 pairs are
knockback in {-1, 0, 0.5, 3, 16.5, 60} and resist in {-1, 0, 0.5, 1, 2}. The `>` → `>=` mutant
changes the gate's answer only where exactly one operand is zero and neither is negative:
knockback 0 with resist in {0, 0.5, 1, 2} (4 pairs), plus resist 0 with knockback in {0.5, 3, 16.5,
60} (4 pairs). That is 8. Pairs with a negative operand give the same answer under both forms, so
they cannot differ, and that is why the count is 8 and not the 18 pairs that have a non-positive
operand.

---

## Step 4 (probe): Main.DamageVar — NOT REACHED, stopped before the port

Date: 2026-11-16

Replacement #4 is `Main.DamageVar` (`server/Terraria/Main.cs:67617`), the rounding core. Before any
Rust, the coverage probe asked whether the recorded run calls it at all.

**Probe 1, constant change.** The variance factor `0.01f` in `DamageVar` was changed to `0.011f`,
rebuilt, and run for 600 ticks. Result: **byte identical** to the baseline on every field,
`rng` included. **Probe 2, a larger change:** `0.01f` → `0.05f`, rebuilt, run: **byte identical**
again. A change of 0.05 changes every roll, so an identical result means the changed line never
ran.

**Probe 3, direct count.** A temporary `Console.WriteLine` at the top of `DamageVar` was run for
600 ticks. It printed **zero lines**. That counts every call, including the settle ticks, which run
before the oracle starts. The line was then removed, the constant restored, and the rebuilt
baseline was confirmed byte identical to `oracle/k-base.txt`.

**Why it is unreached.** The callers, all cited by method and line: `NPC.BeHurtByOtherNPC`
(`server/Terraria/NPC.cs:93788`), reached only when one NPC touches another; projectile damage for
projectiles not owned by a player (`Projectile.cs:12971`); the player paths (`Player.cs:29233`,
`:29501`–`:29536`, `:31692`, `:44524`, `:44784`, `:46196`); and the projectile paths in
`Projectile.cs:14720`, `:14906`, `:15120`. The schedule creates no player, and in this run no NPC
touches another and no enemy projectile is fired. Since no call happens, none of these paths is
verified by the run.

**Decision: stop.** A sweep is the right instrument when the run already reaches the function's
integration. For `DamageVar`, nothing is reached, so a sweep would verify arithmetic that no
recorded run uses. That is the situation the sweep argument does not cover. The port is not
started. The next step is the synthetic-player work, or a schedule change, and that decision is the
user's, because a schedule change moves every baseline.

**Note on the probe method.** A constant change that leaves the run identical is only evidence of
non-reach if the changed line is actually on the path. Probe 3 confirms the call count directly, so
the conclusion does not rest on the constant change alone.

---

## Synthetic player: a scripted player in the headless oracle

Date: 2026-11-16

The recorded run had no client, so no player was ever active. Every player-gated function was
unreachable, and the oracle could not verify any of them. This entry adds a scripted player, and
measures what it reaches.

### Baseline change, and how the old numbers still reproduce

**The default recorded run changed.** Every tick number in earlier entries was measured on the
no-player baseline. `SYNTH_PLAYER=0` reproduces that baseline exactly: `oracle/nosynth.txt` is
byte identical to the earlier `k-base`. The earlier entries are therefore not stale in the
sense of being unreproducible. They reproduce with `SYNTH_PLAYER=0`. The default, which runs with
the player, has new baselines, listed below. The change is made in one deliberate commit that says
so, as the caveat asked.

### What was built

- `csharp/server/PortDiag/SyntheticPlayer.cs`: activates `Main.player[0]` at tick 0, from a fixed
  state (name, life 200, mana 20, a position at spawn, zero velocity). It has no input.
- `Oracle.Activity`: at tick 0 calls `SyntheticPlayer.Activate()`. From tick 130, every 40 ticks
  (`t % 40 == 10`), hits the player with `Player.Hurt(LegacyDefault, 12, +1)`, after setting its
  defense. That path is `Player.Hurt` (`Player.cs:38556`), which calls
  `Main.CalculateDamagePlayersTake` (`Player.cs:38606`).
- `Rust.cs`: per-function call counters in the shadow summary, one line per function, so each
  replacement's in-situ count is visible on its own. The shadow total cannot show which function a
  change came from.

### The scripted defense is a stat the script supplies

`statDefense` is reset to 0 in `ResetEffects` every update and is recomputed only from equipment.
The player has no equipment, so the script sets it to `SyntheticPlayer.Defense` immediately before
each hit. `Activity` runs before `UpdatePlayers` within the same tick, so nothing resets it in
between. This is a scripted stat, not a real armour calculation. It is stated here so nobody reads
the defense as game state.

### Measured reach

| Check | Result |
|---|---|
| Activation alone | runs with no exception; `rng` identical to baseline; `hash` changes from tick 0 |
| Determinism, with the player | two runs byte identical (`synth-base4` vs `synth-base5`) |
| In-situ calls, `CalculateDamagePlayersTake` | **12** (one per scripted hit), 0 mismatches |
| In-situ calls, NPC damage / knockback | **26** each. The 24 scheduled strikes plus **2 from projectile hits** |
| Scripted hit, C# live, damage mutant (0.5 → 0.45) | caught by the shadow; state unchanged (C# live) |
| Scripted hit, Rust live, same mutant | **hash diverges at tick 130**, the first scripted hit |
| Scripted hit, Rust live, unmutated | byte identical to `synth-base4` |

The live divergence is the integration check for replacement #2: a change to the Rust damage
formula now moves the recorded game state, through `Player.Hurt`, at the first scripted hit.

**The defense value matters, and an earlier attempt was invisible.** At defense 10, the correct
value is 12 − 5 = 7.0 and the mutant's is 7.5. Both floor to 7 in `Player.Hurt`, so the live mutant
gave no divergence at all. Defense 11 gives 6.5 against 7.05, which floors to 6 and 7, and the
mutant then moves the state. The lesson is the same one as the expert multiplier: a mutant that
changes no integer outcome is not a test. The defense was raised to 11 for that reason.

### DamageVar is reached, by projectiles, not by NPC contact

The previous probe found zero calls to `Main.DamageVar`. With the synthetic player, two of the
recorded run's projectile hits reach it, through `Projectile.Damage_PVE_Inner` (`Projectile.cs`).
NPC-on-NPC contact (`NPC.BeHurtByOtherNPC`) is not what reaches it, despite the earlier suggestion.

This was tested, not inferred. The `DamageVar` roll was changed from `0.01f` to `0.05f` with the
player active. The run diverges at tick 114 (`hash`, `he`, `projs`), and `rng` stays identical.
So the two calls are not just reached; they change the recorded state. Those are the calls that a
DamageVar port would be checked against. The temporary probes were reverted, and the baseline was
confirmed identical afterwards.

The two NPC strikes beyond the schedule (26, not 24) come from the same projectile path: every one
of the 26 `CalculateDamageNPCsTake` calls is from `StrikeNPC_Inner`, and two of those strikes are
the projectile hits above.

### New baseline

| Configuration | File | Notes |
|---|---|---|
| Default (player on, defense 11) | `oracle/synth-base4.txt` | deterministic (`synth-base5`); live-identical |
| No player (`SYNTH_PLAYER=0`) | `oracle/nosynth.txt` | identical to the old `k-base` |

### Still not covered

- **Player input.** The player never moves. Swings, pick hits and item use need input, and the
  server has none, so swing paths (`swing_damage`) remain unreached. A scripted input record is the
  next extension, and it is the same shape as the existing `ORACLE_INPUT_*` tooling in the client
  oracle.
- **Inventory and equipment.** There is no armour, so the defense is scripted, as above.
- **Enemy spawning around the player.** Not measured. Whether the active player changes which
  NPCs spawn in the recorded run has not been checked.

### Rule: a surviving mutation is not evidence of unreachable code

A mutation test is only as strong as its inputs. A change can survive because the value it changes
is swallowed downstream, not because the code is unreachable. Here, the damage mutant (0.5 → 0.45)
gave identical integers at defense 10 (7.0 and 7.5 both floor to 7 in `Player.Hurt`), so it
looked unreachable when it was merely absorbed.

The rule, which applies to every mutation test in this project, including the DamageVar probe:

1. **Choose inputs the change cannot be swallowed by.** Pick values where the mutated and the
   correct result differ after every downstream rounding, floor, or truncation. Check this on paper
   before running.
2. **A surviving mutation needs a second line of evidence before it is read as "unreachable".**
   The second line is a direct counter at the call site, a larger change, or a different input. The
   DamageVar conclusion stood only because three checks agreed: two constant changes and a direct
   call count of zero.

3. **A passing acceptance test needs inputs that could have failed it.** A clean shadow run, a
   byte-identical live run, and a passing `rng` check are all weak when every input is on the
   path where two implementations agree. The DamageVar round export is the counterexample: a wrong
   port (`round()` instead of `round_ties_even()`) passed the shadow check on two in-situ calls,
   the in-situ check, and the live acceptance test, because neither call landed on an exact tie.
   Only the sweep, which had 401 ties on purpose, saw it: 191 mismatches.

Rules 2 and 3 are the same point. A surviving mutation and a passing test are both evidence only
if the inputs could have distinguished the cases. A check that cannot fail tells you nothing,
whether it is a mutation that survives or an acceptance test that passes. Before reading either as
"correct" or "unreachable", check the inputs.

Consequence for earlier units: replacement #1 (`CalculateDamageNPCsTake`) was accepted on 24
in-situ calls and no sweep. The same bar would have passed the round bug, so #1 has not been shown to
be correct over its input range. A sweep for #1 over damage and defense, including the floor
boundary, is the retrofit that tests that claim. **Run 2026-11-16: 126,721 calls, 0 mismatches**,
so #1 is now shown correct over damage 0..300 against defense -20..400.

The retrofit also demonstrated its own necessity, which is the point of rule 3. Moving the floor
from 1.0 to 0.5 -- a bug the schedule's inputs cannot reach, because damage 12 against small
defenses never approaches the floor -- gives 40,602 sweep mismatches, **0 in situ**, and a live run
byte identical to the baseline. The bar #1 was originally accepted under would have passed it.

---

## Step 4 / DamageVar core — PASSED, luck branches unreached

Date: 2026-11-16
Plan: [plans/04-damagevar.md](plans/04-damagevar.md)
Replaced: the arithmetic of `Main.DamageVar` (`server/Terraria/Main.cs:67617`). Two exports:
`trs_damage_var_scale(dmg, k)` and `trs_damage_var_round(num)` (`rust/crates/terraria_rs/src/lib.rs`).

**This is the first unit that touches the shared RNG.** Every `rand` draw stays in C#, in the same
order, with the luck comparisons and the debug early return where they were. Only the scaling
`dmg * (1 + k * 0.01)` and the final rounding moved to Rust. The acceptance criterion is `rng`, which
must match the baseline. It does.

### Coverage probe, first

The roll constant `0.01f` in the first draw was changed to `0.05f`, so that rounding could not
swallow the change: a roll of ±15 moves the scaled value by 0.75 for a damage of 12, which is well
across an integer boundary. Rebuilt and run for 600 ticks: **diverges at tick 114** (`hash`, `he`),
with `rng` identical and `projs` diverging from tick 168. This matches the earlier probe and shows
the call path is live. Reverted; the baseline was confirmed identical.

### In situ: the two exports are counted separately

| Export | In-situ calls | How counted |
|---|---|---|
| `trs_damage_var_scale` | **2** | per-function total 12,557, minus 12,555 from the sweep |
| `trs_damage_var_round` | **2** | per-function total 12,958, minus 12,956 from the sweep |

Both exports are wired. Two calls is thin, and the sweep below carries the input range. Both in-situ
calls have `dmg = 12` and `luck = 0`, checked by logging the arguments temporarily.

Shadow (C# live): **0 mismatches** in situ. The default run is **byte identical** to the synthetic
baseline (`oracle/dv4-base.txt`), `hash` and `rng` included.

### Sweep

`Oracle.DamageVarSweep()` runs in `Oracle.Init()` after the knockback sweep, before tick 0. It does
not call `Main.DamageVar`, because that draws from `Main.rand`, and a sweep that drew from the
shared stream would move every later number. It calls the C# arithmetic the game runs
(`Main.DamageVarScaleCSharp`, `Main.DamageVarRoundCSharp`) through the Rust wrappers.

| Grid | Calls |
|---|---|
| Scale: every k in −15..=15, damage 0 to 100 in steps of 0.25, plus 250.5, 999.75, 2000, 12345.5 | **12,555** |
| Round: the scaled results above | 12,555 |
| Round: exact ties at every half from −100 to 100 | 401 |
| **Round total** | **12,956** |

**0 mismatches** for both exports. The recorded run is byte identical with the sweep present.

### Tests

`cargo test --release`: **31 passed**, including:
- `round_ties_even_differs_from_round_at_a_tie`, which asserts that `2.5f32.round()` is 3 and
  `2.5f32.round_ties_even()` is 2. This guards the claim that the tie test is not vacuous.
- `damage_var_round_ties_go_to_even`, with ties 0.5 → 0, 1.5 → 2, 2.5 → 2, 3.5 → 4, and the
  negative mirror.
- `damage_var_scale_covers_the_full_roll_range`, over k in −15..=15.

The rounding is `round_ties_even`, not `round()`. The C# is `(int)Math.Round(num)`, and
`Math.Round` has no float overload, so C# widens to double. An f32 widens exactly and a tie stays a
tie, so rounding in f32 gives the same result. Stated in the code so nobody rediscovers it.

### Mutations

Both were run with a control before and after (restore, rebuild, sweep at 0 mismatches, baseline
identical).

| Mutation | Sweep mismatches | In-situ mismatches | Live state |
|---|---|---|---|
| scale: roll factor `0.01` → `0.05` | **12,120** of 12,555 | **2 of 2** | diverges at tick 114 (`hash`, `he`) |
| round: ties-to-even → `round()` (half away) | **191** of 12,956 | **0 of 2** | **no divergence** |

The round mutant is the one that matters for the rule in `LOG.md`. It survives both in-situ calls,
because neither call lands on an exact tie. Read alone, the in-situ run would call the round export
correct. The sweep is the second line of evidence: it catches 191 mismatches at ties. So the
surviving mutation is not read as "no effect", and the sweep is what establishes that the export is
correct over the tie inputs.

### Live run, the acceptance criterion

`RUST_LIVE=1`: **byte identical** to the baseline on every field. `rng` **ok over 600 values, max
error 0**. Two live runs are byte identical to each other. The draw count did not move.

### Luck branches: unreached in situ

Both in-situ calls have `luck = 0`, so neither takes a luck branch. The luck branches draw more
numbers than the default path, so a change to them is the next thing to verify. They are covered by
the sweep only for the arithmetic: the sweep does not draw. Reaching them needs a player with luck,
which is a synthetic-player extension, not a schedule change. This is the next coverage gap.

### Not done

Nothing is committed, and the work is not reviewed. The luck branches are untested on the draw
path. The player's luck is 0 by construction, so these branches can only be reached by giving the
synthetic player a luck value.

---

## The client arm is broken, and the failure was masked

Date: 2026-11-16

Found by the user asking a question I could not answer: how do we know it still builds and runs.
For the headless server the answer is "continuously, including minutes ago". For the client arm the
answer turned out to be "it does not".

### What was wrong

`csharp/client/PortDiag/Oracle.cs` referenced `FrameSkipMode` with no `using Terraria.Enums`, so
**the client build failed**. Fixed by adding the using; both `build-host.sh` and `build-pristine.sh`
now compile cleanly.

### Why nobody noticed, which matters more than the bug

The build was invoked as `./tools/build-host.sh 2>&1 | tail -1`. That prints only the log path, and
a pipeline takes its exit status from the **last** command, so `tail` returning 0 masked csc's
failure entirely. The `&&` that followed then ran as if the build had succeeded.

`build-host/Terraria.exe` dates from **13:55**, while the server binary from the same working
session dates from **21:25**. Every client experiment after 13:55 therefore ran against a stale
binary that did not contain the edits being tested.

### What this does and does not invalidate

**Does not:** anything in the migration proper. The oracle is the headless server, which is rebuilt
and re-run for every change and was verified minutes before this was found. All four replacements
were verified there.

**Does:** the client arm's later results are not reproducible as they stand.

*Correction to the first version of this entry.* It claimed the rebuilt client "records 0 ticks —
the oracle never initialises". That was wrong: Steam was closed for that run, and the client needs
it. With Steam running the client records all 600 ticks normally. The claim was made from a single
failed run without checking the environment, which is the same mistake as reading a build result
through `tail`.

What is true, measured with Steam running and the build fixed: **the client is nondeterministic
even on idle runs**. Two runs of the same arm, same binary, diverge — `rng` at tick 21, `hash` at
tick 120. So the Step B A/B cannot be run today: the instrument is noisier than the thing it would
measure. The A/B passed earlier against the 13:55 binary; with the tree as it now stands it is
**unreproducible**, not retracted.

Reverting the `FrameSkipMode` / `ThrottleWhenInactive` edits does **not** restore idle determinism
(two runs still diverge, `rng` at tick 36), so the cause lies elsewhere in the client's drift and
was not worth chasing: the client is not the oracle and was abandoned for this exact class of
problem. **Treat the client arm as unmaintained and do not cite results from it.**

The elimination table in "Step C (final)" is the other casualty. Its later rows — the
`FrameSkipMode` + `ThrottleWhenInactive` attempt especially — may have been measured against a
binary without the change in it. The table's conclusion survives on the rows measured before 13:55
and on the `rng` cursor evidence, but individual rows after that point should not be trusted.

### Rules this adds

4. **Never read a build's result through `| tail -n`.** Grep for the status line, or check the exit
   code. A pipeline hides the failure of everything but its last stage.
5. **An arm nobody builds is an arm nobody can trust.** The client broke in commit 7706d8e and went
   unnoticed for the rest of the session because every subsequent check was server-only. Either
   build both arms in one script, or mark the unused one as unmaintained and stop citing results
   from it.

---

## Validated by playing it

Date: 2026-11-17

The first validation of this project by a human playing the game rather than by a scripted run.

With the client arm wired to the bridge and `RUST_LIVE=1`, so Rust computes the damage the game
uses, the operator played: hit an enemy, and took a hit. Both directions worked and looked normal.

- **3,029 ticks** recorded over the session.
- **Shadow log empty**, which means zero mismatches: it is written on the first disagreement, so an
  empty file is a positive result rather than an absent one.
- No Rust-related errors. The four exceptions in the log are the Razer, Corsair and Logitech RGB
  SDKs being absent, which is normal on Linux and appears in every Terraria log, plus Steam's
  breakpad handler installing.

This is weaker evidence than the sweeps and far more convincing than either, which is worth being
clear about. It exercises a handful of damage values against the sweeps' hundreds of thousands, and
it cannot be re-run identically. What it does is close the gap between "498,000 calls agree in a
headless process" and "the game plays correctly", which no amount of console output could.

### A gap it exposed

`Rust.ReportShadow()` is called from the oracle's exit path, reached when `ORACLE_TICKS` is
satisfied. Closing the window instead -- which is what a person does -- skips it, so the per-function
call counts for the session were never printed and are lost. The totals had to be inferred from the
empty shadow file. Worth hooking to process exit so a human-driven session reports its counts like
a scripted one.

---

## Batch 05, in progress: exit report, client wiring, ScaleStats probe, and a sandbox incident

Date: 2026-11-17
Plan: [plans/05-finish-the-pure-tier.md](plans/05-finish-the-pure-tier.md)

### Item 1: ReportShadow on process exit — done, window-close unverified

`Rust.cs` registers `ReportShadow` on `AppDomain.CurrentDomain.ProcessExit` once, on the first
`Rust.Available()`; `ReportShadow` is idempotent. Verified on the headless server by sending `exit`
on stdin with `ORACLE_TICKS` unset, so the oracle's own clean exit never runs: the summary and the
per-function line were printed. The baseline is unchanged (byte identical, 498,143 calls).
**Not verified:** closing a real client window by hand. No window tool is installed here; this is
for the operator's in-game gate.

### Item 2: knockback and DamageVar in the client — done

Mirrored from the server into `host/` (untracked): the `ApplyKnockback` extraction and the DamageVar
wrapper. `SyntheticPlayer.cs` ported to `csharp/client/PortDiag/`. The client's scripted schedule is
gated on `ORACLE_SCRIPT=1`, so a person playing is never scripted. A 3,000-tick scripted client run:
bridge up, `libterraria_rs.so` mapped `r-xp` (read from `/proc/<pid>/maps`), every export non-zero,
0 mismatches. Client counts are reported, not compared, because the arm is not deterministic.

### Item 3: NPC.ScaleStats — probe only, port not started

`ScaleStats` (`server/Terraria/NPC.cs:18185`) was probed by adding `lifeMax += 1` before the
`life = lifeMax` assignment. The run diverged from **tick 0**, so `ScaleStats` runs in the recorded
run, most likely for the world's existing NPCs at load. This is a state-level result; no direct
call counter exists for it. The source was restored and the baseline reproduced byte for byte.

### Incident: the sandbox world was overwritten by an exit probe

The exit probe in item 1 ended the server by sending `exit` on stdin. The server printed
`Saving before exit...` and wrote `Kingdom_of_Hoodlums.wld` in the sandbox save directory. The
run scripts only check the real saves in `~/.local/share`, so nothing flagged it, and the baseline
then stopped reproducing at tick 0 (time 2544 instead of 52975).

Recovered by copying the game's own `Kingdom_of_Hoodlums.wld.bak` (written by that save, holding the
pre-save file) over the sandbox world. A run from it reproduces `oracle/mybase.txt` byte for byte,
498,143 calls and 0 mismatches. The real saves were never touched.

**Rule this adds:** a run that can save must not be used to test exit paths. Test an exit path in a
copy of the sandbox world, or with autosave and exit-save disabled, and check the **sandbox** world's
md5 as well as the real saves.

### Not done

Item 4 (DamageVar luck) and item 5 (scripted input for `swing_damage`) have not been started. Item 3
has a probe, but no port. Giving the synthetic player luck changes the baseline, so it needs a
deliberate baseline change with its own entry.

Decision: **partial.** Items 1 and 2 accepted, with item 1's window-close check left to the gate.

## Batch 05, item 3: ScaleStats census, and a finding about console output

Date: 2026-11-17

### The census (server, 600 ticks, Kingdom_of_Hoodlums, classic world)

Counted in memory during the run and printed once at exit, with no I/O during the run:

- **2,463 calls** to `NPC.ScaleStats` in the 600 ticks.
- **523 distinct NPC types**, from natural spawns (the synthetic player turns enemy spawning on).
- **531 distinct `(type, lifeMax, damage, knockBackResist, difficulty)` tuples**, so the inputs vary
  widely, and a sweep over them would be a real test rather than a repeat of one value.
- **All 2,463 calls at `difficulty = 1`, which is `GameDifficultyLevel.Classic`** (`Expert` is `2f`,
  `DataStructures/GameDifficultyLevel.cs`). So `ScaleStats_ByPlayerCount` and
  `ScaleStats_ForExpertHardmode` are **unreached**: both need `difficulty >= Expert`.

The reached path is `ScaleStats_ByDifficulty` and its tweaks (`NPC.cs:18222`, ~300 lines through
`:18517`). Most of that is type tables and world reads (`AnyNPCs`, `Main.getGoodWorld`) that have to
stay in C#. The pure part is a few scalar multiplications, so a port would be a thin wrapper around
C# logic. That boundary is a decision for the operator, so it has not been made here.

### Finding: console output during a run changes the run

A per-call `Console.WriteLine` in `ScaleStats` (2,463 lines) made the 600-tick run diverge from tick
594 in `rng`. The same run with the census kept in memory (printed once at exit) was identical to the
baseline. Two unmodified controls were identical to `oracle/mybase.txt`.

The mechanism is not established. The LOG's earlier concurrent-consumer hypothesis (Step C, final)
fits, but has not been tested. The working rule: **do not put I/O on the oracle's hot path**, and
treat any probe that prints per call as able to move the run.

### Reverted

Both probes (the console line and the in-memory census) were removed. `NPC.cs` and `Rust.cs` were
restored from backups, and the rebuilt baseline is byte-identical to `oracle/mybase.txt`
(498,143 calls, 0 mismatches). The sandbox world is `af696f24b6c34c3a8b54435c456a899e`, unchanged.

### Status

Item 3 is **not ported**. Items 4 and 5 are not started.

---

## Decision: `NPC.ScaleStats` is deferred to Step 5

Date: 2026-11-17

Not skipped, deferred, and not because it is large — `ScaleStats_ByDifficulty` is eleven lines,
smaller than the knockback block already migrated. Deferred because of **shape** and
**verifiability**.

*Shape.* Step 3 units take scalars and return a value, which is what makes a sweep possible. This
mutates the NPC's own fields and reads `Main.player`, `Main.netMode`, `Main.getGoodWorld` and
`Main.hardMode`, so there is no clean input to sweep over, and every global would have to cross the
boundary as an argument until the signature *is* the function.

*Verifiability, which is the real reason.* Transcribed arithmetic can be verified exhaustively,
because the correct answer is derivable independently. A transcribed **data table** cannot: a sweep
over the 523 NPC types in `_Tweaks` would compare our copy of the table against our copy of the
table and agree perfectly whether or not the transcription was right. That is rule 3 — a test that
cannot fail tells you nothing — and it is why the census result (2,463 calls, 531 distinct argument
tuples, all at difficulty 1) does not help: breadth of *calls* is not breadth of *verification*.

*Ordering.* The per-type table belongs with the NPC subsystem when its state moves into native
memory, which is the guide's Step 5. Porting it now means porting it twice: once as a wrapper over
data C# still owns, again when the data moves.

**When that step comes**, the natural first unit inside it is `GameDifficultyData.Sample` — linear
interpolation over a key array, genuinely pure, roughly 5,000 calls a run, with an exact donor in
`sample_curve`. Note that in situ it is only ever sampled at difficulty 1, so its breadth would have
to come from a sweep.

## Batch 05, item 4: DamageVar luck, blocked on an rng outlier

Date: 2026-11-17

### What was built (uncommitted, gated)

`csharp/server/PortDiag/Oracle.cs`: with `ORACLE_LUCK=1`, the scripted hit (ticks 130, 170, ...)
sets the synthetic player's `luck` from the schedule `{2, -2, 0.5, -0.5, 0}` and rolls its damage
through `Main.DamageVar(12f, luck)`, so the luck branches run and their result reaches the state
hash. Off by default, so the default baseline is unchanged: 498,143 calls, byte identical to
`oracle/mybase.txt`. This is a **separate configuration with its own baseline**, not a change to
the recorded one.

### Measured

- Luck configuration, C# live: 498,175 calls; `damage_var_scale` 12,577 and `damage_var_round`
  12,970, against 12,557 and 12,958 in the default run. The +20 scale calls are the branch draws: the
  two always-taken luck values take the branch on 4 hits, and the two fractional values took it on
  their 4 hits. The `0` hits draw nothing.
- Luck configuration, `RUST_LIVE=1`: 0 mismatches on all calls.
- **Determinism, luck configuration: 16 runs, one outlier.** Fifteen runs matched the first C#-live
  run byte for byte, including `rng`. One `RUST_LIVE=1` run differed from tick 547 on: `rng` 11 vs
  15, with the state hash and every other field identical at that tick. A repeat of the same
  `RUST_LIVE` configuration matched, and so did the next nine. It has not recurred in 16 runs of
  this configuration, but it was not explained.
- **Determinism, default configuration: 0 outliers in the 8 runs of this batch**, plus the earlier
  runs that all matched `mybase`.

### Consequence

The rng acceptance criterion for item 4 is **not met**. One rng-only mismatch in 16 is the failure
the LOG's own rule describes (the wind-counter entry: "treat an rng-only mismatch as a failure"). The
outlier is **not attributed to the luck path**. At about 1 in 16, eight clean default runs are
consistent with the default configuration drifting at the same rate, so 0 of 8 does not clear it.
It may be the phenomenon the ScaleStats census hit: a per-call console write on the hot path moved
`rng` at tick 594, while an in-memory census did not. If so it is latent oracle drift, which would
weaken every byte-identical claim in this log, not only the luck work. The peer session is running
14 default-configuration runs to settle it.

The mutation tests for the luck branches were not run, because their results would depend on runs
that are not yet deterministic.

### Status

Item 4: **blocked, rng outlier unexplained.** Item 5: not started.

## Batch 05: the rng drift, mechanism hunt (negative so far)

Date: 2026-11-17

Three checks against the default configuration, all against `oracle/mybase.txt`. None has found the
mechanism.

1. **The ScaleStats console divergence, re-read.** The divergence at tick 593-594 is **rng-only**:
   `hash`, `he` and `htile` are identical and only `rng` differs (43 vs 47 at tick 593). That is the
   same signature as the luck outlier.
2. **A minimal hot-path write does not reproduce it.** One `Console.WriteLine` per tick in
   `Oracle.Tick`, three runs: all three identical to `mybase`. The earlier divergence needed the 2,463
   writes inside `ScaleStats`, so output volume alone is not the trigger.
3. **CPU load does not reproduce it.** Eight busy loops (no I/O, no game state) on a 12-core machine,
   four default runs: all four identical to `mybase`.

### Read, not yet tested

Wall-clock reads in the server update path were searched. The DedServ loop (`Main.cs:5845`) gates
`Update` on a `Stopwatch`, but the oracle forces the update, so tick order does not depend on time.
`Netplay.UpdateDataRates` (`Netplay.cs:762`) is time-gated and draws nothing. Clock-seeded
`Main.rand` reassignments (`HitTile.cs:38`, `NPC.cs:94692`, `WorldGen.cs:31896`, `Dust.cs:83`,
`Netplay.cs:248,432`) are null-guarded, so they do not fire once the oracle has pinned the stream.
None of these has been shown to draw on the recorded path.

### Status

**The mechanism is not known.** The leading explanation, a timing-dependent draw, is weakened by
(3) but not excluded, since the load changes timing in a different way than the write did. The
next step, if this is pursued, is to record the draw's call site in memory during a run that drifts,
which needs a reproducer first. The default configuration showed 0 of 8 outliers here and 14 of 14
identical in the peer session's sweep. Item 4 stays blocked.

## Batch 05: the rng drift, closed as a known intermittent

Date: 2026-11-17. Decision by the operator, after the hunt above returned three negatives.

### What it is

An **rng-only divergence**: at some tick the `rng` cursor differs from the reference while the state
hash and every other recorded field are identical, on that tick and on every tick after. Seen twice:
the luck-configuration outlier (tick 547, `rng` 11 vs 15) and the ScaleStats console divergence
(tick 593, `rng` 43 vs 47). Both have the same signature, so they are treated as one phenomenon.

Observed rate: 1 in 16 in the luck configuration. The default configuration has shown **0 in 22**
(8 runs in this batch, 14 in the peer session's sweep).

### What it is not

Each of these was tested, not assumed:

- **Not output volume.** One `Console.WriteLine` per tick, 3 of 3 runs clean.
- **Not general timing pressure.** Eight busy loops on 12 cores, 4 of 4 runs clean.
- **Not a value error.** It has never changed a hashed value. The same numbers are drawn; the cursor
  simply ends a tick in a different place, which is the wind-counter shape (same roll, different
  tick) rather than a different roll.

### What 0 in 22 actually proves

Not that the default is clean. Under the hypothesis that the default drifts at the luck rate of
1/16, the chance of 22 clean runs is (15/16)^22 = **0.24** — so the default drifting at the same rate
is not excluded. About 46 clean runs would be needed for p < 0.05. That purchase was declined: it
buys a probability, not a mechanism, and the mechanism is what would actually retire the risk.

### The rule this leaves behind

**An rng-only disagreement is repeated before it is read.** Re-run the same configuration; if the
repeat matches, the first run was this intermittent and the comparison stands. If the repeat also
disagrees, it is a real failure and must be diagnosed. A disagreement that includes *any* hashed
field is a failure immediately and is never repeated away.

This is deliberately narrower than "treat an rng-only mismatch as a failure" from the wind-counter
entry, and it supersedes it **for this signature only** — hash identical, rng alone differing. The
wind-counter rule stands wherever a mismatch touches state. The reason the weaker rule is acceptable:
a drift that has never altered a hashed value in any observed instance cannot, by itself, hide a
wrong Rust result, because a wrong result changes the value the hash covers.

### The risk this accepts, stated plainly

If the drift is in fact general oracle drift, then an `rng` match is weaker evidence than this log
has been treating it as, and a Rust replacement that drew the wrong *number of* values could in
principle be masked by a repeat that happened to agree. That is the open exposure. It is accepted
because: the drift has survived two targeted experiments without touching state; the repeat rule
makes a single occurrence non-fatal rather than invisible; and every replacement so far is also
covered by a sweep, which compares values and does not depend on the cursor at all.

### Status

**Hunt closed, not solved.** If it is ever reopened, the next step is to record the drifting draw's
call site in memory during a run that drifts, which needs a reproducer first — and three experiments
failed to produce one. Item 4 (`DamageVar` luck branches) stays **blocked** on this, since a
luck-branch mutation test cannot be read while the baseline may move. Item 5 not started.

## Tier 0, unit 1: CheckAABBvAABBCollision — not reached by the headless oracle; port stopped

Date: 2026-11-17
Plan: [plans/07-tier0-pure-geometry.md](plans/07-tier0-pure-geometry.md)

### The coverage gate fails

**Probe 1, a predicate mutation.** The first comparison (`position1.X < position2.X + dimensions2.X`,
`Collision.cs:188`) changed to `<=`, rebuilt, run for 600 ticks. Result: **identical to baseline**.
A survival is not evidence of unreachability (plans/05 rule 2), so a second line was taken.

**Probe 2, a direct count.** An in-memory counter at the top of the method, printed at exit with no
I/O during the run. Result: **0 calls in 600 ticks**, the whole run including the scripted activity.

The reason is the callers. Of the eight call sites in the tree, six are client-only (`UIList.cs:29`,
the mouse handlers at `Main.cs:43690`, `:43702`, `:43714`, and the shader code at
`GameContent/Shaders/WaterShaderData.cs:196`, `:236`, `:285`). The server's only internal caller is
`Collision.cs:301`, inside the `lineWidth` overload (`:276`), which is reached from player projectile
code (`Projectile.cs:15644` and onwards: lance and melee hitboxes). The scripted run creates no
player-owned projectile, so that path never runs.

**Consequence.** `CheckAABBvAABBCollision` is not visible to the headless oracle. Plans/06 and 07
say it "runs constantly in situ"; that is wrong for this oracle, and the plan should be corrected.
Porting it now would be a unit with no in-situ integration, the same class of gap as lighting, so
it is stopped here under the gate rule (plans/05 rule 1: "if the gate cannot see the function, stop
and report").

### Restored

Both probes were removed, `Collision.cs` restored (checksum verified) and `Rust.cs` restored from
backup. The rebuilt baseline is byte-identical to `oracle/mybase.txt` (498,143 calls, 0 mismatches),
and the sandbox world is `af696f24b6c34c3a8b54435c456a899e`.

### Status

Unit 1: **stopped at the coverage gate, not ported.** Units 2–6 not started. The brief's stop-after-
unit-1 checkpoint is reached early, by the gate rather than by a pass.

## Scripted player action, piece 1: stopped at the aim stop condition

Date: 2026-11-17
Plan: [plans/08-scripted-player-action.md](plans/08-scripted-player-action.md)

Built behind `ORACLE_INPUT=1`, off by default: the tick-0 setup (assertions on `Main.myPlayer == 255`
and `Main.getGoodWorld == false`, `SetDefaults(ItemID.CopperPickaxe)` into slot 0, `selectedItemState.Select(0)`,
`CanKillTile`), and per tick a held `controlUseItem` with `Main.mouseX/Y` set so the game's aim
computation lands on the target. Probes count `tileTargetX/Y` mismatches and `HeldItem.type`
mismatches, and count real uses (the 0 to positive transition of `itemAnimation`).

### What happened

1. **The dirt target was out of reach.** The first setup failed loudly: the player stands in air at
   tile (2095,233), and the only dirt is at dy = +4, beyond the 3-tile reach. The window showed grass
   (type 2) within reach. `GetPickaxeDamage` has no grass-specific case and `tileNoFail` sets only
   types 81, 481 and 482, so grass takes the same path as dirt. The target became grass tile (2092,236).
   **The swing count of 3 was derived for dirt. For grass it is unverified until a run shows it.**
2. **A stale server held port 7777.** A diagnostic run that threw in setup did not exit, because
   other server threads kept the process alive. The launcher had already returned, so it never
   killed the process. Every later run then bound to a port that was taken and recorded 0 ticks.
   The stale process was stopped with the sanctioned kill pattern. **Harness rule: after an
   exception in an oracle run, check for surviving `TerrariaServer.bin.x86_64` processes before
   trusting the next run.**
3. **The aim write is overwritten every tick.** With a clean port the run completed. Setup passed:
   pick 3509 in slot 0, target 2092,236, `screenPosition` (0,0). But all 300 held ticks showed
   `tileTarget = 5,5` (the clamp corner), `mouse = 0,0`, no real use, no break, and 300 aim mismatches.
   **Cause:** `PlayerInput.UpdateInput()` runs on the server path (`Main.cs:18572`), and its
   `UpdateMainMouse` (`PlayerInput.cs`, the write at `Main.mouseX = MouseX`) copies the static
   `PlayerInput.MouseX`, which is 0 on a headless server, into `Main.mouseX` every tick. The
   assumption that `UpdateInput` does not run headless was false, and the seam analysis in
   `plans/07` relied on it.
4. **Held-type probe:** `HeldItem.type` matched 3509 on all 300 held ticks, so the slot is right and
   the failure is the aim.

### Default baseline

On the build with the piece-1 code present and the flag off, the default run is byte identical to
`oracle/mybase.txt` (498,143 calls, 0 mismatches). The sandbox world is `af696f24`.

### Status

Piece 1 **stopped at the aim stop condition** (plans/08, rule 7). Not fixed here: the brief names it a
redesign. The natural candidate is to set the static `PlayerInput.MouseX/MouseY` instead of
`Main.mouseX/Y`, which is one level further up the same input path. It has not been tried, and it
needs checking that `UpdateMainMouse` runs on the server before it is relied on. Piece 2 not started.

## Scripted player action, piece 1: the post-input hook is not reached headless

Date: 2026-11-17

The peer's fix (move the aim write from `Activity` to a hook after `PlayerInput.UpdateInput()`,
where `UpdateMainMouse` runs) was built: `Terraria.PortDiag.Oracle.Aim();` after
`PlayerInput.UpdateInput()` in the server's `DoUpdate_HandleInput` (`server/Terraria/Main.cs:18574`),
recorded in `csharp/WIRING.md`. `Aim()` reads the target from setup and writes `Main.mouseX/Y`.

**Result: `Aim()` is never called.** The probe counts every entry and it reads `Aim calls=0` over
600 ticks, so the write never happens and the aim samples still show `mouse=0,0`, `tileTarget=5,5`.

**The gates I checked are open.** At setup, on the server:
`showSplash=False gameMenu=False gamePaused=False capturing=False dedServ=True`. Neither the splash
return (`Main.cs:17031`), the `dedServ`-only return (`:17205`), the `wantsToPause3` return
(`:17329`) nor the capture return (`:17079`) explains it. `Update` calls `DoUpdate` unconditionally
(`:16979`), and `DoUpdate_HandleInput` sits in the unconditional body at `:17350`.

**Open:** the cause is not yet known. The gate flags are sampled once, at tick 0, so `wantsToPause3`
may be true on later ticks, and that would return before `:17350` every time. Measuring it per tick
(a counter at `:17329`) is the next step. Simulation still advances in these runs, which suggests the
paths differ between ticks, so this is not settled by reading.

**Default baseline on the current build** (hook present, flag off): byte identical to
`oracle/mybase.txt`, 498,143 calls, 0 mismatches.

Status: piece 1 remains stopped. The aim write is not in effect in any configuration. Piece 2 not started.

## Scripted player action, piece 1: aim works, use does not start

Date: 2026-11-17

### The DoUpdate_HandleInput hook never runs

`DoUpdate_HandleInput()` is called from inside `if (!dedServ)` (`Main.cs:17139`, the block is still open at
`:17350`; brace balance over `17139..17349` is +1). A hook there is unreachable on a dedicated server, so
it was removed from `Main.cs` and `WIRING.md`.

### What the aim fix is

The per-tick aim write was wiped by `PlayerInput.SetZoom_Unscaled()` (`Main.cs:17067`, server path, in
`DoUpdate` between `Oracle.Tick()` and `UpdatePlayers`). It restores `Main.mouseX` from `_originalMouseX`,
which is 0 headless. A bracket at `UpdatePlayers` and at `Player.Update` (`Player.cs:25584`) measured
`mouseX = 0` in both places, which located the writer.

Fix: `Oracle.Aim()` is called from `DoUpdate` immediately after `SetZoom_Unscaled()` (`Main.cs:17067`,
recorded in `csharp/WIRING.md`). It writes `Main.mouseX/Y` from the target.

### Measured, 600-tick input run

- Setup: pick 3509 in slot 0, target tile (2092,236), `screenPosition` (0,0).
- `Aim calls=718`, `aim writes=300`.
- Samples on all 300 held ticks: `tileTarget=2092,236`, `mouse=33480,3784`.
- **Aim mismatches 0, held-type mismatches 0.** The aim inversion lands on the target tile.
- **Real uses 0, no break, no swing.** `itemAnimation` stays 0 while `controlUseItem` is True.

### Where it stands

Aim is solved. The use does not start, and the cause is not yet located. `ItemCheckWrapped` is called
unconditionally from `Update` (`Player.cs:28509`), so the use path is reached. The consumer of
`controlUseItem` is inside `ItemCheck` and its helpers, which were not instrumented. Next step: count
entries into the use branch and record which condition fails.

Piece 1 remains stopped at the cadence stop condition (plans/08, rule 7). Piece 2 not started.

Default baseline on the final build (flag off): byte identical to `oracle/mybase.txt`, 498,143 calls,
0 mismatches.

## Scripted player action, piece 1: swings start, tiles do not break

Date: 2026-11-17

### What works, measured

- **Aim:** `tileTarget = (2092,236)` on all held ticks, 0 mismatches. The write is `Oracle.Aim()`, called
  from `DoUpdate` after `PlayerInput.SetZoom_Unscaled()` (`Main.cs:17067`, recorded in `WIRING.md`).
- **Held item:** the copper pickaxe (`3509`) is in slot 0 and selected, 0 mismatches.
- **Use gate:** pulsing `controlUseItem` (off for one tick in every 30, `Player.cs:43150` and
  `:43246`) makes the gate pass. The gate probe counted 386 of 386 on-ticks with every term true.
- **Use start:** with `lastItemUseAttemptSuccess = true` set at setup, `ItemCheck_StartActualUse` runs
  19 times, each setting `itemAnimation` to 23.

### Where it stops, measured

- **The tile is never mined.** `PickTile` is called 0 times. Its only caller path is
  `ItemCheck_UseMiningTools_ActuallyUseMiningTool`, reached from `ItemCheck_UseMiningTools`, which the
  probe counted at 0 calls. That function is called from `ItemCheck_OwnerOnlyCode`, which is gated on
  `whoAmI == Main.myPlayer` (`Player.cs:43756`, the `Main.myPlayer` gate at the call site). On a dedicated
  server `Main.myPlayer` is 255, so slot 0 is not the owner and the mining code never runs.

### The attempt-success seam

Without it, `ItemCheck` refuses every use for a non-local player: `flag2 &= lastItemUseAttemptSuccess`
(`Player.cs:43173`), a bit that only the remote client sends (`MessageBuffer.cs:1052`). Setting it true
at setup stands in for a client whose attempts succeed. Measured: `TryStartUse` returned true 386 of 386
times before the change, and 19 of 19 uses started after it.

### What this leaves

The swing starts, but the tile hit requires owner status, and the server has no owner for slot 0.
Giving slot 0 ownership means changing `Main.myPlayer`, which the controlUseItem injection design relies
on being 255 (`ResetControls` gate). That is a redesign, so it is stopped here, not decided here.
Piece 1's acceptance (a tile breaking in 3 swings) is **not met**. Piece 2 not started.

### Probes removed

The temporary probes (gate, try, anim, pick, mine counters) were removed from `Player.cs` (restored to the
pre-probe copy) and `Oracle.cs`. The mechanism kept: the aim hook, the pulse, the attempt-success seam.

## Scripted player action, piece 1: result, with the owner-only downgrade

Date: 2026-11-17

### Acceptance, as measured

- Two 600-tick `ORACLE_INPUT=1` runs of the same configuration: **byte identical**, `rng` included.
- Default configuration on the final build: byte identical to `oracle/mybase.txt` (498,143 calls, 0 mismatches).
- **Grass tile (2092,236) broke in 2 swings, measured (not 3).** The 3 was derived for dirt; grass takes
  two. Break at tick 182 of 600. The tile is in the sub-hash rectangle, so the break shows in `ht`.
- Held item `3509` in slot 0, 0 mismatches. Aim `tileTarget = (2092,236)` on all held ticks, 0 mismatches.
- Swings start from the game's own use path: 19 `ItemCheck_StartActualUse` calls, each setting
  `itemAnimation = 23`, after the pulsed release gate and the attempt-success seam.

### The downgrade, stated plainly

The **tile hit** is driven directly: `Player.PickTile(x, y, pick)` once per swing period, from
`Oracle.Activity`/`InputTick`. The game's own mining path (`ItemCheck_UseMiningTools`) runs only for the
owner (`ItemCheck_OwnerOnlyCode`, gated on `whoAmI == Main.myPlayer`, `Player.cs:43756`), and the server has
no owner for slot 0. So this is **the mining arithmetic reached with real tile state**
(`GetPickaxeDamage`, `HitTile.AddDamage`, `KillTile`), **not** a player swinging and breaking a tile. Input
to mining integration is not covered, and headless it cannot be: that path lives in the client.

### The general fact this exposes

A dedicated server does not decide player actions. The client decides, and the server is told:
`lastItemUseAttemptSuccess` (`MessageBuffer.cs:1052`) and the owner-only item code are two faces of one fact.
This belongs in `STEPS.md` beside `swing_damage`.

### Status

Piece 1: **acceptance met in the reduced form** (real swings, grass break in 2 swings measured, deterministic),
with the downgrade above. Piece 2 (player-owned projectile, unit 5 counter, luck branches) **not started**.

## Scripted player action, piece 2 step 1: a player-owned projectile is refused on the server

Date: 2026-11-17

### What was tried

`Projectile.NewProjectile` with owner 0 (slot 0), placed at a scripted NPC's centre with zero velocity, at
tick 400. Measured result: the NPC's life stayed at 150 (no hit), the returned index was **1000**, and the
projectile was not active.

### Why

`Projectile.cs` (the `NewProjectile` overload taking floats) begins:

- `Owner == -1` becomes `255`.
- `bool num = Main.netMode == 0 || Owner == Main.myPlayer;`
- `if (!num) return 1000;`

On a dedicated server `Main.netMode == 2` and `Main.myPlayer == 255`. So the projectile is refused for any
owner other than 255, and the owner that passes (255) does not make a projectile owned by slot 0, so the
owned-hit branch at `Projectile.cs:12971` cannot be reached. The game's own code asserts the same thing with
its message "Will not sync or do damage!" (`Projectile.cs:10865`-block, the `Invariant.Assert`).

### Status

This is the **client-authority wall in a new place**: the server does not create player-owned projectiles, the
client does and tells the server. Per the stop rule, it is not engineered around (changing `netMode` or
`myPlayer` would alter the whole run). Piece 2 is stopped at step 1. Steps 2 (unit 5 counter) and 3 (luck-set
player, `DamageVar` owned branch) depend on step 1 and are not started.

The probe was removed (`Oracle.cs` restored to the pre-probe copy); the default baseline is unaffected by it
because it was never in the default path.

## Scripted player action, piece 2 step 1: owner held; the hit is not established

Date: 2026-11-17

### Route

The server refuses `NewProjectile` for any owner but `myPlayer` (`Projectile.cs:10871`). The server's own
route for a client-reported projectile is `MessageBuffer.cs:1733`: `NewProjectileSetup(key)`, `SetDefaults`,
then field assignments from the packet, then `FinalizeProjectile`. The same route is used here, with
`default(ProjectileKey)` (`Spawner = 0`) and owner 0. This emulates the client's decision that a
projectile exists. It does **not** cover client-to-server integration, and headless it cannot.

### Measured

- The projectile is created in slot 0 with **owner 0** (kept for its whole life; an earlier reading of 255 came
  from the exit report, long after the projectile had died, and is not the owner during its life).
- It stays active from tick 401 and deactivates by tick 429.
- **The NPC's life does not drop while the projectile is alive, nor across its deactivation.**
- The life drops that do appear (150 to 146 at tick 420-421, 146 to 137 later) coincide with the scripted NPC
  strikes at `t % 20 == 0`, which target the same NPC (index 0). They cannot be attributed to the projectile.

### Status

Owner and existence are established. A projectile **hit** is not: the damage that should follow a hit is not
seen, and the scripted strikes on the same NPC hide any effect. Piece 2 step 1 is **not closed**. Stated
plainly rather than presented as a hit.

What would close it, in order: (1) target an NPC that the schedule never strikes, so the only damage source is
the projectile; (2) read the projectile's hit path (`Projectile.cs` damage code and what kills an arrow with zero
velocity) to see whether it is removed without hitting. Steps 2 and 3 depend on this and are not started.

The probe was removed (`Oracle.cs` restored to the pre-probe copy).

## Scripted player action: piece 2 closed as blocked, structurally

Date: 2026-11-17

### The dilemma, from the code

`Projectile.Damage()` (`Projectile.cs:12503`) runs the whole PvE path inside `if (owner == Main.myPlayer)`
(`:12521`), with the call to `Damage_PVE` at `:12524`. On a dedicated server `Main.myPlayer == 255`.

- A projectile owned by slot 0 never enters `Damage_PVE`, so it never deals damage.
- A projectile owned by 255 does enter it, but it is not player-owned, so the `ownedBySomeone` branch at
  `Projectile.cs:12971` (`Main.DamageVar(num15, Main.player[owner].luck)`) is not the one that runs.

So no choice of owner or target reaches the luck branches through the game's own path. Unit 5 (the
`lineWidth` overload) is reached only from lance, melee and laser code inside the same `Damage_PVE` path, so
it is unreachable here too.

**Not measured:** I did not run the single entry counter at the top of `Damage_PVE` that would show zero
entries across a run. The closure rests on the gate line at `:12521`, which is read directly.

### What piece 2 delivers

- The construction route works: `NewProjectileSetup` plus field assignments, as `MessageBuffer.cs:1733` does,
  yields a projectile in slot 0 with owner 0 for its whole life. This settles that `Projectile.cs:10871` is a
  client-side guard in front of construction, not part of it.
- It does not deliver a hit, for the reason above.

### The downgrade, for the record

The route emulates the client's decision that a projectile exists. It does not cover client-to-server
integration, and headless it cannot.

### Consequences, which reach past this batch

- **Tier 0 unit 5** is reachable in situ only through lance, melee and laser code, all inside `Damage_PVE`,
  so it is unreachable on this oracle. Units 2 and 3 are dead code, and unit 6 is portal-gun only. **Tier 0 has no
  unit with in-situ coverage on this oracle.**
- **Item 4's luck branches** are reached on this oracle only through the `ORACLE_LUCK` direct call, which is the
  weaker evidence.

### The fact the batch established

A dedicated server does not decide player actions. The client decides, and the server is told. This has now been
found four times, by counters: item use (`lastItemUseAttemptSuccess`, `MessageBuffer.cs:1052`), mining
(`ItemCheck_OwnerOnlyCode`, owner-gated), player-owned projectile construction (`Projectile.cs:10871`), and
player-owned damage (`Projectile.cs:12521`). It bounds what the headless oracle can verify in situ. It belongs in
`STEPS.md`.

### Piece 1, for the record

The mining arithmetic is driven with real tile state through `Player.PickTile`, deterministic across two runs,
with the default baseline unchanged (498,143 calls, 0 mismatches). The 3-swing dirt figure is **derived, not
measured**. Grass is a transform, not a removal: grass to dirt on the first call, dirt broken on the second.

## Tier 0 integration, unit 1: CheckAABBvAABBCollision (arithmetic only)

Date: 2026-11-17
Plan: [plans/09-tier0-integration.md](plans/09-tier0-integration.md)

### Source, cited

`server/Terraria/Collision.cs:186`, method body at lines 188-192. Structure: `if (A && B && C) { return D; } return false;`
with, in order:

- A: `position1.X < position2.X + dimensions2.X` (strict)
- B: `position1.Y < position2.Y + dimensions2.Y` (strict)
- C: `position1.X + dimensions1.X > position2.X` (strict)
- D: `position1.Y + dimensions1.Y > position2.Y` (strict; the result when A, B and C all hold)

All operands are `float`. The result is a plain boolean of four float comparisons, with no widening.

### Branches

| Branch | Taken when | Return |
|---|---|---|
| A-false | A is false | false |
| B-false | A true, B false | false |
| C-false | A and B true, C false | false |
| D-false | A, B, C true, D false | false |
| D-true | A, B, C and D all true | true |

Five branches. Each must be hit by the sweep. A branch with zero sweep cases is a failed acceptance.

### Donor

`overlaps` (`../terraria-port/engine/crates/sim/src/items.rs:29`) is the same four strict inequalities in a
different conjunction order. For an AND of float comparisons with no side effects, order cannot change the
result, so the donor is equivalent. Stated, not relied on silently: the port is written from the decompile.

### Unit 1: results

**Sweep.** 810,000 cases: 6 positions and 5 dimensions per axis, across 8 axes. Calls: 810,000. Mismatches: 0.
Classifier disagreements (the separate predicate evaluation vs the returned value): 0.

**Branch coverage, sweep cases per branch:**

| Branch | Sweep cases | Status |
|---|---|---|
| A-false | 360,000 | reached |
| B-false | 200,000 | reached |
| C-false | 160,000 | reached |
| D-false | 57,600 | reached |
| D-true | 32,400 | reached |

**Mutations, one per branch, each caught by the sweep:**

| Mutation | Branch | Mismatches (of 810,000) |
|---|---|---|
| M1: `p1.x < p2.x + d2.x` to `<=` | A | 11,520 |
| M2: `p1.y < p2.y + d2.y` to `<=` | B | 11,520 |
| M3: `p1.x + d1.x > p2.x` to `>=` | C | 11,520 |
| M4: `p1.y + d1.y > p2.y` to `>=` | D | 11,520 |
| M5: `p1.y + d1.y > p2.y + 0.5` | D | 10,800 |

Controls before and after the mutations: 0 mismatches. The library was restored byte-identical to the clean copy.

**Edge cases.** The grid includes zero dimensions and negative dimensions. Exact touching (p1 + d1 == p2) is in the
grid, and the strict comparisons reject it. Cargo unit tests (8 for this unit) cover: each branch, zero-dimension
point strictly inside (collides), zero-dimension point on the edge (does not collide), and exact touching. One of
my first unit-test expectations was wrong: I expected a zero-width point strictly inside a box to return 0, when all
four comparisons hold and the correct answer is 1. The port was right and the expectation was corrected.

**Wiring regression guard, not unit evidence.** In-situ calls: 0 (the 810,000 aabb calls are all from the sweep).
Default run: ticks byte identical to `oracle/mybase.txt`. `RUST_LIVE=1` run: ticks byte identical to
`oracle/mybase.txt`. Neither is evidence for this unit, since no in-situ call could differ.

**`cargo test --release`:** 39 passed, 0 failed.

**Real saves:** checked above.

**Status: arithmetic only, unreachable in situ on this oracle (0 calls measured in 600 ticks).** Not "passed".

### Unit 1: why M1-M4 each produce 11,520 mismatches

Four mutations gave the same count. Checked, not assumed:

- **Different comparisons.** The first mismatching case of each mutation isolates a single tie at the mutated
  comparison: M1 (branch A) `p1=(0,0) d1=(0.5,0.5) p2=(0,0) d2=(0,0.5)`; M2 (B) `p1=(0,0) d1=(0.5,0.5) p2=(0,0)
  d2=(0.5,0)`; M3 (C) `p1=(0,0) d1=(0,0.5) p2=(0,0) d2=(0.5,0.5)`; M4 (D) `p1=(0,0) d1=(0.5,0) p2=(0,0)
  d2=(0.5,0.5)`. Each case has exactly one tie, at the comparison its mutation changes.
- **Equal counts follow from the grid.** A Python recount over the same 810,000-case grid, using the same
  comparisons, reproduces the oracle's numbers exactly: M1 11,520, M2 11,520, M3 11,520, M4 11,520, M5 10,800.
  The grid is a symmetric product of positions and dimensions across both boxes, so the tie sets of the four
  comparisons have equal size. The count is a structural fact of the grid, not a sign of a shared or
  double-counted edit.

## Tier 0 integration, unit 5: CheckAABBvLineCollision, lineWidth overload (arithmetic only)

Date: 2026-11-17
Source: `server/Terraria/Collision.cs:276`-`:358` (method body from line 277). Donor: none.

### Structure, cited

1. **Line box setup** (`:277`-`:294`). `dimensions.X > 0` selects the positive branch (X pos) or the else branch
   (X non-positive, including zero). The same split for Y. Four setup combinations.
2. **AABB test** (`:295`): `CheckAABBvAABBCollision(objectPosition, objectDimensions, position, dimensions)` (unit 1,
   already in Rust). False returns `false` **without writing** `collisionPoint`.
3. **Corner loop** (`:309`-`:316`), four corners `array[0..3]` (rotated by `-atan2`), each tested with
   `Math.Abs(Y) < num && X < collisionPoint && X >= 0`. Sub-branches: abs fails; `X < cp` fails; `X >= 0` fails;
   update (sets `collisionPoint`, `result = true`).
4. **Edge loop** (`:322`-`:355`), four edges `j = 0..3`, each with two tests:
   - Test 1 (first edge set, `vector3`-`vector4`): `num5 != 0` (else skip, B10); `num6 = ...`, range check `[0,1]`
     (low fails B11a, high fails B11b); `num7` range check (low B12a, high B12b); hit B13 (update `cp = Min`).
   - Test 2 (second edge set, `vector5`-`vector6`): `num5 == 0` **`continue`** (B14, skips to next `j`); `num8` range
     (low B15a, high B15b); `num9` range (low B16a, high B16b); hit B17 (update `cp = Min`).
5. **Return** (`:357`): `result`, true or false (B18 true, B19 false).

### Branch list (each must be hit by the sweep, with its case count)

| ID | Branch |
|---|---|
| B01 | X positive setup (`dimensions.X > 0`) |
| B02 | X non-positive setup |
| B03 | Y positive setup |
| B04 | Y non-positive setup |
| B05 | AABB test false: early return, `collisionPoint` not written |
| B06 | corner: `Math.Abs(Y) < num` false |
| B07 | corner: `X < collisionPoint` false (abs passed) |
| B08 | corner: `X >= 0` false (abs and `X < cp` passed) |
| B09 | corner update (all three true) |
| B10 | edge test 1: `num5 == 0` (parallel, no test) |
| B11a | edge test 1, `num6 < 0` |
| B11b | edge test 1, `num6 > 1` |
| B12a | edge test 1, `num7 < 0` (with `num6` in range) |
| B12b | edge test 1, `num7 > 1` (with `num6` in range) |
| B13 | edge test 1 hit (update) |
| B14 | edge test 2: `num5 == 0` (`continue`) |
| B15a | edge test 2, `num8 < 0` |
| B15b | edge test 2, `num8 > 1` |
| B16a | edge test 2, `num9 < 0` (with `num8` in range) |
| B16b | edge test 2, `num9 > 1` (with `num8` in range) |
| B17 | edge test 2 hit (update) |
| B18 | return true |
| B19 | return false |

### Precision, the traps this unit has

- `num3 = (float)Math.Atan2(vector2.Y, vector2.X)` (double in, float out), then `RotatedBy(0f - num3)`: the argument
  is a `float` promoted to `double`, `Math.Cos` and `Math.Sin` run in double and are cast to float, and every
  product and sum is float. Mirror each step; do not compute the rotation in double.
- `num2 = vector2.Length()`: an XNA method, not in the server tree. Assumed to be `(float)Math.Sqrt(X*X + Y*Y)`
  with the sum in float. **Unverified assumption**: the sweep compares against the real `Vector2.Length`, so a wrong
  assumption shows as mismatches rather than passing silently.
- `Math.Min(float, float)` on the collision point; `Math.Abs` on float.
- `collisionPoint` is a `ref` **second result**. The early return at B05 leaves it at its input value, so the
  sweep varies the input value and compares the output on every path, including the paths that never write it.
- Edge-case inputs: `lineWidth = 0` and a large `lineWidth`; `lineStart == lineEnd` (degenerate, so both `dimensions`
  components are zero and `num2 = 0`); a line wholly inside the box; wholly outside on each of the four sides;
  exactly touching (not a collision under the strict AABB test).

### Unit 5: results

**Sweep.** 1,687,500 cases over: object position and both line endpoints each in {-1, 0, 0.5, 1, 2}; object
dimensions in {0, 0.5, 1}; lineWidth in {0, 0.5, 2, 6}; input collision point in {-3, 0.5, 4}. Includes
`lineStart == lineEnd`, zero and large width, and lines inside, outside and touching the box.
Calls: 1,687,500. Mismatches: 0 (result and collision point, the point compared by bits).
Shadow total `aabb = 2,497,500` = unit 1's 810,000 sweep cases plus 1,687,500 calls that unit 5's C# body makes to
unit 1 (`Collision.cs:295`); the unit 5 sweep counts are separate.

**Branch reach, C# body hits (`Rust.Hit`), all 23 branches reached:**

| Branch | Hits | Branch | Hits |
|---|---|---|---|
| B01 X positive | 675,000 | B13 test1 hit | 299,478 |
| B02 X non-positive | 1,012,500 | B14 test2 parallel | 297,426 |
| B03 Y positive | 675,000 | B15a test2 num8 < 0 | 196,620 |
| B04 Y non-positive | 1,012,500 | B15b test2 num8 > 1 | 1,208,721 |
| B05 AABB false, early return | 871,410 | B16a test2 num9 < 0 | 619,608 |
| B06 corner abs fails | 787,929 | B16b test2 num9 > 1 | 648,186 |
| B07 corner X < cp fails | 1,347,771 | B17 test2 hit | 295,938 |
| B08 corner X >= 0 fails | 482,694 | B18 return true | 295,530 |
| B09 corner update | 645,966 | B19 return false | 196,377 |
| B10 test1 parallel | 1,208,721 | (B22/B23 instrument the return) | 532,284 / 283,806 |
| B11a test1 num6 < 0 | 654,660 | | |
| B11b test1 num6 > 1 | 607,455 | | |
| B12a test1 num7 < 0 | 299,478 | | |
| B12b test1 num7 > 1 | 297,426 | | |

(Hit counts above are the sweep's branch counts from the C# body. B10 and B14 have equal counts across the grid
because the grid is symmetric in the two test edges.) The LOG 'Branches' table numbering B18/B19 maps to the
instrumented return hits B22/B23 in `Collision.cs`; the table above lists both.

**Mutations, one per branch, Rust side, each run against the same sweep:**

| Mutation | Branch | Mismatches (of 1,687,500) |
|---|---|---|
| M01: zero-dimension setup `>` to `>=`, X | B01/B02 | **0, equivalent** (see below) |
| M02: zero-dimension setup `>` to `>=`, Y | B03/B04 | **0, equivalent** (see below) |
| M03: AABB early return removed | B05 | 849,755 |
| M04: corner abs `<` to `<=` | B06 | 591 |
| M05: corner `X < cp` to `<=` | B07 | 51,897 |
| M06: corner `X >= 0` to `> 0` | B08 | 103,416 |
| M07: corner update value +0.25 | B09 | 419,508 |
| M08: test1 parallel inverted | B10 | 35,412 |
| M09: test1 num6 low boundary `>=` to `>` | B11a (boundary) | **0, survived** (see below) |
| M10: test1 num6 high boundary `<=` to `<` | B11b | 3,561 |
| M11: test1 num7 low boundary `>=` to `>` | B12a | 1,185 |
| M12: test1 num7 high boundary `<=` to `<` | B12b | 399 |
| M13: test1 hit value +0.25 | B13 | 31,851 |
| M14: test2 parallel continue inverted | B14 | 37,527 |
| M15: test2 num8 low boundary `>=` to `>` | B15a (boundary) | **0, survived** (see below) |
| M16: test2 num8 high boundary `<=` to `<` | B15b | 3,735 |
| M17: test2 num9 low boundary `>=` to `>` | B16a | 636 |
| M18: test2 num9 high boundary `<=` to `<` | B16b | 939 |
| M19: test2 hit value +0.25 | B17 | 33,792 |
| M20: true return flipped when cp <= 0 | B18 | 112,881 |
| M21: false return flipped when cp in (3, 3.1) | B19 | 2,928 |
| control before / after | — | 0 / 0 |

**Survivals, stated, not passed.**

- **M01, M02 (zero-dimension setup boundary): equivalent mutants.** With a dimension of exactly zero, the positive
  branch gives `dimensions = 0 + lw` and `position = ls − num`; the else branch gives `dimensions = lw` and
  `position = ls + (0 − num)`. These are the same floats, so no output can distinguish them. Both branches are
  reached (B01 675,000, B02 1,012,500). The survival is the arithmetic, not a gap in the sweep.
- **M09, M15 (num6 == 0 and num8 == 0 boundaries): not killed, reason open.** A mutant that excludes exact zero
  changes the result only when the zero-parameter edge hit is the sole source of a hit, and the grid never produced
  that configuration. The configuration requires a rotated corner to land exactly on an edge start, which for the
  axis-aligned cases touches the box edge (the strict AABB test then rejects it) and for diagonal cases needs exact
  trig values the dyadic grid does not produce. I have not proved it unreachable. **Open: the boundary is not
  covered.** A targeted case set for it is the next step if the operator wants the boundary closed.

**Edge cases.** Covered by the grid: `lineWidth = 0` and 6; `lineStart == lineEnd`; lines inside the box, outside
on each side, and touching. The degenerate zero-width point never collides, and a zero-length segment with width 1
inside a larger box is not detected (`Rust` unit tests; the sweep agrees with the C#). This second result is a
property of the decompiled method, recorded as such.

**Precision.** Rust mirrors the float and double steps as written: `atan2` and `cos`/`sin` in double, cast to
float; `Vector2.Length` assumed `(float)Math.Sqrt(X*X + Y*Y)` (XNA source not in the tree). The sweep compares
against the real C# `Vector2.Length`, and it agreed on all 1,687,500 cases, so that assumption is supported by
the sweep rather than asserted.

**Wiring regression guard, not unit evidence.** In-situ calls: 0 (the 1,687,500 lineWidth calls are all from the
sweep). Default ticks byte identical to `oracle/mybase.txt`. Live (`RUST_LIVE=1`) ticks byte identical as well.

**`cargo test --release`:** 47 passed.

**Real saves:** world `36be1e8e` unchanged.

**Status: arithmetic only, unreachable in situ on this oracle (Damage_PVE owner gate, Projectile.cs:12521).** Not
"passed". Two boundary sub-cases (M09, M15) remain open as stated above.

### Unit 5: correction to the branch-hit table above

The hit table in the unit 5 results above mislabelled several rows: the sweep's instrumentation numbers
(`Rust.Hit`) do not match the enumeration's names, and the table had transcribed them against the wrong names.
The mutation table is correct, since it uses the enumeration names. Corrected mapping, with each enumeration name
and its instrumentation index, from the sweep's output:

| Enumeration branch | Instrument index | Hits |
|---|---|---|
| B01 X positive setup | 1 | 675,000 |
| B02 X non-positive setup | 2 | 1,012,500 |
| B03 Y positive setup | 3 | 675,000 |
| B04 Y non-positive setup | 4 | 1,012,500 |
| B05 AABB false, early return | 5 | 871,410 |
| B06 corner abs fails | 6 | 787,929 |
| B07 corner X < cp fails | 7 | 1,347,771 |
| B08 corner X >= 0 fails | 8 | 482,694 |
| B09 corner update | 9 | 645,966 |
| B10 test1 num5 == 0 | 10 | 1,208,721 |
| B11a test1 num6 < 0 | 11 | 654,660 |
| B11b test1 num6 > 1 | 12 | 607,455 |
| B12a test1 num7 < 0 | 13 | 299,478 |
| B12b test1 num7 > 1 | 14 | 297,426 |
| B13 test1 hit | 15 | 196,620 |
| B14 test2 num5 == 0 (continue) | 16 | 1,208,721 |
| B15a test2 num8 < 0 | 17 | 619,608 |
| B15b test2 num8 > 1 | 18 | 648,186 |
| B16a test2 num9 < 0 | 19 | 295,938 |
| B16b test2 num9 > 1 | 20 | 295,530 |
| B17 test2 hit | 21 | 196,377 |
| B18 return true | 22 | 532,284 |
| B19 return false (full path) | 23 | 283,806 |

Early return (B05) 871,410 plus returns 532,284 + 283,806 = 1,687,500, which accounts for every case. Every
branch is reached. The mutation results above are unchanged.

### Unit 5: M09 and M15 closed, by route 2 (constructible, output-equivalent)

**Targeted cases.** Twelve hand-built cases place the object's left edge at `x = 0` through both line-end points
`(0, num)` and `(0, -num)`. Geometry: angle 0, line from (0,0) to (L,0), width 2*num, object at (0, -num) spanning
(dx, 3*num). The object interior contains `num` strictly, and every object corner has |Y| >= num, so no corner test
can supply the zero point. Result: 12 cases, 12 calls, 0 mismatches; **B24 (num6 == 0) = 12 and B25 (num8 == 0) = 12**.
The zeros are reached, away from any corner.

**Mutants against the targeted cases.** M09 (num6 low boundary `>=` to `>`): 0 mismatches. M15 (num8 low
boundary `>=` to `>`): 0 mismatches. Both survive.

**Why, by the arithmetic.** The left object edge (array[3] to array[0]) is the one edge that meets both zero
points. Its top-line test gives `num6 = 0`, `result = true`, and a point `cp = min(cp, 0)`. Its bottom-line test gives
`num8 = 0`, `num9 = 1`, the same `result = true`, and the same `cp = min(cp, 0)`. Each mutant removes one of two
hits that contribute identical values. The other hit supplies the same output, so the mutant is output-equivalent
on this family. The two boundaries are mutually swallowing.

**Scope of the proof.** Shown for the family above (angle 0, the object's left edge through both line-end points).
Whether exact zeros arise outside angle 0 is not proven: the rotation at other angles carries float error, so
exact-zero equality is not produced on the swept inputs, but I have not proved it impossible for all angles.
Recorded as open at that boundary, not as passed.

**Status: M09 and M15 closed as equivalent on the constructed family, with the scope stated.** Unit 5 is complete:
arithmetic only, unreachable in situ.

### Standing assumption: `Vector2.Length` (project-wide)

`Vector2.Length()` is an XNA method whose source is not in the tree. The working assumption is
`(float)Math.Sqrt(X*X + Y*Y)`, with the sum in float and the square root in double, cast to float.

- **Evidence:** unit 5's sweep, 1,687,500 cases, agreeing bit-for-bit on the result and on the collision point. The
  length feeds the comparison at `Collision.cs:327`, so the sweep exercises it on the swept domain.
- **Scope:** validated on the swept domain. Not proven for all inputs.
- **Reach:** every future unit touching `Vector2.Length` inherits this assumption. Check against the sweep before
  relying on it in a new unit.
- **Route to harden it:** `terraria-reference/work/FNA.dll` (1,090,560 bytes) holds the method. A direct check is
  possible with a disassembler, which is not installed here. Not pursued now; the empirical agreement is adequate.

### Edge outcomes, reproduced on purpose

Two outcomes are properties of the decompiled method, and the Rust port reproduces them faithfully:

- **A zero-width point never collides.** With lineWidth 0, the corner test needs `|Y| < 0`, which never holds.
- **A zero-length segment with width 1 inside a larger box is not detected.** Detection is only through corner
  proximity (`|Y| < num`), and no corner is that close to a zero-length segment. This looks like a genuine defect in
  the decompiled game. **It is reproduced deliberately**, under the operator's standing decision to replicate the
  game as it is. It is not a defect of this port and must not be fixed in it.

## Tier 0 integration, unit 4: CheckAABBvLineCollision2 (arithmetic only)

Date: 2026-11-17
Source: `server/Terraria/Collision.cs:265`-`:274`. Donor: none. Delegates to unit 5 at `:270`.

### Structure, cited

```
float collisionPoint = 0f;
if (!Utils.RectangleLineCollision(aabbPosition, aabbPosition + aabbDimensions, lineStart, lineEnd))
    return CheckAABBvLineCollision(aabbPosition, aabbDimensions, lineStart, lineEnd, 0.0001f, ref collisionPoint);
return true;
```

### Branches

| Branch | Taken when | Result |
|---|---|---|
| U4-B1 | the gate `Utils.RectangleLineCollision` is true | true, no unit 5 call |
| U4-B2 | the gate is false | the unit 5 result with lineWidth 0.0001 and collision point 0 |

Two branches. Unit 5's own 23 branches are inherited through U4-B2 and are covered by unit 5's sweep.

### Boundary decision

`Utils.RectangleLineCollision` is not a Tier 0 unit. It stays in C# and its boolean result crosses to Rust as
input, the same boundary rule as the rest of the batch. The Rust port is therefore the delegation and the constant:
`gate ? 1 : line_width_collision(..., 0.0001, 0)`. The gate's own correctness is not verified here. It is outside this unit.

### Reconciliation prediction

Unit 4's sweep calls unit 5 once per gate-false case. Unit 5 calls unit 1 once per call. So over the unit 4 sweep:
`lineWidth delta = aabb delta = gate-false count`. If this does not reconcile, the delegation is not wired as expected.

### Equivalent mutant, predicted

The collision point is written before any read on the full path, and the gate-false path returns a boolean that does
not depend on the input point. So the initial point 0 is unobservable through unit 4. A mutation of that constant is
expected to be output-equivalent. Predicted, to be measured.

### Unit 4: results

**Sweep.** 140,625 cases: object position and both line endpoints over {-1, 0, 0.5, 1, 2}; object dimensions over
{0, 0.5, 1}. Calls: 140,625. Mismatches: 0.

**Branch reach:** B26 (gate true) 25,112; B27 (gate false, delegated to unit 5) 115,513. Both reached.

**Reconciliation, as predicted:** unit 4's sweep made 115,513 delegated unit 5 calls, and `lineWidth delta = aabb
delta = 115,513 = gate-false count`. `aabb` is unit 5's inner call to unit 1, so the delegation chain is wired
as written: unit 4 to unit 5 to unit 1.

**Mutations, one per branch:**

| Mutation | Branch | Mismatches (of 140,625) |
|---|---|---|
| M1: gate true branch inverted | B26 | 114,083 |
| M2: delegated result inverted | B27 | 115,513 (every gate-false case) |
| M3: delegated width 0.0001 to 0.5 | B27 | 3,844 |
| M4: delegated input point 0 to 0.5 | B27 | **0, equivalent (predicted)** |
| controls before / after | — | 0 / 0 |

**M4 equivalence, by the algebra.** The input collision point is overwritten (`collisionPoint = num2`) before any read
on the full path, and the early-return path returns a boolean that does not depend on the input point. So the
initial 0 is unobservable through unit 4, and the mutant is equivalent. This was predicted before the run and the
run confirms it.

**Repeat, recorded.** During the unit 4 build, one default run diverged from `mybase` at tick 507, rng only
(`hash`, `he` and `htile` identical; `rng` 10 vs 14, moving on from there). Per the rng rule it was repeated once on
the same build, and the repeat was byte identical to `mybase`. This is the known intermittent: the comparison stands,
and it is reported here so it is not hidden.

**Wiring regression guard, not unit evidence.** In-situ calls: 0 (all 140,625 are from the sweep). Default ticks
byte identical to `oracle/mybase.txt` (the repeat). `RUST_LIVE=1` ticks byte identical as well.

**`cargo test --release`:** 50 passed.

**Real saves:** world `36be1e8e` unchanged.

**Status: arithmetic only, unreachable in situ on this oracle.** Unit 4 is reached only through
`Collision.CheckAABBvLineCollision2` callers, which sit in the conveyor path (`StepConveyorBelt`, Collision.cs:4215,
:4295, :4299), and the conveyor belt is absent from the oracle's world. Not "passed".

## The rng drift is general, not luck-specific — observed in the default configuration

Date: 2026-11-17, during the Tier 0 unit 4 build.

A **default-configuration** run diverged: tick 507, `hash`, `he` and `htile` identical, `rng` 10 vs
14. Repeated once on the same build; the repeat matched `mybase`. Handled exactly as the standing
rule prescribes, and recorded as the known intermittent.

**This retires the open question from earlier the same day.** The luck-configuration outlier (1 in
16) could not be distinguished from the default drifting at the same rate: 22 clean default runs gave
only (15/16)^22 = 0.24 against a common rate, so the "luck path" attribution was never established
and was deliberately not made. The default has now drifted on its own. The phenomenon is therefore
**general oracle drift**, and the luck path is exonerated.

Consequences:

- The attribution question is closed. Nothing further is owed to the luck path on this account.
- **The accepted exposure recorded under "closed as a known intermittent" is now realised, not
  hypothetical.** An `rng` match is weaker evidence than this log treated it as before today. The
  mitigations stand and are load-bearing: the repeat-before-reading rule, and the fact that every
  replacement also carries a value sweep, which does not depend on the cursor at all.
- The repeat rule has now been **exercised in anger once** and behaved as designed: a single
  occurrence was non-fatal but visible, rather than silently absorbed.
- It remains **unexplained**. The mechanism hunt stays closed by decision, not by discovery. If it is
  ever reopened, this occurrence is a data point: tick 507, default configuration, `rng` 10 vs 14,
  during a build that differed from `mybase` only in the unit 4 wiring.

## Tier 0 integration, unit 6: DistFromSeg, PointOnLine, FindOverlapPoints (arithmetic only)

Date: 2026-11-17
Source: `server/Terraria/Collision.cs:122` (`DistFromSeg`), `:136` (`PointOnLine`), `:169` (`FindOverlapPoints`). All three
are private. Portal-gun only (`PortalHelper.cs:364` → `CheckLinevLine` `:69` → `OneDimensionalIntersection` `:142` → these).

### Corrections to the plan, found by reading the bodies

- **`DistFromSeg` never writes its `ref float u`.** The parameter is unused, so the second result is the input value
  unchanged. It is still compared, trivially.
- **`DistFromSeg`'s `radius` parameter is unused** in the body. Rust does not take it.
- **A degenerate segment throws.** `num5 < (double)Epsilon` raises `Exception("Expected line segment, not point.")`
  (`:129`-`:131`). The port must reproduce the throw as a status, and the sweep counts it.

### Decision: `OneDimensionalIntersection` stays in C#; `FindOverlapPoints` is ported

**Direction of the dependency:** `OneDimensionalIntersection` (`:142`) **calls** `FindOverlapPoints` (`:159`) and consumes
its `float[]`. `FindOverlapPoints` is the inner unit.

**Reasons.** `OneDimensionalIntersection` builds a `List<Vector2>` and returns a `Vector2[]`. Porting it would make the
boundary carry a per-call allocation contract, which the batch has avoided everywhere else. `FindOverlapPoints` returns a
scalar count and two floats, a cleaner boundary. The boundary is placed at the inner unit because its signature is
near-scalar; the outer unit's allocation stays in C#.

### Branches

`DistFromSeg` (`:122`):
| ID | Branch |
|---|---|
| D1 | degenerate: `num5 < Epsilon`, throws |
| D2 | ok: returns `|num*num4 - num3*num2| / num5` |
| D3 | boundary: `num5 == Epsilon` exactly, not degenerate, proceeds |

`PointOnLine` (`:136`):
| ID | Branch |
|---|---|
| P1 | distance < Epsilon, true |
| P2 | distance >= Epsilon, false |
| P3 | boundary: distance == Epsilon exactly, false |

`FindOverlapPoints` (`:169`):
| ID | Branch |
|---|---|
| F1 | `num > num2`: empty array |
| F2 | `num != num2`: two elements |
| F3 | `num == num2`: one element (touching) |

### Precision and the traps

- `DistFromSeg` subtractions are float, then widened to double (`double num = q1.X - q0.X;`). Mirror that exactly:
  the subtraction is in float; the rest is in double.
- `Math.Sqrt` and `Math.Abs` in double. The division is double.
- `Math.Min` and `Math.Max` on floats have sign-of-zero rules in .NET: for equal values, `Max` returns the first unless it is
  negative, and `Min` returns the first if it is negative, else the second. The sweep includes `-0.0f` inputs so the
  sign-of-zero behaviour is tested, not assumed.
- `Epsilon` crosses as an explicit scalar; the sweep asserts `Collision.Epsilon == MathF.E`.
- Private methods are driven by reflection from the sweep, since there is no public accessor.

### Edge cases chosen to fail

- `DistFromSeg` degenerate, `q0 == q1` (throws); segment length exactly `Epsilon` (proceeds).
- `PointOnLine` at distance exactly `Epsilon` from the segment, above and below.
- `FindOverlapPoints` touching (`rp1 == rp2`), both negative, both above 1, straddling, and `-0.0f`.

### Unit 6: results

**Corrections to the enumeration above, found by measurement.**

- **`P2` is "distance > Epsilon, false"** (the enumeration above says `>=`). `P3` is the exact-equal case. The code splits
  them as `dist < Epsilon` (P1), `dist > Epsilon` (P2) and `dist == Epsilon` (P3).
- **The degenerate threshold is a length, not a zero-length test.** `DistFromSeg` throws for every segment shorter than
  `Epsilon` (about 2.718), not only for `q0 == q1`. The edge-case list above said "degenerate, q0 == q1" and is wrong. Any
  segment shorter than about 2.718 throws, so `PointOnLine` is defined only on longer segments. The unit tests for
  this were first written with segments of length 1 and failed for that reason; the failure was the test, and the
  decompile is the reference.
- **Math.Min and Math.Max under Mono are not the .NET Core rule.** The sweep, not the documentation, decided this. The
  first Rust port followed .NET Core (for equal values, `Max` returns the first unless negative). The sweep found 12
  mismatches, all involving -0 inputs. The bit-level run showed the C# under Mono returns -0 for `Max(0f, -0f)`, so
  Mono's `Max` returns the second argument on equal values, and `Min` the same. The Rust is now `a > b ? a : b` and
  `a < b ? a : b`. **This is a runtime fact about the game's own runtime, recorded here because it is not visible from the
  source.** It is evidence for the rule "measure a runtime primitive against the runtime the game runs on, not against a
  documentation of another runtime."
- **`DistFromSeg` never writes `ref float u`, and `radius` is unused**; both are noted above. The export takes neither.

**Sweep.** `FindOverlapPoints`: 64 cases, 64 calls. `DistFromSeg`: 46,660 cases, 4,752 throws, 93,320 calls.
`PointOnLine`: 46,660 cases, 4,752 throws, 41,908 calls. Mismatches: 0. The calls reconcile: `DistFromSeg` is called
directly once per case and again inside `PointOnLine`, so 2 × 46,660 = 93,320; `PointOnLine` reaches its shadow call
only where `DistFromSeg` does not throw, so 46,660 − 4,752 = 41,908. The grid is over points in {-1, 0, 0.5, 5, 10,
15}², segment endpoints in {0, 1, 5, 10, -5, Epsilon}², and the exact-Epsilon points (±Epsilon and its two adjacent
floats) against the segment (0,0)-(10,0). `Collision.Epsilon == MathF.E` is asserted before the sweep.

**Branch reach, by the C# instrumentation:**

| Branch | Hits |
|---|---|
| D1 degenerate, throws (B28) | 9,504 |
| D2 ok, value returned (B29) | 83,816 |
| D3 length exactly Epsilon, proceeds (B30) | 1,728 |
| P1 distance < Epsilon, true (B31) | 13,249 |
| P2 distance > Epsilon, false (B32) | 28,369 |
| P3 distance == Epsilon, false (B33) | 290 |
| F1 empty, num > num2 (B34) | **5** |
| F2 two elements (B35) | 44 |
| F3 one element, touching (B36) | 15 |

All nine reached. F1 is the thinnest branch (5 hits): the grid rarely produces an empty overlap, and the 5 hits are
genuine. It is recorded as thin, not as a gap.

**Mutations, one per branch:**

| Mutation | Branch | Mismatches |
|---|---|---|
| M1: F1 `num > num2` to `>=` | F1 | 15 |
| M2: F2/F3 split inverted | F2, F3 | 59 |
| M3: F clamp `1.0` to `1.5` | F | 27 |
| M4: D1 threshold `<` to `<=` | D1, D3 | 2,592 |
| M5: D2 formula scaled by 1 + 2^-52 | D2 | 80,704 |
| M6: P `<` to `<=` | P3 | 290 |
| M7: Max keeps the first on equal | Min/Max sign of zero | 12 |
| M8: Min keeps the first on equal | Min/Max sign of zero | 2 |
| controls before / after | — | 0 / 0 |

All eight killed. M7 and M8 are the sign-of-zero rules, which the sweep decided (they are the same rule the bit-level
run found).

**The `ref float u` second result.** It passes through unchanged: the body never writes it. Compared trivially, and
recorded as such.

**Wiring regression guard, not unit evidence.** In-situ calls: 0. The unit 6 functions are reached only through
`PortalHelper.cs:364` → `CheckLinevLine` `:69` → `OneDimensionalIntersection` `:142` → these, which are portal-gun
code, not reached on this oracle. Default ticks byte identical to `oracle/mybase.txt` (the sweeps are pure).

**`cargo test --release`:** 59 passed. **Real saves:** world `36be1e8e` unchanged.

**Decision recorded: `OneDimensionalIntersection` stays in C#; `FindOverlapPoints` is ported.** The dependency runs
from `OneDimensionalIntersection` (`:142`) to `FindOverlapPoints` (`:159`): the outer unit calls the inner one and
consumes its `float[]`. The boundary belongs at the inner unit. `OneDimensionalIntersection` builds a `List<Vector2>` and
returns a `Vector2[]`, so porting it would put a per-call allocation contract on the boundary, which the batch avoids
elsewhere. `FindOverlapPoints` returns a count and two floats, a near-scalar boundary. The earlier note that described
this backwards is corrected by this paragraph.

**Status: arithmetic only, unreachable in situ on this oracle (portal-gun only).** Not "passed".

**Unit 6 live guard, recorded:** `RUST_LIVE=1` ticks byte identical to `oracle/mybase.txt`, shadow 5,190,110 calls and
0 mismatches in live mode. Wiring guard only, not unit evidence. World `36be1e8e` unchanged.

## Standing rule: measure runtime primitives on Mono, not from another runtime's documentation

Date: 2026-11-17, found during Tier 0 unit 6.

**`Math.Min` and `Math.Max` under Mono do not follow the .NET Core rule.** The first port of
`FindOverlapPoints` followed .NET Core semantics (on equal values, return the first unless negative)
and the sweep produced 12 mismatches, every one with a `-0` input. A bit-level run against the C#
running under Mono showed `Math.Max(0f, -0f)` returns **`-0`**: on equal values **Mono returns the
second argument, for both `Min` and `Max`**. Rust now mirrors that, and the Rust side carries tests
asserting the sign of the zero.

**The rule:** a runtime primitive's edge-case behaviour is established by **measuring it on the
runtime the game runs on**, never from documentation of another runtime, and never from the porter's
recollection. `-0`, ties and NaN are where runtimes diverge, so a sweep that cannot produce those
inputs cannot validate the primitive.

### Retroactive audit, done the same day

The obvious question is whether anything already ported is wrong for this reason. Checked:

- **Rust side:** `net_min`/`net_max` are used in exactly one place, `FindOverlapPoints`
  (`rust/crates/terraria_rs/src/lib.rs:515`–`:518`). No other export uses a min or max at all.
- **C# side:** none of the four earlier replacements — `CalculateDamageNPCsTake` (`Main.cs:67668`),
  `CalculateDamagePlayersTake` (`:67693`), `DamageVar` (`:67620`) or the knockback block
  (`NPC.cs:82228`) — contains `Math.Min`, `Math.Max`, `Clamp` or `MathHelper`.
- The **only** runtime primitive any of the four depends on is **`Math.Round`, in `DamageVar`**. That
  is the export which once passed the shadow check, the in-situ check *and* a byte-identical live run
  while being wrong, and was caught by a sweep containing deliberate ties — that is, it was validated
  by measurement against the C# under Mono, which is exactly what this new rule prescribes. So it is
  covered, and for the right reason rather than by luck.

**Conclusion: no retroactive exposure.** The finding is forward-looking, and it is one of the more
valuable things this batch produced — the next port that reaches for a min, a max, a round or a
comparison involving signed zero now has a rule instead of an assumption.

### Unit 6: what `Epsilon` is used for

`Collision.Epsilon` (`MathF.E`) is used as a **length threshold**, not a tolerance. `DistFromSeg` throws whenever
the segment length is below `Epsilon` (`num5 < Epsilon`, `Collision.cs:129`), so `PointOnLine` is defined only on
segments longer than about 2.718. The same constant also serves `PointOnLine`'s distance comparison (`< Epsilon`).
The two uses are different in kind: one is a validity bound on the input, the other a tolerance on the output. The
choice of `MathF.E` reads as arbitrary as a tolerance; read as a length bound, it is the value the sweep confirmed.

## `swing_damage` (plans/10): GetPickaxeDamage, enumeration and boundary (no build, no run)

Date: 2026-11-17. Written while the client play-test holds the library; nothing was built or staged.
Source: `server/Terraria/Player.cs:54636`-`:54824` (`GetPickaxeDamage`, `PickTile_DetermineDamage` at `:54561`,
`PickTile` at `:54489`, `DoesPickTargetTransformOnKill` at `:54827`, `HitTile.AddDamage` at `HitTile.cs`).

### Corrections to the brief, found by reading the bodies

1. **The boundary `(tileType, pickPower, getGoodWorld)` is not sufficient.** The chain also reads the position
   (`x`, `y`), `Main.worldSurface`, `Main.maxTilesX`, `Main.UnderworldLayer`, the world flags `infectedSeed`,
   `notTheBeesWorld`, `noTrapsWorld`, `tenthAnniversaryWorld`, and the tile's `frameY` for type 137.
2. **`GetPickaxeDamage` is not pure.** The blocks for types 128/269 and 334 shift `x` or `y`, read `Main.tile` at the
   shifted position, call `hitTile.UpdatePosition`, and set `Main.blockMouse = true`. Their only effect on the
   arithmetic is to set `num = 0`.
3. **Dirt is 70 per swing, not 35.** The chain gives dirt `+ pickPower` once (`type 0` falls through to the else
   branch), and the trailing list at `:54750` (`147 || 0 || 40 || 53 || 57 || 59 || 123 || 224 || 397`) adds
   `+ pickPower` again. So dirt is 2 × pickPower. Grass (2) is not in the trailing list: 35 per call.
   **The 3-swing figure for dirt in the earlier LOG is wrong.** Fresh dirt breaks in 2 calls (70, then 140 ≥ 100).
4. **The measured grass sequence fits the decompile for the second call.** Grass 35 on call 1, then dirt 70 on call 2:
   the cumulative buffer is 105 ≥ 100, so dirt breaks on call 2. The **transform on call 1** (grass to dirt, cumulative
   35, below 100) is **not** produced by `DoesPickTargetTransformOnKill`, which zeroes only at cumulative ≥ 100. The
   transform is unexplained by this unit's code and is outside it. Recorded as an open observation, not as explained.

### The chain, branch by branch (for GetPickaxeDamage)

Let `pp` be pickPower. Let `noFail`, `dungeon`, `cloud`, `rope` be the rule-table lookups for the type (`tileNoFail`,
`tileDungeon`, `TileID.Sets.Clouds`, `Main.tileRope`).

| ID | Branch | Effect |
|---|---|---|
| G1 | `noFail` | `num = 100` |
| G2 | outer: `!dungeon` and type not in {58, 25, 117, 203} | enters the type chain |
| G2a | type 85 | `num = (!getGoodWorld) ? num + pp : num + pp/4` |
| G2b | type not in {48, 232}, not `cloud` | the type sub-chain below |
| G2b-1 | type 226 | `num += pp/4` |
| G2b-2 | type 107 or 221 | `num += pp/2` |
| G2b-3 | type 108 or 222 | `num += pp/3` |
| G2b-4 | type 111 or 223 | `num += pp/4` |
| G2b-5 | else (includes dirt, grass) | `num = (type != 211) ? num + pp : num + pp/5` |
| G2c | type 48/232 or `cloud` | `num += pp*2` |
| G3 | `dungeon` or type in {58, 25, 117, 203} | `num += pp/2` |
| G4 | type 211 and pp < 200 (`:54687`) | `num = 0` |
| G5 | the else-if chain at `:54691`-`:54749` (see below) | zeroes or enters a sub-block |
| G5a | `!infectedSeed` and (25 or 203) and pp < 65 | `num = 0` |
| G5b | type 117 and pp < 65 | `num = 0` |
| G5c | type 37 and pp < 50 | `num = 0` |
| G5d | (22 or 204) and belowSurface and pp < 55 | `num = 0` |
| G5e | type 56 and pp < 55 | `num = 0` |
| G5f | type 77 and pp < 65 and inUnderworld | `num = 0` |
| G5g | type 58 and pp < 65 | `num = 0` |
| G5h | (226 or 237) and pp < 210 | `num = 0` |
| G5i | type 137 and pp < 210 and frame137Gate (enters the block, **which skips the later else-ifs**) | `num = 0` if `frame137InRange` |
| G5j | `dungeon` and pp < 100 and belowSurface | `num = 0` if outerDungeonBand |
| G5k | (107 or 221) and pp < 100 | `num = 0` |
| G5l | (108 or 222) and pp < 110 | `num = 0` |
| G5m | (111 or 223) and pp < 150 | `num = 0` |
| G6 | types {147, 0, 40, 53, 57, 59, 123, 224, 397} (`:54750`) | `num += pp` (dirt gets this) |
| G7 | type 404 (`:54754`) | `num += 5` |
| G8 | type 165, or `rope`, or type 199 (`:54758`) | `num = 100` |
| G9 | type 128 or 269 (`:54762`), or 334 (`:54776`) | the world-walk blocks: may set `num = 0` (walkZero) |
| G10 | return | `num` |

G5i is a subtlety: when type 137 enters its block, the chain skips G5j to G5m. The Rust port must reproduce the
skip, not just the individual conditions.

### Boundary, decided

**Inputs to the Rust port:** `type` (int), `pp` (int), `getGoodWorld` (bool), `canKill` (bool, `WorldGen.CanKillTile`),
`noFail`, `dungeon`, `cloud`, `rope`, `infectedSeed`, `belowSurface` (`y > worldSurface`), `inUnderworld`
(`y >= UnderworldLayer`), `outerDungeonBand` (the x test against `maxTilesX`), `frame137Gate`
(`!notTheBees || !noTraps || tenthAnniversary`), `frame137InRange` (from `frameY/18`), `walkZero` (the outcome of the
128/269/334 blocks, computed in C#).

**Stays in C#:** the position walks and their `Main.tile` reads, the `hitTile.UpdatePosition` calls, `Main.blockMouse`,
`DoesPickTargetTransformOnKill` (it reads the buffer), `hitTile.AddDamage`, `PickTile`'s kill and packets.

**The doubling is in Rust, by an explicit decision.** The brief placed it in `PickTile_DetermineDamage`. It is a
multiplier on every damage value, so leaving it in C# leaves the flagged risk untested. Rust computes
`damage = (canKill ? chain : 0)`, then `* 2` if `getGoodWorld`, with wrapping integer arithmetic (C# is unchecked).
The transform check stays in C# after the Rust value, which keeps the order the C# has.

**Integer arithmetic.** Every division is `int` division truncating toward zero (`pp / 4`, `pp / 5`, `pp / 3`, `pp / 2`).
Rust's `/` truncates the same way. Every multiplication and addition wraps (C# is unchecked). The sweep includes
`pp` near `int.MaxValue`, which is where the wrap shows.

### Coverage plan

- **In situ (`ORACLE_INPUT=1`):** the direct `PickTile` driver reaches only the types the sandbox world puts in reach
  (grass 2 and dirt 0 at the target, and nothing else). State the call count with the transform sequence as the
  observable. Expected: grass then dirt, two calls.
- **Sweep over the type space:** `type` over the full range the switch and the rule tables cover, `pp` over {0, 1, 4, 5,
  34, 35, 47, 49, 50, 64, 65, 99, 100, 109, 110, 149, 150, 199, 200, 209, 210, 1000, large} and near `int.MaxValue`,
  `getGoodWorld` both, `canKill` both, and the rule booleans over their combinations. **Every branch G1 to G10 gets a
  case count, and a zero count is a failed acceptance.** Each branch with a boundary (`pp` at 49/50, 64/65, 99/100,
  109/110, 149/150, 199/200, 209/210) gets cases on both sides.

### Runtime primitives

None in the port: integer arithmetic only. The `Math.Min` in `PickTile` (`:54503`, on `int`) is outside the port.
If it is ever ported, measure it under Mono first; `Math.Min` on equal ints has no sign-of-zero issue.

### swing_damage: decisions recorded (supersedes the earlier dirt figure)

- **Supersedes:** the "3-swing figure on dirt" in the piece 1 entry above, which was derived from the first chain and
  stopped before the trailing block. The decompile (`Player.cs:54751`) adds `pickPower` a second time for type 0, so
  **fresh dirt breaks in 2 calls** (70, then 140 >= 100). The earlier figure is withdrawn, not retained as a footnote.
- **The grass-then-dirt sequence is arithmetic, not an anomaly:** grass 35 on call 1, dirt 70 on call 2, cumulative 105
  >= 100, so dirt breaks on call 2.
- **Boundary, approved:** Rust takes the `GetPickaxeDamage` chain, the `canKill` gate and the `getGoodWorld` doubling. Inputs
  are scalars; rule arrays stay in C# (`tileNoFail`, `tileDungeon`, `TileID.Sets.Clouds`, `Main.tileRope`), as passed
  booleans.
- **`walkZero` justification:** the 128/269 and 334 blocks have side effects (`x`/`y` shifts, `Main.tile` reads,
  `hitTile.UpdatePosition`, `Main.blockMouse`). Their only effect on the arithmetic is `num = 0`. That is what makes it
  sound to pass the outcome as one boolean. The side effects do not cross the boundary.
- **What crosses is the arithmetic chain, not the predicates.** The position tests (`x`, `y`, `worldSurface`,
  `UnderworldLayer`, `maxTilesX`), the seed and world flags, and `frameY` for type 137 are evaluated in C#. The predicates
  are not ported and not verified by this unit. Recorded in STEPS.md beside the coverage note.
- **Transform check stays in C#**, after the Rust damage value, preserving the C# order.

### Open observation, to be measured (not theorised)

The grass-to-dirt transform on call 1 (cumulative 35) is not produced by `DoesPickTargetTransformOnKill`, which zeroes
only at cumulative >= 100. The one-run check: `ORACLE_INPUT=1` with the `PickTile` driver disabled, observing whether the
tile at (2092,236) still transforms. If it does, the observation is unrelated world simulation and closes as such. This
run waits for the build freeze to lift.

## In-game play-test, RUST_LIVE: PASSED

Date: 2026-11-17, 20:28–20:35. Operator played the client build with Rust authoritative.

Setup: `tools/build-host.sh` (csc exit 0, 0 errors, 698 warnings — build result read by grepping
`csc exit`, never through a pipe), `rust/target/release/libterraria_rs.so` fresh, staged to
`runtime/Terraria.exe`, launched with **`RUST_LIVE=1`** and
`-savedirectory /home/luis/.cache/ref-sandbox-1`. Steam running (the bridge needs it; a previous
attempt failed only because Steam was closed).

Measured, from the run's own output:

    [RUST] bridge up: abi 1, trs_add(2, 3) = 5
    [RUST] shadow: 85 calls, 0 mismatches (RUST LIVE)
    [RUST] per function: npc_damage=16 players_damage=7 knockback=16
                         damage_var_scale=23 damage_var_round=23

**All four replacements exercised with non-zero counts in a real game, with Rust values actually
used rather than merely compared, and zero mismatches.** This is the gate the operator set after the
console-first rhythm was agreed, and it is the first time `knockback` and `DamageVar` have run in a
window — the earlier play-test had only the two damage functions wired client-side.

Housekeeping, verified rather than assumed:

- Real saves unchanged: world `36be1e8e59558b175afd4db6303424b8`, player
  `f46dbbab3237b4372ebc3bdc4cfbe7dc`.
- The sandbox player was written at 20:34, which is the evidence that a session actually happened
  rather than the window being opened and closed.
- Four `exception`-matching lines in the log are all benign and none is ours: three missing RGB
  vendor DLLs (Razer, Corsair, Logitech — expected on Linux) and one Steam networking socket assert
  during shutdown.
- `ReportShadow` printed on window close, via the `ProcessExit` hook. That hook was built for exactly
  this case (plans/05 item 1) and this is its first real use: a human-closed session would otherwise
  have lost its counts.

**What this does NOT show.** The Tier 0 counters all read 0 (`aabb`, `lineWidth`, `lineCollision2`,
`distFromSeg`, `pointOnLine`, `findOverlap`). That is **not** evidence about their reachability: the
client trees carry no `Collision.cs` edits, so those counters have no call sites in this build and
could not have incremented. Tier 0's in-situ status is unchanged and still rests on the headless
measurements.

**Build freeze.** While this ran, the execution session was held off `cargo build`, library mutation
and `runtime/` staging, because the client loads the library lazily on its first damage call and a
rebuild or mutation mid-test would have substituted a different — possibly deliberately broken —
library. Freeze lifted at the end of the run.

## swing_damage (plans/10): port, sweep, in-situ, mutations (2026-11-17)

Scope of these numbers: the sweep compares the Rust port to the C# reference transcription (`Player.PickChainCSharp`,
`Player.PickGateCSharp`). The transcription itself was checked by reading it against the decompiled `GetPickaxeDamage`
(`Player.cs:54636` to `:54824`, backup `scratchpad/Player.swing.pre.cs`) branch by branch. That reading is the evidence for
the C# side; the sweep is the evidence for Rust against C#. The C# reference is not a line-for-line copy of the original
method: the chain takes its predicates as booleans, and the `type < 0 ||` term of the cloud test is dropped because tile
types are never negative.

Build and tests
- `./tools/build-server.sh`: `csc exit=0 errors=0`. First attempt failed on a wrong argument count in the sweep (fixed).
- `cargo test --release`: 67 passed (8 of them `pick_tests`).
- `cargo build --release` is required after any `lib.rs` change. The first oracle run crashed with
  `EntryPointNotFoundException: trs_pick_chain` because the cdylib predated the export. Rebuilt; the crash is recorded here
  so it is not read as a port failure.

Sweep (default oracle run, Init, before any tick)
- `swing_damage sweep: chain 974016 calls, gate 60 calls, 0 mismatches, unreached branches: none`
- Cases: every tile type 0..800 x 19 pick powers x both getGoodWorld values x 32 seeded combinations of 11 predicates
  (own `System.Random`, seed 20260717; not `Main.rand`). Gate: 15 numbers x 2 canKill x 2 gw.
- Branch counters 37..65 and 67..70 all reached; 66 is unused.

In-situ (`ORACLE_INPUT=1`, direct driver on)
- `swing-in-a` and `swing-in-b` identical (600 ticks, byte-for-byte).
- Direct mining: `PickTile` calls=2, grass (type 2) broken to dirt on call 1 (tick 151), dirt broken on call 2 (tick 181);
  2 swings to break. Confirms the corrected dirt figure (2 calls, not 3).
- Chain shadow: `pickChain=974018` (974016 sweep + 2 in situ), `pickGate=62`, 0 mismatches.
- The oracle's own line `expect 3 on dirt at 35 per swing` is stale; it predates the correction and is not used.

Wiring guard
- `RUST_LIVE=1`: 600 ticks, identical to the default baseline `oracle/swing-base-1.txt` (which matches `oracle/mybase.txt`).

Transform check (plans/10 open observation)
- `ORACLE_INPUT=1 ORACLE_PICK_DRIVER=0` (new switch, default on): tile (2092,236) stays type 2 (grass) for all 600 ticks,
  `broke=False`, `PickTile calls=0`. The grass→dirt step in the driver-on runs is caused by the direct `PickTile`
  call, not by world simulation. Closed.

Mutations (`scratchpad/swing-mutate.py`; one mutation per branch family; restored after; `reports/swing-mutation-results.txt`)
| Mutation | Mismatches |
|---|---|
| control (no change) | 0 |
| G1 `noFail` removed | 113,223 |
| G2 type 85 with getGoodWorld (`pp/4` to `pp/3`) | 53 |
| G3 type 226 (`pp/4` to `pp/5`) | 3 |
| G4 type 211 bound (`pp<200` to `pp<199`) | 15 |
| G5 type 137 frame gate removed | 63 |
| G5 dungeon band `outer` inverted | 12,645 |
| G5 type 22 bound (`pp<55` to `pp<56`) | 10 |
| G6 trailing list (drop 0) | 262 |
| G7 type 404 (`+5` to `+4`) | 320 |
| G8 rope term removed | 229,399 |
| walk zero (both walk blocks, one outcome) | 462,536 |
| gate `canKill` removed | 27 |
| gate getGoodWorld doubling (`*2` to `*3`) | 14 |

Each family is caught. Note the walk mutation covers both walk blocks at once (they share one outcome, `walkZero`), so
the 128/269 and 334 paths are not separated by it.

Restore and checks after the mutations
- `lib.rs` byte-identical to its backup; `cargo test --release`: 67 passed; `cargo build --release` rerun.
- Real world `36be1e8e59558b175afd4db6303424b8` and player `f46dbbab3237b4372ebc3bdc4cfbe7dc` unchanged. Sandbox world
  `af696f24b6c34c3a8b54435c456a899e` unchanged.
- No `TerrariaServer` process left running.

Open
- Predicates (position tests, world flags, type 137 frame value) are evaluated in C# and are not verified by any unit.
  That is stated in STEPS.md, unchanged.
- `ORACLE_INPUT` swing-only mining (owner-gated `ItemCheck`) still does not break tiles; the direct driver is the only path.

## The grass transform: mechanism identified (closes the open observation)

Date: 2026-11-17. The execution session's probe showed the grass→dirt step is caused by the direct
`PickTile` call and **not** by world simulation: with `ORACLE_PICK_DRIVER=0` the tile at (2092,236)
stays grass for 600 ticks. That is correlation; the mechanism is now identified, with citations.

**`PickTile` calls `KillTile(..., fail: true)` on every hit that does *not* break the tile.** Its
`AddDamage(bufferIndex, damage) >= 100` test (`Player.cs:54502`) has an `else` branch about 58 lines
further on which calls `WorldGen.KillTile(x, y, fail: true)`.

**A failed kill converts grass to dirt.** `WorldGen.KillTile` (`:64160`) contains, inside its
`if (fail)` block, `if (tile.type == 2 || tile.type == 23 || tile.type == 109 || tile.type == 199 ||
tile.type == 477 || tile.type == 492) { tile.type = 0; }`.

So the measured sequence is fully explained and is not an anomaly:

| Call | Tile | Damage | Cumulative | Outcome |
|---|---|---|---|---|
| 1 (tick 151) | grass, type 2 | 35 | 35 | below 100 → `KillTile(fail: true)` → **type becomes 0 (dirt)** |
| 2 (tick 181) | dirt, type 0 | 70 (`pickPower` twice, `Player.cs:54751`) | 105 | ≥ 100 → **breaks** |

**Two distinct transform lists exist and must not be conflated:**

- `KillTile`'s **failed-hit** list: 2, 23, 109, 199, 477, 492 → becomes dirt.
- `DoesPickTargetTransformOnKill`'s list (`Player.cs:54827`), which zeroes the damage only at
  cumulative ≥ 100: 2, 477, 492, 23, 60, 70, 109, 199, `Main.tileMoss`, 662, 661,
  `TileID.Sets.tileMossBrick`, 633.

Different sets, different mechanisms, different trigger conditions.

**Consequence for the recorded figures.** "2 calls" is correct for the measured *grass* sequence, and
"2 calls" is also correct for *fresh dirt* (70, then 140) — but they are different scenarios that
happen to share a number. State which one any future figure refers to. The 3-call figure was mine and
is wrong on both counts.

## DamageVar luck branches (plans/11, 2026-11-17)

Scope: the luck branches call the same two exports as the core (`DamageVarScale`, `DamageVarRound`); every draw and
comparison stays in C#. This is a coverage record, not a port. The game's own luck path (`Projectile.cs:12971`, inside
`Damage_PVE`, gated on `owner == Main.myPlayer`, `Projectile.cs:12521`) is unreachable on a dedicated server; the verified
path is the scripted direct call.

The branch table was checked against the body (`Main.cs`, `DamageVar`): L1 to L11 as the brief tabulates, draw counts
1, 2 (L2 base always counts, L3/L7 are the failed roll), 3 (passed roll), 1 for L11 (`luck == 0`, the base roll only).
L5/L6 and L9/L10 are the two candidate outcomes under a passed roll; L4 and L8 are the passed-roll rows. One check
on the brief: it counts L2 as its own row. It is the base roll, present in every call except L1, so the report shows it as
the count of non-L1 calls and draws are checked on the leaf rows.

Instrumentation (counting only; control flow unchanged)
- `Main.DamageVar` (`server/Terraria/Main.cs`, gitignored): `Rust.Hit(71)` is L1; `Hit(72)` is L2; `Hit(73..81)` are L3..L11.
  The `else` arms and the nested `if`s only add counting. `luck < 0` was restructured to `else if (luck < 0f) { if (roll) }`,
  which draws the same values in the same order.
- `csharp/server/PortDiag/Rust.cs` (and client copy): hit array widened to 90.
- `csharp/server/PortDiag/Oracle.cs`: `LuckedDamageVar` reads the rng cursor (`UnifiedRandom.inext`, values 1..55, so the
  cycle is 55) before and after each scripted call and classifies the call by the counters that moved. A call matches
  one leaf set (L1 moves 71; every other leaf moves 72 plus its outcome set). `LuckReport` prints scripted hits per row,
  the counter total (which includes the game's own `DamageVar` calls), and the draw check. Nothing is printed per call.
- `ORACLE_LUCK=1` now hits every 20 ticks (24 hits, from tick 130) instead of every 40. The default configuration keeps 40.
  The luck schedule index is `(t - 130) / 20`. L1 is forced for scripted hit 5 by setting `DebugOptions.NoDamageVar` for
  that call only, restored straight after.
- Why the cadence changed: at 40 ticks there were 12 hits. L3, L5/L6, L7 and L9/L10 each need a particular roll, and at
  12 hits some rows were empty (L3 0, L7 0 in the first pass). At 20 ticks every row is reached.

Determinism (step 1)
- Two `ORACLE_LUCK=1` runs, 600 ticks, final build: byte-identical, including `rng`. 0 repeats needed.
- An earlier apparent difference (line 331, byte 48961) was seen once, in a comparison of the 40-tick pair, and was NOT
  explained. Later, the files were byte-identical, but that does not explain the first observation. What is known: the
  output file is opened with `append: false` (Oracle.cs:147, truncated at open) and written in buffered chunks, so a
  reader mid-run sees a short file, not a different byte at the same offset. A different byte that later becomes equal
  is not what one writer produces. It is consistent with a second writer on the same path, but no second writer was
  identified. Status: unexplained; not reproduced; not attributed. Repeat-before-reading still applies.

Coverage and draws (step 2, step 3). Scripted calls: 24. Draw mismatches: 0. Branch mismatches: 0.
| Row | Scripted hits | Expected draws | Measured draws |
|---|---|---|---|
| L1 (`NoDamageVar`) | 1 | 0 | 0 |
| L2 (base roll, non-L1 calls) | 23 | 1 | 1 |
| L3 (roll fails, luck > 0) | 2 | 2 | 2 |
| L4 (roll passes, luck > 0) | 7 | 3 | 3 |
| L5 (passed, `num2 > num`, taken) | 2 | 3 | 3 |
| L6 (passed, discarded) | 5 | 3 | 3 |
| L7 (roll fails, luck < 0) | 1 | 2 | 2 |
| L8 (roll passes, luck < 0) | 9 | 3 | 3 |
| L9 (passed, `num3 < num`, taken) | 4 | 3 | 3 |
| L10 (passed, discarded) | 5 | 3 | 3 |
| L11 (`luck == 0`) | 4 | 1 | 1 |

L4 = L5 + L6 (7 = 2 + 5) and L8 = L9 + L10 (9 = 4 + 5), as the tree requires. The game's own calls add 4 to the L2 total
and 4 to L11, from outside the script; they are excluded from the rows above and draw-checked nowhere.

Mutations (`scratchpad/luck-mutate.py`; each against the luck baseline `oracle/luck-a.txt`; restored and verified after each;
`reports/luck-mutation-results.txt`)
| Mutation | Output vs baseline | Counters | Note |
|---|---|---|---|
| L5 `num2 > num` to `>=` | identical | L5 2 to 3, L6 5 to 4 | Legitimate equivalent mutant (same category as unit 5 M01/M02): when `num2 == num` the assignment writes the same value. Visible only through the counters. |
| L9 `num3 < num` to `<=` | identical | none | Legitimate equivalent mutant, by construction (same category as L5 and unit 5 M01/M02): at `num3 == num` the original keeps `num`, the mutant assigns `num = num3`, the same value. Not reached on this schedule (0 equal cases), and the proof does not need the schedule. The output is an int after `DamageVarRound`, so signed zero is also invisible. L9 hits in the baseline: 4. |
| L3/L4 roll inverted (`>= luck`) | differs | L3 2 to 6, L4 7 to 3 | Caught by the state hash. Draw check still 0: the inverted path draws the number its new row expects. |
| L7/L8 roll inverted (`>= -luck`) | differs | L7 1 to 7, L8 9 to 3 | Caught by the state hash. |
| Rust `damage_var_scale` (`0.01` to `0.011`) | identical (C# live) | n/a | Caught by the shadow gate: 12,163 mismatches (`reports/luck-mut-rust_scale.log`). The gate sees value errors on the luck paths; the mutation bites every branch at once, so it proves the path is live, not any row. |

Restore after the mutations: `Main.cs` and `lib.rs` byte-identical to their pre-mutation copies; `cargo test --release`
67 passed; no server process left.

RUST_LIVE and default
- `RUST_LIVE=1 ORACLE_LUCK=1`: byte-identical to `oracle/luck-a.txt`, including `rng`.
- Default configuration (`oracle/default-final.txt`): byte-identical to `oracle/mybase.txt`.

Limits, recorded
- The luck values come from a scripted assignment plus a direct `DamageVar` call, not a player-owned projectile.
- The L5 `>=` flip is an equivalent mutant: the two assignments are equal when equal, so only the counter separates them.
- The L9 `<=` flip is an equivalent mutant (see the mutation table): the equal case cannot change the output, so no targeted case is needed. The rng-control route was not built.
- `Oracle.cs:147` opens the trace with append **false**, so the file truncates at open and is written
  in buffered chunks. A reader mid-run therefore sees a **short file** — an early EOF — which is what
  was actually observed on a separate default-configuration read.
- A **different byte at the same offset, which later compares equal**, is not what one writer
  produces. It is consistent with a *second* writer on the same path, but no second writer was found.
  That remains an inference, not an observation.
- **If a second writer is ever confirmed, it is a harness bug and the fix is unique output paths per
  run.** Worth doing pre-emptively if these observations continue.

### What this does and does not change

**It does not touch the general-drift finding.** That rests on the unit 4 **default**-configuration
occurrence (tick 507, `rng` 10 vs 14, hash and all other fields identical, repeat matched), which was
a genuine value difference at a tick, not a truncation, and is unaffected by this retraction. The
1-in-16 luck outlier and the ScaleStats divergence are likewise untouched. So "the rng drift is
general, not luck-specific", the realised exposure, and the repeat-before-reading rule all stand as
written.

**What it does change** is that one more observation joins the unexplained set rather than being
filed as either a phenomenon or an artefact. Three unexplained value differences and one unexplained
transient, none reproduced on demand, is the honest state.

**Method note worth keeping.** The session wrote the race up as a finding on a single unreproduced
observation, then retracted it unprompted with the mechanism analysis above when asked for its scope
and evidence. That is the behaviour this log wants: an inference offered as an inference, withdrawn
when it will not carry weight. The error was writing it as a finding, not making the inference.

## Step 4 copy cost: SolidCollision (plans/12, 2026-11-18)

Scope: measurement only. Nothing ported. The subject is the 3-argument `SolidCollision` (`Collision.cs:2837`).

Method
- Recording (phase 1): `CopyCost.cs` (csharp/server/PortDiag, new) and a hook at the top of the 3-argument overload in
  `server/Terraria/Collision.cs` (gitignored decompile): `if (Terraria.PortDiag.CopyCost.On) return CopyCost.Measure(...)`.
  `Measure` is a counting copy of the original loop; it returns what the original returns. Default off, so the default
  path runs the original body. One static bool check is the only addition on the default path. Records are in memory
  (9 ints per call). Nothing is written during the run. `Oracle.TickIndex` is a read-only accessor added to Oracle.cs.
- Aggregate and benchmark (phase 2): at exit (`CopyCost.Report`, after the Oracle reports). The benchmark replays the
  recorded calls in-process against the end-of-run tile state, outside the game loop. Each (a)/(b)/(c) runs 20 reps and
  reports the min. A harness-floor control (empty loop) is reported too.

Call mix (600 ticks, default oracle; identical in two recording runs)
- calls 829, 1.38 per tick
- window tiles: mean 21.13, p50 20, p90 25, min 16, max 25 (the brief's "up to ~24" was close; observed max 25)
- early exit taken: 0 of 829 (0.0 percent). The mean tiles read before exit is 21.13, equal to the mean window.
- null tiles: 0.

Timings (ns per call; the three passes are separate runs of the same recording)
| Pass | (a) C# check, early exit | (b) flatten, rules resolved | (c-floor) one FFI call (trs_add) | (b)+(c-floor) | Harness floor |
|---|---|---|---|---|---|
| first (no floor control) | 194 | 133 | 106 | 239 | n/a |
| bench 1 | 337 | 211 | 137 | 348 | 2.1 |
| bench 2 | 197 | 119 | 115 | 234 | 1.9 |

Reading
- (a) moved 194 to 337 across passes, about 1.7x. The between-pass noise is larger than any gap I would call a
  verdict. (b) and (c-floor) moved less but also varied.
- In all three passes (a) is the largest single term. (b)+(c-floor) is at or slightly above (a) in every pass (equal in
  bench 1; 1.2x in bench 2 and 1.2x in the first pass). That is a tie within noise, not a clear win for either side.
- The FFI floor alone (trs_add, no geometry) is as large as the whole check. So the boundary cost is not avoidable on
  this call mix, whatever the Rust compute costs.
- The Rust geometry is not measured: no export takes a window buffer, and adding one is out of scope for a measurement
  batch. (c) is therefore a lower bound on the crossing. The real Rust compute for about 21 tiles would add to it.
- Early exit: it never fires on this oracle, so the flatten and the check read the same number of tiles here. The
  early-exit asymmetry the brief raised is not exercised by this call mix. A mix that does exit early would make the
  flatten strictly worse on those calls. That case is unmeasured.
- Absolute cost: 829 calls at about 0.2 microseconds is about 0.17 ms per 600 ticks. Immaterial on this oracle.

What crosses the boundary, if Step 4 proceeds: per tile, the rule-array resolution (`tileSolid`, `tileSolidTop`,
`halfBrick`) stays in C# and is most of the flatten cost. What Rust would receive is the buffer and the geometry, the
cheapest part of the per-tile work.

Validity limits, stated
- Replay validity: the replay reads the end-of-run tile state, not the state at call time. The 0 result mismatches are
  vacuous, because no recorded call returned true. The replay is unvalidated for hit cases.
- Timing reproducibility: between-pass noise is about 1.7x on (a). Two of three passes put (b)+(c-floor) above (a); the
  third is equal. Not enough to call a winner.
- Call mix: one synthetic player, 829 calls. A world with players and NPCs colliding will produce a different mix,
  which is unmeasured. The verdict is for this mix only.
- The rng: the recording runs and the default run are byte-identical to `oracle/mybase.txt` (including rng). The
  benchmark runs after the last tick, so it cannot affect a recorded state.

Verdict (per the brief's three cases): **close, and not decided by this measurement.** It sits between "viable" and
"blocker", and the measured gap is within the noise. The honest statement is: on this call mix, flattening plus the FFI
crossing costs about the same as the existing check, so there is no clear Step 4 win here. Whether this is the guide's
blocker depends on a heavier call mix, which this oracle does not produce. I do not recommend Step 5 on this evidence.
A decision needs (i) a call mix with real collisions and early exits, and (ii) a Rust geometry measurement through an
export, which is a port and so a separate batch.

Default baseline
- `oracle/cc-default.txt` byte-identical to `oracle/mybase.txt` (switch off).

## Step 4 copy cost: the measurement does not decide, and the ratio test may be the wrong gate

Date: 2026-11-18. Measured by the execution session (`plans/12`), read here.

Numbers, 600-tick default oracle, two recording runs identical: **829 calls, 1.38 per tick**; window
mean **21.13 tiles** (p50 20, p90 25, min 16, max 25); **early exit taken 0 of 829**; null tiles 0.
Timings in ns per call over three passes — (a) C# check with early exit 194 / 337 / 197; (b) flatten
with rules resolved 133 / 211 / 119; (c-floor) one FFI call with no geometry 106 / 137 / 115. So
(b)+(c-floor) is 239 / 348 / 234 against (a)'s 194 / 337 / 197.

**Verdict: a wash, and the session was right to refuse a decision on it.** Between-pass noise on (a)
is about 1.7×, wider than any gap worth calling a result. (b)+(c-floor) sits at or just above (a) in
every pass. The FFI floor alone is about the size of the whole check, so the crossing is not
avoidable on this mix.

### Three reasons this mix cannot settle it

1. **Early exit never fired — 0 of 829.** The scripted player never actually collides, so the
   asymmetry the measurement was designed around is unexercised. A mix with real collisions makes
   the flatten strictly worse on those calls. Unmeasured.
2. **Rust geometry is unmeasured.** No export takes a window buffer and adding one is a port, so
   (c-floor) is a *lower bound* on the crossing cost, not the crossing cost.
3. **The replay's 0 mismatches are vacuous** — no recorded call returned true, so the hit path is
   unvalidated. The session said so rather than reporting a clean number, which is the right call.

This is the oracle's structural limit biting **performance measurement**, not just correctness: the
synthetic player cannot produce a representative call mix any more than it can produce a player
action.

### The reframing that matters more than the ratio

**The absolute cost is 0.17 ms per 600 ticks — immaterial.** Even at a hundred times this call rate
it would be a fraction of a frame. So the guide's criterion, "if copying costs more than the
computation", is a **ratio test on a quantity too small to matter here**, and passing or failing it
would not by itself justify either a port or a deferral.

The question that should decide it is architectural, and it is the one `plans/12` asked for and the
report did not answer: **how much work would actually cross the boundary?** Flattening requires C# to
do the null check, `inActive()`, `active()`, `type`, `Main.tileSolid[type]`,
`!Main.tileSolidTop[type]` and `halfBrick()` per tile — that is nearly all the per-tile work. What
remains for Rust is the geometry comparison. If that is right, `SolidCollision` is a poor Step 4
subject because the boundary leaves almost nothing worth crossing, **regardless of timing** — and it
belongs with the tile grid in Step 5. That analysis is outstanding.

## Step 4 boundary analysis: what would cross, for SolidCollision (plans/12, 2026-11-18)

Read-only, from the body (`Collision.cs:2837`, the 3-argument overload). No runs, no builds. Counts are operations per
tile and per call, not cycles. The solid-tile fraction in the window is not measured, so the geometry term is bounded,
not counted.

Per visited tile, the original does:
- Tile access: `Main.tile[i, j]` (2D array index, then a pointer to the `Tile` object). The original repeats it up to
  about five times per tile, and the JIT may not merge them.
- Classification: a null test, `inActive()`, `active()` (method calls reading the tile's flag fields), and a `type`
  read.
- Rule lookups, only when the earlier tests pass: `Main.tileSolid[type]`, and `Main.tileSolidTop[type]` (short-circuited
  when the first is false).
- Geometry, only for solid, non-top tiles: `halfBrick()`, then four float comparisons and two vector writes.

Ballpark for one call with no early exit (the observed case, 21.13 tiles):
- tile access and classification: about 21 tiles x (1 index + 1 pointer + 4 field or method reads) = roughly 100 ops,
  all in C#.
- rule lookups: at most 21 x 2 = 42 array reads, C#.
- geometry: at most 21 x (1 method + 4 compares + 2 writes), C#, only for the solid share (unmeasured).

Flatten (`(b)` in plans/12), per tile: the null test, `inActive()`, `active()`, `type`, both rule lookups, and
`halfBrick()`, written as one code into a buffer. This is all of the classification and every rule lookup, so it stays
in C# entirely. The only work that moves to Rust is the geometry over the buffer, which is the smallest term above.

What crosses, by formulation:
1. Flatten, as the report measured it: the buffer (one int per tile) and the geometry. C# keeps all tile access,
   classification and rule lookups. Moved: the geometry only, about a fifth of the per-tile operations at the very most,
   and only for solid tiles.
2. Raw `type` plus the two rule tables as native arrays set up once: C# still does the tile access and the
   `inActive()`/`active()`/`halfBrick()` reads per tile to hand Rust the raw fields. Moved: the two rule lookups and the
   geometry. The rule lookups are two array reads per solid tile, so the gain over (1) is small. This variant also
   needs our copy of the two tables, which is the `ScaleStats` objection, and it is not automatically fatal. The fix is
   a startup check that the native tables equal the C# arrays over the whole type range, run once. That check is
   cheap but it is an additional thing to verify and record.
3. Whole `SolidCollision` in Rust, reading a native tile grid: this is the only formulation where most of the per-tile
   work moves, including the tile access, and the only one where the early exit becomes possible on the Rust side too.
   It requires the tile grid to live in native memory. That is Step 5.

Conclusion from the analysis: under formulations (1) and (2), what crosses is the geometry and the rule lookups, and the
expensive part (the tile object access) stays in C#. The boundary therefore carries little work whatever the timing
turns out to be. Formulation (3) moves the most work, and it is the Step 5 tile grid. So `SolidCollision` is a poor
Step 4 subject for reasons of what crosses, independent of the copy-cost timing. This is the same conclusion the
peer reached, now with counts.

Oracle limit, recorded: this is the structural limit biting performance measurement, not only correctness. The
synthetic player cannot produce a representative call mix, in the same way it cannot produce a player action. The
call-mix question is with the operator.

## Census of writes to Main.tile (grep, first pass, plans/12 follow-up, 2026-11-18)

Purpose: the first thing the Step 5 native-grid design must enumerate. Read-only grep over `server/Terraria` (the
decompile), no runs. This is a first pass, not a complete inventory.

Counts (grep hits, not verified writes)
- Direct assignments `Main.tile[..] = ..`: 366. Largest: `WorldGen.cs` 233, `NPC.cs` 60, `Player.cs` 15,
  `Collision.cs` 12, `WaterfallManager.cs` 11, `Projectile.cs` 10, then smaller counts in Gore, WorldUtils, MessageBuffer,
  Utils, NetMessage, Minecart.
- Of those, `Main.tile[..] = new Tile..`: 330. These replace the object in the grid, which changes which object the
  native layout must own.
- Field writes through `Tile` references (`tile.type =`, `tile.active =`, `tile.frameX =`, and similar): 522.
- Calls to tile clearing or copy methods (`ClearTile`, `ClearEverything`, `ClearMetadata`, `CopyFrom`, `ResetTile`): 668.

Limits, stated
- Grep hits, not verified writes. The field-write pattern matches any variable named `t`, `tile` or similar, so it
  over-counts.
- Not exhaustive. Writes through aliases, through `ref` or `out` locals, through the `Tile` methods that set several
  fields at once, and through reflection are not caught by name patterns.
- Writes to `Main.tile` elements are only part of the picture. Reads are not censused here, and they matter as much for
  the view design.
- The 330 "new Tile" replacements need individual reading before the design relies on them.

What the census is for: the native-grid design needs the full list of writers, grouped by who owns the write
(world load, world generation, per-tick simulation, network). That enumeration is still to be done by reading, and
it is the first Step 5 task. No Step 5 work has been started.

## Harness hardening: the second writer, found and closed

Date: 2026-11-18, before any Step 5 work, at the operator's direction.

The line-331 retraction left an inference on the table: the symptom — a different byte at an offset
that later compares equal — is not what one writer produces, but **is** what two writers on one path
produce. No second writer had been found. Audited `tools/run-oracle-server.sh` and found the
mechanism, plus two neighbouring hazards. All three are now guarded.

**1. A surviving server is a second writer.** An oracle exception does not end the process: other
threads keep it alive and the launcher has already returned. The survivor **keeps writing its trace
to the `ORACLE_HASH` path it was given**, so a later run told to use that same path has two writers
on one file, each flushing buffered chunks (`Oracle.cs:150`, `AutoFlush false`). That is precisely the
observed signature, including the part that made no sense — bytes that later compare equal, once the
slower writer finishes last. It also explains the earlier incident where a sequence of runs silently
recorded 0 ticks, because the survivor held the port.

The script now **refuses to start** if any `TerrariaServer.bin.x86_64` is running, naming the pid,
with `ORACLE_FORCE=1` to clear it using the sanctioned pattern instead. Never `pkill -f`.

**2. The staged binary was shared.** `runtime/TerrariaServer.exe` was copied unconditionally, so
starting a run while another was live truncated and rewrote the assembly the live one had mapped.
Closed by the same guard: no second run can start while one is up.

**3. The log was one fixed path**, so each run destroyed the previous run's diagnostics — the evidence
you most want when something has just gone wrong. Now `reports/run-server-$$.log`, per run.

Also: the trace path is removed before launch. A stale trace could not survive into the new bytes
anyway (`append: false` truncates), but removing it makes "the run never wrote" distinguishable from
"the run wrote the same thing", which a comparison cannot otherwise tell apart.

### Verified, not assumed

- Clean run: 60 ticks recorded, pid-stamped log, saves check passed.
- Refusal path: with a 600-tick run live, a second invocation exited with the pid and the reason.
- **Regression: a 600-tick run through the hardened script is byte identical to
  `oracle/mybase.txt`.** The guards change what is allowed to start, not what a run computes.

### What this does and does not resolve

**It gives the four unexplained `rng` observations a sufficient mechanism for the first time**, and
one that predicts every part of the signature. It does **not** prove that mechanism caused them: none
was captured with process state recorded, and the mechanism hunt is closed by decision. The honest
position is that a plausible, now-eliminated cause existed, and that any **future** occurrence is
evidence of something else, because this one can no longer happen.

So the repeat-before-reading rule stays, and its justification changes: it is now insurance against
an unknown rather than a response to a known phenomenon. If no further rng-only difference appears
across Step 5's work, that is weak evidence the second writer was the whole story.

## tools/run-oracle.sh (client arm): concurrency guards mirrored (2026-11-18)

The client arm had the same three hazards as the server arm, and the same guards are now in
`tools/run-oracle.sh`: a refusal if a surviving game is running (pid named, `ORACLE_FORCE=1` clears it with the
sanctioned pattern, never `pkill -f`); a per-run log, `reports/run-$ARM-$$.log`; and removal of the trace path before
launch. The process match is the client's own, `Terraria\.bin\.x86_64`, which does not match the server's
`TerrariaServer.bin.x86_64`.

Verified
- `bash -n`: syntax OK.
- Refusal path: a stand-in process named `Terraria.bin.x86_64` (a copy of `sleep`, not the game) made the script exit 3 with
  the pid in the message, before any staging or launch. The stand-in was stopped by pid.

Not verified, and why
- The clean path (no survivor, a run that completes) has not been run. Doing so launches the windowed client, and the
  operator's standing decision is no client launches. The client baseline has therefore not been re-checked before or
  after this change. It needs an operator-authorised run before the client arm is relied on again.

## Client-arm harness guards: mirrored, and the clean path does not currently work

Date: 2026-11-18. The three guards are mirrored into `tools/run-oracle.sh` by the execution session
(refusal on a live `Terraria.bin.x86_64` with the pid named, `ORACLE_FORCE=1` to clear,
`reports/run-$ARM-$$.log`, trace removed before launch). It verified the refusal path with a stand-in
process and correctly reported that it could not verify the clean path, since that needs a client
launch.

Checked here, with the operator's authorisation:

- **The two guard patterns do not cross-match**, tested directly: `Terraria.bin.x86_64` matches only
  the client pattern, `TerrariaServer.bin.x86_64` only the server pattern. So a live server does not
  block a client run or vice versa.
- **The clean path records 0 ticks.** An automated 120-tick run produced no trace at all. The log is
  14 lines, ending after graphics init (`Resolution changed to: 1920x1080`), with
  `REF Steam not running; social modules skipped.` — although Steam *was* running and the interactive
  play-test 90 minutes earlier loaded `steamclient.so` fine.

**This is not caused by the guards.** They only refuse, stage and name the log; the launch line is
unchanged. The difference from the working play-test is the **automated world-entry path**
(`ORACLE_WORLD`), not Steam and not graphics: interactive launch works, scripted world entry does
not.

That is consistent with this log's own history — the client oracle was abandoned for the headless
server because of exactly this fragility, and `csharp/WIRING.md` records the client arm as
unmaintained and not the oracle. **Recorded as a known state, not chased.** The guards are in place
for whenever someone next needs that arm, and the arm's reproduction remains unverified before and
after, as the execution session said.

If the client arm is ever needed again, the first thing to check is the documented trap: a world
cannot load before `Main.instance.TilesRenderer` exists, and the failure is swallowed on a
thread-pool thread — read `WorldFile.LastThrownLoadException` rather than guessing.
- Update (peer, same day): the clean path was then tested by an automated 120-tick run, which recorded 0 ticks. The
  log stops after graphics init with `REF Steam not running`, although Steam was running. This is the automated
  world-entry path (ORACLE_WORLD), not the guards. The client arm is recorded as a known state, not chased. The
  documented pointer is `WorldFile.LastThrownLoadException`. The guard patterns were checked not to cross-match.

## Step 5 read-only verification: field set and handle exceptions (plans/13, 2026-11-18)

Read-only. No layout written, no ownership moved, no runs.

Field set (verified against `server/Terraria/Tile.cs`, which corrects the scope document)
- 9 instance fields, not 7. Lines 10, 12, 14, 16, 18, 20, 22, 24, 26. Lines 20 to 22 are real `byte` fields
  (`bTileHeader2`, `bTileHeader3`), not comments.
- Data bytes: 2 (type) + 2 (wall) + 1 (liquid) + 2 (sTileHeader) + 1 (bTileHeader) + 1 + 1 + 2 (frameX) + 2 (frameY) = 14,
  not 12. `[StructLayout(Pack = 1)]` does not change a class's managed layout.
- Methods: 85 matches of the instance-method pattern (the scope said 84; difference is at most a constructor).
- Grid data: 15.36M tiles x 14 bytes = 215 MB decimal (205 MiB). Scope said 184 MB at 12 bytes.

Handle-model exceptions (what Tile.cs alone cannot absorb)
1. ADDRESS-OF a field: `Testing/StateSnapshot.cs:82,113` take `fixed (ushort* type = &tile[i, j].type)`. A field that
   becomes a property breaks this. It is in the debug snapshot tool, compiled into the decompile, and must be rewritten
   or excluded.
2. NULL is a real slot state, not an error. `Main.tile = new Tile[maxTilesX, maxTilesY]` (`Main.cs:1691`) starts all
   null. `Framing.GetTileSafely` (`Framing.cs:428`) creates the object lazily. There are about 601 `Main.tile[..] == null`
   or `!= null` tests (WorldGen 304, NPC 86, Collision 58, Player 47, Projectile 40 and others). A handle model needs an
   explicit "absent" state that answers these.
3. DETACHED tiles: `new Tile()` objects that are not grid slots, returned or used as scratch (`Framing.cs:430`, the
   out-of-world case; `GetTileSafely` again; local `tile = new Tile()` in LegacyLighting, LiquidRenderer, TileDrawing,
   WallDrawing, NetMessage, WaterfallManager). Writes to these must not reach the grid, so Tile needs a non-grid backing
   as well as a grid backing.
4. A SECOND grid of the same type: `GenBase._tiles => Main.tile` (`WorldBuilding/GenBase.cs:11`) is an alias, not a
   copy, so it is harmless; but any future copy would be a second grid.
5. REFERENCE IDENTITY and aliasing: about 1,160 local `Tile x = Main.tile[..]` bindings. Under today's classes, a local
   keeps its object after `Main.tile[x,y] = new Tile()` replaces the slot, so it still reads the old contents. Under a
   handle model the same local would read the new contents. This is the semantic change the write-through mirror cannot
   see, because C# stays authoritative and nothing reads native memory. Not enumerated site by site; this is the main
   open risk. No identity comparison of two `Tile` references was found (grep for `ReferenceEquals`, `==` between
   tile names, and `Tile` as a dictionary or hash key found none).
6. REFLECTION on `Tile`: none found.
7. CLONE or COPY: no `Clone`/`CopyFrom` on `Tile`; `TileSnapshot.From(Tile)` and `Apply(Tile)` copy field by field.

Why "Tile.cs alone" does not hold
- A class handle with one managed object per slot costs 469 to 586 MiB for 15.36M slots (24 to 32 bytes per object plus
  the 8-byte reference), more than the grid itself. That defeats the point of a native grid.
- A struct handle removes the per-slot object, but it changes reference semantics: `== null` (about 601 sites) stops
  compiling or changes meaning, `new Tile()` detached objects and locals change meaning, and `Main.tile[x,y].field = v`
  on a returned struct needs a `ref` return. That touches far more than Tile.cs.
- So the scope's premise that the 13,490 access sites keep compiling unchanged is refuted for null tests and for
  aliasing. The blast radius is larger than one file. The count is not final until the aliasing sites are read.

Not done (held for the operator, per plans/13): layout, offset assertions, write-through mirror, per-tick comparison.

## Step 5: the cheap path does not exist — the handle premise is refuted

Date: 2026-11-18. Read-only verification by the execution session, held before any layout was
written. This is why the premise was put first.

**My scope numbers were wrong.** 9 instance fields, not 7 (`Tile.cs:20`–`:22` are real byte fields),
so **14 bytes** per tile, not 12, and the largest grid is **215 MB** decimal (205 MiB), not 184 MB.
85 methods, not 84.

**The claim that `Tile.cs` alone absorbs the change is false.** Five findings, in rising order of
seriousness:

1. **Address-of a field.** `Testing/StateSnapshot.cs:82` and `:113` take
   `fixed (… = &tile[i,j].type)`. A property cannot be addressed; those sites need rewriting or
   excluding.
2. **Null is a real slot state, not an accident.** `Main.cs:1691` allocates the grid **all null**,
   `Framing.GetTileSafely` (`Framing.cs:428`) creates lazily, and about **601 null tests** on slots
   need an "absent" answer. Null is load-bearing semantics.
3. **Detached `Tile` objects that are not grid slots** — `Framing.cs:430` plus scratch locals in
   `LegacyLighting`, `LiquidRenderer`, `TileDrawing`, `WallDrawing`, `NetMessage`,
   `WaterfallManager`. So `Tile` needs a non-grid backing as well as a grid one.
4. **Aliasing, and this is the one that matters: about 1,160 local `Tile` bindings keep the old
   object after a slot is replaced by `new Tile(…)`.** Under a handle they would instead read the
   *new* contents. That is a behavioural change at over a thousand sites.
5. No reference-identity comparisons, no reflection, and no `Clone`/`CopyFrom` on `Tile` were found;
   `TileSnapshot` copies field by field. The only good news here.

**Why a class handle is out on cost alone:** one managed object per slot is 469–586 MiB for 15.36M
slots, more than the grid it indexes. A **struct** handle avoids that, but changes null and reference
semantics at ~601 sites plus the detached and aliasing cases.

### The part that also refutes my verification plan

I proposed write-through shadow as the safe first move: mirror every C# write into native memory, keep
C# authoritative, compare per tick. **That design cannot detect finding 4.** While C# stays
authoritative, the aliased bindings keep reading their old objects exactly as they do today, so the
comparison passes and says nothing about the semantic change that ownership would introduce. The
safety I claimed for the first batch is not there for the risk that matters.

### Where this leaves the project

The tile grid does not have the "clear data boundary" the guide's Step 5 asks for. The realistic
options are:

- **Commit to a struct-handle refactor**: ~601 null sites, the detached cases, the two address-of
  sites, and ~1,160 aliasing sites each needing a decision — inside the **gitignored** decompile, with
  no shadow mechanism able to verify the aliasing change.
- **Pick a different Step 5 subsystem** with a genuinely separable boundary. The tile grid was chosen
  on the guide's advice to prefer tiles; that advice does not survive contact with this code.
- **Accept the cap**: if state never moves, Rust only ever receives pure functions, which bounds the
  migration at a fraction of a percent of the C# — the position the project is in today.

**Next step, and it is read-only:** enumerate the ~1,160 aliasing sites by whether the slot can
actually be replaced during the binding's lifetime. If most cannot, the risk collapses and the
refactor becomes arguable. If many can, the refactor is unsafe at a scale nothing can verify, and the
answer is a different subsystem or the cap. That enumeration is the cheapest thing that could change
the decision, so it comes before the decision.

## Step 5: aliasing classification of local Tile bindings (plans/13 follow-up, sampled-by-method, 2026-11-18)

Question: for each local `Tile t = Main.tile[x, y]` (or equivalent), can the slot be replaced between the binding and the
local's last use, and does the code depend on the old contents? Read-only, by script
(`scratchpad/alias_census.py`, classification in `scratchpad/alias_direct_sites.tsv`).

Method
- Parsed 12,170 methods by indentation (one-tab signatures, brace-matched). 1,141 bindings found in those methods (the grep
  gave about 1,160; the difference is bindings the method parser did not capture).
- "Replacer": a method whose body writes a grid slot (`Main.tile[..] = ..`, `_tiles[..] = ..`, `tile[..] = ..`). 137
  direct replacers.
- Direct: a replacement later in the same method. Class (b) if the local is read after that replacement; (c) if not.
- Call-reachable: a call later in the method to a method that can replace. Two sub-cases: a uniquely named replacer
  (depth unknown), and a name shared by several methods (ambiguous, because the name-based graph over-approximates; a
  name-only graph marks 6,611 of 12,170 methods as replacers, so it is not used as a classifier).

Counts (of 1,141 bindings)
| Class | Count | Share | Meaning |
|---|---|---|---|
| (a) no replacement reachable by any call | 274 | 24.0% | a handle is equivalent here, subject to delegates and virtual calls the name graph misses |
| (b) direct replacement, local read after it | 51 | 4.5% | confirmed dangerous; needs an individual decision |
| (c) direct replacement, local not read after it | 37 | 3.2% | safe as far as the text shows; loops not analysed |
| unresolved, call to a uniquely named replacer | 395 | 34.6% | b or c, depth not settled |
| unresolved, call to an ambiguous name | 384 | 33.7% | b, c or a, not settled |

Reading
- Firm (b): 51. Upper bound on (b), if every unresolved site were dangerous: 51 + 395 + 384 = 830 (72.7%).
- Firm (a): 274, i.e. 24%, is the lower bound on the sites a handle is equivalent for. The 779 unresolved sites (68.3%)
  are where the analysis fails. The failure is call-graph depth and name ambiguity, not a judgement about the code.
- So the honest answer is that most of the aliasing sites cannot be classified without a precise call graph. This
  analysis does not provide one. A Roslyn-based call graph (or equivalent) would settle most of them. It is not built.

Limits, stated
- Name-based call resolution; delegates, virtual dispatch and function pointers are not followed (they can only add
  replacers, so they push sites from (a) toward unresolved).
- Loops: a binding outside a loop and a replacement inside it, earlier in the body, would be missed as (c).
- The 19 bindings the method parser did not capture are not classified.
- The class (b) list of 51 is in `scratchpad/alias_direct_sites.tsv`; each needs an individual decision regardless of the
  rest.

Decision implication (for the operator, not decided here): a handle model changes behaviour at the (b) sites and at any
unresolved site that turns out to be (b). With 51 firm and up to 830 possible, the refactor is not settled by this
evidence. The choice between (1) a precise call graph before any refactor, (2) a different Step 5 subsystem, or (3) accepting
that state does not move, is the operator's.

## Step 5: the aliasing wall is specific to tiles, not to the approach

Date: 2026-11-18. The execution session's aliasing classification settled the tile grid: of 1,141
bindings, **51 confirmed dangerous** (direct replacement with the local read afterwards), 274 safe,
37 safe-as-text, and **779 unresolved (68.3%)**. `(b)` is bounded between **51 and 830**, lower bound
firm. The name-based call graph marks 6,611 of 12,170 methods as replacers, so it cannot serve as a
classifier — which is why the unresolved bucket is most of the set.

So the tile grid is **not arguable on this evidence**, and settling it would need a precise
(Roslyn-based) call graph that does not exist.

### The check that changes the decision

Before investing in that tooling, one question: is this wall a property of the *approach* or of
*tiles*? Measured — slot replacements, `Main.<array>[…] = new …`:

| Subsystem | Slot replacements |
|---|---|
| **tile** | **330** |
| player | 4 |
| projectile | 2 |
| dust | 2 |
| npc | 1 |
| item | 1 |

**The tile grid is an outlier by two orders of magnitude.** The entity arrays are recycled in place —
`active = false` and reuse — rather than replaced, so a local binding does not go stale, and the
aliasing objection that killed the tile grid **does not apply to them**. A handle or native-ownership
model is viable there without a call graph.

### What this means

- **Do not build the Roslyn call graph yet.** It would be a large investment to settle a question that
  only the tile grid asks.
- **The tile grid is deferred, not refuted** — it needs either that call graph or a decision to accept
  51+ hand-checked sites. Either way it is not the first Step 5 subject.
- **Step 5 is not blocked.** It needs a different subject, which is what the guide's own instruction
  ("choose one subsystem with a clear data boundary") was asking for all along. The grid was chosen on
  the guide's *preference* for tiles; the preference loses to its own criterion here.

**Caution against over-reading this.** Low slot replacement means the *aliasing* objection is absent.
It says nothing about the guide's other named Step 5 blocker: "if the subsystem needs C# objects (for
example, references to `Player` or `NPC` instances), it is not ready — break those references first,
using handles or indices." Entities plausibly hold references to other managed objects, and that is
the next thing to measure, not assume. The guide also warns that projectiles and NPCs are harder than
tile-based systems, for reasons unrelated to aliasing.

## Step 5 reference-surface survey: NPC, Projectile, WorldItem, Dust (plans/13 follow-up, read-only, 2026-11-18)

Read-only, by script over the class-level field declarations. Value types: primitives, nullable primitives, XNA
structs (Vector2, Color, Point, Rectangle), and enums. Reference types: arrays, strings, objects, and classes.
Struct-typed fields are listed by name where their size is not resolved here. Counts are class-level instance fields only.

Item is excluded as a world candidate: `Main.item` is `WorldItem[401]`. `Item` (122 fields, 307 value bytes) is the
inventory and shop class. Only `WorldItem` is the world-slot candidate.

Per candidate

NPC (`Main.npc = new NPC[maxNPCs + 1]`, maxNPCs = `InitData.MaxNPCs` = 200, so 201 slots, `Main.cs:1701`, `InitData.cs:5`)
- Class-level fields: 172 (157 value, 15 reference), plus the Entity base (15 fields, 14 value).
- Packed value bytes: 415 (NPC) + 57 (Entity) = about 472 bytes per instance. Footprint: 201 x 472 = about 95 KB.
- References: all are arrays (`float[]` x3, `int[]` x3, `bool[]` x2, `Vector2[]`, `PlayerNetSyncState[]`), two strings, two
  `LegacySoundStyle`, one `ConditionalDialogue`. The arrays are per-instance heap objects, so the real heap cost per NPC
  is larger than the packed bytes. They would need inline fixed blocks or separate native arrays.
- Entity references: none as object fields. `target` is `int` (an index), so it needs no change.

Projectile (`new Projectile[1001]`, `Main.cs:1707`)
- 93 class-level fields (79 value, 12 reference), plus Entity (57 bytes). Packed value bytes: 205 + 57 = about 262 bytes;
  footprint 1001 x 262 = about 262 KB.
- References (12 in total): arrays (`float[]` x3, `int[]` x3, `bool[]`, `Vector2[]`), two strings, `MinionSpawnInfo`
  (class), one `object customHitbox`. Two field types are not resolved here: `GameDifficultyData.LinearCurve` and
  `List<Vector2> WhipPointsForCollision`.
- Struct-typed value: `ProjectileKey key` (struct, size not resolved here).
- Entity references: `owner` is `int` (an index). Not an object reference.

WorldItem (`new WorldItem[401]`, `Main.cs:1697`)
- 19 class-level fields (18 value, 1 reference: `string Name`), plus Entity (57 bytes). Packed value bytes: 51 + 57 = about
  108 bytes; footprint 401 x 108 = about 43 KB. Very small.

Dust (`new Dust[6001]`, `Main.cs:1693`)
- 18 class-level fields (16 value, 2 reference: `ArmorShaderData shader` (class), `object customData`). Packed value bytes:
  66; footprint 6001 x 66 = about 396 KB. `Rectangle frame` is listed as a class in the codebase but is the XNA struct in
  use here; not resolved further.
- Dust is not purely client-side: `WorldGen.cs:7140` creates dust during world generation on the headless server.

Disqualifiers (the four the plan asked for), by grep
| Check | NPC | Projectile | WorldItem | Dust |
|---|---|---|---|---|
| Address-of or `fixed` on a field | none | none | none | none |
| `ref`/`out` on an array slot | none | none | none | none |
| Null-as-state (explicit null tests on the slot) | 2 | 0 | 0 | 0 |
| Slot constructions (`= new X` into the array) | 3 | 4 | 11 | 5 (includes WorldGen 7140) |
| Detached constructions not stored into a slot | 25 | 5 | 2 | 1 |
| Reflection on the type | none | none | none | none |
| `Clone`/`CopyFrom` on the type | none | none | none | none |
| Identity comparison of two slots | none | none | none | none |
| Slot replacement (peer measurement, reconfirmed) | 1 | 2 | 1 | 2 |

Reading the detached counts: the NPC figure of 25 is mostly UI reference dummies and content samples
(`ID/ContentSamples.cs`, `GameContent/UI/...`) rather than simulation. They are the same kind of detached instance as the
tile grid's scratch tiles: they need a backing that is not a slot, or they stay managed.

Reading the survey
- Packed footprint is not the constraint for any of the four: all four are under half a megabyte, against 205 MB for the
  tile grid. Layout cost is not what decides this.
- The real per-instance cost is the reference arrays (NPC 15 references, mostly arrays; Projectile 12). Each is a separate
  heap allocation, so a native layout has to decide between inline fixed blocks and separate native arrays. That is a design
  choice, and it is not a blocker.
- Entity-to-entity references are already indices (`target`, `owner`, `whoAmI`). The guide's named blocker, "references to
  Player or NPC instances", is not present as an object field in these four. Methods may still hold references in locals;
  those were not surveyed here.
- Slot replacements are rare (1 to 2 per array), and they are object-initialiser sites in NewNPC, the projectile spawn, and
  the dust and item creation. Aliasing is therefore small here, consistent with the peer's measurement.

Recommendation (for the operator; no winner picked here)
- By these disqualifiers, Projectile and WorldItem have the fewest blockers: small per-instance reference sets, no
  address-of, few slot replacements. NPC has the largest reference surface (15 per-instance arrays) and the most detached
  instances, mostly UI. Dust is the smallest data, but it is created during world generation, so it is not client-only
  here, and it is weak evidence for a headless verifier.
- Verifiability differs from cheapness: the headless oracle exercises NPC and Projectile through the simulation, which
  Dust does not reach in the same way.

## Step 5's first subject: `WorldItem`, chosen on evidence

Date: 2026-11-18. From the execution session's reference-surface survey plus two checks made here.

| Candidate | Fields (ref) | Packed × slots | Slot repl. | Detached | Verdict |
|---|---|---|---|---|---|
| **`WorldItem`** | **19 (1: `Name`)** | **108 B × 401 ≈ 43 KB** | **1** | **2** | **chosen** |
| `Projectile` | 93 (12: arrays, `MinionSpawnInfo`, `object customHitbox`, `ProjectileKey` of unresolved size) | 262 B × 1001 ≈ 262 KB | 2 | 5 | second |
| `Dust` | 18 (2) | 66 B × 6001 ≈ 396 KB | 2 | 1 | small but peripheral |
| `NPC` | 172 (15: mostly per-instance arrays) | 472 B × 201 ≈ 95 KB | 1 | 25 | largest reference surface |

None of the four holds an object reference to a `Player`, `NPC`, `Projectile` or `Item` — `target`,
`owner` and `whoAmI` are already int indices, which is the guide's "break those references first"
precondition **already satisfied**. No address-of, no `ref`/`out` on slots, no reflection, no
`Clone`/`CopyFrom`, no identity comparisons, in any candidate. Footprint is not a constraint anywhere:
every candidate is under half a megabyte against the tile grid's 205 MB.

### The two checks that decided it

1. **The oracle already hashes items per tick.** `Oracle.cs:1284` walks `Main.item`, counting active
   slots and folding index, type and more into the state hash. So Step 5's pass criterion — "the
   full-state hash matches the oracle for all ticks" — **is already implemented for this subsystem**,
   with no new mechanism to build or to trust.
2. **Items are already exercised in situ, by design.** `Oracle.cs:1043`: the scripted run breaks a row
   of tiles below spawn specifically to exercise "tile breaking **and the item drops it creates**".

That second point is what Tier 0, lighting and `Collision` all failed. It is the scarcest property in
this project, and `WorldItem` has it already.

### Why write-through shadow is sound here, when it was not for tiles

The fatal objection to the tile plan was that write-through cannot detect aliasing: with C# still
authoritative, stale bindings keep reading their old objects and the comparison passes. `WorldItem`
has **1** slot replacement against the grid's 330 and is recycled in place, so there are no stale
bindings for the comparison to miss. The verification design that was unsound for tiles is sound here,
and the difference is a property of the subject, not of the method.

### Open design point

`Name` is the single reference field. Decide explicitly whether it crosses (as an interned id) or
stays in C# as presentation derived from `type`. Recommendation: keep it in C# unless something in the
update path reads it.

## Step 5 subject: WorldItem, steps 1 to 3 (plans/14, 2026-11-18)

Scope: field verification, the layout and its startup assertion, and the acceptance numbers. No ownership moved, no item
logic ported, no mirror built yet. The mirror is held for a decision (below).

1. Field set, verified against `server/Terraria/WorldItem.cs` and `Entity.cs`. This corrects my own survey.
   - The survey's "19 fields, one reference (`Name`), 108 B" is wrong. Its regex counted `=>` properties as fields.
   - `WorldItem` declares 12 fields, plus an auto-property `inner` (`public Item inner { get; private set; }`, line 44)
     whose backing field is a reference to an `Item` object. So the one reference is `inner`, not `Name`.
   - `type`, `stack`, `prefix`, `value`, `maxStack`, `scale`, `Name`, `IsACoin`, `IsAir`, `active` are properties that read
     or write `inner` (lines 46 to 106). They are not stored on the `WorldItem`.
   - `Entity` has 14 fields (not 15): `whoAmI`, `position`, `velocity`, `oldPosition`, `oldVelocity`, `oldDirection`,
     `direction`, `width`, `height`, `wet`, `shimmerWet`, `honeyWet`, `wetCount` (byte), `lavaWet`.
   - Packed storage: Entity 57 B; WorldItem own 36 B; `inner` 8 B as a reference (4 B as an index in the native record).
     Native record: 97 B (27 storage fields; 31 table entries after splitting `Vector2` into x and y).
   - Each slot also owns an `Item`: 130 field lines, of which the value fields come to about 295 B, with four references
     (`_nameOverride`, `UseSound`, `ToolTip`, `BestiaryNotes`). The footprint is therefore about 97 + 295 B per slot, plus
     references, not 43 KB. The 401 slots come to roughly 160 KB before references.

2. The `Name` decision. `Name` is a presentation read (`inner.Name`, line 102). Its two reads on world items are a hover
   label (`Main.cs:40690`) and a map layer (`Map/BossBagMapLayer.cs:19`). `UpdateItem` (`WorldItem.cs:343`) does not read
   `Name`. Decision: `Name` stays in C# as presentation derived from `inner`/`type` and is not mirrored.

3. Layout and assertion, both sides.
   - Rust: `rust/crates/terraria_rs/src/layout.rs` holds the table (31 entries, C# declaration order). Size 97 B. Export
     `trs_worlditem_layout`. Unit tests: size 97, offsets strictly packed, Entity part 57 B (3 passing).
   - C#: `csharp/server/PortDiag/WorldItemLayout.cs` holds a `[StructLayout(Sequential, Pack = 1)]` mirror with `byte` in
     place of `bool`, and `Assert()`. Called from `Oracle.Init` after `Rust.Available()`.
   - Clean run, 600 ticks: output byte-identical to `oracle/mybase.txt`, no layout failure logged.
   - Perturbation (demonstrated): `layout.rs` `offsets()` shifted the `shimmerTime` entry by +1. Rebuilt. The run died at
     startup with `WorldItem layout: field shimmerTime at offset C# 82 != native 83`, recorded 0 ticks.
   - The perturbed run left its server alive after the exception, which is the survivor hazard. Stopped by pid. This is
     the case the hardened runner's refusal exists for.
   - Revert: `layout.rs` restored and verified byte-identical to its pre-perturbation copy. Rebuilt, 3 layout tests pass.

4. Acceptance numbers, from the existing baseline trace (`oracle/mybase.txt`, field `items=`), no new run.
   - 600 ticks; ticks with at least one active item: 540 (90%).
   - Peak active count: 16. Mean: 14.2. Minimum: 0.
   - So the subsystem is exercised by the scripted run, as the peer's acceptance clause required. It does not come out
     near zero.

5. Correction to the existing hash claim. The oracle's per-tick item fold (`Oracle.cs:1287`) hashes only active items,
   and only index, `type`, `stack`, `position.X`, `position.Y`. It does not hash velocity, the reservation and grab timers,
   the wet flags, `direction`, `width`/`height`, or any `Item` field beyond `type` and `stack`. So the existing check is
   narrower than "full-state". A full-state mirror comparison would be new.

Mirror: not built. The write-through design needs field-to-property conversion so that every write goes through a setter
and is mirrored. The enumeration is then complete by construction (a property catches unqualified writes inside class
bodies as well as dotted ones). The counts that decide it:
- `Entity` fields (14), shared with NPC, Projectile and Player: 3,303 dotted write sites across 73 files. The setter
  would type-check for `WorldItem` and do nothing else. No struct-member writes (`position.X = ...`) were found, so
  compilation should not break, but this is unverified until the conversion compiles.
- `WorldItem` own fields (12): 25 dotted write sites across 7 files, plus unqualified writes inside the class.
- `Item` (`inner`), 118 fields: about 5,955 dotted write sites across 130 files, and the `Item` class is shared with the
  player inventory. Mirroring `WorldItem` completely needs this as well, since `type`, `stack` and `prefix` live there.
Decision needed before building the mirror: whether to convert `Item` (a large shared change) or to mirror only the
`WorldItem` storage and treat `inner` as a separate step. This is a decision for the operator, not one to make here.

## `WorldItem` batch 1: two of my premises corrected, and the mirror becomes a snapshot

Date: 2026-11-18. Both corrections are the execution session's, found by checking the source rather
than inheriting the survey — which is what it was asked to do and what the tile episode should have
taught me the first time.

**Correction 1: `WorldItem` is a wrapper, not a flat record.** It declares **12** fields, and its one
object reference is **`inner`, an `Item`** (`WorldItem.cs:44`) — not `Name`. `type`, `stack`,
`prefix`, `value` and `Name` are **properties that read `inner`**. The earlier survey's regex counted
`=>` properties as fields. So the native record is 97 bytes over 27 storage fields, but each slot also
owns an `Item` of roughly 295 bytes plus four references: the real footprint is about **160 KB**, not
43 KB, and mirroring `WorldItem` *completely* requires mirroring `Item` as well, because the fields
that matter live there.

**Correction 2: my "the oracle already hashes items full-state" claim was overstated.** The per-tick
fold (`Oracle.cs:1287`) hashes **active items only**, and only index, `type`, `stack` and position
X/Y. Not velocity, timers, wet flags, nor any `Item` field beyond `type` and `stack`. So Step 5's pass
criterion does **not** already exist for this subsystem; a comparison has to be built.

**What survives:** the subsystem is genuinely exercised — **540 of 600 ticks have an active item,
peak 16, mean 14.2** — which was the property it was chosen for, and it holds. The layout and its
offset assertion also work, demonstrated properly: shifting `shimmerTime` by one byte killed the run
at startup with `field shimmerTime at offset C# 82 != native 83` and recorded 0 ticks.

### The decision: a per-tick snapshot, not a write-through mirror

The session found that write-through needs field-to-property conversion, because the writes are to
public fields, and priced it: `Entity` fields (shared with `NPC`, `Projectile`, `Player`) **3,303
write sites across 73 files**; `WorldItem`'s own 25; `Item` (shared with the inventory) about **5,955
sites across 130 files**.

That is a ~9,000-site change, and **batch 1 does not need it.** Write interception exists to prove
the *write enumeration* is complete, and the write enumeration is only required once **ownership
moves**. For verifying the layout, the packing and the comparison harness, a **snapshot taken once
per tick** — reading through the existing properties, no conversion anywhere — proves exactly as much
of what batch 1 claims.

So batch 1 becomes: layout and assertions (done), then a per-tick snapshot of all mirrored fields into
the native buffer, then a full-field comparison against the C# side, every tick, for 600 ticks.

**The smaller claim, stated honestly:** a snapshot proves the layout is right and the state is
representable. It does **not** prove every write can be intercepted. That question is deferred to the
ownership batch, where the field-to-property conversion is unavoidable and has to be priced as its own
decision — with `Item`'s 5,955 shared sites the dominant term and a strong argument for taking
`Projectile` before anything that drags `Item` in.

## Step 5 subject: WorldItem, batch 1 snapshot and comparison (plans/14, 2026-11-18)

The claim, stated at its actual size: a per-tick snapshot proves that the layout is right and that the state is
representable in the native record. It does NOT prove that every write can be intercepted. Write interception needs
field-to-property conversion (about 9,000 sites, including 5,955 in the shared `Item` class), and that is deferred until
ownership moves.

What was built (no ownership moved; nothing read from native memory by the game)
- Native store, `rust/crates/terraria_rs/src/snapshot.rs`: 401 slots, each holding a presence flag, a 97-byte
  `WorldItem` storage record (layout.rs), and a 27-byte `Item`-projection record. The projection is the nine
  `WorldItem` properties that read `inner`: `type`, `stack`, `prefix`, `value`, `maxStack`, `scale`, `IsACoin`, `IsAir`,
  and `color` (four bytes). Exports `trs_snapshot_put`, `trs_snapshot_get`, `trs_itemproj_layout`, `trs_snapshot_slots`.
- C# side, `csharp/server/PortDiag/WorldItemSnapshot.cs`: once per tick, at the end of `Oracle.Tick`, every slot is read
  through the existing properties and packed into the native store. Then every slot is read back and every mirrored field
  is compared with the live value on the same tick. Off unless `ORACLE_WISNAP=1`.
- The comparison is the round trip, C# to native to C#, compared against the live object. It catches offset misuse and
  encoding errors. Its independence from the packing code is partial: both use the same field descriptors.

Results (600 ticks, `ORACLE_WISNAP=1`)
- Presence checks: 240,600 (401 slots x 600 ticks). Field comparisons: 10,345,800. Mismatches: 0.
- Output hash file: byte-identical to `oracle/mybase.txt`, so the snapshot does not perturb the run.
- Presence is not activity. All 401 slots are constructed at startup (`Main.cs:18239`), so peak present is 401. Active
  items (`type != 0`) peak at 16, as recorded in the earlier batch (540 of 600 ticks with an active item).

Check that the comparison can fail (the vacuous-zero trap)
- A deliberate corruption was put in the native read path: bit 0 of byte 5 of slot 5's projection record (inside the
  `stack` field; the code comment said `scale`, which is wrong, and was reverted with the code).
- 60-tick run: 60 mismatches, all `stack` on slot 5, one per tick. The first line read `tick 0 slot 5 stack native 256
  live 0`. Reverted and verified byte-identical; Rust tests pass (72).

Default baseline (switch off): `oracle/wis-default.txt` byte-identical to `oracle/mybase.txt`.

What this batch does not cover, stated
- The comparison reads every mirrored field, but only through the native record. The `inner` handle is presence only; the
  `Item` object itself is not stored, so its other 100-plus fields are not mirrored.
- The existing hash fold (`Oracle.cs:1287`) covers active items only, and only index, type, stack and position. The
  snapshot covers every slot and every mirrored field, so it is the wider check, but it is still not full-state: `Item`
  fields beyond the nine, and the entity timers beyond the storage record, are outside it by design.
- Write interception: deferred. A matching snapshot does not show that no write path was missed. It shows that the
  values present on each tick are representable and correctly read back.

## `WorldItem` batch 1: PASSED, and what it does and does not establish

Date: 2026-11-18. Measured by the execution session, read here.

A native store for 401 slots (presence, the 97-byte `WorldItem` storage record, and a 27-byte
`Item`-side projection of the nine properties that read `inner`). Per tick, every slot is read through
the existing properties, packed, stored, read back and compared field by field. Gated behind
`ORACLE_WISNAP=1`.

- **240,600 presence checks, 10,345,800 field comparisons, 0 mismatches** over 600 ticks.
- Snapshot-on run **byte identical to `oracle/mybase.txt`**; default run byte identical too.
- **The gate can fail**: one byte of the native read path corrupted on slot 5 gave 60 mismatches in a
  60-tick run, all on `stack` for slot 5, one per tick. Reverted and verified byte identical.
- Layout offsets asserted on both sides at startup, with the failure demonstrated earlier by
  perturbing `shimmerTime`.

**Distinction the session drew and worth keeping: presence is not activity.** Peak *present* is 401,
because all slots are constructed at startup (`Main.cs:18239`). Peak *active* is 16, mean 14.2 over
540 of 600 ticks.

### The limits, as recorded rather than implied

1. This proves the layout is right and the state is **representable**. It does **not** prove every
   write can be intercepted.
2. The `inner` `Item`'s other fields are outside the snapshot by design.
3. **The comparison round-trips through the same field descriptors as the packer, so it is not fully
   independent of the code it checks.** The session volunteered this, which is the right instinct —
   a shared bug between packer and comparer would pass.

**Closing (3) is cheap and worth doing**: one known-value test that sets a slot's fields to distinct
values, packs, then reads the native bytes **by hand-computed offset** rather than through the
descriptor table, and asserts each value. That validates the descriptors against arithmetic done
independently, once, and removes the circularity for every field at the same time.

### Where Step 5 actually stands after this

**The verification mechanism now exists and works** — layout, two-sided offset assertions, snapshot,
per-tick full-field comparison, and a demonstrated failure mode. It is reusable for any entity
subsystem.

**The state move is what remains, and it is gated on a field-to-property conversion.** Writes are to
public fields, so interception needs properties, and the counts are: `Entity` **3,303 sites across 73
files** (shared by `NPC`, `Projectile`, `Player`, `WorldItem`), `WorldItem`'s own 25, and `Item`
about **5,955 sites across 130 files**.

So the floor for moving *any* entity subsystem's ownership is the `Entity` conversion at ~3,300 sites;
`WorldItem` additionally requires `Item`'s ~5,955. **That makes `Projectile` the cheaper second
subject** — it needs `Entity` but not `Item`. And it makes the `Entity` conversion a shared,
one-time cost rather than a per-subsystem one, which is the strongest argument for paying it.

All of it inside the **gitignored** decompile, so `csharp/WIRING.md` must carry the recipe or the work
is unrepeatable.

## WorldItem batch 1: known-value test with hand-computed offsets (plans/14, 2026-11-18)

Closes the circularity noted in batch 1. The packer and the comparer share one descriptor table, so a bug in the table
would pass the round trip unseen. This test reads the packed bytes at offsets written out by hand, not taken from the
table or from Rust.

- Method: a detached `WorldItem` (not in `Main.item`) gets a distinct value in every mirrored field. The packer writes its
  two records. Each field is read at a literal offset from the test source, and compared with the value set.
- The literal offsets are hand arithmetic from the field sizes: Entity 57 B (offsets 0 to 56), WorldItem own 36 B (57 to
  92), `inner` (93); projection `type` 0, `stack` 4, `prefix` 8, `value` 9, `maxStack` 13, `scale` 17, `IsACoin` 21,
  `IsAir` 22, `color` 23 to 26.
- Result: 43 fields (31 storage, 12 projection) read at hand-computed offsets, 0 failures.
- Demonstrated failure: one literal offset deliberately wrong (`shimmerTime` at 83, not 82). Result: `known-value FAIL
  shimmerTime at 83: got 4128768 want 1056964608`, 1 failure. Reverted, verified byte-identical, rerun: 0 failures.
- Scope: this checks the descriptor table and the packer against independent arithmetic. It does not check the native
  store, and it does not check the state the game produces (the per-tick comparison does that).
- Presence versus activity, for any reader of the counts: peak present is 401 because every slot is constructed at
  startup (`Main.cs:18239`). Peak active (`type != 0`) is 16. "401" overstates coverage if read alone.

Where Step 5 now stands, as recorded by the plan session: the verification mechanism exists and is reusable. The state move
is gated on field-to-property conversion: `Entity` 3,303 sites across 73 files (shared by NPC, Projectile, Player and
WorldItem), `WorldItem` 25, `Item` about 5,955 across 130 files. `Projectile` needs `Entity` but not `Item`.

## Roslyn rewriter: validated, and it reframes the conversion cost

Date: 2026-11-18.

### Reuse check: nothing to reuse

Searched both sibling trees. The only `Microsoft.CodeAnalysis` mention anywhere is incidental —
`terraria-reference/reports/roundtrip.md` listing compiler-injected attributes in the rebuilt
assembly. `terraria-reference/tools/` is Python log analysers and build scripts; the engine's Rust
crates are unrelated. **No existing C# parsing or rewriting tooling exists to build on.**

Two things *are* reusable and matter: `roundtrip.md` establishes that the decompile recompiles to a
metadata-equivalent assembly (0 missing named types), which is the precondition for rewriting it at
all; and `tools/build-server.sh` holds the exact `csc` invocation and reference set, which a semantic
model would need.

### The toolchain works offline — proved, not assumed

A full **.NET SDK 10.0.402** is installed, with `Microsoft.CodeAnalysis.CSharp.dll` in
`Roslyn/bincore`, the `net10.0` ref pack, and two shared frameworks. A proof-of-concept referencing
those DLLs **directly** (no NuGet, nothing cached for them) built offline and ran:

- Parsed `Tile.cs`, `WorldItem.cs` and `Entity.cs` from the decompile with no errors.
- **Independently confirmed the field counts**: `Tile` **9** instance fields — `type`, `wall`,
  `liquid`, `sTileHeader`, `bTileHeader`, `bTileHeader2`, `bTileHeader3`, `frameX`, `frameY`, summing
  to exactly **14 bytes**; `WorldItem` **12**; `Entity` **14**. The session's corrected numbers are
  right and my originals were wrong, now verified by a parser rather than a regex.
- **Performed the rewrite**: converted a public instance field to a property over a native accessor,
  and confirmed the rewritten tree re-parses clean.

### The cost reframing, which is the point

The conversion was priced at ~3,303 `Entity` write sites plus ~5,955 `Item` sites, as if every write
needed editing. **It does not.** `obj.field = v` and `obj.Property = v` are syntactically identical in
C#, so a field-to-property conversion leaves plain assignments untouched. Measured on `Entity`'s
fields:

| Pattern | Count | Breaks? |
|---|---|---|
| Plain assignment (`e.whoAmI = v`, `e.position = v`) | **1,104** | **no** |
| Struct-field member mutation (`e.position.X = v`, `e.velocity.Y += v`) | **1,438** | **yes** — a property's returned struct cannot be mutated |
| `ref`/`out` on an entity field | **3** | yes |
| Address-of | **0** | — |

So the real figure is **~1,441 sites, not 3,303** — and they are **one mechanical pattern**, which is
precisely what a rewriter is for: `e.position.X = v` becomes
`{ var p = e.position; p.X = v; e.position = p; }`.

**There is also a zero-breakage option**: leave the four `Vector2` fields as fields and convert only
the ten scalar fields. Nothing breaks at all — at the price that position and velocity cannot then be
intercepted, which may be acceptable for a first move since the snapshot already mirrors them.

The acceptance test for any of this is already built and unusually strong: the converted tree must
**compile** and produce a 600-tick trace **byte identical to `oracle/mybase.txt`**. A conversion that
changes no behaviour gives exactly that.

### Open item

The execution session reported `inner`, an `Item`, at `WorldItem.cs:44` as `WorldItem`'s one object
reference. The parser lists 12 instance fields and **`inner` is not among them**. Either it is
declared differently than assumed or the line reference is off; it bears on the layout, so it needs
confirming before the next batch.

## Roslyn rewriter (plans/15): Entity fields to properties

Tool: `tools/rewriter/Rewriter.cs`, built by `tools/rewriter/build.sh`. Modes `report` (default), `stageA`,
`stageB`; `--apply` writes. Refuses to write on any overlapping edit.

**Dry-run counts** (semantic, Roslyn symbol resolution; these supersede the earlier text-grep counts):
plain-assign 5,272; plain-read 29,960; struct-mutate 4,074; struct-method 738 (reads, not mutations);
ref-out-copy 26; struct-mutate-manual 1; address-of 0. The grep counts (1,104 / 1,438 / 3) missed implicit
`this`, compound and `++` assignments, and most receivers, so they are not used.

**Stage A (applied):** 4,134 edits in 17 files. `csc exit=0 errors=0`. 600-tick run byte-identical to
`oracle/mybase.txt` (Kingdom_of_Hoodlums, sandbox md5 af696f24). Idempotent: a second `stageA --apply` reports
`0 edit(s)` and leaves the tree unchanged.

**Stage A fix found by the idempotence run.** The first version wrote the manual `Projectile.cs:24775` edit as
plain `velocity.Y = 0f; velocity.X = 0f;`. A second run treated those as new struct mutations and rewrote them
(2 edits). The manual replacement now uses the same copy-in/copy-out block Stage A emits, so a fresh run and a
second run agree.

**ref/out decisions (26 copy sites, 0 manual).** Copy-in/copy-out is allowed only for callees checked by reading
their bodies: `StepDown`, `StepUp`, `ApplyKnockback`, `Utils.Swap`, `ApplyConveyorBeltMovementToVelocity` (each
reads its ref parameter and touches nothing reached through the owning entity during the call), and
`TrackCollision` (checked by its writes and delegates). Any other `ref`/`out` site on an Entity field is a manual
decision and blocks the write. Count: 0 remaining.

**Stage B (applied):** 14 edits in `server/Terraria/Entity.cs`, one per field: `private T _name = init;` plus
`public T name { get => _name; set => _name = value; }`. Rejects static, const or readonly fields. `csc exit=0
errors=0 warnings=697`. 600-tick run byte-identical to `oracle/mybase.txt`, and to the Stage A run.

**Bug found in the Stage B dry run.** The `Entity.cs` match used `EndsWith("Entity.cs")`, which also matched
`TileEntity.cs` and `LeashedEntity.cs`, and crashed. It now matches the exact file name.

**Tests:** `cargo test --release`: 72 passed, 0 failed. Real saves unchanged: `Kingdom_of_Hoodlums.wld`
36be1e8e59558b175afd4db6303424b8, `a2.plr` f46dbbab3237b4372ebc3bdc4cfbe7dc.

**Not verified:** the fresh-decompile test. The re-run started from the pre-Stage-A copy of `server/`, not from a
new decompile. That shows the rewriter is a fixed point on this tree, not that it reproduces from a clean
decompile. Stated as not run.

**`inner` (WorldItem.cs:44):** `public Item inner { get; private set; }` is an auto-property, so the compiler
generates its backing field. It is not a declared field, which is why the 12-field count excluded it. The
layout's `inner` entry (presence and handle) is correct. The earlier survey's "one reference (Name)" was wrong:
the reference is `inner`. Correction recorded here; the survey text is not rewritten.

## Roslyn rewriter: Stages A and B passed, and my grep estimates were wrong by ~3x

Date: 2026-11-18. Measured by the execution session, read here.

**Stage A** (normalise struct-field mutation): **4,134 edits in 17 files**. `csc exit=0`, 0 errors.
600-tick run **byte identical to `oracle/mybase.txt`**. **Idempotent** — a second run reports 0 edits.

**Stage B** (the 14 `Entity` fields to properties over private backing fields): **14 edits**,
`Entity.cs` only. `csc exit=0`, 0 errors, 697 warnings. Byte identical to `mybase` *and* to the
Stage A run. `cargo test --release` 72 passed. Real saves unchanged.

### My grep estimates were badly wrong, and the tool's numbers supersede them

| Category | My grep | Tool (semantic) |
|---|---|---|
| plain assignment | 1,104 | **5,272** |
| struct mutation | 1,438 | **4,074** |
| `ref`/`out` | 3 | **26** |
| address-of | 0 | 0 |
| plain read | — | 29,960 |
| struct method call (reads) | — | 738 |

About **3× under** across the board, because the greps matched only `position|velocity|oldPosition|
oldVelocity` and only `.X`/`.Y`, missing the other ten fields and other mutation forms. **Method note:
a grep estimate of a syntactic population is a lower bound, not an estimate**, and it should be
labelled as such when quoted. I quoted mine as a reframing of the cost; the reframing survives — one
mechanical pattern rather than mixed hand work — but the magnitude was wrong.

### Two bugs the acceptance criteria caught, which is why they exist

1. **Idempotence caught a real defect.** A manual edit at `Projectile.cs:24775` had been written as
   plain struct assignments rather than the canonical copy-in/copy-out block, so a second run rewrote
   it. Fixed to emit the same form as the rest of Stage A. Without the idempotence requirement this
   would have sat there until someone re-ran the tool.
2. **The dry run caught a wrong match.** The `Entity.cs` pattern also hit `TileEntity.cs` and
   `LeashedEntity.cs`. Now matched by exact file name — caught before anything was applied, which is
   what the report-first mode is for.

### `inner`, resolved

`WorldItem.cs:44`'s `inner` is an **auto-property**, so the compiler generates its backing field and
it is not a declared field. Both records were partly right: the parser was right that it is not a
field, and the session's layout entry is right that `inner` is the object reference. The error was the
original survey's "one reference (`Name`)".

### The one criterion not tested

**Reproduction from a fresh decompile is unverified.** The re-run started from a pre-Stage-A copy of
`server/`, not a new decompile. Idempotence on this tree is proved; re-runnability — which is the
tool's entire justification over prose in `WIRING.md` — is not.

It is testable without re-decompiling: `terraria-reference/decompiled-server` is a **pristine** server
decompile (0 `PortDiag` references). Copy it to scratch — **never modify the reference tree** — run
the rewriter at the copy, and compare edit counts against 4,134 / 14. It will not *build* there, since
it lacks the decompiler fixes and the `PortDiag` wiring, so the criterion is "applies cleanly with
comparable counts", not "compiles".

**Edit count, reconciled (plans/15, fresh-reference test).** The tool's edit count is not the site count. For a
Stage A run, edits = (struct-mutate sites − sites on a manual-edit line) + (ref-out-copy sites) + 2 × (statement
groups with a ref-out copy) + (manual edits). Checked on both trees:
- Reference: 4,085 + 25 + 2×16 + 0 = 4,142 (observed 4,142).
- Ours: (4,074 − 1) + 26 + 2×17 + 1 = 4,134 (observed 4,134). The "−1" is the `Projectile.cs:24775` struct site,
  which the manual edit replaces; the manual edit is the "+1".
The 8-edit gap: the reference has 11 more inline struct sites (the knockback body that ours moved into
`NPC.ApplyKnockback`), and ours has one more ref-out statement (the `ApplyKnockback` call), which costs 1 argument
edit plus 2 insertions. Plus the 1 manual-line difference: 12 − 1 − 3 = 8. Counts depend on the input tree.

## Pre-commit check: one file quarantined for holding a transcribed body

Date: 2026-11-18, reviewing the day's work before committing.

`csharp/server/PortDiag/CopyCost.cs` lines 117–138 are a **verbatim transcription of
`Collision.SolidCollision`'s inner loop** — identical structure and conditions, down to the
decompiler's `num2`. It was written that way so the benchmark could time "the check as C# does it",
which is reasonable engineering and a breach of the standing rule: the decompiled tree is copyrighted
game code, cite method and line, never copy. This project caught four such places before its first
commit; this is the fifth.

**Added to `.gitignore` rather than committed.** The measurement is concluded and its numbers are in
"Step 4 copy cost", so nothing is lost but the ability to re-run it unchanged. If it is ever re-run,
the harness should **call `Collision.SolidCollision`** instead of transcribing it — which is also the
better measurement, since timing a transcription times our copy rather than the game's code.

Checked and clean: `WorldItemSnapshot.cs`, `WorldItemLayout.cs`, `tools/rewriter/Rewriter.cs` (its one
long string literal is the generated `__rw_` replacement block, our own construction, not game
source), `layout.rs`, `snapshot.rs`.

## `Item` dry run: the population is 7x larger than the grep and the work is ~122 edits

Date: 2026-11-18. Report mode only, nothing applied. Report at `reports/item-dry.txt`.

Semantic counts over all `Item` instance fields — **41,260 sites**, against the ~5,955 grep figure in
circulation. **7× under**, not the 3× seen on `Entity`; the grep was a lower bound, as expected, but
by more than expected.

| Category | Count |
|---|---|
| plain assignment | 35,785 |
| plain read | 5,473 |
| **struct mutation** | **0** |
| struct method | 0 |
| address-of | 0 |
| `ref`/`out` copy | **2**, both in one statement (`UI/ItemSlot.cs:954`, `Utils.Swap(ref inv[slot].favorited, ref Main.mouseItem.favorited)`) |

### The conclusion, which is the opposite of the fear

**`Item` has no struct-typed fields, so Stage A's pattern does not occur at all.** Predicted Stage A
edits by the formula: `0 + 2 + 2×1 + 0 = ` **4**. Stage B is one edit per field declaration.

**Verified here with the parser** (the session flagged its own figure as uncounted): `Item` has **118
instance field declarations, 118 declarators** — one field per declaration, 11 properties, 110
methods. So Stage B is ~118 edits in one file.

**Total work: about 122 edits, not thousands.** The 41,260 sites are overwhelmingly plain assignments
and reads, which a field-to-property conversion leaves untouched. That reframes the `WorldItem`
ownership question entirely: `Item` was the dominant term in the cost estimate and it is now the
cheaper half.

### Structure worth knowing

- `Item.cs` itself holds **32,999 sites (80%)**. Outside it: `Player.cs` 2,688, `Recipe.cs` 2,681,
  `UI/ItemSlot.cs` 530, `Main.cs` 420, `UI/ItemSorting.cs` 361, `ContentSamples.cs` 267,
  `ChestUI.cs` 155, `Chest.cs` 105, `WorldGen.cs` 100. **`WorldItem.cs` holds only 23.**
- So **"the world-item path" was the wrong frame**: this population is mostly inventory, crafting and
  the class's own code. A conversion touches the inventory system, not just dropped items.
- `Item` is a class, so properties are structurally sound.

### Caveats recorded rather than smoothed

- The single `ref` site has an **array-element receiver** (`inv[slot]`). The copy-in/copy-out text
  re-evaluates that receiver once, which is exact for a class element — but `Utils.Swap`'s body was
  checked for `Vector2` on `Entity`, and that a `bool` instantiation behaves the same is **reasoning,
  not a test**.
- The rewriter gained `--type <fully-qualified>` (default `Terraria.Entity`), a per-file breakdown,
  and a refusal to run Stage A/B on non-`Entity` types. **Uncommitted.**

## Item conversion (plans/16): Stage A applied, Stage B stopped

**Result.** Stage A applied (4 edits, predicted 4). Stage B not applied: it stopped at a pattern the tool does
not handle. The tree is Entity A+B plus Item A. `csc exit=0 errors=0`. 600-tick run byte-identical to
`oracle/mybase.txt`, which is a regression guard on the paths the oracle runs. Real saves unchanged.
`cargo test --release`: 72 passed.

**Correction to the dry run.** The dry run reported "struct mutation: 0" for `Item`. That was wrong. The tool
classified struct mutations only for fields of type `Vector2` (`StructFieldNames`). `Item` has a `Color`
field, `color`, and one member write through it fails to compile once it is a property:
`server/Terraria/MessageBuffer.cs:3341`, `inner.color.PackedValue = reader.ReadUInt32();` (CS1612). It is the
only compile error from Stage B's attempt, so it is the only Item-typed member write of that shape. Other
`.color.A` writes in the tree (`NPC.cs`, `Projectile.cs`, `Main.cs`, `PlayerDrawLayers.cs`) are on other
types, not `Item`.

**Decision point (not engineered past).** Stage A handles struct-member writes on `Vector2` fields only. Options:
(a) generalise the struct classifier to all value-typed fields, then apply Stage B with a manual decision for
this one site; (b) hand-edit `MessageBuffer.cs:3341` into the copy-in/copy-out form and record it as manual;
(c) hold.

**`Utils.Swap` (closed by reading, not by test).** `Utils.cs:216`: `Swap<T>(ref T t1, ref T t2)` is three
assignments through a temporary. It has no type-specific code, no reflection, and no boxing. For `bool` the
copy-in/copy-out form is exact. It also holds when both receivers are the same object, because each write-back
then carries the same value. The site is `UI/ItemSlot.cs:954`, a UI path the headless oracle does not execute.
So this is reasoning about the body, not a test.

**Formatting.** The first Stage A output put the generated lines at the wrong indentation. Fixed in the tool
(pre-lines are inserted at the start of the statement's line). The tree was regenerated from the pristine
snapshot, so Entity's Stage A output also has the corrected layout.

**Stage B design, now in the tool.** Generalised from `Entity`: the class and file come from the type name.
Static and const fields are skipped (not instance state). Attributes on an instance field stop the run. The
property keeps the field's own access modifier, and a field with none is private. A `readonly` field gets a
readonly backing field and a get-only property. For `Entity` the output is unchanged. Dry run for `Item`:
118 edits, one per field declaration (119 Roslyn symbols, the extra one being `inner`'s compiler backing
field). Not applied.

**Reflection check.** `Item` fields are not read by name. The only field-walking reflection is
`Testing/Cloning/DeepCloning.cs`. It copies every instance field, backing fields included, so values survive.
That harness is not on the oracle's path.

**Files the conversion touches that the oracle is not believed to execute** (not measured by coverage):
`UI/ItemSlot.cs`, `Cinematics/DD2Film.cs`, `Cinematics/DSTFilm.cs`,
`GameContent/Bestiary/UnlockableNPCEntryIcon.cs`, `GameContent/MinecartDiggerHelper.cs`,
`GameContent/PortalHelper.cs`, `WorldGen.cs`, `MessageBuffer.cs`, and `IO/WorldFile.cs` (save/load paths the
run may or may not exercise).

## `Item` conversion: Stage A applied, Stage B blocked by a classifier blind spot

Date: 2026-11-18.

**Stage A applied and verified**: predicted 4, dry run 4, applied 4. Tree is `Entity` A+B plus `Item`
A — `csc exit=0`, 600-tick run **byte identical to `oracle/mybase.txt`**, 72 cargo tests, real saves
unchanged.

**Stage B blocked, and the reason is a tool bug the session found and reported rather than patched
around.** The dry run said `Item` had **0 struct mutations**; that was wrong. **The classifier only
recognised `Vector2` fields**, and `Item` has a `Color` field — `color`, `Item.cs:191`, its only
struct field. Stage B's compile then failed on the one write through it:
`MessageBuffer.cs:3341`, `inner.color.PackedValue = reader.ReadUInt32();` → `CS1612`. Stage A's shape
does not cover it, so the session stopped instead of extending the classifier mid-batch.

Also found and fixed: the first Stage A output had wrong indentation. The tree was regenerated from
the pristine snapshot, `Entity`'s Stage A output changed with it, and the 600-tick oracle is **still
identical** — which is the regeneration being validated, not just the fix.

**`Utils.Swap` closed by reading**: `Utils.cs:216`, `Swap<T>(ref T, ref T)` is three assignments
through a temporary with no type-specific code, reflection or boxing, so the copy-in/copy-out form is
exact for `bool`, including when both receivers are the same object. Reasoning from the body, not a
test, on a path the oracle does not run — recorded as such.

### Correction to the "oracle does not execute" list

The session listed nine files. Two need amending, and the distinction matters because the list is the
statement of what this batch did **not** verify:

- **`WorldGen.cs` is executed during the recorded ticks.** Our own log establishes the chain
  `PickTile` → `WorldGen.KillTile(fail: true)` → grass becomes dirt, measured at tick 151 and the
  break at 181. Remove it from the list.
- **`IO/WorldFile.cs` is executed, but at world load — outside the hashed window.** So it is correct
  that the baseline does not cover it; "not executed" is the wrong reason. Worth stating precisely,
  because "runs before tick 0" and "never runs" have different consequences for anything that reads
  or writes `Item` state during load.

The rest stand, and `MessageBuffer.cs` in particular is genuinely unexercised on a dedicated server
with no clients connected — which is also exactly where the one blocking site lives.

### Decision: generalise the classifier (option a)

Not the hand edit alone. The blind spot is the finding: **the classifier recognised one struct type
out of all value types**, and `Color`, `Rectangle`, `Point` and friends are common in this codebase,
so the same silent miss waits in every future type. A dry run that confidently reports 0 and is wrong
costs more than the site it missed.

`Entity` is unaffected — its only struct field is `Vector2`, and `int`/`bool`/`byte` have no mutable
members — but that is luck, not design.

The generalised classifier should handle `MessageBuffer.cs:3341` with the **existing** Stage A shape,
since `inner.color.PackedValue = v` becomes `var c = inner.color; c.PackedValue = v; inner.color = c;`
— the same read-modify-write as a `Vector2`. No new shape needed.

## Item conversion (plans/16): completed

Supersedes the stop recorded above. The struct classifier now covers every struct-typed field, not only `Vector2`.
The earlier "struct mutation: 0" for `Item` was wrong, and the tool's own classifier caused it.

**Classifier.** `StructFieldNames` is now every field of a struct type (`Vector2`, `Color`, `Rectangle`, `Point`,
...), excluding primitives, enums and `Nullable<T>`, which have no mutable members. **Entity re-dry-run:** the
category counts and every struct/ref site line match the baseline (40,017 sites; struct-mutate 4,074; struct-method
738; ref-out 26; manual 1). Nothing new on `Entity`.

**Stage B idempotence defect, found and fixed.** Stage B had never been run twice. A second run would have seen
the backing fields it wrote as new instance fields. Added a guard: a private `_name` field with a property `name`
that uses it is skipped. Verified below (second runs report 0).

**Predicted vs actual, from pristine:**

| Step | Predicted | Actual |
|---|---|---|
| Entity Stage A | 4,134 | 4,134 |
| Entity Stage B | 14 | 14 |
| Entity Stage A rerun | 0 | 0 |
| Entity Stage B rerun | 0 | 0 |
| Item Stage A (4 ref + 1 struct, `MessageBuffer.cs:3341`) | 5 | 5 |
| Item Stage A rerun | 0 | 0 |
| Item Stage B dry run | 118 | 118 |
| Item Stage B apply | 118 | 118 |
| Item Stage B rerun | 0 | 0 |

**Compile.** `csc exit=0 errors=0 warnings=697`, from the regenerated tree.

**Baseline, labelled as a partial guard.** 600-tick run byte-identical to `oracle/mybase.txt`. This covers only
the paths the oracle executes. It is not evidence for `Item`'s inventory, crafting or UI paths.

**Other checks.** `cargo test --release`: 72 passed. Real saves unchanged: world
`36be1e8e59558b175afd4db6303424b8`, player `f46dbbab3237b4372ebc3bdc4cfbe7dc`.

**Compile as the check for this transformation.** 41,258 of 41,260 original `Item` sites are plain field
assignments or reads, where `obj.field` and `obj.Property` are the same C#. The compiler is therefore strong
evidence for them. The one struct write (`MessageBuffer.cs:3341`) is exactly the kind the compiler would have
rejected, and it was the only such site.

**`Utils.Swap` (closed by reading).** `Utils.cs:216`: `Swap<T>(ref T t1, ref T t2)` is three assignments through a
temporary, with no type-specific code, reflection, or boxing. For `bool` the copy-in/copy-out form is exact, also
when both receivers are the same object. Reasoned from the body; not tested. Site: `UI/ItemSlot.cs:954`.

**Reflection.** `Item` fields are not read by name. `Testing/Cloning/DeepCloning.cs` walks every instance field,
backing fields included, so values survive. It is not on the oracle's path.

**Files the conversion touches that the oracle does not verify.** Not measured by coverage:
- `UI/ItemSlot.cs`: the oracle does not execute it.
- `MessageBuffer.cs`: a dedicated server with no clients never runs this path, so the compiler is the only check.
- `Cinematics/DD2Film.cs`, `Cinematics/DSTFilm.cs`, `GameContent/Bestiary/UnlockableNPCEntryIcon.cs`,
  `GameContent/MinecartDiggerHelper.cs`, `GameContent/PortalHelper.cs`: not believed executed.

Corrections to the earlier list:
- `WorldGen.cs` **is** executed during the recorded ticks (`PickTile` calls `WorldGen.KillTile(fail: true)`, measured
  at tick 151 with the break at 181). Removed from the list.
- `IO/WorldFile.cs` **is** executed, but at world load, before tick 0, so it is outside the hashed window. An
  item-state change there is not covered by the baseline.

## `Item` conversion complete, and the last risk class checked

Date: 2026-11-18.

Classifier generalised to every struct-typed field. **The `Entity` dry run after the fix is identical
to baseline** — 40,017 sites, struct-mutate 4,074, struct-method 738, ref-out 26, manual 1, every
struct and ref line matching. Nothing new on `Entity`, which confirms it was unaffected rather than
merely assumed to be.

Predicted against actual, all from the pristine snapshot:

| | predicted / actual |
|---|---|
| `Entity` Stage A | 4,134 / 4,134 |
| `Entity` Stage B | 14 / 14 |
| `Item` Stage A | **5** / 5 (4 ref + the struct site the classifier now sees) |
| `Item` Stage B | 118 / 118 |
| all four reruns | 0 / 0 |

`csc exit=0`, 0 errors. 600-tick run byte identical to `oracle/mybase.txt` — **a partial guard**, over
the paths the oracle runs, not `Item`'s inventory, crafting or UI. 72 cargo tests. Saves unchanged.

### The second idempotence defect, and a gap in my own review

**Stage B had never been run twice.** A second run would have converted its own backing fields —
`_width` becoming `__width` behind a property reading `_width` — a quiet corruption that only shows up
the next time anyone re-applies the tool, which is exactly when nobody is watching. Fixed with a guard
that skips a private `_name` field backed by a property `name` that uses it; the unchanged 118 count
shows the guard skipped no real field.

**That should have been caught in review of `plans/15`.** Its report claimed idempotence in the Stage
A paragraph only, and I accepted it as covering both stages. The acceptance criterion existed; I did
not check which stage it had been applied to.

### The last risk class for a field-to-property conversion: field-name reflection

Checked here. A conversion renames the storage, so anything matching **field names** at runtime could
break. Result: **nothing on a game path touches the converted fields.**

- All field reflection outside `Testing/` is over **static** members of ID classes —
  `Lang.cs:487`/`:572` (`IdClass`, `ItemID`), `ID/SoundID.cs:1238`, each with
  `BindingFlags.Static | BindingFlags.Public`. The conversion touched **instance** fields, so there is
  no overlap.
- `Graphics/GraphicsUtils.cs:9` reflects into XNA's `SpriteBatch`, not our types.
- Instance-field reflection exists only in `Testing/Cloning/` (`DeepCloning.cs`,
  `DeepCloneCodegen.cs`, `LoggingILGenerator.cs`), which the session identified: it walks every
  instance field including backing fields and copies **values**, so names do not matter. Off the
  oracle's path regardless.

### Still unverified, and why

On paths the oracle does not run: `UI/ItemSlot.cs`; `MessageBuffer.cs`, where a dedicated server with
no clients means **the compiler is the only check that will ever run** over the struct site at
`:3341`; `Cinematics/DD2Film.cs` and `DSTFilm.cs`; `GameContent/Bestiary/UnlockableNPCEntryIcon.cs`,
`MinecartDiggerHelper.cs`, `PortalHelper.cs`. `WorldFile.cs` runs at load, before tick 0, so outside
the hashed window.

**Why the compiler legitimately carries this batch**: 41,258 of `Item`'s 41,260 original sites are
plain assignments and reads, where `obj.field` and `obj.Property` are identical C#. The one struct
write is precisely the kind `csc` rejects, and it was the only one. That reasoning does not generalise
to other refactors and is recorded here so nobody borrows it for one.

## UnifiedRandom and Liquid kickoff (2026-11-19)

Baseline before edits: 72 Rust tests, server build clean (697 existing warnings), and two 600-tick traces
byte-identical to each other and `oracle/mybase.txt`. Real world/player MD5 remained
`36be1e8e59558b175afd4db6303424b8` / `f46dbbab3237b4372ebc3bdc4cfbe7dc`.

ABI bumped to 2. `UnifiedRandom` now covers every constructor and public operation. The boundary sweep made
1,876 calls across seven seeds including integer limits, the large-range path, peek, bytes, reseed and invalid
arguments; invalid calls made no native draw. The 600-tick run made about 6.5M operations with zero per-call
mismatches. Shadow and `RUST_LIVE=1` traces both matched the baseline byte-for-byte.

Liquid uses a packed 7×3 region and ordered commands. The first real shadow run found ten instances of one
bug: Rust admitted the left third tile into a seven-wide average when the right third tile was empty, whereas
C# falls back to five-wide. After correcting the paired expansion rule: five synthetic ABI cases and 344
in-world transitions, zero mismatches. Shadow and Rust-live traces matched each other and the pre-port baseline.
Rust has 85 passing release tests. Server and client compile with zero errors (697/698 existing warnings).

## Automatic visible liquid demonstration (2026-11-19)

Added `tools/run-liquid-demo.sh` and the opt-in client `LiquidDemo`. Each run copies the sandbox saves, enters
`Kingdom_of_Hoodlums` automatically, builds a five-lane daylight arena and captures setup, water, lava, honey,
shimmer, water/lava and restored PNGs. It runs C# shadow first and Rust-live second, compares semantic phase
state, records the whole-client oracle, restores the arena/scheduler in memory and verifies source sandbox and
normal save hashes.

The test did useful work before it passed. Per-entry tiles and kill/delay values were exact, but the first live
run ended with 19–38 extra liquid units and 1,676 extra entry calls. Three boundary effects were missing:

- the wide levelling branches enqueue neighbors in two ordered batches;
- `AddWater` acceptance depends on `checkingLiquid` and the tile state at the mutation point, not the final
  packed region;
- `AddWater` clears `skipLiquid`, after which the falling branch sets it again;
- the three-cell 254 average conditionally consumes `WorldGen.genRand.Next(30)`.

Rust now carries `checkingLiquid`, emits only accepted ordered queue additions, defers the RNG draw to the
game-owned generator, and the bridge restores the final skip state after queue insertion. Shadow records the
accepted C# additions and compares their order, so this class of disparity is no longer invisible.

The phase trace deliberately excludes `frameX`/`frameY` and elapsed draw time. Independent client loads vary
those presentation values even when liquid type, amount, active/checking/skip state and merge tiles are exact;
raw traces and their diff remain in the report rather than being called gameplay failures.

Rewriter `unified-random` and `liquid` modes report zero edits on second application in both trees. The final
automatic run in `reports/liquid-demo-20261119-120859` passed both arms: each made 17,990 liquid bridge calls
with zero mismatches, all seven semantic phase states matched, all 14 expected PNGs were nonempty, and source
sandbox plus normal-save hashes remained unchanged. The normalized whole-client oracle still differs because
uncontrolled presentation/draw RNG is outside this liquid test; that diagnostic difference is retained in the
report and does not replace the deterministic liquid phase comparison.

## Native tile shadow and first native collision reader (2026-11-19)

The implementation census corrected `plans/13`: this build has nine `Tile` fields and 14 packed data bytes,
not seven/12. The 8401×2401 array requires a 322,732,816-byte native mirror at 16 bytes per slot. The semantic
rewriter found 13,458 field accesses, 2,996 writes and 377 `Tile[,]` element replacements per tree. Only two
unsafe snapshot address sites and one `ref` type swap blocked property conversion. Alias bindings preserve a
single `Tile` object stored in multiple cells; cloned tiles deliberately start unbound.

The first rewriter run exposed a recipe defect: it replaced the snapshot record declaration but not both raw
copy bodies. The compiler rejected the remaining address-of-property expressions. No gameplay build was
produced. The recipe now replaces the three syntax nodes atomically and treats either raw address marker as a
partial transformation. Both `tile-grid` and `solid-collision` report zero edits on their second application in
the server and host trees.

With C# still authoritative, Rust allocated the full mirror and hashed the oracle rectangle every tick. An
all-nine-field known-value test plus restoration and 600 ticks produced 602 comparisons with zero mismatches.
The default property/assignment path, the mirror path, and the stored baseline were byte-identical.

After that prerequisite passed, the three-argument `Collision.SolidCollision` became the first native reader.
Rust reads the mirror directly and owns a one-time copy of `tileSolid`/`tileSolidTop`. Six synthetic cases cover
full overlap, exact edge contact, upper/lower half-brick, actuated tiles and solid-top exclusion. Together with
829 in-world calls, both shadow and live runs made 835 calls with zero mismatches. Their 600-tick traces match
each other and `oracle/mybase.txt` byte-for-byte. Rust has 90 passing release tests; server/client build with
zero errors (697/698 existing warnings); sandbox and normal-save hashes are unchanged. Evidence:
`reports/tile-grid-shadow-20261119/REPORT.md`.

Boundary: C# still owns `Main.tile` and reads its backing fields; native storage is a write-through shadow.
Only the three-argument overload is Rust-authoritative. The four-argument platform-aware overload is next.

### Client regression exposed a nondeterministic demo input

The first post-tile-grid liquid demo failed phase equality despite zero Liquid, tile-grid and collision
mismatches. The first difference appeared in honey/shimmer distribution; shadow made 18,522 entry calls while
live made 17,990. This was not a Rust collision discrepancy: the demo's three-cell 254-to-255 rounding still
drew from `Main.rand`, which the client draw loop consumes at a timing-dependent rate. The previous passing
two-pass demo had therefore compared equal by chance.

For `LIQUID_DEMO=1` only, that single rounding call now uses a dedicated `UnifiedRandom(0x51A7E)` reset at
arena setup. Normal server/client gameplay still calls `WorldGen.genRand.Next(30)`. The rerun at
`reports/liquid-demo-20261119-123954` passed: both arms made 17,990 liquid calls, all seven semantic phases
matched, all 14 screenshots were present, the arena restored, and source/normal saves were unchanged. The
final server shadow and Rust-live traces after this harness correction remain byte-identical to the baseline.

## Platform-aware `SolidCollision` (2026-11-19)

ABI 4 adds a separate immutable platform classification table, the runtime platform frame width, and
`trs_solid_collision_with_top`. The four-argument body is preserved as `SolidCollisionWithTopCSharp`; shadow
compares each call and live mode returns Rust. The native predicate follows the decompile exactly: ordinary
solid tiles remain valid, non-platform solid-top tiles require `frameY == 0`, and platforms accept frame
quotients 0–7, 12–16, or 25–26. Active, actuated, half-brick, strict-edge and bounds behavior stays shared
with the first overload.

The rewriter transforms both overloads independently, rejects either partial bridge/reference pair, and is a
zero-edit fixed point in both private trees. Rust has 92 passing release tests. Server and client compile with
zero errors (697/698 existing warnings). The deterministic sweep made six base and 12 top-surface calls; the
600-tick shadow and live runs each reported 835 base calls, 12 top-surface calls and zero mismatches. Default,
shadow and live traces are byte-identical to `oracle/mybase.txt`, and save hashes are unchanged. Evidence is
under `reports/platform-solid-collision-20261119/`.

The first liquid regression rerun had zero bridge mismatches but different later phase hashes: world-load
liquid entries were still present in the global scheduler, and their count varied with client startup timing.
The demo now snapshots then clears both queues and resets scheduler counters before building the arena; restore
puts the complete original state back. The final run at `reports/liquid-demo-20261119-144348` passed with
17,990 calls in each arm, identical phases, zero mismatches, all screenshots present, exact restoration and
unchanged source/normal saves. This is a harness isolation change; gameplay scheduling is untouched.

## Native `SolidTiles` and `SolidFullTiles` (2026-11-19)

ABI 5 adds `trs_solid_tiles` and `trs_solid_full_tiles`, both reading the existing native tile mirror and
immutable solid-rule tables. The integer-region reader preserves inclusive endpoints, reversed empty ranges,
world-edge rejection, null-cell termination, active/actuated checks, ordinary solids and the optional
solid-top `frameY == 0` rule. The full-tile reader preserves position-to-tile conversion and clamping, and
rejects null, inactive, actuated, half-brick, sloped and solid-top cells. The `Vector2` and versatile helpers
remain thin C# adapters.

The `solid-tiles` rewriter preserves the three core bodies as private C# references and installs independent
base, top-surface and full-tile comparison paths. Its first dry run exposed stale Roslyn node identities while
rewriting multiple overloads; the process stopped before changing either private tree. Resolving each later
method from the current member list fixed the recipe. It then applied once and reported zero edits on the
second server and host passes.

The deterministic server sweep made 8 base, 5 top-surface and 10 full-tile calls with zero mismatches. This is
the nonzero acceptance coverage: the ordinary 600-tick server path and the isolated liquid demo naturally made
zero calls to all three readers. Default, shadow and Rust-live server traces are byte-identical to each other
and `oracle/mybase.txt`. Rust has 96 passing release tests; server/client compile with zero errors (697/698
existing warnings). The liquid regression at `reports/liquid-demo-20261119-150335` passed with 17,990 entry
calls per arm, matching phase states, zero mismatches, exact restoration and unchanged source/normal saves.
All final save hashes are unchanged. Evidence: `reports/solid-tiles-20261119/REPORT.md`.

The next collision slice is `EmptyTile` and the related point-solidity readers. Rendering, SDL3, threading,
WebAssembly, the liquid scheduler and entity ownership remain outside this boundary.

## Complete liquid decisions (2026-11-19)

ABI 6 moves scheduler ranges/counters, panic and stuck decisions, queue admission, deletion thresholds,
merge selection and world-load `SettleWaterAt` into Rust. `Main.tile`, fixed queue arrays, WorldGen tile
mutations, framing, sounds, progress, saves and network sends stay host services. `ReInit`, `StartPanic`,
`UpdateLiquid`, `AddWater`, `DelWater`, merge selection and fast settlement all retain independent private
C# bodies for transactional shadow comparison.

Rust has 105 passing release tests. Both C# targets compile with zero errors (697/698 existing warnings).
The real 600-tick world-load shadow run made 20 quick-settlement, 349 entry, 1,477 scheduler and 21 deletion
calls with zero mismatches; live made 20/349/1,128/21, also with zero mismatches. Tile-mirror comparison made
602 checks with zero mismatches. Both traces match each other and `oracle/mybase.txt` byte-for-byte, and the
sandbox world hash remained unchanged. The `liquid-complete` rewriter builds and is a zero-edit fixed point
in both current private trees.

Rust-live now has a resumable native tile-mirror pump that returns transactional tile deltas and ordered
commands. Capacity failure rolls back its cursor, entry slice, and complete tile journal. Multi-entry pumping
is enabled and stops only when ordered host work or a skipped-entry boundary requires a checkpoint. During
brand-new world generation, C# evaluates the dungeon predicate as an allowed host service and Rust applies
the result transactionally.

The remaining client disparity was in the test clock, not the liquid transition: Terraria's WorldGen outer
trigger continued incrementing `skipCount` while screenshot completion was draw-driven. The lab now holds
that ambient trigger and advances exactly one scheduler step per controlled demo tick. It records active and
buffer counts, wet/skip counters, complete queue hashes and arena tile hashes before and after every step.

Final evidence is `reports/liquid-demo-20261119-162316/REPORT.md`: all seven phase states and all 4,800
scheduler records are byte-identical. Shadow made 18,015 independent entry comparisons with zero mismatches;
live made 21,967 entry transitions through 19,820 pump crossings, including 194 multi-entry batches, with
zero mismatches. Screenshots, exact restoration and all save hashes pass. On the headless live run, 32 of 33
pump crossings were multi-entry and the 600-tick trace remained byte-identical to `oracle/mybase.txt`.
The whole-client render oracle remains a preserved diagnostic difference because draw RNG is not a liquid
clock; it is not substituted for the exact controlled liquid event trace.

## Native `Collision.EmptyTile` (2026-11-19)

ABI 7 moves the complete `Collision.EmptyTile(int, int, bool)` decision into Rust. The native tile mirror
supplies active state; two 20-byte packed arrays supply every player and NPC rectangle plus the exact flags
used by the C# filters. Buffers are stack allocated. C# storage and the private reference body remain in place,
with Rust authoritative only under `RUST_LIVE=1`.

The first shadow run caught a boundary error before tick zero: C# packed player active, dead and ghost as
three bytes while Rust initially treated them as bits in one byte. Dead and ghost players therefore looked
live. The failed run remains in `reports/run-server-306041.log`. Aligning the Rust record with the packed
layout closed both mismatches.

Final server evidence: 107 Rust tests pass; server/client builds have zero errors (697/698 existing warnings);
the targeted sweep made 12 restored tile/player/NPC calls and the normal 600-tick path made another 27, for
39 calls with zero mismatches. Default, `EMPTY_TILE_SHADOW=1`, and Rust-live traces are byte-identical to
`oracle/mybase.txt`. Both rewriter trees report zero edits on the second application. The visible liquid
regression at `reports/liquid-demo-20261119-171742/REPORT.md` passed with identical phase and scheduler traces,
exact restoration and unchanged source/normal saves. `IsWorldPointSolid` is next.

## Native `Collision.IsWorldPointSolid` (2026-11-19)

ABI 8 adds `trs_is_world_point_solid`, reusing the write-through tile mirror plus the immutable solid and
platform tables. Rust now owns point-to-tile conversion, the one-tile world margin, null/activity/actuation
and solid filtering, the optional platform/type-380 exclusion, full blocks, half bricks and all four slopes.
The C# body remains private and authoritative outside `RUST_LIVE=1`.

Two validation failures improved the final gate. `reports/run-server-319226.log` showed that adding
`15.999f` to a large world coordinate rounded onto the adjacent tile; the sweep now uses a representable
inner point. `reports/run-server-320950.log` showed Rust rejecting platform calls because `TileID.Count`
equals the rule-array length even though valid IDs stop at `Count - 1`; the validation boundary is now
covered by a unit test. Neither failure changed saves.

Final evidence: 111 Rust release tests pass; server/client compile with zero errors (697/698 existing
warnings); the restored sweep makes 25 calls with zero mismatches. Default, shadow and Rust-live 600-tick
traces are byte-identical to `oracle/mybase.txt`, and both rewriter trees are zero-edit fixed points. The
liquid regression at `reports/liquid-demo-20261119-173617/REPORT.md` passed with identical phase and 4,800
scheduler states, exact restoration, and unchanged source sandbox plus normal saves. Coordinate-based
`WorldGen.SolidTile*` predicates are next.

## Native `WorldGen.SolidTile*` predicates (2026-11-19)

ABI 9 adds a single native dispatcher for all ten coordinate-based `SolidTile*` decisions and adds
`Main.tileNoAttach` to the immutable native rule surface. Rust reproduces each method's distinct null and
world-boundary convention together with doors, actuation, solid-top classification, half bricks, directional
slopes, platform top-frame ranges and type 380. Object-taking overloads remain C#; `Point` overloads flow
through the migrated integer entry points.

The deterministic sweep made 99 restored calls with every predicate nonzero and zero mismatches. The normal
600-tick server path plus sweep reported 118,672 `SolidTile`, 14 `SolidTile2`, 2,721 `SolidTile3`, 2,743
`SolidTileNoPlatforms`, 6 `SolidTileNoAttach`, 17 bottom-slope, 8 platform-frame, 12 top-slope and 10 calls
for each horizontal-slope predicate, all with zero mismatches. Default, shadow and Rust-live traces remain
byte-identical to `oracle/mybase.txt`; the normal world hash remains unchanged.

Rust has 115 passing release tests and both C# targets compile with zero errors (697/698 existing warnings).
The rewriter applied all ten bodies once and is a zero-edit fixed point in both trees. The visible client
regression at `reports/liquid-demo-20261119-175440/REPORT.md` passed with identical controlled liquid states,
exact restoration and unchanged source/normal saves; each arm naturally made over 240,000 `SolidTile` calls
with zero mismatches. `Collision.CanHit` and line-of-sight readers are next.

## Native `Collision.CanHit` and `CanHitLine` (2026-11-19)

ABI 10 moves the two pure tile-grid traversal cores into Rust. The Point-based `CanHit` body retains its
paired full-neighbor guard and center-tile rules; `CanHitLine` retains its independent single-precision DDA
and three-wide blocking samples. Entity and Vector adapters remain C#. Callback-driven `CanHitWithCheck`
and list/output-driven `HitLine` remain explicit later boundaries rather than being approximated.

Final evidence: 119 Rust release tests pass; server/client builds have zero errors (697/698 existing
warnings); both private trees are zero-edit rewriter fixed points. The restored sweep made 11 `CanHit` and
10 `CanHitLine` calls. The normal shadow and live server paths each made 1,670 and 20,173 calls respectively,
all with zero mismatches. Default, shadow and Rust-live 600-tick traces are byte-identical to
`oracle/mybase.txt`, and all save hashes are unchanged. The visible native-grid regression at
`reports/liquid-demo-20261119-191738/REPORT.md` passed with identical phase and scheduler states, exact
restoration, and unchanged saves. Raw evidence is in `reports/can-hit-20261119/`.

## Native `HitLine` and wall-line readers (2026-11-19)

ABI 11 adds packed ignored-point input and complete boolean/coordinate output for `HitLine`, plus native
specific-wall and exposed-wall traversals for `AnyWallOfTypeOnLine` and `HitLineWall`. The latter copies
`Main.wallHouse` once and reproduces the eight-neighbor enclosure rule. Three original C# bodies remain as
private references, and both rewriter targets are zero-edit fixed points.

Final evidence: 121 Rust release tests pass; server/client builds have zero errors (697/698 existing warnings).
The restored sweep made 5/3/3 calls with zero mismatches. Shadow and Rust-live 600-tick traces are identical
to `oracle/mybase.txt`, and saves are unchanged. The visible regression at
`reports/liquid-demo-20261119-193015/REPORT.md` passed, but made zero natural calls to these Smart Cursor and
laser-oriented methods; behavioral acceptance therefore remains the targeted in-engine sweep. The next
slice is arbitrary-delegate `CanHitWithCheck`, using a callback tape/resumable interface rather than
hard-coding Terraria's current delegate names.

## Native `Collision.CanHitWithCheck` (2026-11-19)

ABI 12 adds ordered callback-tape replay for the seven-argument Vector2 core. The managed callback executes
once through the preserved C# traversal; Rust independently verifies every coordinate and outcome, including
a callback that throws and is caught by the original method. Missing, extra, or reordered records fail with
a dedicated status and cannot become authoritative.

Final evidence: 122 Rust release tests pass, both C# builds have zero errors, and both rewriter targets are
fixed points. The sweep made four calls covering true, false, thrown, and solid-short-circuit paths with zero
mismatches. Shadow/live traces equal `oracle/mybase.txt`, saves are unchanged, and the ABI 12 client regression
at `reports/liquid-demo-20261119-194417/REPORT.md` passed. These scenarios made no natural calls, so coverage
is explicitly targeted. A future reference-free live path needs a resumable callback pump for mutating delegates.

## Native wall substep helpers (2026-11-19)

ABI 13 exposes the two direct wall-cell decisions already used inside the ABI 11 line walkers:
`HitWallSubstep` and `HitSpecificWallSubstep`. The bridge gives each its own call and mismatch counters and
returns Rust only in live mode after success. `HitWallSubstep` reuses the copied wall-house rules and native
solid tables for the exposed/enclosed decision.

The rewriter additionally retargets `AnyWallOfTypeOnLineCSharp` and `HitLineWallCSharp` to the new private
C# helper names. This prevents the preserved reference line walkers from reaching the public Rust wrapper.
Both private trees reached a zero-edit fixed point on the second application.

Final server evidence: 122 Rust release tests pass; both C# targets build with zero errors (697/698 existing
warnings); the restored sweep makes four general-wall and two specific-wall calls with zero mismatches.
Shadow and Rust-live 600-tick traces equal each other and `oracle/mybase.txt`, and save hashes are unchanged.
The visible tile-grid regression at `reports/liquid-demo-20261119-195602/REPORT.md` also passes with exact
controlled-state equality and restoration. Evidence is in `reports/wall-substeps-20261119/`. The
liquid-contact collision readers are next.

## Native liquid-contact collision readers (2026-11-20)

ABI 14 moves `WetCollision`, `LavaCollision`, `DrownCollision`, `GetWaterLine`, and
`GetWaterLineIterate` decisions into Rust. `WetCollision` treats `Collision.honey` and
`Collision.shimmer` as explicit outputs. Point overloads remain C# adapters, and the movement-changing
`WaterCollision` remains for the next batch.

The water-line bridge probes Rust before its private C# reference executes. This matters because the original
body creates missing tile objects: Rust sees the original null state independently, while C# retains the
storage-side compatibility mutation. Both rewriter targets apply once and reach zero edits on the second run.

Final server evidence: 127 Rust release tests pass; both C# targets build with zero errors (697/698 existing
warnings). The restored laboratory makes 5/3/6/3/1 calls across wet, lava, drowning, water-line, and iterative
water-line readers with zero mismatches. Each shadow/live 600-tick run naturally makes 12,691 wet, 12,665
lava, and 2,614 drowning calls with zero mismatches. Default, shadow, and live traces equal
`oracle/mybase.txt`, and sandbox plus normal-save hashes are unchanged. Raw evidence is in
`reports/liquid-contact-20261120/`.

The first visible attempt (`reports/liquid-demo-20261120-082007/`) never entered a world: shadow exited with
code 2 and live reached its bounded menu timeout, with zero gameplay calls and unchanged saves. The rerun
used the oracle's supported shorter menu warmup and passed at `reports/liquid-demo-20261120-082345/REPORT.md`.
Its shadow/live arms made 13,602/12,540 wet, 13,411/12,371 lava, and 6,330/7,894 drowning calls respectively,
all with zero mismatches; controlled liquid states, restoration, source saves, and normal saves also passed.

## Native `Collision.WaterCollision` (2026-11-20)

ABI 15 moves the liquid-surface movement reader into Rust. The returned velocity preserves Terraria's
integer `liquid / 32 * 2 + 2` surface depth, strict edges, topmost-liquid requirement, fall-through and
lava-walk gates, and the original unused `fall2` parameter. Honey and shimmer remain walkable surfaces.

Final server evidence: 130 Rust release tests pass; both C# targets compile with zero errors (697/698 existing
warnings); both rewriter targets are fixed points. The restored sweep makes 11 calls with zero mismatches.
Default, shadow, and Rust-live 600-tick traces equal `oracle/mybase.txt`, and sandbox plus normal-save hashes
are unchanged. Raw evidence is in `reports/water-collision-20261120/`.

The visible two-pass regression at `reports/liquid-demo-20261120-083515/REPORT.md` passes with identical
controlled liquid states, exact restoration, and unchanged saves. It makes zero natural `WaterCollision`
calls because the scripted player never enters liquid, so it is recorded as regression evidence rather than
behavioral coverage; the restored 11-case server laboratory supplies that coverage.

## Native solid movement collision (2026-11-20)

ABI 16 moves `TileCollision`, `noSlopeCollision`, `SlopeCollision`, and `WalkDownSlope` into Rust, including
closed-door rules and all shared collision flags. The independent C# slope reference calls the private C#
tile body, preventing nested Rust-live calls from contaminating its result.

The first shadow pass found an equal-height slope-selection error; the targeted no-slope laboratory then
found the preserved `+0.01f` ceiling epsilon. After correction, 133 Rust tests pass, both C# targets build
with zero errors, both rewriters are fixed points, and the final shadow/live runs make 17,488 tile, 2
no-slope, 17,404 slope, and 4,877 walk calls with zero mismatches. Both traces equal `oracle/mybase.txt`.
Evidence is in `reports/movement-collision-20261120/`.

## Native collision composition and search helpers (2026-11-20)

ABI 17 moves tile-contact construction, stepped tile collision, bottom-center resizing, clear-spot testing,
collision-tile list construction, and direction selection into Rust. Native code composes ABI 16 collision
cores internally and returns transactional packed contact/point arrays plus final shared collision flags.

The atomic rewrite preserves all six C# bodies and retargets nested calls to private C# references. Both
private trees reach zero-edit fixed points. The restored 11x11 lab covers all contact sides, four directions,
step boundaries, and resize success/failure, then restores tiles and flags.

Final evidence: 137 Rust tests pass; both builds have zero errors; shadow/live each report
7,761/3/3/1,200/32/1 calls with zero mismatches. Default, shadow, live, and baseline traces are identical,
and saves are unchanged. The visible regression at `reports/liquid-demo-20261120-091948/REPORT.md` passes.
Evidence is in `reports/collision-search-20261120/`.

## Native Any/Advanced collision readers (2026-11-20)

ABI 18 moves both Any collision variants and Advanced collision to Rust. Caller tables are packed per call.
Advanced probes native state before its private C# reference, so C# null-neighbor initialization cannot
contaminate the independent decision while still retaining the host storage side effect.

Final evidence: 141 Rust tests pass; both C# builds have zero errors; both rewrite targets are fixed points.
The restored lab makes 7/8/11 calls with zero mismatches and restores all state. Default, shadow, live, and
baseline traces are identical, and saves are unchanged. The visible regression at
`reports/liquid-demo-20261120-094837/REPORT.md` passes but makes zero natural calls. Evidence is in
`reports/any-advanced-collision-20261120/`.

## Rust-owned tile grid (2026-11-20)

ABI 22 makes the native tile records authoritative in opt-in live modes. The implementation preserves null
slots, detached clones, stale references after replacement, and shared-reference aliases. Rust mutation is
centralized and alias-aware; a transactional ordered journal reconciles native field and presence changes
back into managed compatibility handles.

Final server evidence: 152 Rust tests pass; both C# builds have zero errors; both ownership rewrite targets
are fixed points. The managed sweep reports 6 native reads, 8 host writes, 4 Rust writes, one alias bind,
one alias unbind, and seven journal drains with zero mismatches. Default, shadow, tile-live, Rust-live, and
`oracle/mybase.txt` 600-tick traces are byte-identical, and save hashes are unchanged. Evidence is in
`reports/tile-grid-owner-20261120/`.

The post-ownership visible collision course passes at `reports/collision-demo-20261120-111006/` with 3,072
calls per arm and zero mismatches. The complete liquid/native-grid regression passes at
`reports/liquid-demo-20261120-112648/`; shadow/live phase hashes and all 2,400 ordered scheduler states match,
18,015/21,967 liquid calls have zero mismatches, restoration is exact, and canonical saves are unchanged.

## Projectile ownership started (2026-11-20)

ABI 23 now defines the bulk native projectile store and lifecycle laboratory. Six focused Rust tests pass,
both C# targets build with zero errors, and the first 30-tick shadow run compares 30,030 packed slots plus
the static immunity table with zero mismatches. Oldest-slot, generated-key allocation, lookup, and `ClearAll`
all have nonzero synthetic coverage and restore native state transactionally. The trace matches the prior
smoke trace and the world hash is unchanged. This is checkpoint evidence, not completion: defaults, actual
spawn/destruction routing, the fixed-point rewrite, and ABIs 24–27 remain open. See
`plans/39-projectile-ownership.md`.
# 2026-11-20 — Collision module completed at ABI 21

The remaining geometry, search, hazard, step, conveyor, sticky, impact, switch, and laser routines
now route through Rust. The restored collision lab and natural 600-tick play made thousands of
calls with zero mismatches. Default, shadow, live, and `oracle/mybase.txt` are byte-identical; save
hashes are unchanged. The visible two-pass collision course passed with identical phase hashes and
all screenshots. Evidence: `reports/collision-complete-20261120/` and
`reports/collision-demo-20261120-102421/`.
## 2026-11-20 — Projectile ABI 23 defaults and setup

- Expanded projectile trail transport from ten entries to Terraria's actual 120-entry maximum and preserved
  each projectile's exact trail length.
- Generated and committed all 1,136 native default records. Differential testing corrected the planned RNG
  list: type 977 is randomized; 978 is not. The exhaustive sweep reports 1,331 defaults calls and zero
  mismatches, and regeneration is byte-identical.
- Added transactional native projectile setup, key lookup/allocation behavior, randomized reservoir selection,
  oldest fallback, pooling controls, generation wrapping, transformation, and rollback tests.
- Ported projectile finalization and checked 7,180 managed/native cases with zero mismatches.
- Rust projectile tests: 12 passed. Server and client builds: zero errors. A one-tick restored server sweep
  reported zero projectile mismatches and the canonical world hash remained unchanged.
- Complete spawn host commands, `Kill`, atomic rewriting, live-mode acceptance and the longer validation gates
  remain open; ABI stays at 23.
## 2026-11-20 — Projectile lifecycle foundation live

- Installed a fixed-point `projectile-lifecycle-foundation` rewrite in both private trees for lookup, clear,
  oldest selection, setup, defaults, transformation, spawn initialization and finalization.
- Natural shadow coverage exposed and fixed two lifecycle errors: startup-sensitive `Main.projPet` values
  must patch generated defaults without overriding types 1098/1105/1123, and native `ClearAll` must clone the
  generated blank managed projectile rather than a zeroed Rust record.
- The restored laboratory covers five deliberate spawns, including random AI/frame values, no-pooling and a
  modifier host command. The 600-tick run reaches seven total spawns and reports zero mismatches.
- Shadow and `PROJECTILE_LIVE=1` 600-tick traces are byte-identical to each other and `oracle/mybase.txt`;
  the canonical world hash remains unchanged. Complete `Kill` remains the ABI 23 blocker.

## 2026-11-20 — Projectile Kill pump integrated

- Added a caller-owned transactional Rust `Kill` state machine with explicit begin/resume/commit operations;
  failed host commands and unsupported types leave caller state and output untouched.
- Added ordered cancel-channel, arrow-impact visual and network-kill commands and installed a fixed-point
  `projectile-kill-foundation` rewrite in both private trees.
- The production wrapper keeps C# authoritative in shadow mode and executes only the Rust command sequence
  for supported types in projectile-live mode. Unsupported families deliberately fall back to C# and are
  counted rather than silently treated as migrated.
- The restored corpus now covers the inactive path and 32 active types. Explicit recipes cover arrows,
  scaled/color dust, trail-oriented effects and the first state-mutating velocity-cloud group (358, 406,
  1042), whose projectile velocity is decided in Rust before the presentation command. It makes 66 calls
  with zero unsupported paths, zero mismatches, and identical shadow/live traces. The 600-tick arrow
  checkpoint reaches six calls and remains byte-identical to `oracle/mybase.txt`; save hashes are unchanged.
- Twenty focused Rust projectile tests pass. ABI 23 is still open until every remaining `Kill` branch,
  RNG request and host-command category is represented and differentially accepted.
- The enlarged visual corpus initially changed only the diagnostic RNG call counter late in the trace. It is
  now run inside an explicit untracked RNG scope with a private seeded generator. Final 600-tick shadow and
  projectile-live runs each make 68 Kill calls, report zero mismatches, and are byte-identical to each other
  and `oracle/mybase.txt`. The full Rust suite has 172 passing tests; both C# targets build with zero errors.
- Added the first gameplay-effect host command: owned type-291/type-295 deaths now request child projectile
  292/296 from Rust after channel cancellation. Rust selects the owner gate, center, damage, knockback and
  ordering; type 295 preserves the decompiled double-precision 75% truncation. The laboratory snapshots and
  restores projectile slots, generations and key maps. Shadow/live each make 70 Kill calls with zero
  unsupported paths or mismatches and identical one-tick traces.
- The corresponding 600-tick shadow/live gates each make 72 Kill calls and nine spawn calls, report zero
  mismatches, remain byte-identical to one another and `oracle/mybase.txt`, and leave the world hash unchanged.
- Extended deterministic child-spawn ownership to types 237, 243 and 478. Rust selects child 238/244/480,
  preserves type 478's double-precision 80% damage and 50% knockback scaling, and keeps cancel/spawn/network
  ordering explicit. The expanded restored shadow corpus makes 76 Kill calls and ten spawn calls with zero
  unsupported paths or mismatches.
- Installed a fixed-point damage-tape rewrite at all 51 `Damage()` calls in `KillCSharp`. Host damage now
  returns the complete projectile/auxiliary delta to the caller-owned Rust pump before it resumes. Type 249
  is the first accepted multi-command path: visual recipe, Rust-owned 100x100 recenter and penetration,
  damage command, delta import, then destruction. Targeted shadow/live each make 78 Kill calls with zero
  unsupported paths or mismatches and identical traces. Twenty-three projectile Rust tests pass.
- The type-249 600-tick shadow/live gates each make 80 Kill calls and 12 spawn calls, report zero mismatches,
  and are byte-identical to one another and `oracle/mybase.txt`; the canonical world hash remains unchanged.
- Added three further ordered-damage families. Type 818 emits RNG-driven presentation then `Damage`; type 710
  mutates `ai[1]`, recenters to 40x40, imports the damage delta, then emits presentation; type 856 emits its
  stellar presentation, recenters to 128x128 with unlimited penetration, then imports damage. The focused Rust
  suite now has 26 passing Projectile tests. Both C# targets still build with zero errors.
- The restored one-tick corpus now makes 84 Kill calls across 41 active types plus the inactive path, with zero
  unsupported paths and zero mismatches. The paired 600-tick shadow/live runs make 86 Kill calls and are
  byte-identical to each other and `oracle/mybase.txt`; the canonical world hash remains unchanged.
- Fixed a validation-only RNG leak uncovered by the new visual families: the laboratory's untracked scope was
  suppressing every `UnifiedRandom` on the thread, including persistent secondary generators. Untracked mode is
  now restricted to the disposable laboratory generator by object identity. Final 600-tick runs report zero
  UnifiedRandom, Projectile, and Liquid mismatches.
- Added type 608 as the fourth additional damage family. Rust sets both penetration fields, requests and imports
  `Damage`, then emits the full armor-shader dust and gore recipe. The corpus now covers 42 active types with 86
  one-tick calls; paired 600-tick runs make 88 Kill calls, report zero mismatches in every bridge, match
  `oracle/mybase.txt`, and preserve the world hash. All 179 Rust tests pass and both C# targets build with zero
  errors.
- Added ten more reviewed Kill types. Types 658/618/620 share the fragment recipe while Rust owns type 618's
  `ai[0] = 86` mutation. Types 601, 625-628 and 631 cover portal-colored and small presentation effects. Type
  539 recenters to an 80x80 damage hitbox, imports the complete `Damage` delta, then emits its effects. The
  restored corpus now covers 52 active types with 106 one-tick calls; paired 600-tick runs make 108 Kill calls,
  report zero mismatches in UnifiedRandom, Projectile and Liquid, match each other and `oracle/mybase.txt`, and
  preserve the canonical world hash. Thirty focused Projectile tests and all 182 Rust tests pass; both C#
  targets build with zero errors.
- Added the adjacent nine visual-only Kill branches: 572, 581, 585, 590, 671, 675, 811, 814 and 819. Their
  sound, dust, gore, trail-velocity and AI-selected presentation variants execute as one explicit host recipe
  after Rust selects the branch. The restored corpus now covers 61 active types with 124 one-tick calls. Paired
  600-tick runs make 126 Kill calls, have zero mismatches across every bridge, match each other and
  `oracle/mybase.txt`, and preserve the world hash. Thirty-one focused Projectile tests and all 183 Rust tests
  pass; both managed targets build with zero errors.
- Added the radial particle branches 920, 921, 926 and 937. The host recipe preserves the original counts,
  random angular offsets, speeds, dimensions and Queen Slime dust color while Rust owns branch selection and
  command order. The restored corpus now covers 76 active types with 154 one-tick calls; paired 600-tick runs
  make 156 calls, report zero mismatches, and match each other and `oracle/mybase.txt`. Thirty-five focused
  Projectile tests and all 187 Rust tests pass; both managed targets build with zero errors.
- Began the stateful `aiStyle == 16` bomb family by moving the complete pure `PrepareBombToBlow` transition
  into Rust. The native transition exactly covers all original resize groups, center preservation,
  `tileCollide = false`, `ai[1] = 0`, alpha, damage and knockback changes. An exhaustive profile test covers
  every listed projectile type plus the no-resize case. Added a transactional native export, an idempotent
  access rewrite, and a restored 75-case managed differential sweep; shadow and live harness passes both report
  zero mismatches and identical traces. All 189 Rust tests pass. Production admission remains
  intentionally closed until the pump also owns the ordered self-hurt, `Damage`, tracked-sound, bomb-effect
  and tile-explosion command sequence.
- Admitted the first complete bomb family: types 28, 37, 516 and 519. Rust now orders preparation,
  conditional self-hurt with recorded projectile-delta replay, host `Damage`, tracked-sound shutdown, exact
  dust/gore presentation, networking and the host WorldGen tile-explosion service. The live bridge now applies
  each staged native record before executing its host command, correcting hitbox/state visibility for existing
  damage paths as well as bombs. The corpus covers 80 active types with 162 one-tick calls; paired 600-tick
  runs make 164 calls, have zero mismatches, and match each other and `oracle/mybase.txt`. Thirty-nine focused
  Projectile tests and all 191 Rust tests pass; both managed targets build with zero errors.
- Expanded the complete bomb pump to cracked-tile types 30, 397, 517 and 588. Rust selects type 588's
  distinct RNG-driven dust/gore recipe while the other seven admitted bombs use the standard recipe; the host
  remains responsible only for ordered presentation and WorldGen services. The corpus now covers 84 active
  types with 170 one-tick calls; paired 600-tick runs make 172 calls, report zero mismatches in every bridge,
  and match each other and `oracle/mybase.txt`. Forty focused Projectile tests and all 192 Rust tests pass;
  both managed targets build with zero errors.
- Added large-radius bomb types 29, 470, 637, 1086 and 1087. Rust preserves each prepared damage/knockback
  profile, the temporary 200/240/250-pixel presentation geometry, the final 10/22-pixel hitbox and the correct
  WorldGen explosion request. The corpus now covers 89 active types with 180 one-tick calls; paired 600-tick
  runs make 182 calls, report zero mismatches, and remain byte-identical to each other and `oracle/mybase.txt`.
  Forty-one focused Projectile tests and all 193 Rust tests pass; both managed targets build with zero errors.
- Added small liquid-bomb types 779, 783, 862 and 863 to the complete bomb pump. Rust owns their 48-pixel
  prepared hitbox, `Damage`, shared liquid-explosion presentation, final 22-pixel hitbox and ordered tile
  explosion. Type 1105 now owns the distinct non-bomb branch that reuses the same presentation recipe without
  bomb mutations. The restored corpus covers 94 active types with 190 targeted Kill calls; paired 600-tick
  runs make 192 calls, report zero unsupported paths and zero mismatches, and remain byte-identical to each
  other and `oracle/mybase.txt`. Forty-three focused Projectile tests and all 195 Rust tests pass; both C#
  targets build with zero errors and the canonical world hash is unchanged.
- Added type 1020 and the first achievement host command. Rust owns the altitude/owner gate and orders the
  achievement, tracked-sound shutdown and shared explosion presentation before network destruction. A new
  fixed-point rewrite records the independent C# achievement event for shadow replay. The automatic client
  pair executes one player-buff and one achievement command in both modes with zero Projectile mismatches;
  its differing draw-only RNG/frame fields remain non-semantic client diagnostics. The deterministic corpus
  now covers 95 active types with 192 targeted calls, and paired 600-tick server runs make 194 calls with zero
  unsupported paths or mismatches while remaining byte-identical to `oracle/mybase.txt`. Forty-four focused
  Projectile tests and all 196 Rust tests pass; both managed builds have zero errors and save hashes remain
  unchanged.
- Added bomb type 164. Unlike the earlier standard bombs, its preparation intentionally leaves position,
  dimensions, damage and knockback unchanged; Rust then imports the host `Damage` result, recenters the shared
  22-pixel presentation/tile-explosion hitbox and completes destruction. The corpus now covers 96 active types
  with 194 targeted calls; paired 600-tick runs make 196 calls with zero unsupported paths or mismatches and
  remain byte-identical to `oracle/mybase.txt`. Forty-five focused Projectile tests and all 197 Rust tests pass,
  and the world hash remains unchanged.
- Added double-damage bomb types 75 and 102. Rust owns the initial prepared `Damage` request, standard bomb
  presentation, the second 128-pixel damage hitbox, type-75 damage/knockback override, final 22-pixel hitbox
  and tile explosion. The first shadow attempt correctly reported an exhausted damage tape, revealing that
  calls in `Kill_Bombs_DoUsualKillCode` were not instrumented; the rewrite now covers both the main Kill body
  and helper and reaches a zero-edit fixed point. The accepted corpus covers 98 active types with 196 targeted
  calls; paired 600-tick runs make 198 calls with zero unsupported paths or mismatches and exactly match
  `oracle/mybase.txt`. Forty-six focused Projectile tests and all 198 Rust tests pass; both managed targets
  build with zero errors and the world hash remains unchanged.
- Added large no-resize bombs 108/1002 and medium explosives 133-138/303/338/339/930. Rust preserves the
  original rectangular visual geometry for 108/1002 before their 10-pixel final hitbox, while the ten-type
  medium group uses a dedicated host recipe matching its sound selection, 30 smoke dusts, 40 fire dusts and
  eight ordered gore spawns. The accepted set reaches 110 active types, 220 targeted Kill calls and 222 calls
  in paired 600-tick runs. Shadow/live traces have zero unsupported paths or mismatches and exactly match
  `oracle/mybase.txt`; all 200 Rust tests and both managed builds pass, and the world hash is unchanged.
- Added the 200-pixel prepared explosive family 139-144/340/341. Rust owns the prepared `Damage` hitbox,
  exact transition to an 80-pixel effect geometry, dedicated smoke/fire/gore recipe, 10-pixel final hitbox and
  ordered tile explosion. The corpus reaches 118 active types and 236 targeted Kill calls; paired 600-tick
  runs make 238 calls with zero unsupported paths or mismatches and remain byte-identical to
  `oracle/mybase.txt`. Forty-nine focused Projectile tests and all 201 Rust tests pass, both managed targets
  build with zero errors, and the world hash is unchanged.
- Added type 1077 and the first ordered world-spread host command. Rust selects the ice-spread variant,
  computes the tile center with the original truncation, requests radius 4.2 after the exact presentation
  recipe, and only then requests tile explosion. The accepted corpus reached 119 active types, 238 targeted
  calls and 240 calls in paired 600-tick runs, with one world-spread command, zero mismatches and traces equal
  to `oracle/mybase.txt`. All 202 Rust tests passed and the world hash remained unchanged.
- Extended the same transactional path to types 910/911 and 784-792/799-801/805-807/810/903-906. Rust now
  owns dirt, water, lava, honey and dry spread selection, exact radii, ordering, geometry and five dedicated
  presentation recipes. The laboratory was moved away from the world edge after its first run exposed a
  synthetic-test-only out-of-range call in Terraria's own dirt spread. The accepted interior laboratory
  reaches 141 active types, 282 targeted calls and 23 ordered world-spread commands; paired 600-tick runs
  make 284 Kill calls. Both modes report zero unsupported paths and zero mismatches, match each other and
  `oracle/mybase.txt`, preserve the canonical world hash, and all 203 Rust tests plus both managed builds pass.
- Added visual bomb types 793-798/808/809. Rust owns their prepared damage pass, 50-pixel presentation
  geometry, recipe selection, transition to the final 10-pixel hitbox and ordered tile explosion. The host
  recipe preserves the original smoke, fire, ring and gore RNG order. The accepted corpus reaches 149 active
  types and 298 targeted calls; paired 600-tick runs make 300 calls with zero unsupported paths or mismatches
  and remain byte-identical to `oracle/mybase.txt`. All 204 Rust tests and both managed builds pass, and the
  canonical world hash is unchanged.
- Added owner-local liquid-ring bombs 776-778/780-782/803/804. Rust selects child types 779/783/862/863,
  half damage, owner and center, then orders a six-child radial spawn before network destruction and tile
  explosion. The host preserves the original RNG sequence, child lifetime reductions and presentation.
  Targeted shadow/live runs make 322 Kill calls, 58 validated spawns and eight liquid-ring commands with zero
  mismatches; paired 600-tick runs make 324 Kill calls and 60 spawn validations and remain byte-identical to
  `oracle/mybase.txt`. All 205 Rust tests and both managed builds pass, and the world hash is unchanged.
- Added special bomb types 773 and 1088. Rust owns scarab direction snapping, the velocity clamp, 80-to-10
  geometry and the ordered directional tunnel command. For acorns, Rust owns presentation and consumes a
  read-only host planting probe before selecting either tile placement or reserved item drop. Their mutating
  branches run only under `PROJECTILE_WORLD_EFFECT_LAB=1`; the disposable shadow/live pair exercises one
  scarab dig, one acorn probe and one apply command with identical traces and zero mismatches. The normal
  corpus reaches 159 active types and 326 targeted calls; paired uncontaminated 600-tick runs make 328 calls,
  exactly match `oracle/mybase.txt`, preserve the world hash, and report zero mismatches. All 207 Rust tests
  and both managed builds pass.
- Added projectile Kill types 1054 and 681. Rust now orders the spider-boulder NPC-spawn host service before
  common destruction and owns the goblin bomb's center-preserving 80-to-22-to-80 geometry, presentation,
  and two ordered damage calls. The restored corpus reaches 161 active types, 330 targeted calls and 332
  calls in paired 600-tick runs. Shadow/live traces exactly match each other and `oracle/mybase.txt`, the
  canonical world hash is unchanged, both managed builds have zero errors, and all 209 Rust tests pass.
- Added Kill presentation types 873/1012 and the complete AI-style-48 beam family 255/260/290/294/433.
  Rust owns the exact beam start-delay, owner/network authority, center, movement vector and velocity-derived
  payload, issuing one particle-orchestra command. The corpus now covers 168 active types, 344 targeted calls
  and 346 calls in paired 600-tick runs. Shadow/live/baseline traces are byte-identical, five beam commands
  are exercised with zero mismatches, saves are unchanged, both managed builds pass, and all 211 Rust tests pass.
- Added type 1085 and types 662/680/685/686/704. Rust owns the broken-mirror old-velocity/position mutation,
  strict inflated-hitbox player penalty decision, and ordered player-state command; its laboratory restores the
  affected player field. The adjacent tracked-sound and dust-only deaths use exact host recipes and RNG order.
  Coverage reaches 174 active types, 356 targeted calls and 358 paired 600-tick calls with zero mismatches,
  byte-identical baseline traces, unchanged saves, zero managed build errors, and all 213 Rust tests passing.
- Added types 664/666/668/706 and 614. Rust consumes the packed owner Apprentice-T3 flag, chooses the exact
  96- or 208-pixel centered hitbox, orders and imports `Damage`, then selects the matching RNG-consuming
  presentation recipe. Both equipment variants run through the production wrapper and restore the player flag.
  Coverage reaches 179 active types, 368 targeted and 370 paired 600-tick calls with zero mismatches,
  byte-identical baseline traces, unchanged saves, zero managed build errors, and all 214 Rust tests passing.
- Added types 634/635 with a dedicated ordered RNG-discard host command. Rust preserves the original one or
  two pre-damage selections, recenters the projectile to 50x50, sets both penetration fields to -1, imports
  the `Damage` delta, and selects the exact crimson explosion recipe. The corpus now covers 181 active types,
  372 targeted calls and 374 paired 600-tick calls. Shadow, live and `oracle/mybase.txt` traces are
  byte-identical; all bridges report zero mismatches and unsupported paths, the world hash is unchanged,
  both managed targets build with zero errors, and all 215 Rust tests pass.
- Added type 644. Rust orders the Rainbow Crystal explosion service, decides the owner-local damage path,
  sets friendly state, applies a centered 60x60 hitbox with unlimited penetration, imports `Damage`, and
  restores the original width, height and penetration around the post-damage center. Coverage reaches 182
  active types, 374 targeted calls and 376 paired 600-tick calls. Both traces match `oracle/mybase.txt`, all
  bridges report zero mismatches, the world hash is unchanged, both managed builds pass, and all 216 Rust
  tests pass.
- Added type 645. Rust performs the exact `WorldGen.SolidTile(Tile)`-equivalent decision from the native tile
  mirror and passes only the resulting lighting choice to the visual host recipe. Projectile shadow mode now
  activates the tile mirror for this dependency. Coverage reaches 183 active types, 376 targeted calls and
  378 paired 600-tick calls; shadow/live/baseline traces are byte-identical, all mismatch counts are zero,
  saves are unchanged, both managed builds pass, and all 217 Rust tests pass.
- Added type 651 and command kind 20. Rust decides the local-owner/local-AI gate, start and end tile
  coordinates, owner, tool mode and client-network versus server-wiring branch. The preserved C# reference
  records the exact command through the new fixed-point `projectile-kill-wiring-tape` rewrite; live mode
  executes it once. Coverage reaches 184 active types, 378 targeted and 380 paired 600-tick calls, with one
  wiring command, zero mismatches, byte-identical baseline traces, unchanged saves, zero managed build
  errors, and all 218 Rust tests passing.
- Added types 661 and 596. Rust owns their centered 160x160 and 60x60 damage geometry, type 661 unlimited
  penetration, and type 596's classic 30 versus expert 22 damage selection, then imports `Damage` before the
  exact effects. Coverage reaches 186 active types, 382 targeted calls and 384 paired 600-tick calls. Both
  traces remain byte-identical to `oracle/mybase.txt`, every mismatch and unsupported count is zero, the
  world hash is unchanged, both managed builds pass, and all 220 Rust tests pass.
- Added type 676 and the first explicit external-player command. Rust evaluates the exact client-only
  active/dead/creative-god/distance gate from packed local-player facts, orders buff 197 for 900 ticks, and
  shadow mode verifies the command against the independently recorded C# player-buff tape. The restored
  server corpus now covers 62 active types with 126 one-tick calls; paired 600-tick runs make 128 calls, have
  zero mismatches and remain byte-identical to `oracle/mybase.txt`. A disposable automatic client pass records
  `killPlayerBuffCommands=1`, 126 Kill calls, zero unsupported paths and zero Projectile mismatches. Thirty-two
  focused Projectile tests and all 184 Rust tests pass; both managed targets build with zero errors.
- Added the six particle-only branches 756, 961, 962, 1036, 1038 and 1116. Rust selects the branch and the
  host recipe preserves each original particle loop and RNG draw order. The restored corpus now covers 68
  active types with 138 one-tick calls; paired 600-tick runs make 140 calls, report zero mismatches in every
  bridge, and match each other and `oracle/mybase.txt`. Thirty-three focused Projectile tests and all 185 Rust
  tests pass; both managed targets build with zero errors. The first attempted targeted pair intentionally
  remained logged after it exposed a stale staged native library; rebuilding and staging the production
  library produced the clean acceptance pair.
- Added types 949, 1084, 1098 and 1123. Rust owns branch selection while one ordered host recipe preserves
  the original torch-dust lookup, RGB handling, dust counts and velocity changes. The restored corpus now
  covers 72 active types with 146 one-tick calls; paired 600-tick runs make 148 calls, report zero mismatches,
  and match each other and `oracle/mybase.txt`. Thirty-four focused Projectile tests and all 186 Rust tests
  pass; both managed targets build with zero errors.
- Added type 659 and types 641/643. Rust owns type 659's AI gate, centered 80x80 damage geometry, imported
  `Damage` result and exact visual ordering. For the parent-orb deaths, Rust owns the local-owner gate and
  orders cleanup of child types 642/644; shadow mode verifies the owner/type payload through a new independent
  tape, while live mode executes it once. The corrected `projectile-kill-child-tape` rewriter transforms both
  nested branches atomically and reaches a zero-edit fixed point in both private trees. Coverage reaches 189
  active types, 388 targeted calls and 390 paired 600-tick calls, including two nonzero child-cleanup commands.
  Shadow/live/baseline traces are byte-identical, mismatch and unsupported counts are zero, the canonical
  world hash is unchanged, both managed builds have zero errors, and all 222 Rust tests pass. Evidence:
  `reports/projectile-abi23-kill/child-cleanup-shadow-600.txt`,
  `reports/projectile-abi23-kill/child-cleanup-live-600.txt`, `reports/run-server-531939.log`, and
  `reports/run-server-532316.log`.
- Added types 636, 619 and 617. Rust owns the Frostburn randomized child request, the cloud burst's randomized
  child group, and the Nebula blast's damage, visuals, keyed-child cleanup and randomized spawn groups through
  four ordered host commands and three fixed-point tape rewrites. A full validation initially exposed a
  synthetic-laboratory leak: the saved projectile array was a shallow clone, so child spawns could mutate
  saved objects and shift later gameplay RNG. The laboratory now uses disposable projectile, dust and gore
  arrays and restores the original arrays exactly. The final corpus covers 192 active types, 394 targeted
  calls and 396 paired 600-tick calls. Shadow/live/baseline traces are byte-identical, mismatch and unsupported
  counts are zero, the world hash is unchanged, both managed builds have zero errors, and all 225 Rust tests
  pass. Evidence: `reports/projectile-abi23-kill/isolated-full-shadow-600.txt`,
  `reports/projectile-abi23-kill/isolated-full-live-600.txt`, `reports/run-server-574969.log`, and
  `reports/run-server-575293.log`.
- Added type 587 through ordered command 26. Rust owns the rainbow-slime branch and its exact geometry,
  old-velocity and hue payload; the host performs the NPC color filter/mutation, sound and particles. The
  restored laboratory proves a real intersecting NPC mutation and restores the slot, and the new rewriter
  reaches a zero-edit fixed point in both private trees. Coverage reaches 193 active types, 396 targeted
  calls and 398 paired 600-tick calls. Shadow/live/baseline traces are byte-identical, mismatch and unsupported
  counts are zero, the world hash is unchanged, both managed builds pass, and all 226 Rust tests pass.
  Evidence: `reports/projectile-abi23-kill/rainbow-slime-shadow-600.txt`,
  `reports/projectile-abi23-kill/rainbow-slime-live-600.txt`, `reports/run-server-579754.log`, and
  `reports/run-server-580045.log`.
- Accepted type 616 as bounded slice P23-000. Rust owns its centered 80x80 damage geometry, visual recipe 70
  and ordered taped `Damage` request while the host preserves sound, four smoke dusts, eighty flame dusts,
  gore and RNG order. Coverage reaches 194 active types, 398 targeted calls and 400 paired 600-tick calls.
  The new Rust-live trace, its shadow partner and `oracle/mybase.txt` are byte-identical; unsupported paths
  and every mismatch count are zero; all sandbox and normal save hashes are unchanged; both managed builds
  have zero errors; and all 227 Rust tests pass. Evidence:
  `reports/projectile-abi23-kill/type616-shadow-600.txt`,
  `reports/projectile-abi23-kill/type616-live-600.txt`, `reports/run-server-585429.log`, and
  `reports/run-server-36623.log`. Plan 41 now bounds all further Projectile work to one 60-90 minute slice
  per pushed commit; P23-001 is next and covers only types 715-718 native geometry and damage decisions.
- Completed bounded slice P23-001 without admitting new production types. The new native-only probe centers
  the 128x128 hitbox for types 715/716 and the 240x240 hitbox for types 717/718, then emits the ordered
  `Damage` request. Two focused tests cover all four types and transactional rejection. Rust and server
  release builds pass; focused type-616 one-tick shadow/live traces are byte-identical, with 16 Kill calls,
  zero unsupported paths and zero mismatches in each arm. Production remains at 194 accepted active types;
  P23-002 is next and is limited to the independently taped `AI_147_Explosion` host service.
- Completed bounded slice P23-002. Native command 27 follows Damage and packs the exact staged type,
  position, dimensions and AI selector for the preserved `AI_147_Explosion` host service. The managed tape
  independently records and compares that invocation; live execution can call it once. Four focused tests
  pass, Rust/server/client release builds succeed with zero managed errors, and both private rewriter targets
  apply two edits once then reach a zero-edit fixed point. Focused one-tick shadow/live traces are identical
  with 16 Kill calls, zero unsupported paths, zero mismatches and an unchanged world hash. Production counts
  remain at 194 accepted active types and command 27 remains unreachable; P23-003 is next.
- Completed P23-003 locally. Types 715-718 are now admitted through sound, centered 128/240-pixel Damage,
  independently taped AI-147 and radius 3/5 tile-service ordering. The restored 15x15 laboratory proves only
  716/718 destroy the center tile and restores every original reference. Six focused tests and Rust/server/
  client builds pass. Focused shadow/live runs each make 18 Kill calls and four AI-147 commands with nonzero
  tile commands, zero unsupported paths or mismatches, identical traces and an unchanged world hash. Coverage
  is 198 accepted active Kill types; changes remain uncommitted by user request and P23-004 is next.
- Completed P23-004 locally. Type 589 now uses Rust-selected red/green/purple/gold/white payloads and host
  recipe 72 for Item27 plus the exact 30-dust RNG and velocity order. The focused selector test and all three
  builds pass. Shadow/live one-tick traces are identical with 20 Kill calls, zero unsupported paths or
  mismatches and an unchanged world hash. Coverage is 199 accepted active Kill types; P23-005 is next.
- Completed P23-005 locally. Type 502 now uses native visual recipe 73 while the host preserves the ordered
  trail scan, zero-position exclusion, half-size offset, type-66 dust creation, hue RNG and no-gravity flag.
  The focused trail/payload test and all three builds pass. Shadow/live one-tick traces are identical with
  20 Kill calls, zero unsupported paths or mismatches and an unchanged world hash. Coverage is 200 accepted
  active Kill types; CP23-001A is next.
- Completed CP23-001 locally. All 235 Rust tests, Rust build, and both managed builds pass; both private
  AI-147 rewrites remain zero-edit fixed points. The first 600-tick pair revealed two synthetic item drops
  leaking from the restored AI-147 tile laboratory into the oracle. `KillCommonSweep` now isolates and
  restores `Main.item` alongside projectiles, dust and gore. The repaired shadow/live runs each make 408 Kill
  calls with zero unsupported paths or mismatches and are byte-identical to each other and `oracle/mybase.txt`.
  Complete sandbox and normal save hashes remain unchanged. P23-006 is next.
- Completed P23-006 locally without gameplay changes. Plan 42 now records the preserved Kill body as 7,630
  lines with 345 type-bearing conditions and 390 explicit numeric references. The native allow-list contains
  200 active types; 280 explicit references remain outside it, including nested exclusions and cross-entity
  tests that must not be mistaken for independent roots. Plan 41 splits the remainder into source-coherent
  implementation rows and five-slice checkpoints. P23-007 is next.
- Completed P23-007 locally. Types 836 and 1092 are admitted through native visual recipes 74 and 75 while
  the host preserves their exact dust geometry and flags. The focused payload/final-state test and all three
  builds pass. Shadow/live one-tick traces are identical with 22 Kill calls, zero unsupported paths or
  mismatches and an unchanged world hash. P23-007S is next.
- Completed P23-007S locally. Type 510 now uses visual recipe 76 followed by command 28 for an independently
  taped randomized child burst. The host service preserves the exact 20-30 child count, normalization,
  velocity scale, type 511-513 choice and spawn order. The focused native test, all builds and both rewriter
  fixed points pass. Shadow/live traces are identical with one burst command, 20 Kill calls, zero unsupported
  paths or mismatches and an unchanged world hash. P23-007W is next.
- Completed P23-007W locally. Types 868, 869 and 996 now use visual recipe 77 followed outside client mode by
  command 29 for an independently taped tree-style, background or moon randomization and network message 7.
  The focused net-mode test, all builds and both rewriter fixed points pass. Process-isolated shadow/live runs
  produce three service commands, 26 Kill calls, zero unsupported paths or mismatches and traces identical to
  each other and the baseline. P23-008 is next.
- Completed P23-008 locally after splitting the originally broad tile-aware row by dependency. Type 408 now
  uses visual recipe 78 for its exact fifteen dust and three gore operations without native state mutation.
  The focused payload/state test and all three builds pass. Shadow/live one-tick traces are identical with
  20 Kill calls, zero unsupported paths or mismatches and an unchanged world hash. P23-008S is next.
- Completed P23-008S locally. Type 385 now uses native visual recipe 79 and native tile-grid search before
  command 30 supplies an independently taped type-384/type-386 spawn. Two focused tests, all three builds and
  both private rewrite fixed points pass. Shadow/live one-tick traces are byte-identical and match baseline
  tick 0; each run reports one spawn command, 20 Kill calls, zero unsupported paths and zero mismatches.
  P23-008D is next. Changes remain uncommitted by user request.
- Completed P23-008D locally. Types 424-426 now use exact native scaled geometry and recipes 80/81 around
  the accepted independent Damage tape. The focused test and all builds pass; paired one-tick runs make 24
  Kill calls with zero unsupported paths or mismatches and byte-identical baseline tick 0. P23-008L is next.
- Completed P23-008L locally. Types 1037/1049 now use native network gating and two-stage geometry, accepted
  Damage replay and wet-dependent recipe 83. The independent command-31 tape and both rewrite fixed points
  pass, as do all builds and the focused test. Paired runs report two network commands, 22 Kill calls, zero
  unsupported paths or mismatches and identical baseline tick 0. P23-009 is next.
- Completed P23-009 locally. Types 399, 323, 378 and 1097 now use recipes 84-87; Rust owns both randomized
  child-group gates and command 32 compares their complete inputs against an independent C# tape. The focused
  test, all builds and both rewrite fixed points pass. Paired runs make 26 Kill calls and two group commands
  with zero unsupported paths or mismatches and identical baseline tick 0. P23-010 is next.
- Completed P23-010 locally. The eight reviewed weapon-death branches are presentation-only and now use
  recipes 88-94, with Rust owning type 837's conditional sound decision. The focused test and all builds pass;
  paired runs make 34 Kill calls with zero unsupported paths or mismatches and identical baseline tick 0.
  P23-011 is next.
- Completed P23-011 locally. Recipes 95-99 cover the eight legacy child/effect branches, with native
  velocity/alpha gates and a dedicated rewrite for type 229's independently taped command-32 group. The
  focused test and all builds pass; paired runs make 34 Kill calls and one group command with zero unsupported
  paths or mismatches and identical baseline tick 0. P23-012 is next.
- Completed P23-012 locally. Source review confirmed types 181, 189, 566, 178 and 289 have presentation-only
  Kill branches. Native recipes 100-102 select the simple and dense randomized dust/gore services, preserving
  the exact host RNG order. The focused test, Rust build and both managed builds pass. Paired one-tick runs
  make 28 Kill calls with zero unsupported paths or mismatches and byte-identical baseline tick 0; both restore
  the expected sandbox world hash. P23-013 is next. Changes remain uncommitted by user request.
- Split P23-013 at its actual ownership boundary and completed P23-013V locally. Recipes 103-106 cover types
  475, 505, 506, 171, 1124, 166 and 158-161; the host preserves the exact curved-chain float operation order.
  The focused test, Rust build and both managed builds pass. Paired runs make 38 Kill calls with zero
  unsupported paths or mismatches, identical baseline tick 0 and unchanged world hashes. P23-013S is next
  and is limited to type 117's independently taped owner-local child pair.
- Completed P23-013S locally. Type 117 now orders recipe 107 before Rust's owner-local command-32 decision;
  `ReferenceLegacyChildGroup` preserves its exact two type-1124 child spawns and RNG. The dedicated rewrite
  applies once and reaches zero edits in both private trees. After repairing two laboratory-only coverage
  classifications, the final pair makes 20 Kill calls and one group command with zero unsupported paths or
  mismatches, identical baseline tick 0 and unchanged world hashes. CP23-002A is next.
- Completed checkpoint CP23-002 locally. All 249 Rust tests, Rust/server/client builds and the type-117
  fixed-point rewrites pass. Shadow and Rust-live 600-tick runs each make 500 Kill calls with zero unsupported
  paths and zero mismatches; both traces exactly equal each other and `oracle/mybase.txt`. Pre/post hashes are
  identical for normal players (`19bcdcdf...31a4`), normal worlds (`643b5538...f138`) and the sandbox
  (`0609cc5e...338`). P23-014 is next. No commit or push was made.
- Split P23-014 by side-effect boundary and completed P23-014V locally. `KillContext` now carries the runtime
  projectile-pet flag, allowing Rust to reproduce the gate for types 1024/93 while types 191-194 remain before
  it. Recipes 108-110 preserve the exact gore/dust RNG. The focused test and all builds pass; paired runs make
  30 Kill calls with zero unsupported paths or mismatches and identical baseline tick 0. P23-014G1 is next.
- Completed P23-014G1 locally. Recipe 111, the independent network tape, exact 30-step velocity mutation and
  spider pre-effect ordering cover types 99, 1013, 727, 1021, 1054 and 1055. The final focused pair makes 32
  Kill calls, seven network and two spider commands with zero unsupported paths or mismatches.
- Completed P23-014G2A and P23-014G2B locally. Commands 33 and 13 variant 7 independently tape the randomized
  item drops for types 1014/1057 and type 1048's world spread. Their focused pairs have zero unsupported paths
  or mismatches and baseline-identical tick 0.
- Completed P23-014G2C locally. Type 1053 now uses exact 64-pixel staging, native line-of-sight checks and a
  resumable command-34 9x9 lava scan. After increasing the laboratory pump bound, both arms make 20 Kill
  calls, 45 lava placements and one network command with zero unsupported paths or mismatches. The traces are
  byte-identical, tick 0 matches `oracle/mybase.txt`, and the sandbox world hash remains unchanged. P23-015V
  is next and is limited to types 1005 and 763. Changes remain uncommitted by user request.
- Completed P23-015V locally. Recipes 112/113 cover types 1005/763 while Rust performs the exact repeated
  velocity multiplications in source order. The focused Rust test and both managed builds pass. Shadow/live
  runs each make 22 Kill calls with zero unsupported paths or mismatches; traces are identical, tick 0 matches
  the baseline, and the sandbox world hash is unchanged. P23-015G (type 772 only) is next. No commit or push.
- Completed P23-015G locally. Type 772 uses recipe 114 after six exact velocity multiplications, followed by
  independently taped command 35 for the owner-local geode drop. The dedicated rewrite reaches zero edits in
  both trees, all builds and the focused Rust test pass, and the final pair makes 20 Kill calls plus one geode
  command with zero unsupported paths/mismatches and baseline-identical tick 0. P23-015R is next. No commit.
- Completed P23-015R locally. Type 1078 now orders command 36, recipe 115, exact resize, Damage and recipe 116.
  The focused native test covers the owner/Damage path; the paired server run covers the independent random
  item tape. Both arms make 20 Kill calls and one random-item command with zero unsupported paths/mismatches,
  identical traces, baseline-identical tick 0 and unchanged world hash. P23-015S is next. No commit or push.
- Completed P23-015S locally. Type 655 now uses recipe 117 and command 37; Rust owns the 30 velocity updates
  and wet/dry decision while the host performs the ordered item or NPC mutation. `KillCommonSweep` now swaps
  in a disposable NPC array, and the focused pair exercises both branches: 21 Kill calls, two spawn commands,
  zero unsupported paths/mismatches, identical traces and baseline-identical tick 0. CP23-002C is next.
- Completed CP23-002C locally. The full Rust suite passes 258 tests; Rust, server and client builds pass; the
  generalized Kill rewrite is a zero-edit fixed point in both private trees. The first full run exposed that
  type 1053's independent C# reference left 45 lava placements behind. `KillCommonSweep` now restores both
  object identities and cloned values for the affected 16x16 tile area. Final shadow and Rust-live runs each
  make 543 Kill calls with zero unsupported paths, Projectile mismatches or liquid mismatches; their traces
  are byte-identical to each other and `oracle/mybase.txt`. Normal and sandbox save hashes are unchanged.
  P23-016 is next. No commit or push by user request.
- Completed P23-016V locally. Audit split 728/729 from the shared 723-726/907/1133 branch because the first
  pair is presentation-only. Recipes 118/119 preserve the exact managed sound/dust/gore behavior while Rust
  owns dispatch and completion. The focused native test and all builds pass; paired runs make 23 Kill calls
  with zero unsupported paths or mismatches, byte-identical traces and baseline-identical tick 0. P23-016G
  is next. No commit or push.
- Completed P23-016G1 locally. Recipe 120 covers presentation-only types 724-726, 907 and 1133, preserving
  type 907's reduced dust/gore velocities and type 1133's alternate dust. The focused test and all builds
  pass; paired runs make 29 Kill calls with zero unsupported paths or mismatches and identical baseline tick
  0. P23-016G2 (type 723 only) is next. No commit or push.
- Completed P23-016G2 locally. Recipe 121 and command 38 cover type 723's visuals and owner/AI-gated item
  request. The independently recorded tape is consumed exactly in shadow mode, the generalized rewrite
  applies once then reaches zero edits in both trees, and both builds plus the focused Rust test pass. Paired
  runs make 22 Kill calls and one type-723 item command with zero unsupported paths/mismatches, identical
  traces and baseline-identical tick 0. P23-017 is next. No commit or push.
- Completed P23-017V locally. Recipes 122-124 cover types 967/1026/177, type 969 uses the existing tracked
  sound command, and type 1134 preserves its empty branch. The focused Rust test and all builds pass; paired
  runs make 30 Kill calls with zero unsupported paths or mismatches and identical baseline tick 0.
  P23-017S1 (types 91/92 only) is next. No commit or push.
- Completed P23-017S1 locally. Recipe 125 and command 39 cover types 91/92. The first shadow run caught an
  unguarded source rewrite; the rewriter now replaces only the original branch body and repairs already
  transformed trees, then reaches zero edits. Final paired runs make 26 Kill calls and two spawn commands
  with zero unsupported paths/mismatches and identical baseline tick 0. P23-017S2 is next. No commit/push.
- Completed P23-017S2 locally. Recipe 126 and the velocity-extended command 39 cover type 89's owner-gated
  two-child spawn. The type-89 rewrite preserves its guard and both private trees are fixed points. Focused
  tests and all builds pass; paired runs make 25 Kill calls and three total legacy-magic spawn commands with
  zero unsupported paths/mismatches and identical baseline tick 0. P23-018V is next. No commit or push.
- Completed P23-018V locally. Recipes 127-129 cover types 118/119/128/359/309/308. The focused Rust test and
  both builds pass; paired runs make 35 Kill calls with zero unsupported paths/mismatches, identical traces
  and baseline-identical tick 0.
- Completed P23-018D locally. Recipe 130 plus the existing independent Damage tape cover type 1120's exact
  centered resize, penetration and immunity rewrite, Damage ordering, and 22x22 restoration. The focused
  Rust test and both builds pass; paired runs make 25 Kill calls with zero unsupported paths/mismatches,
  identical traces and baseline-identical tick 0. CP23-003A is next. No commit or push.
- Completed CP23-003A/B locally. All 266 Rust release tests pass; Rust, server and client builds pass; the
  generalized Kill rewrite is a zero-edit fixed point in both private trees. Both 600-tick arms make 593
  Kill calls with zero unsupported paths or mismatches. Their 600-line traces are byte-identical to each
  other and `oracle/mybase.txt`, and normal plus sandbox save hashes are unchanged. P23-019 is next. No
  commit or push.
- Completed P23-019 locally in three bounded parts. Recipes 131-134 cover types 731/1115/337/377/379.
  Recipe 135 plus the existing Damage tape covers gem roots 121-126/597, with native tests for every feature
  multiplier. Recipe 136 and command 40 cover type 80 from pre-reference tile facts. Final focused arms emit
  one type-80 tile command, report zero unsupported paths/mismatches, restore the tile, and match each other
  and baseline tick 0. P23-020 is next. No commit or push.
- P23-020V passes locally. Recipes 137-140 cover elemental presentation roots 76-78/55/719/51/267/2/82;
  the focused native test and both builds pass, and paired arms make 43 Kill calls with zero unsupported
  paths/mismatches and baseline-identical traces. Audit found type 478 already implemented and tested in the
  accepted shared child-spawn core, so a duplicate branch was removed. P23-020H (477/479 HitTiles) is next.
- P23-020H passes locally. Recipe 141 makes Rust select one ordered managed `Collision.HitTiles` service for
  types 477/479. The focused native test and both builds pass; paired arms make 29 Kill calls with zero
  unsupported paths/mismatches, and their traces match each other and baseline tick 0. P23-021 is next.
- P23-021 passes locally. Recipes 142-149 cover types 474/172/103/278/3/48/54/599/909/330/4/5. The focused
  native test and both builds pass; paired arms make 49 Kill calls with zero unsupported paths/mismatches,
  identical traces and baseline-identical tick 0. P23-022 is next. No commit or push.
- P23-022 passes locally. Recipe 150 covers 9/12/503/955 and native state owns type 503's one-time velocity
  halving. Recipe 151 covers type 281; Rust owns its `ai[0]` skip/hostile gates, centered 128x128 hitbox and
  ordered Damage request. Focused native tests and both builds pass; paired arms have zero unsupported paths
  or mismatches and baseline-identical traces. P23-023 is next. No commit or push.
- P23-023 through P23-026 pass locally. Recipes 152-170 cover the dense elemental, shared HitTiles,
  visual/item-return, and compact legacy families recorded in plan 41. Command 41 independently records
  static-immunity reset for types 283/286; command 42 records the owner/no-drop item return for 761/762.
  CP23-004 passed 277 Rust release tests, Rust/server/client builds, rewrite fixed points, 691 paired
  600-tick Kill calls per arm, zero unsupported paths or mismatches, exact shadow/live/baseline trace
  identity, and unchanged normal plus sandbox save hashes. Later focused pairs also pass: P23-024 has 69,
  P23-025I has 27 plus two item commands, and P23-026 has 39 Kill calls per arm. P23-027 is next; ABI
  remains 23.
- P23-027 passes locally. Recipes 171-175 cover types 109/39/71/179/40/21/471/532/1111/583/584, including
  the exact dust-type mapping and the distinct green/pink color payloads. The focused Rust test and both
  managed builds pass. Shadow and Rust-live runs each make 50 Kill calls with zero unsupported paths or
  mismatches; their traces are identical and match baseline tick 0. The sandbox world hash remains
  `7620f3b8...984f`, matching CP23-004. P23-028 is next. No commit or push.
- P23-028 passes locally. Recipes 176-180 cover types 24/27/38/44/45/41, preserving the exact dust and gore
  RNG order. Rust owns type 41's owner-local penetration change, integer-centered 64x64 resize and ordered
  Damage call. The focused Rust test and both managed builds pass. Shadow and Rust-live runs each make 57
  Kill calls with zero unsupported paths or mismatches; traces are identical and match baseline tick 0.
  All ten CP23-004 save hashes remain unchanged. CP23-005A is next. No commit or push.
- CP23-005A/B passes locally. The complete release suite has 283 passing Rust tests; Rust, server and client
  builds have zero errors; lifecycle/foundation and the affected Kill rewrite modes are zero-edit fixed
  points in both private trees. Shadow and Rust-live 600-tick runs each make 777 Kill calls with zero
  unsupported paths or mismatches. Both 600-line traces and `oracle/mybase.txt` share SHA-256
  `54776527...2a71`. All ten normal and sandbox save hashes are unchanged. P23-029 is next. No commit/push.
- P23-029 passes locally. Recipes 181-183 preserve the managed visual tails for types 514, 306 and 183;
  Rust owns type 514's owner-local 112x112 resize, penetration/AI mutation and Damage ordering. New command
  43 records and replays the RNG and child-spawn services for types 306, 469 and 183. The focused Rust test,
  native/server/client builds and both rewrite fixed-point checks pass. Shadow and Rust-live runs each make
  65 Kill calls and three complex-spawn commands with zero unsupported paths or mismatches. Their traces and
  baseline tick 0 share SHA-256 `1f8a0b7c...e1a6a`; all ten save hashes are unchanged. P23-030 is next.
  No commit or push.
- P23-030 passes locally. Recipe 184 preserves the eight visual variants for types 167-170 and 415-418;
  Rust owns the aiStyle guard, non-owner lifetime rule, integer-centered 192x192 hitbox, penetration and
  Damage ordering. The focused Rust test, native/server/client builds and Damage rewrite fixed-point checks
  pass. Shadow and Rust-live runs each make 73 Kill calls with zero unsupported paths or mismatches. Their
  traces and baseline tick 0 share SHA-256 `1f8a0b7c...e1a6a`; all ten save hashes are unchanged. P23-031
  is next. No commit or push.
- P23-031 passes locally. Recipes 185-190 cover all 16 final legacy roots. Rust owns the 1023/312/246
  hitbox and Damage sequence, type-246 child service, area-buff selection and post-network world-conversion
  ordering. The focused Rust test, native/server/client builds and new five-edit rewrite fixed point pass.
  Shadow and Rust-live runs each make 89 Kill calls, one child-group command, three area-buff commands and
  three world-convert commands with zero unsupported paths or mismatches. Their traces and baseline tick 0
  share SHA-256 `1f8a0b7c...e1a6a`; all ten save hashes are unchanged. P23-032 is next. No commit or push.
- P23-032 passes locally. Rust now owns the remaining K01 gameplay roots: type-472 web selection;
  1122/1091/1117 lightning prepare, Damage, optional self-hurt, cleanup and tree-child ordering; type 1080's
  strict player intersection/buff/early return; and the 79/16/34 damage hitboxes. Commands 46-49 capture
  web and procedural-lightning host work. Recipes 191-198 retain the exact original presentation bodies in
  the idempotently generated `KillK01Presentation` adapter. The complete release suite passes 287 tests;
  Rust, server and client builds have zero errors; both private trees are zero-edit fixed points. Focused
  shadow/live runs each make 80 Kill calls, one player-buff, one web and three lightning prepare/clear
  commands with zero unsupported paths or mismatches. Both traces and baseline tick 0 share SHA-256
  `1f8a0b7c...e1a6a`; all normal and sandbox save hashes are unchanged. The conditional leafy-tree child
  command is covered by the focused native state-machine test but was not naturally reached by the server
  seed. P23-033 is next. No commit or push.
- P23-033 passes locally. Recipes 199-231 cover all remaining K02/K03 presentation roots, while Rust owns
  persistent hitbox/state changes, service gates and Damage ordering. Command 50 records and replays eleven
  tower/NPC/projectile/mount/buff host services. The complete release suite passes 289 tests; Rust, server
  and client builds have zero errors; the new rewrite reaches a zero-edit fixed point in both private trees.
  Focused shadow/live runs each make 95 Kill calls and 11 K02/K03 service commands with zero unsupported
  paths or mismatches. Both traces and baseline tick 0 share SHA-256 `1f8a0b7c...e1a6a`; all normal and
  sandbox save hashes are unchanged. P23-034 is next. No commit or push.
- P23-034 completes the source-authoritative Kill census. The new reproducible audit hashes the untouched
  `Kill`/`Kill_ExplodeTiles` bodies, expands 438 explicit projectile IDs, derives six generic families from
  the native defaults artifact and classifies ten cross-entity type tests with no unreviewed expression.
  It exposed real coverage gaps that exercised-call validation could not: generic Seraph and bobber roots,
  13 helper-only IDs, aiStyle-10/cracked-brick behavior, helper item returns and type-587 NPC colour state.
  They are bounded as P23-035..038; P23-035 was the first repair. No commit or push.
- P23-035 passes locally. Native command 51 owns the generic aiStyle-1 Seraph feature-bit decision and
  ordered death presentation; command 52 owns local-owner bobber selection, exact runtime item-range
  validation and post-service `ai[1]` reset for all 19 default bobbers. The preserved generated helpers
  contain only the host particle/player-item services, and shadow tapes compare every payload. The complete
  release suite passes 291 tests; Rust, server and client builds have zero errors; both private trees are
  zero-edit fixed points. Focused shadow/live runs each make 77 Kill calls, one Seraph and 19 bobber
  commands with zero unsupported paths or mismatches. Both traces and baseline tick 0 share SHA-256
  `1f8a0b7c...e1a6a`; all ten normal and sandbox save hashes are unchanged. The source audit no longer
  reports either generic family. P23-036 is next. No commit or push.
- P23-036 passes locally. Commands 53-60 move the complete aiStyle-10 falling-tile mapping and
  placement/drop/shape/network decisions plus the types 736-738 cracked-brick RNG/removal sequence into
  Rust. Managed code is limited to independently taped presentation and tile-storage services. The full
  suite passes 293 Rust tests; Rust, server and client builds have zero errors; the new rewrite is a
  zero-edit fixed point in both private trees. Shadow and Rust-live runs each make 85 Kill calls, 20
  falling probes, 19 placements and networks, one slope correction, one blocked drop, eight cracked probes
  and three cracked removals with zero unsupported paths or mismatches. Both traces and baseline tick 0
  share SHA-256 `1f8a0b7c...e1a6a`; all ten normal and sandbox save hashes are unchanged. The audit now
  labels both helper cross-entity tests covered; its remaining nonzero exit is limited to P23-037/038.
  P23-037 is next. No commit or push.
- P23-037 passes locally. Command 61 owns the remaining `Kill_ExplodeTiles` item return decisions for
  types 12/155/171/475/505/506/861, including stack truncation, reserve/none ownership, the type-861 offset,
  remix-world, local-owner and no-drop gates. The managed bridge only executes and records the requested
  item service. The full suite passes 295 Rust tests; Rust, server and client builds have zero errors; the
  eleven-site rewrite is a zero-edit fixed point in both private trees. Shadow and Rust-live runs each make
  80 Kill calls and 12 helper-return commands with zero unsupported paths or mismatches. Both traces and
  baseline tick 0 share SHA-256 `1f8a0b7c...e1a6a`; all ten save hashes are unchanged. The pristine-source
  admission audit now exits zero. Type 587's catalogued NPC-colour semantic repair remains P23-038.
  No commit or push.
- P23-038 passes locally. The Kill context now carries a packed pre-reference NPC snapshot. Rust performs
  type 587's active/type filtering, strict projectile/NPC rectangle intersection, HSL target conversion and
  0.9 colour interpolation, then emits ordered sound, per-NPC colour (command 62) and dust (command 63)
  services. The full suite passes 296 Rust tests and both managed targets build with zero errors. Focused
  shadow and Rust-live runs each make 59 Kill calls and emit one colour plus one dust command with zero
  unsupported paths or mismatches. Both traces and baseline tick 0 are byte-identical; all ten normal and
  sandbox save hashes are unchanged. The pristine-source audit now marks every catalogued cross-entity test
  covered. P23-FINAL-A is next. No commit or push.
- P23-FINAL-A passes locally. `tools/rewriter/Rewriter.cs` now exposes one transactional
  `projectile-lifecycle` mode that composes every accepted lifecycle/Kill rewrite against scratch storage,
  validates exact reviewed bridge-call counts and writes only the finished file. A clean Projectile source
  applies once and reaches zero edits on its second pass. Both private trees receive the atomic ABI-23
  certification on their first pass and report zero edits on their second. A deliberately removed wiring
  marker is rejected as a partial/divergent manifest with exit 4 and no source write. The rewriter and both
  managed targets build successfully. P23-FINAL-B is next. No commit or push.
- P23-FINAL-B passes locally. The new client `ProjectileDemo` and `tools/run-projectile-demo.sh` run visible,
  disposable shadow and Projectile-live arms against `Kingdom_of_Hoodlums`. Ordinary expiry, a type-291 child
  spawn, type-249 explosion/Damage ordering and a type-80 world tile effect each execute through the public
  lifecycle/Kill boundary. Both arms make four Kill calls and five spawns with zero unsupported paths or
  mismatches; their six semantic phases are byte-identical. Twelve nonempty screenshots were captured, all
  isolated tile/projectile/effect storage was restored, and source sandbox plus normal saves are unchanged.
  Evidence is in `reports/projectile-demo-20261121-214825/`. P23-FINAL-C is next. No commit or push.

## 2026-11-21 — Projectile P23-FINAL-C1 K23 RNG/spawn ownership

- The closure audit found command 50 still delegated K23 gameplay decisions. Services 2 and 4 are now
  explicit resumable Rust flows: command 64 requests each bounded RNG value and command 65 executes an
  exact child spawn selected by Rust.
- Types 567/568 now own normalized velocity and child type 569-571. Type 521 owns count 3-5, nonzero
  velocity retries, speed, type 522, damage, knockback and old-position spawn geometry.
- Focused shadow/live arms each make 60 Kill calls, 16 RNG requests and five exact spawns with zero
  unsupported paths/mismatches. Their traces are byte-identical. All 297 Rust tests and both managed builds
  pass; ten canonical save hashes are unchanged.
- ABI 23 remains open. P23-FINAL-C2 (service 3 NPC targeting/shuffle/spawns) is next. No commit or push.

## 2026-11-21 — Projectile P23-FINAL-C2 targeted child ownership

- Type 483 now packs all NPC eligibility and geometry facts before the reference runs. Rust applies the
  original `CanBeChasedBy(..., true)` filters, 2,000-pixel distance test and native `CanHitLine` reader,
  then owns target selection and the exact 100-iteration rejection shuffle.
- Command 64 preserves every ordered RNG request and command 65 executes only the exact type-484 child
  spawn selected by Rust. The preserved C# service independently records the same draw/spawn tape.
- Focused shadow and Projectile-live arms each made two service-3 calls, including one targeted case, with
  261 shuffle requests, 293 total RNG requests and ten exact spawns. Both report zero unsupported paths and
  zero mismatches; traces are byte-identical at SHA-256 `1f8a0b7c...e1a6a`.
- All 298 release Rust tests pass. Rust, server and client builds, the source admission audit and both atomic
  `projectile-lifecycle` fixed points pass. All ten canonical save hashes are unchanged. Evidence is
  `reports/projectile-p23-final-c2/`.
- ABI remains 23. P23-FINAL-C3 (K23 services 5 and 10) is next; ABI 24 remains blocked. This handoff is being
  committed and pushed at the user's request.

## P23-FINAL-C3: K23 services 5 and 10 (Rust-owned cross-projectile decisions)

Scope: only services 5 (type 709, pristine Projectile.cs:74768-74791) and 10 (type 442, pristine :74938-74955).
Both were opaque `KillK23Service` branches. Rust now owns the selection, the velocities, the spawn parameters and
the draw range. Managed code keeps the spawns, the `Main.rand` draw value, the `timeLeft` and `localAI[0]` writes,
and the tracked sound, each through an independently recorded tape.

Protocol (new commands 66-70; command 64 and the shared exact-spawn tape are reused):
- 66 mutation: `ai[1] = 1`, `velocity`, `netUpdate` on one target index, one command per match in slot order.
- 70 indexed spawn: the exact spawn of command 65 plus the new slot index. Command 65 is unchanged for C1/C2.
- 64 draw `Main.rand.Next(2, 6)` into `host_ints[3]`, then 67 `timeLeft = 30 * draw`.
- 68 tracked sound at the source centre; the `SlotId` float returns as its bit pattern.
- 69 `localAI[0]` on the spawned projectile, from those bits.
- Type 442 uses 66 for each match, then a plain 65 spawn of 443 with zero velocity and knockback 0.

Rust helpers: `xna_rectangle_intersects` (strict `Rectangle.Intersects`), `k23_projectile_mutation_next` (the
owner/type/overlap predicate over an 80x80 box at `(int)Center - 40`, velocity `(Center - other.Center) / 5`),
`k23_group_next` (mutations, then the spawn). The packed snapshot is `K23TargetProjectileRecord` (1000 slots:
active, owner, type, `getRect()`, `Center`), passed through `KillContext`; a count other than 1000 fails closed.

Two defects found and fixed while validating:
- The shadow run reported a mismatch. `Kill` runs the reference before the snapshot, so the reference's own
  1110 spawn was in the snapshot and Rust selected it. The snapshot is now packed before the reference runs.
- The projectiles a laboratory run spawns stayed in `Main.projectile`, so a later sweep selected them. The
  group sweep now clears the array, installs its neighbours, and restores the original array contents.

Tests: `k23_group_tests` adds six: strict rectangle edges, selection with each decoy (other owner, other type,
inactive, outside the box, edge touch, self) and the truncated centre, the fail-closed count, the full type-709
sequence, the type-442 sequence, and the non-owner gate. `p23_033` now supplies the empty snapshot for types 709
and 442; without it the test panicked while holding `TEST_LOCK`, which poisoned the lock and failed 57 tests.

Evidence (focused pair, `PROJECTILE_KILL_LAB_FILTER=709,442`, one tick, Kingdom_of_Hoodlums):
- Shadow and Rust-live traces are byte-identical; tick 0 equals `oracle/mybase.txt`.
- Per arm: 61 Kill calls (the filter does not stop the other sweeps), two service-5 and two service-10 calls, two
  mutation commands (one per type's neighbour), two draws, two indexed spawns, two exact spawns, two tracked sounds,
  four field writes, zero unsupported paths, zero mismatches.
- Rust suite 304 passed. Server and host builds: zero errors. `projectile-lifecycle` dry run: zero edits on
  server and host. World `36be1e8e59558b175afd4db6303424b8` and player `f46dbbab3237b4372ebc3bdc4cfbe7dc` unchanged.

Not covered here, and recorded as such:
- Live mode builds the snapshot before the Kill, so it assumes nothing in the pre-service steps (the 709
  damage and visual recipe, the 442 visual recipe) moves another projectile. The shadow run only checks this for
  the laboratory cases.
- No full 600-tick checkpoint: that belongs to the next checkpoint row, not this slice.
- No commit.

## P23-LAB-001: laboratory storage inventory (written before code)

Method: the bridge's reference methods (`ProjectileBridge.cs`, `Reference*`, lines 847-1230) were scanned for
writes to each shared storage, with each write attributed to the reference that contains it. The private bodies
that the references delegate to (`projectile.Kill*Reference()`, in `server/Terraria/Projectile.cs`) write the
same categories and are covered by the same rows. Survival requirement: **identity** = the same object must come
back in the same slot; **value** = its fields must come back equal. "Both" is required where a stale object would
keep being used.

| # | Storage | Written by (reference families) | Snapshot granularity | Must survive | Guard covers |
|---|---|---|---|---|---|
| 1 | `Main.projectile` (array and element objects) | NewProjectile in K23Service, ExactSpawn, ComplexLegacySpawn, KillChildren, KillKeyedChildren, LegacyChildGroup, LegacyMagic91Spawn, RandomCloud/Frostburn/Nebula, Type510Burst, Type385Spawn; neighbour mutation (C3 services 5/10) | array reference, each slot's object reference, each object's fields (arrays by value) | both | yes |
| 2 | `Main.dust` | NewDust in RainbowSlimeDust and private bodies | as 1 | both | yes |
| 3 | `Main.gore` | NewGore in private bodies | as 1 | both | yes |
| 4 | `Main.item` (WorldItem) | NewItem in FallingDrop, GeodeDrop, HelperItemReturn, ReturnedItem, Type1078RandomItem, Type655Spawns, Type723ItemDrop, Type99ItemDrop | as 1 | both | yes |
| 5 | `Main.npc` | NewNPC in K23Service, AreaBuff, RainbowNpcColor, RainbowSlimeDeath, Type655Spawns; `npc.color` writes | as 1 | both | yes |
| 6 | `Main.tile` window `[0,16)x[0,16)` | WorldGen writes in CrackedKillTile, FallingProbeObserved, FallingSlope, Type385Spawn, Type1053PlaceLava, WorldConvert, WorldRandomization | cell reference, tile object fields | both | yes, **window only** |
| 7 | `Projectile.slotGenerations` and `Projectile.keyToIndex` (projectile key registry) | written as slots are allocated and freed by NewProjectile and Kill (the key-to-slot map and per-slot generations) | array values | value | yes |
| 8 | `Main.rand` (object and cursor) | ReferenceK23Next (taped); direct `Main.rand` draws in LegacyChildGroup, LegacyMagic91Spawn, RandomCloud/Frostburn/Nebula, Type510Burst, GeodeDrop, Type1078RandomItem, Type655Spawns, WorldRandomization, ComplexLegacySpawn | object reference, object fields (inext, SeedArray) | both | yes |
| 9 | `Main` primitive statics (for example `windCounter`, `myPlayer`, `netMode`, `NoPooling`, `getGoodWorld`) | assigned by the laboratory and by the private bodies | field value | value | yes; **not** reference-typed statics |
| 10 | `Main.player[0]` fields (buffs, `statLife`, bad-luck fields) | AddBuff in PlayerBuff and AreaBuff | object fields; arrays by value | value | yes, **player 0 only** |
| 11 | Tracked-sound slots | PlayTrackedSound in K23Service (service 5), RainbowSlimeSound, PlaySound in several | `SoundEngine` private collections | identity | **no**: not enumerable from outside `SoundEngine` |
| 12 | Achievements | ReferenceAchievement (tape; the host effect is `Main.Achievements`) | `Main.Achievements` object | value | **no**: not enumerated |
| 13 | Network queue | ProjectileNetUpdate, Wiring, FallingNetwork, FallingSlope, CrackedKillTile, WorldRandomization (`NetMessage`) | `NetMessage` buffers | n/a | **no**: headless with no clients; not hashed |
| 14 | Liquid and wiring statics beyond the arrays in row 7 | Type1053PlaceLava and Wiring, through private bodies | — | — | **no**: only what lies in the row-6 window is covered |
| 15 | `Player` other than `[0]`, and reference-typed fields of the objects in rows 1-5 | inventory-item writes and buff lists | identity only | identity | **no**: reference fields are identity-only |

**Found outside the reference list, and not covered by this row:** `LifecycleSweep` (`ProjectileBridge.cs`, around
line 282) saves `Main.projectile` with a **shallow** `Clone()` and restores it by copying references back. That
is the leak 1 pattern. It is a separate harness and is not under the guard. Whether it runs `Kill` on the saved
objects has to be checked; this is recorded rather than fixed here.

Gap statement: a storage nobody enumerated is caught only by the fingerprint, and only inside the windows it
covers. Rows 11-14 and the reference fields in row 15 remain uncovered. Those gaps are named, not closed.

## P23-LAB-001: the laboratory guard (results)

Mechanism: `LaboratoryGuard.Run` brackets every laboratory `Kill`. It captures each storage in the inventory above,
runs the body, restores every storage (identity and value), and fingerprints each storage again. A storage whose
fingerprint differs from its pre-run value has leaked, and the run fails at once, naming the storage. The fingerprint
covers the projectile, dust, gore, item and NPC slots, the tile window, the projectile key registry, `Main.rand`,
the primitive `Main` statics, and `Main.player[0]`. Enabled with `PROJECTILE_LAB_GUARD=1`. Self-test:
`PROJECTILE_LAB_GUARD_SELFTEST=1`.

Cost: the guarded focused shadow arm takes about 106 s and the live arm about 125 s. The unguarded arm takes about 51 s.
The guard is gated for that reason.

Self-test (`[LAB-GUARD] selftest`): each of the ten storages was dirtied and restored, and every storage reported
`dirtied=True restored=True`.

Historical leaks, reintroduced one at a time with `PROJECTILE_LAB_LEAK`, each run with the guard on:

| Leak | Reintroduced by | Caught at | Detector output |
|---|---|---|---|
| 1 shallow projectile array clone | `shallow-clone`: laboratory uses a shallow clone and the guard restores slot references only | the first run that mutates a shared projectile: `Kill type=709` | `leaked storage=Main.projectile` |
| 2 tile window not isolated around the type-1053 reference | `unisolated-tiles`: neither the existing type-1053 restore nor the guard's tile restore runs | the first type-1053 run | `Kill type=1053 leaked storage=tiles[0,16)^2` |
| 3 spawns survive between runs | `uncleared-projectiles`: projectile slots are not restored between runs, and the group sweep does not clear the array | the first run that spawns: `Kill type=709` | `leaked storage=Main.projectile` |

Control: the same filters with no leak give zero leaks. Revert: after unsetting the three switches, the guarded
focused shadow run is byte-identical to the earlier guarded run, and the unguarded focused shadow run is
byte-identical to the C3 focused trace. Both match baseline tick 0.

Focused pair, guarded, `PROJECTILE_KILL_LAB_FILTER=709,442`, one tick: shadow and live traces byte-identical; 61 Kill
calls per arm; zero unsupported paths; zero mismatches; zero leaks.

Rust: 305 tests pass. The lock `TEST_LOCK` is now taken with `unwrap_or_else(|poisoned| poisoned.into_inner())`
(143 sites), so one panic no longer fails every later test. The new test `test_lock_recovers_after_a_panic_while_holding_it`
poisons the lock on purpose and takes it again.

Builds: Rust release library, server and host each compile with zero errors. `projectile-lifecycle` dry run: zero edits
on the server tree and on the host tree. Save files unchanged: `a2.plr` `f46dbbab`, `Kingdom_of_Hoodlums.wld` `36be1e8e`
(normal) and `af696f24` (sandbox), `The_Dope_Base.wld` `f09c68e0`, `The_Stormy_Forge_of_Gossip.wld` `903f8d6f`. These are
the hashes recorded earlier in this session. The full ten-hash set was not recorded before this row, so it is not claimed here.

Not covered (named, not closed):
- Storages not enumerated or not hashed: tracked-sound slots in `SoundEngine`; `Main.Achievements`; the `NetMessage`
  queue; liquid and wiring statics outside the row-6 window; other players and the inventory items reached through
  reference-typed fields (identity only).
- The tile window is `[0,16)^2`. Other tile regions a reference writes are not isolated (for example the falling and cracked
  references, which write at their own positions).
- `LifecycleSweep` saves `Main.projectile` with a shallow clone (`ProjectileBridge.cs`, around line 282). It is outside
  the guard. Whether it runs `Kill` on the saved objects is not checked here.
- The guard only brackets `Kill`. The other laboratory entry points (for example `LifecycleSweep`, the demo, and the
  `Ai147` sweep run outside `KillCommonSweep`) are not bracketed.
- The fingerprint is broad but reflective. A reference-typed field contributes identity only, so a mutation inside a
  referenced object that is not itself a storage row is not seen.

## P23-LAB-002: LifecycleSweep isolation (result)

Repair: `LifecycleSweep` (`ProjectileBridge.cs`, around line 279) no longer takes a shallow `Projectile[]` clone. The
body swaps in a fresh `Projectile[]` whose slots are new objects, as `KillCommonSweep` does, and the finally restores the
original array object by reference. Lines 283-284 (`generations` and `keys`, which are value arrays) are unchanged. The
sweep is bracketed by `LaboratoryGuard.RunSweep`, which fingerprints the storages before its own restore.

Finding that changed the reproduction: under the repaired code the sweep sets `Main.NoPooling = true`. With pooling off,
`NewProjectile` always allocates a new object into the slot (`Projectile.NewProjectile`, pristine `Projectile.cs`, the
`Main.NoPooling` branch), so a shallow clone cannot reach a shared object. The clone is latent in this sweep. The
reintroduced defect therefore turns pooling back on (`PROJECTILE_LAB_LEAK=lifecycle-shallow-clone` sets
`NoPooling = false`), which is the production condition in which the clone corrupts state. The first attempt, with the
shallow clone alone, was not caught, because nothing changed; that outcome is recorded here, not hidden.

Acceptance (guard on, `PROJECTILE_KILL_LAB_FILTER=709,442`, one tick, Kingdom_of_Hoodlums):
- Reintroduced: `[LAB-GUARD] sweep=LifecycleSweep footprint=Main.projectile` and
  `[PROJECTILE] MISMATCH tick -1 LifecycleSweep leaked storage=Main.projectile`, before any Kill runs.
- Clean control: `footprint=clean`, zero leaks. Byte-identical to the LAB-001 guarded output.
- Revert: the clean run after the reintroduction is byte-identical to the control.
- Focused guarded pair: shadow and `RUST_LIVE=1` byte-identical; 61 Kill calls per arm; zero unsupported paths; zero
  mismatches; zero leaks; tick 0 identical to `oracle/mybase.txt`.

Builds and checks: Rust suite 305 passed; Rust library, server and host zero errors; `projectile-lifecycle` dry run zero
edits on the server and host trees.

Save pre-set and post-set (9 files, `reports/lab002/save-preset.md` and `save-postset.md`): identical. The files are
`a2.plr`, the normal `Kingdom_of_Hoodlums.wld`, `The_Dope_Base.wld` and `The_Stormy_Forge_of_Gossip.wld` (4), and the
sandbox `Kingdom_of_Hoodlums.wld`, `probe_expert.wld`, `probe_hard.wld`, `The_Dope_Base.wld` and `The_Stormy_Forge_of_Gossip.wld` (5).

Not in this row (the next row): `Main.Achievements` (reachable through the Kill pump's case 10, counted as
`_killAchievementCommands`, and persistent outside every save file hashed here) and the six tracked-sound sites.

## P23-LAB-002 addendum: the NoPooling invariant, and how to read a silent reintroduction

**Correction to LAB-002's diagnosis.** The repair report described the shallow clone as live in `LifecycleSweep`. It was
not. At HEAD `LifecycleSweep` already saved `Main.NoPooling` (ProjectileBridge.cs:281), set it `true` (:284) and restored it
(:293), before LAB-002. Under that flag `Projectile.NewProjectile` allocates a new object into the chosen slot rather than
reusing the existing one (pristine `Projectile.cs`, the `Main.NoPooling` branch of `NewProjectile`). No slot in a shallow
clone can therefore alias an object the sweep mutates, and the clone was never live in this sweep. The first reintroduction,
with the clone alone, was not caught because nothing changed; that is the result, and it was reported as such. The
reproduction that is caught (the clone with pooling on) is a constructed production condition, not the sweep as it stands.
The correction is that the repair converts "safe because a flag was set three lines earlier" into "safe by construction".
That is a real gain, but a smaller one than the report first claimed.

**The invariant.** `LifecycleSweep`'s safety depended on `Main.NoPooling == true` during the sweep. Nothing stated it. The
invariant is now written down: a laboratory sweep that spawns into a slot array it does not own must either run with
`NoPooling == true` or use a disposable array (the KillCommonSweep and LifecycleSweep swap). A change that clears the flag
inside such a sweep, or that adds a sweep which spawns into a shared array without the swap, reopens the exposure for real.
The flag has a second reader: the Rust setup call (`trs_projectile_setup` receives `Main.NoPooling` as an input,
ProjectileBridge.cs:2544 at HEAD 2432). So clearing it does not only affect the sweep's allocation: it changes the setup path
as well.

**The transferable rule.** When a guard reports nothing after a defect is reintroduced, that is a finding, not a pass and not
a failure of the reintroduction. It means one of two things, and both have to be ruled out before anything is concluded:
- the guard does not cover the path the defect lives on (a coverage gap, which goes in the inventory);
- the defect is not reachable on that path under the current conditions (a latent defect, which has to be made reachable by
  reproducing its production condition, not by forcing the symptom).
The LAB-002 work did the second check (the `NoPooling` read at :284 showed the clone could not reach a shared object) and then
built the condition under which it could. Only after that did the guard's catch count as evidence. Future leak reproductions
should record which of the two cases was found, next to the result.

## P23-LAB-003: achievements and tracked sounds (inventory extension)

**Measured first, before any design.** These facts changed the design:
- `Main.Achievements` is **null in the dedicated server**. The manager is created in `Main.ClientInitialize`
  (`Main.cs`, around line 10811), which the server never calls. Probe: `[LAB-GUARD] probe achievements manager null=True`.
- `SoundEngine.PlayTrackedSound` returns `SlotId.Invalid` when `Main.dedServ` is set or audio is unsupported
  (`SoundEngine.cs`, the `PlayTrackedSound` overloads). Probe: `probe tracked-sound dedServ=True returnedInvalid=True`.
- A completed achievement saves `achievements.dat` in `Main.SavePath` through `AchievementManager.Save()`. Nothing in the
  dedicated server reaches that path, because the manager does not exist there. The lab's `-savedirectory` is the sandbox.
  Neither `achievements.dat` file existed before this row, in the sandbox or in `~/.local/share/Terraria`, and neither
  exists after the measured runs in the operator's profile.
- `TO_INFINITY_AND_BEYOND` has one condition, `Do` (`AchievementInitializer.cs`, around line 375), so its completion is
  fully observable through the public `Achievement.IsCompleted`.

**Inventory (added rows).**

| # | Storage | Written by | Granularity | Must survive | Snapshot / restore | Status in this build |
|---|---|---|---|---|---|---|
| 12 | `Main.Achievements` (completion of each achievement) | Kill pump case 10 and `ReferenceAchievement` (type 1020 path), `Complete()` on any condition | per achievement: `IsCompleted` through the public API; partial progress is not public | value | restore through `Achievement.ClearProgress()` **only** for an achievement that was incomplete before the run; an achievement that was complete is detected only | **absent** in the server (the manager is null). Covered in the guard by a null-safe section. Exercised only against a standalone manager. |
| 13 | `achievements.dat` (save file in `Main.SavePath`) | `AchievementManager.Save()`, run by every completion | file bytes | value | **detect only**: the guard cannot write the file back | **absent** in the server. Covered by a path-based section that detects a change to the sandbox file. |
| 14–19 | Tracked-sound sites (six) | `ReferenceK23Service` service 5 (`SlotId` into `localAI[0]`), `ReferenceRainbowSlimeSound`, `OnAchievementCompleted`, and the private bodies | `SoundEngine` tracked-slot table | identity | not sampled | **inert in the server**: every site receives `SlotId.Invalid`. The value written into `localAI[0]` is that constant, not state. The storage is unobservable through the public API and the server never writes it. |

**Restore and detection, per storage (the distinction the brief asked for).**
- Main achievement state: detected and restored for an achievement that was incomplete at run start; detected only for one
  that was complete.
- `achievements.dat`: detected only.
- Tracked sounds: neither (not reachable in the server; see the probe).

**Reproductions, each with the guard on, filter `709,442`, shadow, one tick.** LAB-002's rule applied: a silent
reintroduction is a finding, and the cause is established before the result is reported.

| Reintroduction | Result | Cause |
|---|---|---|
| `PROJECTILE_LAB_LEAK=achievement` (`Main.Achievements.GetCondition(...).Complete()` inside the service-5 reference) | `System.NullReferenceException`, no leak report | **Not reachable as state in the server.** `Main.Achievements` is null, so the call throws. The guard reports nothing because nothing changed. |
| `PROJECTILE_LAB_LEAK=sound` (`PlayTrackedSound` inside the service-5 reference) | no leak report; `injected tracked sound invalid=True` | **Not reachable as state in the server.** The call returns `SlotId.Invalid` and writes no tracked slot. The guard has no storage to watch, so it stays silent. |
| `PROJECTILE_LAB_LEAK=achievement-standalone` (the same completion, on a standalone `AchievementManager`, inside the guarded Kill) | `Kill type=709 leaked storage=standalone achievements,achievements.dat (standalone) unrestored=achievements.dat (standalone)`, and also the shared-path `achievements.dat` | **Covered and reachable.** The in-memory state was restored and does not appear in `unrestored`. The file cannot be restored and does. The shared-path entry is the same file, so the same change is reported once more. |

**Self-test** (`PROJECTILE_LAB_GUARD_SELFTEST=1`, sandbox only):
- Main achievement state and `achievements.dat`: `absent (not created in this build)`.
- standalone achievements: `dirtied=True restored=True`.
- standalone `achievements.dat`: `dirtied=True restored=False`, which is detect-only.
- The self-test removes the sandbox `achievements.dat` it creates, so later runs start from the state they found.

**Clean control and revert.** The clean control (filter `709,442`, guard on, shadow) is byte-identical to the LAB-002
control, with zero leaks. The focused guarded pair is shadow and `RUST_LIVE=1` byte-identical, with 61 Kill calls per arm,
zero unsupported paths, zero mismatches and zero leaks. Tick 0 is identical to `oracle/mybase.txt`.

**Bounds, stated as bounds.**
1. Type 1020, which reaches the achievement path, is **not in the laboratory list**. The real completion path is never
   exercised by any focused or checkpoint run. Covering it needs that type added, which is a separate row.
2. In the server build the achievement and file sections are absent by construction. The **only** place the
   dirty-and-restore is exercised for `Main.Achievements` is the standalone manager, which is not the storage the
   game uses. A client build, where `ClientInitialize` creates the manager, would be needed to observe the real one. The
   client build is not run in this environment (standing rule: no client launches).
3. Partial achievement progress is not observable through the public API. The guard sees completion of the whole achievement.
4. Tracked sounds are unobservable in the server and cannot be reached there. The client build, where sounds play, is the
   only place they matter, and it is not run here.
5. The file section detects a change to the save file by path. It cannot tell which manager wrote it.

**Save pre-set and post-set.** Captured before any change (`reports/lab003/save-preset.md`) and after
(`reports/lab003/save-postset.md`). The 9 files are identical. The operator's profile has no `achievements.dat`
before or after.

**Builds and checks.** Rust suite 305 passed. Rust library, server and host zero errors. `projectile-lifecycle`
dry run zero edits on the server and host trees.

## P23-LAB-003 addendum: the client execution, and what the evidence does and does not show

Two client-build runs (`reports/run-host-379412.log`, `reports/run-host-379906.log`) report `killAchievementCommands=1`, so the
achievement path has executed once in the client arm, which the server never does. Both used the sandbox as their save
directory (`-savedirectory`). A search of the whole filesystem finds no `achievements.dat`.

What this supports: the client execution left no achievement file on disk. What it does not show: whether the completion
ran. The counter counts issued commands, and `Complete()` does nothing when the condition is already complete, which would also
produce no save. So "harmless" is not established by the file search alone. The measured statement is "no file was
written and none exists now". The client arm has no guard, and the gap is recorded as a named gap in STEPS.md.

## P23-FINAL-C4: K23 services 1, 6, 7 and 11

**Probe first (natural oracle world, `PROJECTILE_C4_PROBE=1`, read before the laboratory swaps anything):**
- Pillar statics `ShieldStrengthTowerSolar/Vortex/Nebula/Stardust` are all 0; `ShieldStrengthTowerMax` is 100 (a computed
  property). Active pillar NPCs (types 517, 422, 507, 493): 0. So service 1's decision branches are **inert in the natural
  world**. Only its unconditional `netUpdate` and `NetMessage.SendData(101)` run.
- Active NPCs: 2, both town NPCs. `Main.npc` is swapped for fresh objects by the laboratory, so **no laboratory Kill can see
  them**. The natural town half of service 11 is inert in the laboratory.
- `netMode` 2, `myPlayer` 255. Players 0 and 1 are inactive, and each has a mount object. The local player's buff half
  of service 11 is inert naturally. Service 6 is ineligible naturally, because the owner's mount ability is not active.
  Service 7 has no gate, so it is reachable naturally on player 0's mount.

Each service is therefore reached in the laboratory through a fixture, not through the natural world. The fixtures install
the state the service reads, inside the disposable arrays, and restore every value they touch (`C4ServiceSweep`):
- service 1: two pillars (`type 517` with solar 5, and `type 422` with vortex 0), with their statics set and restored;
- services 6 and 7: `Main.player[0].mount` is replaced by a disposable `Mount` in the toggled-on state, using type 8. Type
  8 sets its ability flag from the toggle only when the mounted player is not the local player, so no projectile and no
  sound is created;
- service 11: a town NPC for the NPC half (with the local player inactive), and the local player set to player 0 for the
  player half (with the local player restored afterwards).

**Decisions, effects and tapes.**
- Service 1 (type 629): Rust selects the pillar from the packed NPC type, decides the non-zero test (the `ai[3]` flag, taken
  from the pre-decrement value) and the clamp `Clamp(value - 1, 0, max)`. Command 77 carries the NPC index, the static slot,
  the new value and the flag. Managed applies them, then performs the unconditional netUpdate and network send. Reference:
  `ReferenceK23Service` service 1, written from the rule. Tape: `K23Pillars`.
- Service 6 (type 453): Rust decides eligibility (not the owner, owner's ability active); command 78 carries the owner and
  the projectile's position. Managed calls `UseAbility(…, toggleOn: false)`. Tape: `K23Mounts` (kind 0).
- Service 7 (type 441): command 79 carries the owner; managed calls `StopAbilityCharge()`. Tape: `K23Mounts` (kind 1).
- Service 11 (type 669): the player half is Rust's intersection test on the packed local player (command 6, the existing
  player-buff command); the town half is an ordered scan of the packed NPC slots in slot order, when `netMode != 1` (command
  80, one per overlapping active town NPC). The player buff reuses `ReferencePlayerBuff`'s tape. Tape: `K23NpcBuffs`.

**The ordering finding (found by service 6's shadow mismatch, fixed in the bridge).** `KillRun` built the pump's context
after the shadow reference had run. The reference's own `UseAbility(…, false)` cleared the owner's ability flag, so shadow
read a flag that live did not see, and the Rust eligibility differed. The context is now built before the reference. The
rule this states: **the pump's context must be built from the state a live Kill reads**, which is the state before the
reference. Earlier focused results (C1 to C3) were produced with the old order. The byte-identical 709/442 control after the
move (`reports/c4/control-709-442.txt` against `reports/lab003/control2.txt`) shows no change for those types; the other
types' earlier runs were not repeated.

**Calls per service (guarded focused pair, `PROJECTILE_KILL_LAB_FILTER=629,453,441,669`, one tick, shadow and live identical):**

| Service | Type | Kill calls | Commands | Notes |
|---|---|---|---|---|
| 1 | 629 | 3 | 3 × command 77 | the fixtures run two pillars; the big run runs one |
| 6 | 453 | 1 | 1 × command 78 | the fixture's mount is toggled on |
| 7 | 441 | 2 | 2 × command 79 | no gate; one fixture and one big run |
| 11 | 669 | 3 | 1 × command 80, 1 × command 6 | the town fixture and the local-player fixture |

Zero unsupported paths, zero mismatches, zero leaks, zero exceptions. Tick 0 is identical to `oracle/mybase.txt`.

**Unit tests (Rust):** service 1 (the decision table, including the pre-decrement flag, the clamp, the non-pillar case and the
refused snapshot, and the pump's command); service 6 (eligibility, both ways); service 7 (no gate); service 11 (the player
half, the ordered town scan with its inactive and non-town slots, and the client net-mode skip). Two P23-033 tests were
updated: they expected command 50 for these services. The 669 type no longer asserts a service command, because it has no
overlap in that test's context. The suite has 311 tests.

**Reintroductions (LAB-002 discipline, guard on):**

| Reintroduction | Guard report | Result after the sweep | Classification |
|---|---|---|---|
| `c4-pillar-leak`: the reference decrements the solar static one extra time inside the Kill | none | solar reads 5 after the Kill, its pre-run value (repaired) | **covered and reachable, repaired silently.** The restore covers the statics; the guard reports only a failed restore or an uncovered storage, by design |
| `c4-uncovered-mount`: the service 7 reference sets player 1's mount active | none | `player 1 mount active after the sweep=True` (persists) | **uncovered.** No guard section covers player 1's mount, so the change is neither restored nor reported. Coverage gap |

**Guard additions:** `NPC.ShieldStrengthTower*` (four statics, by value) and `Main.player[0].mount` (by value, with its
self-test). The second covers only player 0's mount; the lab's fixtures use no other owner, so that is the covered set.

**Named bounds, not closed here:**
- Only player 0's mount is under the guard. Any service that toggles another player's mount is uncovered (the
  `c4-uncovered-mount` result above).
- Services 1 and 11 do not fire in the natural server world; they are exercised by fixtures. The natural world is inert for
  them, and that is recorded as a fact, not as coverage.
- A restorable leak is repaired silently by design. The detector sees failed restores and uncovered storages, not repaired
  ones. Any future claim of "the guard caught it" needs a coverage argument, not a silent-run argument.

**Save pre-set and post-set.** Captured before (`reports/c4/save-preset.md`) and after (`reports/c4/save-postset.md`). The
sandbox and normal save files are identical. Neither `achievements.dat` exists.

**Builds and checks.** Rust library builds. Server and host build at zero errors. `projectile-lifecycle` dry run: zero
edits on the server tree and on the host tree.

## P23-LAB-004: context ordering audit (partial, row not passed)

**Result, in one line.** The 587 false mismatch is fixed and its ordering question is settled (safe). The audit's coverage of the full lab is not established: the current build's unfiltered audited run executes 5 kill calls, not the ~513 the earlier build executed, and that difference is not explained. Part 3 (owner-slot guard coverage) is not started.

**Separate finding, not part of this row: invariant under the tile-grid shadow.** Reproduction (guard irrelevant):
`TILE_GRID_SHADOW=1 PROJECTILE_SHADOW=1 tools/run-oracle-server.sh Kingdom_of_Hoodlums <out> 1`, with or without `PROJECTILE_LAB_GUARD=1`. The server log then shows 23 lines of
`Invariant Failed: Item spawned on server with ReserveForLocalPlayer but no local player context` (csharp `server/Terraria/WorldItem.cs`, `ApplySpawnOwnership`). Mechanism: `Item.cs` passes `_DefaultAssignItemsToNewPlayer ?? Main.myPlayer`, and the lab leaves `Main.myPlayer` at 255 on the server while the tile-grid sweep runs. Plain runs without `TILE_GRID_SHADOW` show 0. The guarded audited runs also show `Invariant Failed: SyncProjectile owner (255) must match spawner (0)`. Not chased in this row; open.

**Restore-based guard risk class (new).** A restore-based guard can roll back a legitimate write that downstream code expects to persist. It happened once: `ArraySection.Restore` copies NPC fields back in place, so it erased the rainbow kill's `NPC.color.A` write before the sweep's post-kill check read it. The check failed with `Kill type=587 did not mutate the target NPC color` on every guarded run, and never on unguarded runs. Every guard-protected sweep must now answer: does anything downstream read state the guard restores? Fix applied for 587: the alpha is recorded inside the guard's body lambda, after the whole `KillRun` (reference and pump commands), before restore, and the check reads the recorded value. Shadow and live both pass (zero mismatches) on the rebuilt server.

**587 ordering, settled from source.** `Projectile.Kill` for 587 calls `ProjectileBridge.ReferenceRainbowSlimeDeath`, which for each NPC reads `active`, `type`, the rect and `color` (through `Color.Lerp(npc.color, …)`) and only then writes `npc.color` (`ReferenceRainbowNpcColor`). Each NPC is written once. The pre-reference `RainbowNpcs` snapshot therefore holds exactly the values the source reads, so the audit's "changed after snapshot" flag is a write-after-read, not a stale read. The earlier 587 results stand.

**Audit results.** Two unfiltered audited runs on the same flags:
- 25739 (earlier build): kill=513, audit flags `type=587 changed=RainbowNpcs` only.
- Current build, twice (40342, 45396): kill=5, audit flags 587 (`RainbowNpcs`), 709 and 442 (`K23TargetProjectiles`), 629 (`K23Shield`), 453 (`OwnerMountAbilityActive`), with 15 invariant lines.
The 709, 442, 629 and 453 flags are write-after-snapshot on the C3/C4 fields. Those services were ordered deliberately (the C4 defect) and checked by focused shadow==live pairs, but this row has not re-verified each one. The one-type answer is retracted, because the current-build coverage is not the full lab.

**Verification after the fix (focused 587, guard on, tile grid off):** shadow and live byte-identical, zero `MISMATCH`, zero `pump facts differ`, tick 0 matches `reports/lab004/t0-base.txt`.

**Save check.** Real saves (`~/.local/share/Terraria`) match `reports/lab004/save-preset.md` (a2.plr, Kingdom_of_Hoodlums, The_Dope_Base, The_Stormy_Forge_of_Gossip). The sandbox world changes on every run by design and is not a real-save check.

**Run-script limitation (recorded, not changed).** `tools/run-oracle-server.sh` hard-caps the server at 180 s and then kills it. A guarded unfiltered run legitimately exceeds that cap, so it is killed, not failed. The output then looks dead rather than wrong, with "0 ticks recorded". A scratch copy with a 1500 s cap completed the same run (1 tick). Whether the cap becomes configurable is a separate decision.

**Not done in this row:** part 1's writer table for the 44 kill-context fields; the complete audit (blocked on the coverage question above); part 3 (owner-slot guard coverage) and its downstream-read survey; the C4 field re-verification for 709, 442, 629, 453.

### P23-LAB-004 addendum: the 513 → 5 question, settled

**The "5 kills" reading was a grep error.** `grep ' kill=[0-9]*'` matched the first `kill=` in the log, which was `[C4-FIXTURE] … solar after kill=5`. The snapshot line's `kill=` is the real count. The earlier "current build runs 5 kills" statement in this row is withdrawn.

**The real drop (513 → 902) was a false mismatch that truncated the kill sweep.** `KillCommonSweepBody` iterates over all kill types. The 587 check `if(type==587&&rainbowNpc.color.A!=100){Fail(…);return;}` exits that whole loop, so every kill type after 587 never ran. Measured:
- Reverted alpha edits, rebuilt, same flags on the 1500 s script: `kill=513`, `MISMATCH` for 587. This reproduces the earlier run exactly.
- Fixed build, same flags, same script: `kill=902`, the 587 mismatch gone.
So the earlier 513 figure was the truncated count, and the fix restored coverage. It is not a regression in the current tree, and the 180 s cap is not the explanation (every run in this comparison used the 1500 s script).

**Control, unguarded (`TILE_GRID_SHADOW=1 PROJECTILE_SHADOW=1`, 1500 s script):** `kill=962`, zero `MISMATCH`, 23 invariant lines (10 `Item spawned on server …`, 13 `SyncProjectile owner …`).

**Guarded, same as the audited run (`+ PROJECTILE_LAB_GUARD=1 PROJECTILE_CONTEXT_AUDIT=1`):** `kill=902`, 15 invariant lines (2 `Item spawned`, 13 `SyncProjectile`), and four mismatch events not in the control:
- `[PROJECTILE] MISMATCH … Kill cracked-brick laboratory did not reach RNG success type=736`
- `[EMPTY-TILE] MISMATCH tile=(1,5)` (summary `calls=111 mismatches=7`)
- `[WORLDGEN-SOLID-TILE] MISMATCH SolidTile call=26784 tile=(3,4)`
- `[LIQUID-CONTACT] MISMATCH WetCollision call=282`

These four appear only with the guard on, so the guard is the leading suspect. Not classified yet. Also unexplained: the guarded run reaches 902 kills against the control's 962. Both facts are open, and neither is attributed to the audit.

**Invariant rate.** The tile-grid invariant is not rare: 23 lines in one tick of the unguarded control, 15 in the guarded run. Both kinds (`Item spawned on server with ReserveForLocalPlayer…` and `SyncProjectile owner (255) must match spawner (0)`) appear in every full run. This is recorded with the separate finding above.

**Status.** The 587 measurement was the coverage check, and it is now answered. The audit's claim about 709, 442, 629 and 453 is not re-verified, per the peer's instruction. Records and re-verification of those flags wait until the guard-only mismatches are classified. The guard's restore is the suspect and needs its own row.

### P23-LAB-004 addendum 2: the guard's tile window disturbs the run

**Void by construction: the 587-only audit result.** The 513-kill run ended its kill sweep at type 587 (the `Fail(...); return;` in `KillCommonSweepBody`). It could not have flagged any type after 587, so "only 587 changed" was guaranteed by the truncation and says nothing about the other types. Every audit conclusion drawn from that run is void, not merely uncertain.

**Ablation: the tile-window section is the cause of the four guard-only mismatches and most of the kill shortfall.** One variable changed: `list.Add(TileSection());` removed from `LaboratoryGuard.cs` (built, run, then restored byte-identically from backup, and rebuilt). Same flags as the guarded run (`TILE_GRID_SHADOW=1 PROJECTILE_SHADOW=1 PROJECTILE_LAB_GUARD=1`, 1500 s script):

| Configuration | kills | `MISMATCH` events | invariant lines (Item spawned / SyncProjectile) |
|---|---|---|---|
| Unguarded control | 962 | 0 | 23 (10 / 13) |
| Guarded, tile section on | 902 | 4 (EMPTY-TILE (1,5), WORLDGEN-SOLID-TILE (3,4), LIQUID-CONTACT, type 736 RNG) | 15 (2 / 13) |
| Guarded, tile section off | 957 | 0 | 23 (10 / 13) |

Removing only the tile section restores the control's mismatch count and invariant counts exactly, and brings the kill count to 957, against the control's 962. The remaining 5 are unexplained. The four mismatches are tile reads, and both coordinates lie in the restored `[0,16)²` window. The `Item spawned` difference (10 against 2) follows the same switch, so the tile restore also changes that invariant's count.

**Mechanism, stated at the level measured.** The tile section restores the captured `Tile` objects in place after the bracket. That rolls back tile writes made by the reference, which later code in the same sweep reads. The specific writer and reader pair is not identified; that is the next step, not a claim made here.

**The tile section's own detection value is now in question.** It is a restore, so it both protects tile storage and disturbs it. Removing it loses that storage's coverage, which must be weighed against the disturbance. No decision is made here.

**Acceptance requirement added (from the peer's review, accepted).** A guarded run must produce a trace identical to an unguarded run apart from the guard's own reporting lines. LAB-001's acceptance proved the guard detects (three reintroduced leaks caught), and it never proved the guard does not disturb. That omission cost two rows: the 587 alpha and the tile window. This row fails the requirement at the tile section and is not passed.

**Invariant rate, corrected.** The tile-grid invariant fires on every full run, not occasionally: 23 lines in the unguarded control and 15 in the guarded run, in one tick each. With the tile section off, the guarded count matches the control.

**Open:** identify the tile writer and reader pair; decide whether the tile section is kept, bounded, or narrowed; explain the remaining 5-kill gap (957 against 962); then re-verify the 709, 442, 629 and 453 flags on a run that passes the requirement. Parts 1 and 3 and C5 wait.

### P23-LAB-004 addendum 3: write-through restore, and what the kill gap is

**Restore-point move: not available.** The tile restore already runs at the end of the guarded bracket, which is after the whole kill. A later restore would widen the bracket across kills, so it is not a fix.

**Write-through restore (experiment, guarded, tile section on): three of four mismatches cleared.** After `RestoreObject` each tile's `type` property is re-assigned, which writes the native record (`Tile.type` setter → `__TileGridChanged` → `TileGridBridge.WriteAt`). Result, same flags as before:

| Configuration | kills | mismatches | invariant lines (Item spawned / SyncProjectile) |
|---|---|---|---|
| Unguarded control | 962 | 0 | 23 (10 / 13) |
| Guarded, tiles on, no write-through | 902 | 4 | 15 (2 / 13) |
| Guarded, tiles on, write-through | 902 | 1 (type 736) | 15 (2 / 13) |
| Guarded, tiles off | 957 | 0 | 23 (10 / 13) |

- `EMPTY-TILE`, `WORLDGEN-SOLID-TILE`, `LIQUID-CONTACT` cleared. These are tile-grid comparison failures between the managed `Tile` and the native record, which the restore left disagreeing. This confirms the representation-divergence mechanism.
- Type 736 (cracked brick) remains. It is a gameplay read, not a comparison. The check reads the tile after the bracket restores it, so the tile it expects to have fallen is back in place. This is the 587 class again: read after restore.

**The 902 kill count is the 736 truncation.** The 736 check is `Fail(...); return;` in `KillCommonSweepBody`, the same loop that 587 truncated. The tiles-off run passes 736 and reaches 957. So the kill shortfall is one early return, not a separate mechanism.

**Structural hazard, recorded.** `KillCommonSweepBody` has 18 `Fail(...); return;` sites. Any one failing check ends coverage for every later kill type, and the only visible sign is a smaller kill count. The kill count is therefore a required, reported invariant of every run: a run that does not reach the full type list is not a valid measurement, whatever its mismatch count.

**Other tile-reading checks in the same body, to verify under the same class:** `Kill type-80 laboratory did not remove tile` reads a tile the kill removes, so it is the same restore-before-read risk.

**Standing rule (peer's framing, adopted):** a restore must go through the same path the game writes through. Three distinct failures share that root: 587's alpha read from a different place than it was restored to; tiles restored by a field write that skips the native propagation; and tile reads taken after the bracket rolled them back.

**Candidate guard change, not committed:** the write-through line in `TileSection`'s restore is an experiment marked `//EXPERIMENT`. It clears three of four mismatches and is the mechanism-correct restore. It still needs (a) cleanup into a named, commented restore step, (b) a live-mode check, since in live mode reads come from the native record, and (c) the 736 and type-80 reads moved to capture inside the body, as 587 was.

**Not done:** the five-kill gap (957 against 962) is not yet bisected. The projectile/dust/gore/item/NPC, player, `Main.rand` and key-registry sections are untested one at a time. The four flags (709, 442, 629, 453) are not re-verified.

### P23-LAB-004 addendum 4: write-through verified live; type 736 still open

**Write-through is named and verified in live mode.** The `//EXPERIMENT` line is now `TileGridBridge.Resync(Main.tile, x, y)` after each tile's `RestoreObject` (the republish goes through `WriteAt`, the same export a game write takes; the managed `Tile` setter is not used, because in live mode its getter returns the native record and would re-impose the kill's value). Guarded shadow and guarded live full runs, unfiltered, 1500 s script, one tick:

| Run | kill calls | mismatches | invariant lines | trace |
|---|---|---|---|---|
| Guarded shadow | 918 | 1 (type 736) | 15 | identical to the unguarded control |
| Guarded live | 918 | 1 (type 736) | 15 | identical to the guarded shadow and to the control |

The three tile-comparison mismatches (`EMPTY-TILE`, `WORLDGEN-SOLID-TILE`, `LIQUID-CONTACT`) are absent in both modes.

**Type 736 is not a read after restore.** Its observation was moved inside the kill body (`ObserveKill`, the 587 template). The diagnostic shows the cracked tile at (8,9) still type 481, active, on all 16 attempts, observed inside the body. The kill does not remove it, in the guarded run only. The earlier unguarded control removes it (its check passes and the sweep reaches 962).

**Hypotheses ruled out:**
- Read after the guard's restore: moving the read inside the body did not clear it.
- The `Main.rand` restore starving the 16-attempt retry: disabling only the `Main.rand` section left the 16 failures and the kill count at 918.

**Still open, not identified:** why the tile section's presence changes whether the reference removes this tile. The probe is eligible (owner is the local player, tile active, cracked) and the removal is `WorldGen.KillTile`, so the failure is inside that removal path under the guard. A fix for 736 is not made, and it must not be made by weakening the check.

**Kill count.** The guarded run's kill count is 918, not 962 (unguarded) and not 957 (tile section off). The 736 failure truncates the kill sweep (`Fail(...); return;`), so the shortfall is that truncation until 736 is resolved.

**Not done:** the five-kill bisect (it is only meaningful after 736 is resolved, since the truncation hides the later kill types); the re-verification of the 709, 442, 629 and 453 flags; the retrospective record (the full 600-tick kill counts 500, 543, 593 and 777 are monotone and each matches the oracle baseline; focused counts vary by filter and most entries do not name the filter, so no full-run drop is unexplained, while focused counts cannot be compared across rows as recorded).

## P23-LAB-004, addendum 5: harness defects, the kill count is not coverage, and the 736 scope

Stopped here on purpose: no C5, and no further guarded runs until this is read. Nothing is committed.

### 1. The harness could report a number from an incomplete run and could not say what produced it

Two defects, both present for the whole history of the laboratory.

- **Incomplete runs produced counts.** A server cut off by the wait cap prints no `[PROJECTILE] snapshot` line, but any reader grepping for `kill=` got a plausible integer from whatever partial output existed. The cap message also said `after 180s` in a copy that waited 1500 s.
- **Configuration was not recorded.** Logs did not say whether `PROJECTILE_LAB_GUARD`, `TILE_GRID_SHADOW` or `RUST_LIVE` was set, so any comparison of two counts had to be reconstructed from memory.

Duration audit of every server log in `reports/` (birth to last write):

- Six logs at 180 s (`run-server-19653`, `21721`, `32177`, `32621`, `33632`, `35015`) end with `Terminated` and have no snapshot. These are the cap-killed runs. They report no count.
- Every log with a snapshot completed. Unguarded one-tick arms ran 48–115 s. Guarded arms ran 300–615 s, including the 513, 902, 918 and 957 counts. None of them was cut at 180 s.
- The earlier figure "guard costs about +55 s per arm" (plans/44, line 30) was wrong. Corrected there to about 10x wall clock.
- The guarded run in flight at the time (`run-server-88459`, guarded, 1050 kills) predates the configuration header. Its configuration is known only from this session's record. It finished in about 11 minutes, under the 1500 s wait.

Repairs, in `tools/run-oracle-server.sh`:

- The first line of each log is `[run-config] build=<md5> ticks=… cap=… PROJECTILE_LAB_GUARD=… TILE_GRID_SHADOW=… RUST_LIVE=… PROJECTILE_SHADOW=… PROJECTILE_KILL_LAB_FILTER=…`, with unset variables printed as `unset`.
- A kill count is reported only when the snapshot line exists. Otherwise the run prints `INCOMPLETE RUN … no kill count reported` and exits 4.
- Every cap message prints the cap in force, and the run prints `wall=… cap=… capped=yes|no`.

Not done: the scratchpad `run-long.sh` is still a separate copy with the 1500 literal and the old message. It needs to become a thin wrapper that passes `ORACLE_WAIT_CAP`. The gate guards only the script's own report; anyone grepping a log by hand still gets an integer.

### 2. The kill count is not a coverage measure

Test: the snapshot line records `ticks=`. In every log examined (`run-server-25199`, `53682`, `87895`, `88459`) it is `ticks=1`. The duration hypothesis (more elapsed ticks under the slower guard) is therefore ruled out from data already on disk, without any new run.

Why the count moves anyway: the count is the number of `Kill` calls in the sweep, and the sweep is not fixed. The cracked-brick loop (`ProjectileBridge.cs`, the `foreach(int type in new[]{736,737,738})` and `for(int attempt=0;attempt<16&&!removed;attempt++)`) makes up to 16 attempts, each with two `Kill` calls, and stops early on success. How many attempts run depends on the outcome, so the count depends on the outcome. The guarded run (1050) and the unguarded control (970) differ because the guard changes that outcome. The guard does not add coverage.

The 962 control (earlier recording) and the 970 control come from different code states. The 736 loop's kill calls changed between them, so the 8-kill difference is a code change, not a reproducibility failure. The four-run reproducibility test was started and stopped before it ran: the pre-conversion build produced one partial run, which was killed by pid and its output removed.

**Proposed coverage metric, to be adopted for every future row, not yet implemented.** Distinct kill types whose laboratory body reached its commit comparison, divided by the size of the static type list that `KillCommonSweepBody` enumerates. The denominator is fixed by the source, so it cannot drift with outcomes. The numerator needs one counter per type in the sweep, which is a code change and needs no run to define.

### 3. 736: a scope and a sharper hypothesis, not a quarantine yet

The mismatch text is `Kill cracked-brick laboratory did not reach RNG success type=736`. It is a laboratory precondition check, not a tile comparison. Earlier write-through and read-placement work was aimed at a comparison that was not running.

Facts from the source and the guarded run:

- Only one probe in the sweep draws from `Main.rand`: `ProbeCrackedTile` (`ProjectileBridge.cs`), which draws `Main.rand.Next(2)` and requires `0`. Eligibility also needs `Main.myPlayer == owner`, an active tile and a cracked-brick tile type.
- The family that shares this loop and probe is `{736, 737, 738}`.
- Under the guard, 736 fails on all 16 attempts. 737 and 738 raise no mismatch, so they pass under the same guard in the same loop.

Consequences:

- The exclusion is one type of a three-type family, not the family. Quarantining "the family" would exclude two types that pass.
- Disabling the `Main.rand` restore did not clear the failure. That is the one hypothesis that would explain 16 failures from one stream, so it is weakened, though not ruled out, because eligibility was not logged per attempt.
- Sharper hypothesis: the guard's per-body restore resets the stream, so the 16 draws for 736 are identical. If 736's draw is `1`, all 16 fail. 737 and 738 start from a later stream position and draw `0`. This predicts identical draws across the 16 attempts of 736, and different draws for 737 and 738.
- Test: log the eligibility and draw per attempt inside the guarded run. That needs one guarded run, so it waits for an explicit go-ahead.

Scope statement for the row: under `PROJECTILE_LAB_GUARD=1`, type 736 cannot reach its cracked-brick setup, and the reason is RNG stream position in this loop, which the guard controls. It is a harness limitation. It is not a port divergence. It is an RNG-gated laboratory setup, the class of validation the rewritten plan retires. It is the first concrete case in this row where the laboratory, not the port, is what fails.

### 4. Plan row

P23-LAB-004 remains **OPEN (partial)**. Changes to what it says:

- Retired as open questions: the five-kill gap, the 962/970 discrepancy, and "736 truncates the sweep". The sweep no longer truncates at 736 (the `Fail; return` sites now record and continue), and the count is not coverage.
- Open: the coverage metric (defined above, not implemented); the 736 per-attempt log (needs a guarded run); the `run-long.sh` wrapper; the owner-slot guard coverage and the context-ordering audit (parts 1 and 3 of the original row), which have not started.

## P23-LAB-004, addendum 6: cracked-brick laboratory changed from retry to outcome search (baseline change)

**This is a change to what the laboratory certifies, not an improvement to an existing certificate. The old 736/737/738 records are superseded by this entry, not extended by it.** Anything that cites the old 736/737/738 cracked-brick result must say which version it cites.

**Old predicate:** "this type reached a `0` draw". The lab retried `Main.rand.Next(2)` up to 16 times and passed when the tile was removed. It certified the removal path only when the RNG cooperated, and said nothing about the path where the tile survives. Under the guard the per-body restore returns the stream to the same position on every attempt, so a failure was not distinguishable from a port defect.

**New predicate:** "both draw branches were exercised": for each of 736, 737 and 738, the lab found a candidate seed whose body removes the tile, and a candidate whose body leaves it in place. A type that finds no seed for either branch fails the run loudly.

**Mechanism, and what was rejected.** Forcing the draw by seeding `FindSeed(2, draw)` was rejected. `KillCrackedBrickPresentation` runs before the probe and `Dust.NewDust` (`server/Terraria/Dust.cs`, around lines 75–220) draws from `Main.rand` several times, so the first draw of a seeded stream is not the probe's draw. Modelling the presentation's draws was rejected: it would copy decompiled game code into the repo, and would rot into a wrong assertion when that method changes. The adopted mechanism searches by outcome. For each target, it tries seeds `0..63` (`CrackedSeedBound`), runs the kill once per candidate, and keeps the first candidate whose outcome matches. No seed is hard-coded; the search runs every time.

**Result** (`reports/lab004/outcome-guard.txt`, `reports/lab004/outcome-noguard.txt`, one tick each, `TILE_GRID_SHADOW=1 PROJECTILE_SHADOW=1`):

| Arm | Config line | Kill count | MISMATCH | Invariant lines | Wall clock |
|---|---|---|---|---|---|
| Guarded | `[run-config] build=f89cf79b84bc ticks=1 cap=1500s PROJECTILE_LAB_GUARD=1 TILE_GRID_SHADOW=1 RUST_LIVE=unset PROJECTILE_SHADOW=1 PROJECTILE_KILL_LAB_FILTER=unset` | 963 | 0 | 23 | 602 s |
| Unguarded | `[run-config] build=f89cf79b84bc ticks=1 cap=1500s PROJECTILE_LAB_GUARD=unset TILE_GRID_SHADOW=1 RUST_LIVE=unset PROJECTILE_SHADOW=1 PROJECTILE_KILL_LAB_FILTER=unset` | 963 | 0 | 23 | 56 s |

The two traces are byte-identical (`cmp`). No `found no seed` failure in either run, and `killUnsupported=0`. The guarded and unguarded counts agree for 736, 737 and 738, which is the prediction this change was made to test. The earlier guarded run (1050 kills, one mismatch at 736) used the retry loop and is superseded for these types.

**What this does not establish.**
- The kill count is still outcome-dependent. The search stops at the first candidate that matches, so the count depends on the seed-to-outcome map. It is no longer dependent on the guard. The fixed-denominator metric from addendum 5 is still needed; the count is not a coverage measure.
- Only one candidate seed range was searched (`0..63`). The number found per branch was not logged, so the search length for each type is unknown from the logs.
- The `1` branch being found by search means the tile-survival path was exercised. It does not show that the draw consumed by the probe was `1`; that is not observed.

**Changes in the tree:** `csharp/common/PortDiag/ProjectileBridge.cs` (`CrackedSeedBound`, and the search loop at the `736,737,738` foreach). Build `csc exit=0 errors=0 warnings=697`. Nothing is committed.

## P23-LAB-004, addendum 7: search work separated from certified kills; search length logged; run-long.sh is a wrapper

**Certified kill count.** The seed search's failed candidates are setup, not certification. Each candidate's `Kill` that does not match its target is rolled back out of `_killCalls` and counted in a separate `searchKills` tally (`ProjectileBridge.cs`, the cracked-brick search loop, `beforeCandidate` / `_searchKills`). The snapshot line now carries `kill=` (certified) and `searchKills=` (setup). A certified count from a fixed source sweep therefore no longer varies with how many candidates a search tried.

**Search length.** Each type and target prints one line: `[PROJECTILE] cracked-search type=T removed=R candidates=N found=F bound=64`.

**Results** (one tick each, `TILE_GRID_SHADOW=1 PROJECTILE_SHADOW=1`, build `4ff3c409952f`):

| Arm | Config line | kill (certified) | searchKills | MISMATCH | Invariant lines | Wall clock |
|---|---|---|---|---|---|---|
| Guarded | `[run-config] build=4ff3c409952f ticks=1 cap=1500s PROJECTILE_LAB_GUARD=1 TILE_GRID_SHADOW=1 RUST_LIVE=unset PROJECTILE_SHADOW=1 PROJECTILE_KILL_LAB_FILTER=unset` | 960 | 3 | 0 | 23 | 598 s |
| Unguarded | `[run-config] build=4ff3c409952f ticks=1 cap=1500s PROJECTILE_LAB_GUARD=unset TILE_GRID_SHADOW=1 RUST_LIVE=unset PROJECTILE_SHADOW=1 PROJECTILE_KILL_LAB_FILTER=unset` | 960 | 3 | 0 | 23 | 59 s |

The traces are byte-identical. Search lengths, identical in both arms: 736, 737 and 738 each found the removed branch at candidate 2 (`candidates=2`) and the surviving branch at candidate 1 (`candidates=1`). The bound of 64 is far from reached. The 963 recorded in addendum 6 counted the three failed candidates; 960 is the same sweep with setup work excluded. This is a reporting change, not a change in what is certified.

**`tools/run-oracle-server.sh`** (the repo script, which prints the config header, the incomplete-run gate and the wall clock) is now the only run logic. The scratchpad `run-long.sh` is a thin wrapper that sets `ORACLE_WAIT_CAP` (default 1500) and execs the repo script. The pre-wrapper copy is kept at `scratchpad/run-long.pre-wrapper.sh`.

**Not done in this addendum.**
- The per-type coverage counter from addendum 5, over the static type list of `KillCommonSweepBody`, is not implemented. The certified count above is still a count of kill calls, not a count of types that reached their comparison.
- Part 1 of the original row (the writer table for the 44 `KillContext` fields) and part 3 (owner-slot guard coverage) have not started.

## P23-LAB-004, addendum 8: status documentation reconciled

The active status surfaces now agree with the code and evidence. LAB-004, not C5, is the sole active row.
Its capture/compare detector, tile write-through repair, complete-run gate, configuration reporting,
outcome-based cracked-brick search, separate search counter and long-run wrapper are implemented. Remaining
acceptance work is the complete 44-field writer table, both historical ordering-defect proofs, dynamic
owner-slot guard coverage, the fixed-denominator per-type coverage report and the final guarded pair.

P23-FINAL-C5 is pending and covers only the final opaque K23 services 8 and 9. C3 and C4 are accepted, and
ABI 24 remains blocked until LAB-004, C5 and P23-FINAL-C close. This addendum changes documentation only; it
does not claim new runtime acceptance.

## P23-LAB-004, addendum 9: accepted context ordering, dynamic player guard, and fixed type coverage

P23-LAB-004 is accepted without starting C5 or changing ABI 23.

- `plans/47-context-ordering-audit.md` now records every one of the 44 `KillContext` fields, its managed
  source, possible reference writer, reachable types, and static or targeted clearance. The conservative
  focused set contained 11 types. The guarded audit observed the expected mutable facts for type 587
  (`RainbowNpcs`), 709/442 (`K23TargetProjectiles`), 629 (`K23Shield`), 453
  (`OwnerMountAbilityActive`), and 80 (`Type80TileActive`, `Type80TileIs127`).
- The two historical ordering defects were reintroduced independently. `context-after-reference` on type
  453 reported exactly `OwnerMountAbilityActive`; `c3-snapshot-after-reference` on type 709 reported
  `K23TargetProjectiles[slot 0]`. Both injections were removed for acceptance.
- `LaboratoryGuard.Run` captures owner/local indices before the body and adds player plus mount sections for
  each valid distinct slot in `{0, projectile.owner, Main.myPlayer}`. The service-7 fixture now uses dynamic
  owner slot 1. The `owner-mount-unrestored` proof reported exactly
  `Main.player[1].mount` as leaked and unrestored; the clean fixture is silent.
- `ExpectedKillTypes` is a checked-in sorted unique 509-type denominator. A type is credited only after
  `KillRun` commits and completes its shadow comparison or live application. Unfiltered completion requires
  509/509 with no missing or unexpected values. Filtered diagnostics print `fixed=disabled` and their
  observed set rather than claiming full coverage. `searchKills` remains separate.

Clean guarded one-tick acceptance (`reports/projectile-p23-lab-004/`):

| Arm | Wall | Certified Kill | Search Kill | Type coverage | Unsupported / mismatch / leak |
|---|---:|---:|---:|---:|---:|
| Shadow | 591 s | 960 | 3 | 509/509 | 0 / 0 / 0 |
| Rust-live | 604 s | 960 | 3 | 509/509 | 0 / 0 / 0 |

The traces are byte-identical and both equal `oracle/mybase.txt` tick 0. Each cracked-brick type 736-738
found its removed branch in two candidates and its surviving branch in one candidate in both arms.
All 311 release Rust tests pass. The Rust library, server, client and rewriter build with zero errors.
The Projectile source census reports no missing explicit IDs and no unreviewed cross-entity tests. Both
private `projectile-lifecycle` dry runs report zero edits. The ten normal and sandbox save hashes are
byte-identical before/after, no Terraria process survives, and `git diff --check` passes.

P23-FINAL-C5 is the sole next row. ABI 24 remains blocked. No commit or push was performed.

## P23-FINAL-C5: final opaque K23 services removed

P23-FINAL-C5 is accepted without changing ABI 23 or beginning FINAL-C.

- Service 8 (type 444) now receives screen position, mouse position, screen height and owner gravity in
  the pre-reference context. Rust applies the reversed-gravity Y rule, normalizes from projectile center,
  scales by `localAI[1]`, selects the child type from `localAI[0]`, and emits the existing exact-spawn
  command 65.
- Service 9 (type 639) receives the update-loop index and the pre-reference first inactive projectile slot.
  Rust computes the wrapping `originalTimeLeft + 1` lifetime and its slot-order increment, then emits command
  81 with the exact type-640 spawn plus `ai[0]=0` and `ai[1]=lifetime`.
- The independent C# reference no longer enters the opaque `KillK23Service` body for either service. It records
  exact spawn tapes, including both AI values. The scalar context detector now also covers the eight C5 fields;
  the context audit documents why the next-slot fact must be captured before the reference spawns its child.
- `C5ServiceSweep` covers normal/reversed gravity and both service-9 update-loop outcomes, restoring every
  global and slot it changes.

Focused one-tick evidence (`PROJECTILE_KILL_LAB_FILTER=444,639`) is under
`reports/projectile-p23-final-c5/`. Shadow and Rust-live each report 63 total focused Kill calls, three calls
to service 8, three calls to service 9, three command-81 AI-bearing spawns, zero opaque command-50 services,
zero unsupported paths and zero mismatches. The two traces are byte-identical and both equal baseline tick 0
at SHA-256 `1f8a0b7c730fdbc7dedd93dc8226ccf8ff2fc3bf9d5ebc76ae873af8525e1a6a`.

All 313 release Rust tests pass. The Rust library and both managed targets build with zero errors. The source
census has no missing explicit IDs or unreviewed cross-entity tests; both private `projectile-lifecycle` dry
runs report zero edits. All ten normal/sandbox save hashes are unchanged and no Terraria process survives.
P23-FINAL-C is the sole next row. No commit or push was performed.

## P23-FINAL-C: ABI 23 closure accepted

ABI 23 lifecycle/Kill ownership is closed. ABI 24 implementation did not begin.

Closure evidence is under `reports/projectile-p23-final-c/`:

- all 313 release Rust tests pass; the release library, server and client build with zero errors;
- the pristine-source census reports 438 explicit IDs, no missing native admissions and no unreviewed
  cross-entity tests;
- both private `projectile-lifecycle` dry runs report zero edits;
- default, guarded shadow and guarded Rust-live each produce exactly 600 trace rows;
- all three traces and `oracle/mybase.txt` have SHA-256
  `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`;
- both guarded arms report 966 certified Kills and 3 search Kills, fixed type coverage 509/509 with no missing
  or unexpected types, zero unsupported Kill paths, zero Projectile mismatches and zero guard leaks;
- command-50 opaque K23 service count is zero. The explicit C1-C5 coverage remains nonzero, including 311
  K23 RNG commands, 23 exact spawns, services 3/5/10, all C4 host effects, and three calls each for C5 services
  8/9 plus three AI-bearing type-640 spawn commands;
- cracked-brick search lengths are identical in both arms: two candidates for removal and one for survival
  for each of types 736, 737 and 738;
- all ten normal and sandbox save hashes are unchanged after default, shadow and live runs;
- no Terraria process survives and `git diff --check` passes.

P24-000 is the sole next bounded row: ABI layout and update-snapshot extensions only. It must not implement
the outer slot loop or any P24-001 behavior. No commit or push was performed.

## P24-000: ABI 24 update snapshot accepted

P24-000 advances the native ABI from 23 to 24 without moving any update decision. The bulk scheduler boundary
now packs tick-global world/scheduler facts and all 255 owner-player records. Rust validates snapshot version,
flags, dimensions, modes, counts and boolean fields before transactionally replacing its stored snapshot, and
exports the complete state without partial writes when capacity is insufficient. Projectile slot records,
immunity, keys and trails continue to use the existing bulk boundary.

Two new Rust tests cover exact packed layouts, full round-trip equality, capacity reporting, bad pointers,
invalid values and rollback after failure. All 315 release tests pass. The Rust library, server and client
build successfully with zero managed errors. The Projectile source census has no missing IDs or unreviewed
cross-entity tests, and both `projectile-lifecycle` dry runs remain zero-edit fixed points.

Focused one-tick `PROJECTILE_SHADOW=1` and `RUST_LIVE=1` arms each imported and exported a nonzero update
snapshot. Their traces are byte-identical to each other and baseline tick 0; Projectile mismatches and
unsupported Kill paths remain zero. Normal and sandbox save hashes are unchanged and no server survives.
Evidence is under `reports/projectile-p24-000/`.

P24-001 is the sole next row: add only the non-authoritative native outer-slot iteration skeleton. Do not
begin P24-002 extra-update ordering in the same slice. No commit or push was performed.

## P24-001: native outer-slot iteration skeleton accepted

Rust now exposes a capacity-reporting observational walk over the 1,000 gameplay projectile slots in exact
ascending order. Every visit carries the slot, imported presence/activity bits and imported `whoAmI`; slot
1000 remains the sentinel and is never visited. Insufficient capacity reports 1,000 without writing a partial
list, and a missing/invalid update snapshot fails without output. This slice does not skip a slot, execute an
update, or mutate gameplay state.

The managed bridge validates the visit layout and compares every returned record to the already packed bulk
slot state. It reports a separate `[PROJECTILE-UPDATE]` line so observational coverage cannot be mistaken for
authority. Focused shadow and Rust-live arms each report `iterationCalls=1 visits=1000 authoritative=0`, zero
Projectile mismatches and zero unsupported Kill paths. Both traces are byte-identical to each other and
baseline tick 0. All normal and sandbox save hashes remain unchanged.

Two new Rust tests cover fixed ordering, sentinel exclusion, imported fact preservation, layout, capacity,
null pointers, missing snapshot state and no-partial-write behavior. All 317 release tests pass. The release
library and both managed targets build with zero managed errors; source census and both lifecycle fixed points
pass. Evidence is under `reports/projectile-p24-001/`.

P24-002 is the sole next row: extra-update ordering and per-slot early-return state only. Do not begin
P24-003 lifetime/Kill ordering in the same slice. No commit or push was performed.

## P24-002: extra-update and early-return planning accepted

Rust now builds a packed transactional plan for all 1,000 gameplay slots. Each plan records the imported
`extraUpdates`, the exact scheduled pass count and first/final `numUpdates`, the early-return category, and
the type-640 delay count/final `ai[1]`. The export constructs the complete result before writing, reports
required capacity, rejects missing snapshot state and unreasonable substep counts, and leaves native slots
unchanged. The managed bridge independently reconstructs and compares every result. It remains observational
and reports `authoritative=0`.

The natural one-tick world has no active projectiles at the snapshot boundary, so each shadow/live arm
reports `planCalls=1 plannedSteps=0 earlyReturns=1000`. A transactional five-slot laboratory separately
covers missing, inactive, negative-extra-update, ordinary scheduled and type-640 delayed cases, reporting
`targetedCalls=1 targetedSteps=4 targetedEarlyReturns=3 targetedDelayedSteps=2` in both arms. Projectile
mismatches and unsupported Kill paths are zero. Shadow/live traces are byte-identical and match baseline
tick 0. All ten normal and sandbox save hashes are unchanged, and no Terraria process survives.

Two Rust tests bring the release suite to 319 passing tests. The release library and both managed targets
build with zero managed errors. The Projectile source census has no missing IDs or unreviewed cross-entity
tests, both `projectile-lifecycle` dry runs report zero edits, and `git diff --check` passes. Evidence is in
`reports/projectile-p24-002/`.

P24-003 is the sole next row: lifetime, active-state and Kill ordering only. Do not begin P24-004 trail
advancement in the same slice. No commit or push was performed.

## P24-003: lifetime, active-state and Kill ordering accepted

Rust now exposes a packed resumable checkpoint for the end of one non-delayed projectile substep. It first
honours an inactive result from earlier movement, then performs the DD2 turret lifetime compensation and
ordinary decrement as separate wrapping operations. It requests a time-expiry Kill when needed, imports the
fields returned by that Kill, and still evaluates the separate penetration condition exactly as the preserved
method does. A second penetration Kill can therefore follow a time-expiry Kill. Completion classifies the
result as inactive, nonlocal or local for the following networking stage.

P24-003 remains observational: it neither invokes Kill effects nor commits a projectile record. The later
scheduler command pump will connect its ordered requests to the already accepted ABI-23 Kill implementation.
Six restored managed fixtures cover inactive entry, ordinary local decrement, DD2 overflow arithmetic,
time-then-penetration ordering, penetration with a returned live record, and nonlocal continuation. Both
shadow and Rust-live arms report `lifetimeCalls=6 lifetimeKillRequests=3 lifetimeTimeKills=1
lifetimePenetrationKills=2 lifetimeInactive=2 lifetimeLocal=2 lifetimeNonlocal=2 authoritative=0` with zero
Projectile mismatches or unsupported Kill paths. Their traces are byte-identical and match baseline tick 0;
all ten save hashes are unchanged and no Terraria process survives.

Two Rust tests bring the release suite to 321 passing tests. The release library and both managed targets
build with zero managed errors. The Projectile source census has no missing IDs or unreviewed cross-entity
tests, both atomic rewrite dry runs report zero edits, and `git diff --check` passes. Evidence is under
`reports/projectile-p24-003/`.

P24-004 is the sole next row: old-position/rotation trail advancement only. Do not begin P24-005 wet/liquid
state transitions in the same slice. No commit or push was performed.

## P24-004 and CP24-001: trails and first ABI-24 checkpoint accepted

Rust now applies all six trail-history modes to detached packed storage, including variable history lengths,
mode-3 smoothing, mode-4 owner movement and mode-5 velocity rotation. Mode 1 emits a host presentation recipe
only for the stationary 466/580 case. The targeted shadow/live arms each cover modes 0–5 plus the no-trail
case and one presentation command with zero mismatches. All 323 release tests and all three builds pass.

CP24-001 also passes: source census and both atomic rewrite fixed points are clean; default, shadow,
Projectile-live and full Rust-live traces each contain 600 rows and have the baseline SHA-256
`54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`. All ten save hashes are unchanged and
no Terraria process survives. Evidence is under `reports/projectile-p24-004/` and
`reports/projectile-cp24-001/`. P24-005 is the sole next row. No commit or push was performed.

## P24-005: projectile liquid-contact state accepted

Rust now obtains production contacts from the native tile mirror and owns the complete update-time water,
lava, honey and shimmer state transition block. This includes entry/exit cooldowns, type-155 exit velocity,
water-destruction and type-2 transform requests, type-34/type-80 rules, forced-dry types and ordered splash
and Shimmer commands. A contact-fed validation export independently exercises every branch without mutating
the world. Paired one-tick arms each report 13 calls, all four contacts, the required ordered command kinds,
zero mismatches and byte-identical traces. All 325 Rust tests, release library and both managed builds pass;
the source census and both rewrite fixed points are clean, and all ten save hashes remain unchanged. Evidence
is under `reports/projectile-p24-005/`. P24-006 is next. No commit or push was performed.

## P24-006: common update phases accepted

Rust now owns the common update work on both sides of the temporary managed AI call: player/local-NPC
immunity countdowns; world-boundary minion teleport or deactivation; minion damage/accounting and over-cap
commands; graphical offset, sound delay and old-velocity state; exact wind eligibility/application and owner
gates; and non-colliding wet/dry integration plus direction rules. Ten focused cases cover all four phases
and five ordered commands with zero mismatches. The paired traces are identical, 328 release tests and all
build/audit/fixed-point gates pass, all ten save hashes are unchanged, and no server survives. Evidence is
under `reports/projectile-p24-006/`. P24-007A is next. No commit or push was performed.

## ABI 24 collision/network implementation checkpoint (2026-11-23)

P24-007 now has native common setup, platform policy, ordinary/wet/high-speed tile movement, final
position/slope correction, toy-break and ordered ordinary/cracked tile candidate scanning, plus two
context-free type-response groups. P24-008 owns owner throttling and ordered skipped-client section
reconciliation. P24-009 groundwork uploads all immutable per-type update rules transactionally. The full
Rust suite passes 340/340; release Rust, server and client builds have zero errors. Focused one-tick shadow
and Projectile-live traces are byte-identical, the restored laboratory reports zero mismatches, and the
sandbox world hash remains unchanged. Evidence is ignored under `reports/projectile-p24-progress/`.

This is not ABI-24 acceptance. Context-dependent collision response services, the complete scheduler pump,
CP24-002, the atomic update rewriter, four 600-tick arms, demonstrations and benchmark remain open. ABI 25
has not started. No commit or push was performed.

## P24-007D3: context-dependent collision responses accepted (2026-11-23)

The final collision-response slice now uses a typed resumable Rust command pump with exact payloads for
target and line-of-sight selection, retarget RNG, spawned projectiles, smart rainbow-boulder bounce and
spam filtering, gem-staff behavior, portals, acorn queries, cross-projectile mutation, impacts, sounds and
presentation. The restored managed laboratory covers 14 fixtures, every D3 family bit (`0x3FFF`) and 39
ordered host commands with zero mismatches.

All 344 release Rust tests pass. The release native library and both managed targets build with zero errors,
and the Projectile source census reports no missing explicit IDs or unreviewed cross-entity tests. Focused
one-tick shadow and Projectile-live traces are byte-identical and match baseline tick 0; all normal and
sandbox save hashes are unchanged and no Terraria process remains. Evidence is ignored under
`reports/projectile-p24-007d3/`. P24-007 is closed. P24-009 is the sole next row; ABI 24 authority remains
disabled until scheduler integration and the full acceptance checkpoints pass. No commit or push was performed.

## P24-009: detached Projectile scheduler pump accepted (2026-11-23)

Rust now composes the accepted ABI-24 update phases through one resumable detached state: common prefix and
post-AI state, liquid transitions, trails, native movement/collision responses, temporary AI and Damage host
services, lifetime/Kill ordering, and network reconciliation. Ordered component commands keep their domain
and payload. The state stores all 256 possible network commands. No live projectile slot is committed before
DONE; pre-effect errors remain recoverable, while a returned host error after an effect produces terminal
command 299 so the tick cannot be replayed or duplicated.

The restored server fixture issues AI, acorn query, Kill and Damage in that order, then reaches DONE with the
expected lifetime decrement. A separate injected host failure reaches the fatal state. Both focused arms
report `schedulerCalls=1`, `schedulerCommands=4`, `schedulerCommandKinds=0x103` and
`schedulerFatalProofs=1`, with zero mismatches. Their traces are byte-identical and match baseline tick 0;
normal and sandbox save hashes are unchanged. All 346 release Rust tests pass, the release native library
and both managed targets build with zero errors, and the source census is clean. Evidence is ignored under
`reports/projectile-p24-009/`. CP24-002A/B is next. No commit or push was performed.

## CP24-002: second ABI-24 checkpoint passed (2026-11-23)

The complete 346-test Rust release suite, release native build, server build and client build pass; both
managed targets have zero errors. The Projectile source census has no missing explicit IDs or unreviewed
cross-entity tests, and both private `projectile-lifecycle` dry runs report zero edits.

Default, full shadow, Projectile-live and full Rust-live server modes each record 600 ticks with SHA-256
`54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`, exactly matching
`oracle/mybase.txt`. Guarded modes report one completed scheduler transaction, four ordered commands,
command mask `0x103` and one fatal-boundary proof, with zero mismatches or unsupported paths. The automatic
two-pass Projectile demonstration passes in shadow and Rust-live: semantic phases are identical, all 12
screenshots exist, the arena is restored, and both arms report four Kill calls, five spawn calls, zero
unsupported paths and zero mismatches. Normal and sandbox saves are unchanged and no Terraria process
survives. Evidence is under `reports/projectile-cp24-002/` and
`reports/projectile-demo-20261123-205733/`. P24-FINAL is next. No commit or push was performed.

## P24-FINAL production-readiness repair started (2026-11-23)

Connecting the detached scheduler to production exposed ordering not covered by its former synthetic fixture:
it did not own the complete `extraUpdates` loop, trails ran before movement, and final position ran after
Damage. Native scheduling now owns substep iteration and type-640 delay skips, orders movement before Damage
and trails afterward, and performs per-substep plus final network reconciliation. A new multi-substep/type-640
regression raises the release suite to 347 passing tests.

The rewriter now has an atomic `projectile-update` mode. It preserves the body as `UpdateCSharp`, installs the
bridge wrapper, rejects partial state and reaches zero edits on second server/client passes. Both managed builds
pass with zero errors. The wrapper intentionally still delegates to C# until the production command executor is
complete; native authority and final acceptance remain open. ABI stays 24. No commit or push was performed.

### P24-FINAL production executor checkpoint (2026-11-23)

The packed executor and generated adapters for private update services now compile in both managed targets.
They are isolated behind `PROJECTILE_ABI24_EXPERIMENTAL=1`; normal live flags remain C# authoritative. Wiring
the production pump exposed a composition defect hidden by detached fixtures: D1/D2 response commands were
discarded, and D3-capable families could pass through an earlier response group. Rust now forwards the pure
commands in order and gives the typed D3 set explicit priority. A focused regression raises the release suite
to 349 passing tests. The executor now reproduces liquid entry/exit and stationary-trail RNG/presentation,
packs rainbow-boulder treasure context, performs its highlight/jump and hammer presentations, and calls the
exact flail-impact helpers with the preserved pre-bounce collision vector. Wind now reads the projectile's
post-AI center tile from the native grid rather than using the pre-AI packed coordinate.

A guarded synthetic projectile completed the production executor and matched `UpdateCSharp` byte-for-byte
(`authoritative=1`). The one-tick trace is baseline-identical, both managed builds have zero errors, and no
server survives. This is not ABI-24 acceptance: specialized D1/D2 effect payloads, tile-cut/cracked collision
effects, and remaining production gameplay coverage must be finished before the experimental gate can be
removed. No commit or push was performed.

### P24-FINAL scheduler allocation and common collision payloads (2026-11-23)

The experimental production executor no longer allocates and frees two large native scheduler states for
every projectile call; it retains one pair per update thread. Rust now turns ordinary D1/D2 `HitTiles` and
bounce-sound decisions into complete ordered host commands, preserving the D1/1023 last-velocity distinction
and the other D2 families' post-response velocity. A new focused payload test raises the full release suite to
350/350. Rust release build and both managed builds pass with zero errors. Broadcast, NPC release, particle and
specialized presentation commands stay fail-closed behind the experimental flag until their pre-response
context is represented explicitly.

The guarded one-tick experimental server rerun completed in 57 seconds. It reported
`schedulerCalls=1`, `schedulerCommands=7`, `schedulerFatalProofs=1`, `authoritative=1`, zero Projectile
mismatches and zero unsupported Kill paths. Its tick-0 trace is byte-identical to `oracle/mybase.txt`, the
sandbox world hash remained `36be1e8e59558b175afd4db6303424b8`, and no server process survived. Evidence:
`reports/run-server-342995.log` and `reports/p24-final-experimental-common-payloads.txt` (ignored).

The executor also stopped packing every NPC and all 1,001 projectile peers for collision families that never
read D3 targeting state. It packs those arrays for known D3 consumers and lazily after the managed AI command
if AI transforms an ordinary projectile into a D3 family. Both managed targets rebuilt with zero errors. A
second guarded one-tick run completed in 54 seconds with `authoritative=1`, the same baseline-identical tick 0,
the unchanged sandbox hash, and no surviving process. Evidence: `reports/run-server-344563.log` and
`reports/p24-final-experimental-lazy-context.txt` (ignored).

## P24-FINAL accepted — ABI 24 closed (2026-11-23)

The remaining uncommon collision services are explicit and exact: server bounce broadcast, NPC release,
shadow-beam particles, types 502/1048/116 presentation recipes, tile-484 and cracked-brick cutting, toy-break
Kill ordering, and mode-4 pressure-switch checks. Rust retains the pre-response values required by those
services and owns candidate selection plus the mandatory cracked-tile RNG draw.

Production now enters Rust once from `Main.UpdateWorld_Projectiles`. A resumable batch state owns the fixed
0–999 order and embeds the accepted per-projectile scheduler. The first batch prototype paused for every slot
and benchmarked at 84 seconds versus 72 seconds shadow; this was rejected. The accepted version processes
inactive slots internally, pauses only to capture active slots and perform real host commands, and refreshes
later managed slots after a state-changing service. Its Projectile-live benchmark is 76 seconds versus
72 seconds shadow. The per-projectile public wrapper is reference-only, so normal gameplay has no per-field or
per-projectile native entry traffic.

The first strengthened visible run exposed a natural type-1 collision disparity: the generic native response
did not perform the preserved collided-position advance and Kill. The initial repair then exposed that queued
D2 Kill used the generic component domain and became fatal. The accepted repair implements the ordinary
advance-then-Kill fallback, preserves correct-slope survival, and routes queued collision Kill, Damage and
portal effects as first-class scheduler commands.

All 354 release Rust tests pass. Rust, server and client release builds succeed with zero managed errors. The
Projectile source census has no missing explicit IDs or unreviewed cross-entity cases, and `projectile-update`
is a zero-edit fixed point in both private trees. Default, shadow, optimized Projectile-live and optimized full
Rust-live each record 600 rows with SHA-256
`54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`, exactly `oracle/mybase.txt`.
The live arms report 718 authoritative bulk transactions, zero Projectile mismatches and zero unsupported Kill
paths. Normal and sandbox save hashes are unchanged and no Terraria process survives.

The final strengthened disposable two-pass client demonstration reports PASS in both C# shadow and Rust-live
modes: five Kill calls, six spawns, ordinary movement/collision, 120 Rust-live scheduler transactions, zero
unsupported paths/mismatches, identical semantic phases, all expected screenshots,
exact arena/storage restoration and unchanged canonical saves. Evidence is ignored under
`reports/projectile-p24-final-acceptance/` and `reports/projectile-demo-20261124-002404/`. ABI 25 has not begun;
P25-000, the complete AI dispatch census, is next. No commit or push was performed.

## 2026-11-24 — Projectile ABI 25 census

P25-000 is accepted. `tools/audit-projectile-ai.py` reads the ignored pristine Projectile source and emits
structural metadata only. It verifies an ordered dispatch covering every style from 1 through 210, groups
style 99's two consecutive branches, follows the helper call graph, and records private source ranges,
reachable helpers, projectile type IDs and host-service categories. The accepted source SHA-256 is
`537bdb6aeda382c06398531ffc77c374760bb040357cad22f15bf1ee3f279973`; 147 AI helpers are reachable and no
style is missing. Evidence is ignored under `reports/projectile-abi25/p25-000/`.

The user-owned `terraria-port-engine` repository was inspected for reusable Projectile AI. Its implementation
is a deliberately simplified rule-driven flight/gravity/collision model, not the 210-style Terraria dispatch,
so none of it was imported into the byte-identical migration. P25-AI-001 is next. Style 1 is itself a large
phased family (roughly 3,800 private-source lines and more than 140 referenced projectile types), so it must
be split before native admission. ABI remains 24 and the accepted ABI-24 live path is unchanged. The release
suite remains 354/354. No commit or push was performed.

P25-AI-001A began with a detached resumable Rust state. The first admitted-to-test segment covers the style-1
feature prelude, water destruction, type 1124 frame selection, type 88/20 growth/RNG damage changes, type 601
portal animation state, type 472 recipe selection, type 323 alpha and type 436 animation state. Typed commands
preserve RNG, Kill and presentation order. Three new focused tests pass and the complete development suite is
357/357. This code is intentionally not wired into production yet: running the managed `AI_001` afterward
would repeat the prelude, so authority waits for a full style-1 continuation. P25-AI-001A remains open at the
type 467/468 player-target and line-of-sight boundary. ABI remains 24. No commit or push was performed.

P25-AI-001 advanced through its complete A range and the state portion of B. Rust now selects type 467/468
players through the native tile-grid `CanHit` reader, validates and steers tracked players, selects type
634/635 NPCs through native `CanHitLine`, and preserves their exact acquisition and smoothing order. The
continuation also owns early animation/alpha families, type-920 frame RNG, type-640 trail-stall destruction,
initialization chains and type-710/type-376 wet Kill gates. Presentation remains explicit typed recipe work.
Seven focused tests pass; the release suite is 361/361. This remains detached and non-authoritative until
style-1 phases C-G and the differential bridge are complete. ABI remains 24. No commit or push was performed.

## 2026-11-24 — Projectile ABI 25 continuation and first production dispatcher roots

The detached style-1 state machine now spans phases A-G. It owns the complete style-1 state pass, native
player/NPC targeting and tile-grid visibility reads, ordered RNG and Kill requests, exact child-spawn decision
payloads, peer interactions, rotation and charm behavior. A native opaque-handle API was added so the large
continuation remains on the Rust side; start/resume/snapshot/destroy are layout-checked, invalid resumes are
transactional and use-after-destroy is rejected. Seventeen focused style-1 tests pass. Style 1 remains
non-authoritative because its typed presentation recipes must still reproduce their exact RNG consumption.

The production scheduler now routes AI styles 38, 41, 56, 57, 58, 74, 95, 104, 106, 146, 183, 207 and 209
through Rust in live mode. Effect-free styles use a detached record transformation. The shared resumable pump
handles RNG, Kill, sound and child-spawn commands, imports complete host deltas where needed, and continues
without replay. Sixteen managed/native fixtures cover initialization, established state, phase transitions,
clamping, wet/dry behavior, empty helpers and non-destructive resumable state. The first guarded run exposed fixture normalization differences; comparison was
corrected to start from the exact packed managed pre-state. The latest rerun at
`reports/run-server-83567.log` reports nine detached calls, seven resumable calls, all expected style bits and
zero Projectile mismatches. The one-tick trace completed and the sandbox world hash was unchanged. All 373
release Rust tests pass; Rust, server and client builds complete with zero errors. Kill-path fixtures and the
normal paired 600-tick checkpoint remain open. ABI remains 24. No commit or push was performed.

## 2026-11-24 — Projectile ABI 25 checkpoint 135

The dispatcher has reached 135 accepted styles. The latest focused additions are 13, 27, 28, 64, 89, 90 and
149; their one-tick differential fixtures report zero Projectile mismatches. Style 149 uses the intentionally
deferred typed golf-step service while Rust owns its surrounding lifetime, resting/moving, rotation, switch and
section decisions.

The release suite passes 381/381 tests. Rust, server and client builds have zero errors. The shadow and
Projectile-live 600-tick traces and `oracle/mybase.txt` all hash to
`54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`. All ten normal and sandbox save
hashes are unchanged and no server survived. ABI remains 24; 75 styles plus P25-FINAL remain. No commit or push
was performed.
# 2026-11-24 — Projectile ABI-25 checkpoint 140 accepted

Styles 130, 134, 137, 138 and 123 now share Rust-owned sentry targeting and native tile/line-of-sight readers. The checkpoint caught a delayed RNG leak from fixture-created dust at tick 498; isolating fixture dust and gore made both reruns and the stored baseline byte-identical (`54776527…a71`). Rust tests: 381/381; server/client builds: zero errors; saves unchanged.

## 2026-11-24 — Historical Projectile ABI-25 checkpoint 146 (superseded by CP150)

The post-140 routes reached 146/210. Style 32 now owns its full state path in Rust: ordered strict entity
overlaps, velocity transfer and caps, wet/air damping, gravity, rotation, network flagging and Kill decisions.
Its first differential run correctly exposed omitted tail rules; after adding them, the focused fixture reports
zero Projectile mismatches. The native overlap test covers player, NPC and projectile order plus stationary
Kill. The release suite passes 385/385 and both managed builds have zero errors.

The guarded checkpoint's RNG failure was a laboratory restore defect: reflection restored managed
`UnifiedRandom`, while its paired native handle remained advanced. A transactional native import now restores
`inext` and all 56 seed entries. The formerly failing type-736 proof performs 5,701,028 RNG comparisons with
zero mismatches. ABI remains 24; 64 AI styles and P25-FINAL remain. No commit or push was performed.

## 2026-11-24 — Projectile ABI-25 checkpoint 150

The post-146 batch accepts styles 54, 12, 8 and 4, bringing native AI admission to 150/210. Style 54 owns
peer separation, owner return, native-grid visibility and NPC targeting. Style 12 owns lava bounce, its
deterministic RNG step, special falling variants and ordered presentation. Style 8 owns lava reflection and
the general motion tail. Style 4 owns initial sound selection, fade state, RNG-selected variants, child type
selection and ordered host effects. Focused runs `run-server-498848.log`, `run-server-502772.log`,
`run-server-505522.log` and `run-server-507296.log` report zero Projectile/RNG mismatches and restore the world.

The first full 389-test run exposed a test-only race between newly added projectile tests sharing the global
native tile grid. Tests that share the process-global Projectile and tile stores now acquire a common
projectile-then-grid lock order. Production paths are unaffected, and the normal parallel release harness
passes all 389 tests.

The Rust release library and both managed targets build successfully; managed builds have zero errors. The
source census reports styles 1–210, 147 reachable helpers and `missing=none`; `projectile-lifecycle` reports
zero edits in both private trees. Default, shadow, Projectile-live and full Rust-live each record 600 ticks,
all hashing to `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71` and matching
`oracle/mybase.txt` byte-for-byte. Live completes 718 authoritative bulk transactions; shadow records 978 Kill
calls. No mismatch, unsupported-path or fatal marker appears. All ten canonical save hashes are unchanged and
no Terraria process survives. Evidence is ignored under `reports/projectile-abi25/checkpoint-150/`.

ABI remains 24. Sixty styles and P25-FINAL remain; the sole next row is `P25-AI-002`, followed by styles 3,
5, 6 and 7 and then `CP25-155`. Style 1 remains open for exact presentation recipes and final differential
admission. ABI 26 has not begun. No commit or push was performed.

## 2026-11-24 — Test-lock order fix (test-only)

**Change.** Three tests in `rust/crates/terraria_rs/src/projectile.rs` took the tile-grid test lock
(`tile_grid::tests::TEST_GRID_LOCK`) before the projectile test lock (`PROJECTILE_TEST_LOCK`), the reverse of the
projectile-then-grid order CP150 requires:

- `p25_checkpoint_145_styles_enter_native_command_pumps`
- `p25_ai001a_player_homing_owns_los_targeting_and_steering`
- `p25_ai001a_nebula_bolts_own_npc_los_acquisition_and_smoothing`

Each now acquires the projectile test lock first and the grid lock second. The change is test-only and alters no
production behaviour.

**Mechanism.** A test holding the grid lock can call code that takes the store lock, and a test holding the
projectile lock can take the store and then the grid. With the orders inverted, the two can deadlock. The race is
timing-dependent, so the suite usually passes and only occasionally hangs. A failing run showed 12 `p25_*` tests
blocked with no CPU use. The baseline (`cf9899c`) passed its one parallel run; the hang appeared in the working tree, and the
changes there only shifted thread timing, since the blocked tests' code was untouched.

**Evidence.** Before the fix, the parallel suite hung in the runs measured. After the fix, 60 of 60 parallel runs
of the same test binary pass (0.04 s each). Single-threaded: 389 of 389.

**Why it matters.** The lock order is a project-wide invariant. An intermittent parallel hang is easy to attribute to
a flaky test, so this entry exists to make the cause findable next time.

## 2026-11-24 — P25-AI-002: Projectile AI style 2, validated but not accepted

**Scope.** Style 2 (private lines 24667–25348) is native in phases A–E: wind and the type 93/968/304 prelude
(A); families 909, 162, 281, 240 (B); 497, 861, 249, 347, 501 (C); 504/954/979, 69/70/621, 166, 300, 306 (D);
the 304 family, 370/371/936, the default branch, the velocity clamp and the type 54 tail (E). The C# presentation
services for dust, gore and sound are IDs 497–509. The AI context gained three wind fields, documented in
`plans/47`. Plan 48 holds the phase split, the comparator, the controls and the open items.

**Fixture evidence.** Every style 2 laboratory case compares the whole packed record (flags, `netUpdate`, damage
and knockback included), the aux state, dust and gore by value, and the RNG stream. Each phase has a control that
produced the expected failure. The 166 client case now passes as an ordinary case.

**Arms.** Four guarded 600-tick arms on build `d22d172a2c53`, all byte-identical to `oracle/mybase.txt` (SHA-256
`54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`), with zero mismatches and zero exceptions. Both
live arms record 718 authoritative transactions, and the shadow Rust tally matches CP150's 6164190 calls.

**Two corrections on the way.** A global edit reached other styles' terminal returns; it was reverted, and the diff
was checked to contain no other style's changes. The laboratory leaked items: the style 2 kills spawned into
`Main.item`, which was not isolated, so tick 0 showed four items against zero. The item array is now swapped per case.
The RNG tail draws were counted by the shadow as 26 extra calls; they are now made in untracked scopes, and the
shadow tally matches CP150.

**Not accepted.** Two items block acceptance:
1. `projectile-lifecycle` reports zero edits on the server tree and **one edit on the pristine tree**
   (`pristine/Terraria/Projectile.cs`, pattern `velocity.X = (velocity.Y = 0f);`, unmodified since 16 October). The
   rewrite would change the stock reference, so it has not been applied. The user must decide.
2. An intermittent divergence in lab-enabled shadow runs: 2 of 11 unguarded runs differed only in the `rng=`
   index on lines 555 and 569, with identical world hashes. Eight runs with the style 2 laboratory call disabled were
   all identical. The cause is not found.

**Limitations.** Sound calls are not compared. The style 2 fixtures do not compare the side effects of a native Kill
on tiles, other projectiles or NPCs; the arms cover those. The row is not admitted on fixtures alone.

**Withdrawn.** The type 166 client divergence was first attributed to the laboratory killing a fresh projectile copy.
That hypothesis is wrong. The cause was a control-flow bug in phase D, now fixed. ABI 23 is not implicated and is
not reopened.

**Status.** NEXT remains `P25-AI-002`. Style 2 is not counted as admitted, and the native ABI remains 24.

## 2026-11-25 — P25-AI-002: determinism closed, lifecycle split, admission held

**Blocker 1 closed by decision.** `pristine/` is the stock decompiled reference and is not a rewrite target. Its one
pending `ManualEdits` decision (`Projectile.cs`, `velocity.X = (velocity.Y = 0f);`) must stay unapplied. The lifecycle
check is now `tools/check-lifecycle.sh`: the server tree must report zero edits, and the pristine tree must report
exactly that one known pending decision and no atomic stamp. The rewriter's lifecycle summary names the pending
decisions and the stamp status. `tools/check-lifecycle.sh` passes on both trees.

**Blocker 2 closed by move.** The style 2 per-tick laboratory cases ran on the tick path in shadow and live modes.
They now run only in AI-only fixture mode (`PROJECTILE_AI_ONLY=1`). With them on the tick path, 2 of 11 unguarded
shadow runs had shifted the generator index on lines 555 and 569 with identical world hashes. With them off, 8 of 8
runs were identical. With them in AI-only mode only, 11 of 11 unguarded lab-enabled shadow runs are byte-identical to
`oracle/mybase.txt`, with zero failure markers. The RNG tail draws and the item leak, both found earlier, are fixed.

**Four guarded 600-tick arms** on build `8a4ef7ce9767`: default, shadow, projectile-live and Rust-live are each
byte-identical to `oracle/mybase.txt`, SHA-256 `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`,
with zero mismatches, zero unexpected-unsupported markers and zero exceptions. Live arms record 718 authoritative
transactions. Run configs:
    [run-config] build=8a4ef7ce9767 ticks=600 cap=1500s PROJECTILE_LAB_GUARD=1 TILE_GRID_SHADOW=unset RUST_LIVE=unset PROJECTILE_SHADOW=unset PROJECTILE_KILL_LAB_FILTER=unset
    [run-config] build=8a4ef7ce9767 ticks=600 cap=1500s PROJECTILE_LAB_GUARD=1 TILE_GRID_SHADOW=unset RUST_LIVE=unset PROJECTILE_SHADOW=1 PROJECTILE_KILL_LAB_FILTER=unset
    [run-config] build=8a4ef7ce9767 ticks=600 cap=1500s PROJECTILE_LAB_GUARD=1 TILE_GRID_SHADOW=unset RUST_LIVE=unset PROJECTILE_SHADOW=unset PROJECTILE_KILL_LAB_FILTER=unset
    [run-config] build=8a4ef7ce9767 ticks=600 cap=1500s PROJECTILE_LAB_GUARD=1 TILE_GRID_SHADOW=unset RUST_LIVE=1 PROJECTILE_SHADOW=unset PROJECTILE_KILL_LAB_FILTER=unset

Ten save hashes unchanged against the CP150 before-set. User world and player md5s are `36be1e8e…` and `f46dbbab…`.
No Terraria process survives. Census: 210 styles, range 1–210, `missing=none`. Release suite 426/426 (no Rust change
since that run). Server and client builds have zero errors.

**Admission is held, not granted.** The arms do not exercise style 2 on the native production path. The routing for
style 2 is in place (`ProjectileBridge.cs`, the scheduler routing list). But the live arms' native context-call count
is 97, exactly CP150's count, and the aiSimpleCalls count is 66, also CP150's. The trace shows a projectile in 29 of
600 ticks and none in the rest, and none of those is style 2. The earlier superseded build reached 139 context calls
only because the style 2 laboratory was on the tick path. So the four arms show no regression, but no live evidence
shows that a style 2 projectile runs through the native production path. Style 2 is validated by fixtures in AI-only
mode and by the arms as a regression check. It is not yet demonstrated end to end. NEXT remains `P25-AI-002`.

**Routing for the next decision.** Either accept style 2 on fixture and regression evidence and say so in the record,
or add a live validation that places a style 2 projectile in the world and checks that the native context count rises.

## 2026-11-25 — P25-AI-002: style 2 admitted as the 151st style

**Admission.** Style 2 is admitted under the plan 48 bar: differential fixtures cover its type-specific branches, RNG
requests and command categories. The fixtures compare the whole packed record (flags included), aux state, dust and
gore by value, and the RNG stream, and each phase carries a control that produced the expected failure. Admission is
on fixture and regression evidence. The production exercise is deferred to `P25-FINAL`, the row that sweeps all 210
styles for live evidence. This row's evidence does not show style 2 running end to end in production. Its routing is
in place (`ProjectileBridge.cs`, the scheduler routing list, line 753), but no run here sends a style 2 projectile
through it. The arms show no regression, which is a different claim.

**What the arms do and do not show.** The four guarded arms are byte-identical to `oracle/mybase.txt` on build
`8a4ef7ce9767`, at SHA-256 `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`. Their live counts are
97 native context calls and 66 simple calls, both identical to CP150. The trace has a projectile in 29 of 600 ticks,
and none is style 2. Those arms therefore do not test most of the admitted styles either. This limitation applies to
all checkpoint evidence, CP150 included, and it is recorded in plan 48.

**Confirmation of the blocker-2 fix.** An earlier build, with the style 2 laboratory on the tick path, reached 139
native context calls. The build now admitted has 97. The difference, 42 calls, is the laboratory's own calls, and
moving the cases to AI-only mode removed exactly those. That is independent evidence for the leak diagnosis, and it
is a cleaner proof than the 11-of-11 determinism set alone. The 139 figure comes from one run.

**Determinism set.** Eleven of eleven unguarded lab-enabled shadow runs are byte-identical to `oracle/mybase.txt`,
with no failure markers. The set was run on the build the four arms used.

**Pristine assertion.** The lifecycle check (`tools/check-lifecycle.sh`) passes on both trees. Its failure path on
the pristine tree is unexercised. Exercising it would require changing the stock reference, which is not
acceptable, so the failure path is known and accepted but not verified.

**Status.** Style 2 is the 151st admitted style, and 59 styles remain. NEXT is `P25-AI-003` (style 3), then styles 5,
6 and 7, then `CP25-155`. ABI remains 24 until `P25-FINAL`.

**Finding: FFI slice borrows across the crate (spans closed modules; modules 2 and 3 are not reopened).** A sweep of
`crates/terraria_rs` found 62 `std::slice::from_raw_parts` / `from_raw_parts_mut` sites: 30 in `projectile.rs`,
24 in `tile_grid.rs`, 6 in `liquid_bridge.rs`, 2 in `unified_random.rs`. Each one borrowed a caller-supplied array with a
caller-supplied count. Two defects follow from that shape:

- `from_raw_parts` is undefined behaviour for a null pointer even with length 0. An empty C# array can marshal as a null
  pointer, so `count == 0` with a null pointer reaches the borrow. The draw list of
  `trs_projectile_setup` (the case fixed first) is one such pointer.
- A negative count cast with `as usize` becomes a huge length.

The fix has two parts. `crates/terraria_rs/src/ffi_slice.rs` makes a zero length return the empty slice without touching
the pointer, and provides `is_bad(ptr, count)` for a negative count or a null pointer with a positive count. Each entry
point that borrows now returns its error code for `is_bad` before it borrows; the code is `-1` in `projectile.rs`, `1`
(`tile_grid`'s `BAD_ARGUMENT`) in `tile_grid.rs`, and `-2` in `liquid_bridge.rs` and `unified_random.rs`. Thirty-five
entry functions gained a guard automatically, and two were guarded by hand (`trs_tile_grid_set_collision_completion_rules`
and the K23 average-direction helper). Pointers that were already checked against a fixed slot count (`trs_projectile_ai_context_*`
require `npc_count == NPC_SLOTS`) and the K23 kill-context pointers (validated in the kill entry) keep their existing checks.

Limits of this record: the sweep was by grep and by script, not by a complete audit of each call's callers, and it did not
measure the pre-change count of unguarded sites exactly, so the per-site numbers above are the sites, not the defects.
Modules 2 and 3 (`tile_grid.rs`, `liquid_bridge.rs`) carry the fix, and anyone deciding about those modules should treat
this entry as part of their history.

**Finding: stack use of the continuation state.** `ProjectileAiContextState` is 4387 bytes, passed to C# by pointer with a
`repr(C, packed)` layout. Release frames of `trs_projectile_ai_context_*` are about 12.8 KB; the style 2 and 3 phase
functions are about 250 bytes each. That is not a production risk on a thread of a few megabytes. The default 2 MiB test
stack still overflows some style 2 tests in debug, because by-value moves of the state multiply through debug temporaries.
The suite passes with a 256 MiB test stack, which is not recorded as a requirement. The remedy, passing the state by
`&mut` inside the continuation without changing the FFI layout, is a separate task.


**Finding: a passing control can be an equivalent mutant (applies to every style).** While validating the style 3 B4 866
link, a steering control passed: the target constant 12 was mutated to 12.1, and the criterion reported PASS. The mutated
value only sets the length of the target vector, and the steering step is a fixed 0.25 that depends on the sign of the
difference. The output is therefore identical for these inputs, so the mutant is equivalent, and its pass said nothing about
the branch. Per-case managed-velocity probes confirmed the steering does run (the target case moves from (1, -2) to
(1.25, -1.25)), so the cause was the choice of mutation, not reachability and not the comparator. The control was rejected
and replaced by a mutation of the step (0.25 to 0.26), which fails all five 866 cases.

The rule now recorded in plan 48: a control must mutate a value on the dependency path from the case inputs to a compared
field, and the note must name the constant and the field it moves. A control that passes is not evidence until that
justification is written. This applies to every style, because the method is the same for all of them.


**Finding: a passing control has exactly one of three explanations (applies to every style).** Across this row, three controls
passed when they should have failed, each for a different reason, and each needed a different remedy:
1. **Equivalent mutant.** The mutated constant does not reach any compared field (866: the target length, where the step is
   sign-dependent). Remedy: mutate a value on the dependency path, and name it.
2. **Branch not executed.** The owner-active gate of the 301 link was unsatisfied at tick −1, so its body was never run in
   that instance. Remedy: run the branch in a state where it executes, which here was tick 0.
3. **Field not compared.** The phase-A comparator masked position, direction, sprite direction and `ai[2]` unconditionally.
   Remedy: compare the field. This case invalidates other phases that share the comparator, so it is the one that needs a
   bounded blast-radius check. Here the bound is style 3 only, because only style 3 selects the reduced comparator.

The control rule now requires a passing control to name which of the three it excludes. Masks are opt-in per phase, with full
comparison as the default.


**Precondition for interpreting any control, above the three-way check.** A control result, pass or fail, is about the program
that ran. Before reading a control, establish that the running artifact was built from the source under test. A stale cdylib
produces a result that belongs to a different program than the one reasoned about. This precedes the taxonomy: equivalent
mutant, branch not executed, and field not compared all explain a pass only once the artifact is known to be the right one.
Here the precondition failed once (a restore without a rebuild) and announced itself by a failure set broader than the boundary
cases. The rule is a restore is complete only when the source is clean and the cdylib is rebuilt after the last edit.


**P25-AI-003 (style 3): admission entry.** Admitted on fixture and control evidence, with the granularity below stated per
phase rather than claimed uniformly. The admitted-styles count moves by one (style 3, as the 152nd, in the roadmap line).

*Hard gates (all passed):* the four guarded 600-tick arms (default, shadow, projectile-live, rust-live) are byte-identical to
`oracle/mybase.txt` (SHA-256 `54776527…`); the client build has zero errors; the census reports `missing=none`;
`tools/check-lifecycle.sh` passes on both trees; the ten canonical save hashes match `saves-after.sha256`; no server survives.
The final clean criterion run on the restored build reports `unexpected=0 expected_set_matched=true result=PASS`.

*Per-phase control granularity (what each phase's control actually achieved):*
- **A:** sound delay (8 to 9, non-301 types) controlled under the full comparator (98 unexpected, the reach of the sound block);
  sound, position, direction, sprite direction, ai[1], localAI and scale compared.
- **B1:** the reset value (1 to 2) controlled, failing `style-3-b1-106-reset` on both ticks. The threshold 45 is an equivalent
  mutant: the B1 reset and the generic link set the same three fields, so it cannot be controlled and is recorded as such.
- **B2:** rotation step (0.4 to 0.41) controlled, failing the two high-sound-else cases.
- **B3, 320/383 chain:** the +0.5 (fails 320 and 383 cases), the 383 +0.35, the 0.95 factor, the clamp 16 (16.5 fails only the
  clamp case), the threshold 10 (11 fails only the exact-threshold case), and the 383 800 reset (L5). The clamp hides a 0.01
  step, so it is observable only at a boundary case, which exists.
- **B3, 182 chain:** the x step 0.25 (0.26), the y step (0.26; fails only cases where y velocity differs from the target, the
  sign-dependence), the gate ai[1] > 10 (9) and < 360 (359), and the 800 range (810); each with a case inside or at its boundary.
  The L6 no-target reset is controlled (value 2).
- **B3 staleness:** the packed `chaseable` of slot 5 is flipped; the case must fail as an expected failure, and it does.
- **B3 blocked line of sight (L8):** the tile column between projectile and NPC; the managed reference rejects the target, and
  the cleared control reacquires it; both pass with PASS markers.
- **B4, 866:** steering (step 0.25 on x and y, and the constant 12 rejected as an equivalent mutant: it sets target length only,
  and the step is sign-based), the reset value (ai[0] 1 to 2, failing both 866 reset cases on both ticks), the localAI gate
  (9 and 359 each fail only their boundary case), the 800 range (810 fails only the 802 case). The D 866 rotation (+0.001) and
  dust are controlled.
- **B4, 301:** the scale write (1.75 to 1.76, outside the owner gate, so it validates only that statement), the dust constant
  (1.76 to 1.77, validated on the inactive path at tick -1 and the active path at tick 0), the owner-body reset value (ai[0] to
  2, tick 0), the PI/30 step (PI/31, tick 0), the MountedCenter move (+0.5 on x, fails the three ai[1] < 30 cases at tick 0), and
  the ai[1] == 1 branch (covered by the `quiet` case, pi/4 to pi/5, tick 0). The `owner-inactive` case is the production-style
  evidence for the inactive path: it deactivates the owner at tick 0 mid-game.
- **B4, generic reset:** the threshold 30 (31 fails the boundary case) and the reset value (L3, L5, L6 batched controls).
- **D:** type 106 rotation (covered by fixtures, **no control**), 866 rotation and dust (controlled), 383 rotation (covered by
  fixtures, **no control**), 301 dust (controlled), the tail rotation (0.4 to 0.41, 38 cases), and the
  sentinel early return (fails its case on both ticks).
- **Presentation-only:** the sound at 301 `ai[1] == 20` (presentation 532) and every other sound call; see the limitation below.

*Comparator bound (style 3 only).* Through the phase-A comparator (`RecordEqualPhaseA3`), position, direction, sprite direction
and `ai[2]` were masked unconditionally, and the other four masks defaulted to masking, across every style 3 phase, until those
masks were removed and the defaults inverted. The reduced comparator is selected only when `expected.AiStyle == 3`
(`_ai3PhaseA && expected.AiStyle==3` at ProjectileBridge.cs line 4585). Every other style, style 2 included, went through the full
`RecordEqual`. So the admitted 151 are not implicated, and no retrofit is owed.

*Production exercise (deferred to P25-FINAL).* The arms carry a projectile in 29 of 600 ticks (verified). The native context-call
count is 97 in the three shadow-enabled arms (shadow, projectile-live, rust-live), identical to the CP150 reference
(verified); the default arm prints no counter. So style 3 made no native AI dispatch calls in those arms, which means the arms did
not exercise style 3's native path. The precise per-style statement awaits `P25-FINAL`'s live dispatch census, which is the
instrument that will settle it.

*Limitations.* (1) Sound is uncompared throughout the method: a sound is presentation, not state, so no mutation can make the
comparator fail on it. Every sound call in every remaining style is covered by trace only, and the 301 sound at `ai[1] == 20` is
an instance. This is a ceiling on what the method can establish, not an owed control. (2) Production exercise is deferred to
`P25-FINAL`, as stated above.

*Case-name finding (beside the three-cause taxonomy).* Two cases did not test what their names claimed. `style-3-b4-301-reset-at-sixty`
at tick -1 runs the inactive owner, so the reset is skipped and D's dust runs; its tick-0 instance tests the reset. And
`style-3-b4-301-rotation-one` reaches the link as ai[1] = 2 (B1 increments first), so it takes the `PI / 30` path, not the
`ai[1] == 1` branch; `style-3-sound-301-quiet` (input 0, arriving as 1) is the case that covers that branch. A case name is a
claim and needs checking like any other.

## P25-STACK-001 (continuation state by `&mut`): PASSED, and the row's premise was wrong

2026-11-25. The row is closed. Its stated premise and scope would have fixed nothing, so the measurements
are recorded here in full, ahead of the result.

### The premise, and what was measured

`plans/41` (row `P25-STACK-001`), `plans/48` and `MACHINE_REPLICATION_GUIDE.md` all said the debug overflow
was "in some style 2 tests", caused by by-value moves of `ProjectileAiContextState` through "every arm of
styles 2 and 3", with the fix scoped to those arms plus `projectile_ai_context_advance`.

Measured with no environment variable, one process per test: **142 of 434 tests overflowed** a 2 MiB thread,
134 in `projectile::tests` and 8 in `projectile::k23_group_tests`. **None was a style 2 or style 3 test.**
Styles 2 and 3 did not overflow because their drivers already ran on a 64 MiB scoped thread (`on_big_stack`),
which is why the defect never appeared there.

A gdb backtrace at the fault settled the mechanism. The overflow is **one frame, not accumulated depth**:

```
#0 kill_step (projectile.rs:6434)
#1 trs_projectile_kill_begin (projectile.rs:9589)
#2 kill_pump_inactive_path_and_layout_are_stable (projectile.rs:10617)
```

Three frames into the crate. `kill_step`'s epilogue restores `0x251498` = **2,430,104 bytes**: a single frame
larger than the whole thread. `kill_step` is ABI 23 (CLOSED), 3,115 lines, and `KillPumpState` was **already**
passed by `&mut`. The cost was the *return* type, `Result<(KillPumpState, KillCommand), i32>`, materialised at
**266** return sites at 4,474 bytes each, none of which debug reuses.

Debug frames before, with their owners: `ai001_prelude_advance` 10,590,584 (style 1); `kill_step` 2,430,104
(ABI 23); `projectile_ai_simple_advance_with_context` 1,669,608; `projectile_ai_context_advance` 1,295,560;
`ai3_advance` 966,616; `scheduler_advance` 657,240 (ABI 24); `ai2_advance_chain` 510,776. Styles 2 and 3 were
about 1.5 MB of some 18 MB, on no overflowing path.

Struct sizes (gdb `ptype /o`): `ProjectileSchedulerState` 10038, `ProjectileAiContextState` 4387,
`KillPumpState` 4374, `KillHostResult` 4289, `ProjectileAiSimpleState` 4361, `ProjectileAux` 3995,
`ProjectileRecord` 273, `KillContext` 213, `KillCommand` 100.

So the plan's **mechanism** was right (by-value large state multiplied through the temporaries of a large
match) and its **function list** was wrong. The scope was widened to the functions that actually hold the
frames, on the plan owner's decision of 2026-11-25, taken on these measurements.

### What changed

`kill_step`, `scheduler_emit_queued`, `scheduler_advance`, `ai001_prelude_advance`,
`projectile_ai_simple_advance` and `_with_context`, `projectile_ai_context_advance`, and all 73
`ProjectileAiContextState` continuations (styles 2 and 3 among them) now take `&mut` state and return
`Result<KillCommand, i32>`, or `Option<KillCommand>` for `scheduler_emit_queued`. 991 by-value return sites
were rewritten by a paren-balanced transformer that aborts rather than guess, never by line regex. Every
`repr(C, packed)` layout and every FFI signature is unchanged, so **there is no ABI change**.

**Transactional semantics preserved on purpose.** `trs_projectile_ai001_resume` must leave the stored state
untouched when a resume fails (the opaque-handle guarantee), so it advances a copy and publishes it only on
success. The same care was taken for `trs_projectile_kill_begin`/`resume`, the two scheduler FFI entries and
the batch-slot path: each left its output untouched on `Err` before, and each still does. Two test sites that
relied on `Copy` to call a continuation twice from the same input now take an explicit copy, so they still
test what they tested.

### Evidence

1. `cargo test -p terraria_rs` is **434 of 434 green with no environment variable**. **0 of 434** tests
   overflow at 2 MiB, checked one process per test, against 142 before. `cargo test --release` is 434/434.
   The `RUST_MIN_STACK` note is removed from `MACHINE_REPLICATION_GUIDE.md`, `plans/48` and `plans/41`.
2. One guarded 600-tick arm, `PROJECTILE_LAB_GUARD=1` confirmed in its run-config line (build
   `55a3b8f707c0`, cap 180s), records 600 ticks with SHA-256
   `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`, byte-identical to `oracle/mybase.txt`.
   Zero `unexpectedly unsupported`, exception and fatal-failure markers; no snapshot line, which is by design
   for the default arm, as in CP150's default log. All six sandbox save hashes are unchanged, the world and
   player md5s are the named `36be1e8e…` and `f46dbbab…`, and no `TerrariaServer.bin.x86_64` survives.
3. Release frames re-measured. `trs_projectile_ai_context_start`/`resume` and
   `trs_projectile_kill_begin`/`resume` are **4,096 bytes** each, down from about 12,800; 4,096 is the largest
   frame anywhere in the release cdylib. The largest debug frame is now about 615 KB (a test function), against
   2,430,104 before: about 3.4x headroom on a 2 MiB thread.

### Both test-harness accommodations are retired

`RUST_MIN_STACK` is needed nowhere and is in no config. `on_big_stack`, the 64 MiB scoped thread, is
**deleted**; the drivers call their inner functions directly. Its own comment called it "a test-harness
accommodation, not a production requirement", and that is now true of nothing in the suite.

### The row's scheduling rationale did not survive the measurement

`plans/41` scheduled this row now because "its cost scales with the number of admitted styles: two styles
today, sixty if deferred to `P25-FINAL`". The cost was in fact concentrated in `kill_step` (266 sites) and
`ai001_prelude_advance` (58), both fixed in size and independent of how many styles are admitted. What scales
is the per-style arms, at 11-16 sites each, which is the cheap part. Doing the row now was still right, because
`projectile_ai_context_advance` does grow by a few return sites per admitted style, but the urgency argument as
written was not supported by the numbers, and it should not be reused as written.

### Limitation

The guarded arm is the same regression net described for styles 2 and 3: it carries a projectile in 29 of 600
ticks, so it shows that this refactor changed no observable behaviour on the paths the arm walks, not that
every converted continuation is exercised. That is adequate for a behaviour-preserving signature change whose
real proof is the 434-test suite, and it is not evidence about live per-style dispatch, which remains
`P25-FINAL`'s business.

---

## P25-KILL-AUDIT-001 closure: shadow and live kill sites (plans/49, 2026-11-25)

**Status: still open.** Steps 0-5 of plan 49 are not re-verified in this entry (the cause record for 73 and 85 is in
the step 1-5 notes). On the current tree the AI-only repro (`repro-3-restored`) reports zero mismatches, and the
guarded arms match the baseline, but the shadow/live audit below finds by-construction kill paths, so the row cannot close.

**Guarded arms (600 ticks, ORACLE_WAIT_CAP=900, build as restored after control C).** All three arms equal `oracle/mybase.txt`,
sha256 `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`:
- default: `reports/projectile-abi25/kill-audit/arm-default.txt` (server log `reports/run-server-192881.log`, no projectile snapshot by design)
- shadow: `reports/projectile-abi25/kill-audit/arm-shadow.txt` (server log `reports/run-server-195195.log`)
- live: `reports/projectile-abi25/kill-audit/arm-live.txt` (server log `reports/run-server-197166.log`)

**killUnsupported.** Shadow and live both print 15 (CP150: 8; plan 48, P25-AI-002: 10). Plan 48 attributed the 10 to two
style-2 lab kills. The remaining 5 are not attributed: the logs do not give a per-type breakdown, and the increments come
from the native kill-type gate in `kill_step` (`projectile.rs`, the `Err(-10)` check near line 6682). The default arm
prints no counter because the laboratory is off.

**Plan grep** (`unexpectedly unsupported|Exception|FATAL`) over the three arm logs and the three server logs: zero matches.
A case-insensitive `fatal` search matches only `schedulerFatalProofs=1` (a proof count, per plan 48).

**Invariant lines.** Shadow and live each log 23 `Invariant Failed` lines (10 `ReserveForLocalPlayer`, 13 `SyncProjectile
owner (255) must match spawner (0)`). The default arm logs none. The same 10/13 split appears in pre-plan shadow-config logs
(`reports/projectile-abi25/checkpoint-150/shadow.log`, `reports/projectile-p24-000/shadow.log`, back to 2026-11-23), so they
are pre-existing and not new under shadow or live. Not fixed here. **Limitation:** they are invariant messages in the server's own
output and were not traced to a cause in this step.

**Kill-site audit (`ProjectileBridge.cs`, pristine lines not cited; current file lines only).** "By construction" means the
managed record reaches the compared result (the same defect shape as the removed whitelist). The Rust side adopts a host
record when `has_projectile_delta` is set (`kill_step` near line 6597; `scheduler_advance` near 5713; `ai001_prelude_advance`
near 1072). Where a site was not traced to a specific adopt line, that is stated.

| Site (line) | Function | Verdict |
|---|---|---|
| 812 | ExecuteSchedulerContextAi, kind 2: `Kill()` then managed `Pack` into result with delta | Yes, by construction (adoption path not traced to the exact line) |
| 1467 | ExecuteSchedulerSimpleAi, kind 2: staged `Apply`, `Kill()`, managed `Pack`, delta | Yes, same shape |
| 1679, 1685, 1693 | ExecuteSchedulerComponent: `Kill(); return;` | No substitution; no delta; the kill effect is not compared natively here |
| 1823-1828 | KillCommonSweepBody: native commit vs managed `csharp` | No; a real comparison |
| 1851 | KillCommonSweepBody, kind 5 (damage): host result `Record=csharp` | Yes: the managed post-kill record is fed back and adopted |
| 2165 | KillRun: unsupported counter | No substitution |
| 2236 | KillRun: damage tape replays managed records (taped at 2515) | Yes for the damage step |
| 2254-2290 | KillRun child / keyed / nebula kinds | No record substitution; not verified |
| 2364 | KillRun: lightning prepare tape | Likely yes; not traced |
| 3828, 3834 | ExecuteKillCommand: managed `Damage()` / `SelfHurtPlayers()` then `Pack` with delta | Yes |
| 3962 | ExecuteKillCommand: validation, returns status -1 | No |
| 691, 696, 719 | ExecuteSchedulerCommand: 719 managed `Pack` with delta; 696 `Kill()` only | 719 yes; 696 no |
| 625-638 | UpdateAll: managed `Pack` into batch inputs (629); status check (638) | Inputs are managed; not a result substitution |
| 678 | RunNativeUpdate: passes managed players and NPCs | Input, not result |
| 2758, 2778 | ReferenceKillChildren / ReferenceKillKeyedChildren: managed child kills | No; not compared |
| 5725-5770 | C4 fixtures: managed `Kill()` for setup | No; setup only |

**Test suite:** 436 passed, 0 failed (434 at CP150 plus two new test functions in the working tree).

**Saves:** the ten files in `/home/luis/.cache/ref-sandbox-1` match `reports/projectile-abi25/kill-audit/saves-before.sha256`.

**Leftover servers:** none. **git status at the step 7 check:** `PORT_PLAN.md`, `ProjectileBridge.cs`, `plans/48`, `projectile.rs` modified; `plans/49` untracked. This entry, `STEPS.md` and the plan 48 outcome were written after that check and are also uncommitted. Nothing committed.

**Admission of styles 73 and 85 is unchanged.** Decision for the user.

### Follow-up: killUnsupported breakdown and site 2364 (plan 49 step 6, 2026-11-25)

**killUnsupported per type/style (shadow, 600 ticks, two traced runs with identical counts).** Temporary trace lines were
added to the `KillRun` unsupported branch, the cdylib was not changed, and the file was restored from a saved copy (`cmp` ok,
`git diff` shows no trace lines, server rebuilt with `csc exit=0 errors=0`; see `reports/projectile-abi25/kill-audit/build-server-after-trace-restore.txt`).
Trace logs: `reports/run-server-208789.log` and `reports/run-server-214042.log` (outputs `trace-shadow.txt` and `trace2-shadow.txt`, both
sha256 `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`, equal to the baseline).

| type | style | hits |
|---|---|---|
| 0 | 110 | 2 |
| 0 | 69 | 2 |
| 0 | 85 | 2 |
| 226 | 42 | 2 |
| 536 | 101 | 2 |
| 720 | 148 | 2 |
| 919 | 176 | 2 |
| 734 | 0 | 1 |

Total 15. All lines have status -10 and `LaboratoryGuard.Active=0`. The six type-0 hits have a stack that goes through
`RunAiContextCaseSeeded`, `AiPureChecks` and `SnapshotTick` (`Projectile.Kill` is hooked), so they are the AI laboratory's
own fixtures reaching the production kill hook, not world kills.

**Why type 0.** Fixtures that set no `Type` run as type 0, and type 0 is not in the phase-0 gate lists. Four fixtures in
`ProjectileBridge.cs` set no `record.Type`: `style-69-tether`, `style-85-beam`, `style-85-beam-npc-gone` and
`style-110-invalid-town-target`. The fixtures for styles 42, 101, 148 and 176 set their own types (226, 536, 720, 919). **This
breaks the rule-6 claim for style 85:** the fixture named `style-85-beam` does not run a beam projectile, so the earlier 85
failure and any pass of that fixture say nothing about the beam type. Not fixed here; the admission of 85 is unchanged.

**Gate and attribution of the change from 10 to 15.** The phase-0 gate lists in `projectile.rs` are identical to HEAD (234 and
298 entries), so the gate itself did not change. The fixtures for styles 42, 69, 101, 110, 148, 176 and `style-85-beam` already
exist in HEAD. The only new kill fixture is `style-85-beam-npc-gone` (working tree, not in HEAD), and it accounts for at most two
hits. The style-5 phase-A block added in the working tree (`RunAi5PhaseACases`) hits no unsupported type. **The remaining
three to five extra hits are not attributed**: the traces give type and style, not the fixture name. Attribution needs one
more trace that prints the case name, which was not run.

**Site 2364 (command kind 47, lightning prepare) verdict: by construction, yes.** The C# branch at 2364 takes `entry.Record` and
`entry.Aux` from the tape and returns them with `HasProjectileDelta=1`, and also returns `entry.TreeTop` in `Ints[0]`. Rust adopts
the host record when the delta is set (`kill_step`, near line 6597). The tape entry is written at line 2889 in
`ReferenceLightningDeath`, after the managed `PrepareLightningDeath` runs, as a managed `Pack` of the projectile. So the native
prepare arithmetic is never compared at this step, and the record it returns is the managed snapshot. Same shape as the damage
replays at 1851 and 2236.

**Final checks.** `cargo test -p terraria_rs`: 436 passed, 0 failed. Saves: all ten files match `saves-before.sha256` (path-normalized).
No TerrariaServer left running. `git status --short`: `LOG.md`, `PORT_PLAN.md`, `STEPS.md`, `ProjectileBridge.cs`, `plans/48`,
`projectile.rs` modified; `plans/49` untracked. No commits.

### Follow-up 2: name-tagged attribution and style-85 fixture type (plan 49 step 4(c), 2026-11-25)

**Attribution (trace run `reports/run-server-225109.log`, output `trace3-names.txt`, sha256 baseline).** Temporary case-name trace,
removed afterwards (`cmp` ok to the pre-trace copy, no trace text in `git diff`).

| case name | type | style | hits | in HEAD |
|---|---|---|---|---|
| style-110-invalid-town-target | 0 | 110 | 2 | yes |
| style-69-tether | 0 | 69 | 2 | yes |
| style-85-beam-npc-gone | 0 | 85 | 2 | no (working tree) |
| style-42-crystal-leaf-inactive | 226 | 42 | 2 | yes |
| style-101-projectile-key | 536 | 101 | 2 | yes |
| style-148-star-spawner | 720 | 148 | 2 | yes |
| style-176-no-target | 919 | 176 | 2 | yes |
| style-154-void-lens | 734 | 0 | 1 | yes |

Total 15. The 734 hit's stack is `Projectile.AI_154_VoidLens` under `RunAiContextCaseSeeded`. The plain `style-85-beam` fixture
had no hit in this run.

**Hypothesis verdict: refuted for the counter.** The whitelist was in the C# kill handler, after the begin call. HEAD's `KillRun`
calls `trs_projectile_kill_begin` (HEAD line 2161) and counts -10 (HEAD line 2164) before any whitelist logic, so HEAD would count
the same fixture kills. Seven of the eight hitting fixtures already exist in HEAD; the only new one is `style-85-beam-npc-gone`.
The 10-to-15 change is therefore not explained by the whitelist removal. The cause is still unattributed.

**Plan 48's "style-2 lab kills" is unsupported.** No hit has style 2 in any trace (two runs, 15 hits each).

**Style-85 fixtures.** Pristine assigns aiStyle 85 only in the type-456 branch of `SetDefaults` (Projectile.cs lines 5284-5288), so
456 is the real type. `style-85-beam` and `style-85-beam-npc-gone` now set `record.Type=456` (two edits, nothing else changed).
cdylib (`cargo build --release`: Finished) and server (`csc exit=0 errors=0 warnings=700`) rebuilt.
Repro (`PROJECTILE_AI_ONLY=1 PROJECTILE_SHADOW=1`, `reports/projectile-abi25/kill-audit/repro-85fix.log`, server
`reports/run-server-229360.log`): zero MISMATCH lines, `PROJECTILE-CRITERION unexpected=0 ... result=PASS`.

**Stop: the pass is vacuous for the kill.** Type 456 is in neither phase-0 gate list (`projectile.rs`), so the fixture's kill
returns -10 and `KillRun` returns without comparing anything (killUnsupported=44 in that repro run). The corrected fixture passes
on its AI fields only. It says nothing about the kill, and per rule 4 it is not evidence that the 85 beam kill is correct. Not
fixed; the guarded arms were not run for this reason. Admission of 73 and 85 is unchanged.

**Suggested types for the two fixtures left alone (for the user to decide):** style-69-tether should use type 404 (pristine
Projectile.cs line 4854, the only aiStyle 69 assignment); style-110-invalid-town-target should use type 584 (line 6347, the only
aiStyle 110 assignment). Neither change was made.

**Final checks.** `cargo test -p terraria_rs`: 436 passed. Saves: unchanged (path-normalized compare). No TerrariaServer left.
`git status --short`: same seven entries as before, no commits.

**Guarded arms on the current tree (style-85 fixtures at type 456; `ORACLE_WAIT_CAP=900`, `PROJECTILE_LAB_GUARD=1`, 600 ticks, run one at a time).**
All three equal `oracle/mybase.txt` (sha256 `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`):
- default: `reports/projectile-abi25/kill-audit/arm2-default.txt`, server log `reports/run-server-230222.log`. No counter (laboratory off).
- shadow: `reports/projectile-abi25/kill-audit/arm2-shadow.txt`, server log `reports/run-server-230302.log`. killUnsupported=15 (unchanged from the traced runs).
- live: `reports/projectile-abi25/kill-audit/arm2-live.txt`, server log `reports/run-server-232053.log`. killUnsupported=15.
- Plan grep (`unexpectedly unsupported|Exception|FATAL`) over the three arm logs and the three server logs: zero matches. No MISMATCH lines in any server log.
- The 15 is the same count as before the 456 change. Case names were not traced in these runs, so whether the two style-85 hits now come from type 456 is not checked here.
- Saves: unchanged. No servers left. git status: same seven entries, no commits.

### Follow-up 3: type 456 in the native kill gate, fixture types 404 and 584 (plan 49 step 4(c), user decisions, 2026-11-25)

**Pristine check first.** Pristine `Kill()` (Projectile.cs 71771 onward) has no branch for type 456 or AI style 85. Its only
`friendly`-dependent damage branch (71805) is inert for this hostile projectile (`hostile = true` at 5289). The generic kill path
therefore applies, so routing 456 into the native gate does not route it into a path missing its kill behaviour.

**Gate change.** Type 456 added to gate list A (`projectile.rs`, phase-0 gate), beside its neighbours 452-454, which are in list A.
Test added first: `kill_pump_admits_type_456_hostile_beam_through_the_generic_kill_path`. Before the change it failed with
`left: -10, right: 0`. After the change it passes.

**Build output.** `cargo build --release`: Finished (cdylib). `tools/build-server.sh`: `csc exit=0 errors=0 warnings=700`.

**Fixture types (only `record.Type` changed).** `style-69-tether` set to type 404 (pristine line 4854). `style-110-invalid-town-target`
set to type 584 (pristine line 6347). `style-85-beam` and `style-85-beam-npc-gone` set to type 456 (earlier edit, pristine 5284-5288).

**AI-only repro after the gate change and both fixture changes** (`reports/projectile-abi25/kill-audit/repro-456gate.log`, server
`reports/run-server-240414.log`): zero MISMATCH lines, `PROJECTILE-CRITERION unexpected=0 ... result=PASS`. killUnsupported 44 to 36.
Kill count unchanged at 76. The 85 kill now reaches the comparison at `KillRun` (the `RecordEqual` at about line 2508, reached when
kill-begin returns 0), instead of returning -10 before it. The 8-hit drop is not traced by fixture name.

**Step 5 mutation control on the 456 kill path.** `projectile.rs` was saved to the scratchpad and one compared value was broken for
type 456 only: `time_left` forced to 1 after the phase-0 zeroing. Repro (`reports/projectile-abi25/kill-audit/control-456-timeleft.log`,
server `reports/run-server-241888.log`): four `[PROJECTILE] MISMATCH tick -1 Kill type=456 recordByte=75 auxByte=-1` lines,
`PROJECTILE-CRITERION unexpected=4 ... result=FAIL`. The mutation was then removed: `cmp` ok to the saved copy, marker count 0.
Rebuild output in `reports/projectile-abi25/kill-audit/build-cdylib-after-456-restore.txt` (cdylib `Finished`, server `csc exit=0 errors=0`).
The record byte 75 reported here was not re-mapped to a field name in this step.

**Type 404 is not in the native kill gate.** Its kill returns -10 (vacuous). The user approved only 456, so 404 was not added. Type 584 is
already in list A, so the 110 fixture's kill is compared.

**Guarded arms** (600 ticks, `ORACLE_WAIT_CAP=900`, `PROJECTILE_LAB_GUARD=1`, one at a time). All three equal `oracle/mybase.txt`
(sha256 `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`):
- default: `reports/projectile-abi25/kill-audit/arm3-default.txt`, server `reports/run-server-243195.log`. No counter.
- shadow: `reports/projectile-abi25/kill-audit/arm3-shadow.txt`, server `reports/run-server-243466.log`. killUnsupported=11 (was 15).
- live: `reports/projectile-abi25/kill-audit/arm3-live.txt`, server `reports/run-server-245965.log`. killUnsupported=11 (was 15).
- Plan grep (`unexpectedly unsupported|Exception|FATAL`) over the arm logs and server logs: zero matches. No MISMATCH lines.
- The drop of 4 is consistent with the two admitted gate types (456 for the 85 fixtures and 584 for the 110 fixture) removing their -10 hits.
  Not traced by name in this run, so the split is not confirmed.

**Final checks.** `cargo test -p terraria_rs`: 437 passed, 0 failed. Saves: unchanged (path-normalized compare). No TerrariaServer
running. `git status --short`: `LOG.md`, `PORT_PLAN.md`, `STEPS.md`, `ProjectileBridge.cs`, `plans/48`, `projectile.rs` modified;
`plans/49` untracked. No commits. Admissions of 73 and 85 unchanged.

### Follow-up 4: type 404 in the native kill gate, style-69-tether fixture (user approval, plan 49 step 4(c), 2026-11-25)

**Pristine check.** Pristine `Kill()` (Projectile.cs 71771 onward) has no branch for type 404 or AI style 69. The type-404 record
is `friendly = true` (SetDefaults line 4855), so the friendly-dependent damage branch (line 71805) applies to the flag but sits
inside `aiStyle == 16` (block starts at 71799), which is inert for style 69. The only other type-set test is
`DontCancelChannelOnKill` (line 71790), which the native context already carries. No type-specific kill behaviour is missing from
native `kill_step`, so the change was not stopped.

**Gate change.** Type 404 added to gate list A, beside its neighbour 405 (also in list A). The gate is nested
(`if !matches!(A) { if !matches!(B) { return Err(-10) } }`), so a type in A or B passes and only a type in neither returns -10.
Either list gives the same behaviour; A was chosen by proximity.

**Test first.** `kill_pump_admits_type_404_style_69_tether_through_the_generic_kill_path`: failed before the change with
`left: -10, right: 0`, and passes after.

**Build output.** `cargo build --release`: Finished (cdylib). `tools/build-server.sh`: `csc exit=0 errors=0 warnings=700`.
Quoted in `reports/projectile-abi25/kill-audit/build-cdylib-after-404.txt`.

**AI-only shadow repro after the change** (`reports/projectile-abi25/kill-audit/repro-404gate.log`, server
`reports/run-server-252810.log`): zero MISMATCH lines, `PROJECTILE-CRITERION unexpected=0 ... result=PASS`. killUnsupported 36 to 34,
the two style-69 hits no longer returning -10. Kill count unchanged at 76. The 69 kill reaches the comparison (`RecordEqual` in
`KillRun`, reached when kill-begin returns 0). No mismatch, so no step 3 classification was needed.

**Step 5 mutation control on a 404 kill-path field.** `projectile.rs` saved to the scratchpad. `position_x` of type 404 was increased
by 1.0 after the original-position copy in phase 0, then rebuilt. Repro (`reports/projectile-abi25/kill-audit/control-404-positionx.log`,
server `reports/run-server-253676.log`): two `[PROJECTILE] MISMATCH tick -1 Kill type=404 recordByte=8 auxByte=-1` lines,
`PROJECTILE-CRITERION unexpected=2 ... result=FAIL`. Restored: `cmp` ok to the saved copy, marker count 0. Rebuild in
`reports/projectile-abi25/kill-audit/build-cdylib-after-404-restore.txt` (cdylib `Finished`, server `csc exit=0 errors=0`).

**Byte-to-field mapping (from the `NativeProjectileRecord` layout in `ProjectileBridge.cs`, `Pack=1`, declaration order).**
- `Active` at offset 1; `PositionX` at 6 (bytes 6-9); `PositionY` at 10; `Type` at 59; `Owner` at 63; `Key` at 67; `AiStyle` at 71;
  `TimeLeft` at 75 (bytes 75-78).
- The 456 control's `recordByte=75` is the first byte of `TimeLeft`. That is the field the mutation changed.
- The 404 control's `recordByte=8` lies in `PositionX` (bytes 6-9). The mutation adds 1.0 to a float, so the first differing byte is
  8, not 6; the reported index is the first differing byte, not the field start.
- **Correction:** the earlier plan wording "offset 75 `active`" for style 73 is inconsistent with this layout. Offset 75 is `TimeLeft`,
  and `Active` is at offset 1. The plan's field naming should be checked against this table.

**Type 584 (style-110 fixture)** was already in list A (unchanged here).

**Guarded arms** (600 ticks, `ORACLE_WAIT_CAP=900`, `PROJECTILE_LAB_GUARD=1`, one at a time). All three equal `oracle/mybase.txt`
(sha256 `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`):
- default: `reports/projectile-abi25/kill-audit/arm4-default.txt`, server `reports/run-server-254480.log`. No counter (laboratory off).
- shadow: `reports/projectile-abi25/kill-audit/arm4-shadow.txt`, server `reports/run-server-254644.log`. killUnsupported=9 (was 11).
- live: `reports/projectile-abi25/kill-audit/arm4-live.txt`, server `reports/run-server-257157.log`. killUnsupported=9 (was 11).
- Plan grep over arm logs and server logs: zero matches. No MISMATCH lines.

**Final checks.** `cargo test -p terraria_rs`: 438 passed, 0 failed. Saves: unchanged (path-normalized compare). No TerrariaServer
running. `git status --short`: `LOG.md`, `PORT_PLAN.md`, `STEPS.md`, `ProjectileBridge.cs`, `plans/48`, `projectile.rs` modified;
`plans/49` untracked. An untracked `plans/50-kill-handoff-checkpoints.md` also appeared that this work did not create; it was left
untouched. No commits. Admissions of 73 and 85 unchanged.

### Plan 50 step 1: handoff site map (no edits; stop for a plan-table mismatch)

Re-located in `ProjectileBridge.cs` (current file) and `projectile.rs`. Rust adoption: `kill_step` (near 6593-6600) replaces
`state.record`/`state.aux` with the host record only for `KILL_COMMAND_DAMAGE` (5), `KILL_COMMAND_SELF_HURT` (7) and
`KILL_COMMAND_LIGHTNING_PREPARE` (47). `scheduler_advance` near 5713 and `ai001_prelude_advance` near 1072 adopt as well.

| Site (current line) | Method | Rust command | Adopting function | Arms | Checkpointable |
|---|---|---|---|---|---|
| 1851 | `KillCommonSweepBody` (1819) | kind 5, census loop | `kill_step` | laboratory kill census | **Not as-is.** The managed `Kill()` already ran (line 1823) before the pump, so no pre-damage managed record exists. Needs the census to Pack before its reference Kill. |
| 2236 | `KillRun` (2132), kind 5 tape | kind 5 | `kill_step` | production hook: shadow, live, lab | Yes: capture `Pack` before the managed `Damage()` in `ReferenceDamage` (tape producer, `DamageRecords.Add` near 2515). |
| 2244 | `KillRun`, kind 7 tape | kind 7 | `kill_step` | same | Yes: producer near 2530 (`SelfHurtRecords`). |
| 2362 (cited as 2364) | `KillRun`, kind 47 | kind 47 | `kill_step` (`host_ints[0]` too) | same | Yes: producer at 2889 (`LightningPrepares`); capture before `PrepareLightningDeath`. |
| 812 | `ExecuteSchedulerContextAi` (810) | kind 2 | `scheduler_advance`/`ai001` path | scheduler (shadow/live) | Not as-is. `Apply` runs before the kill, so a Pack after `Apply` is not independent. The laboratory has no separate managed record at this point. Needs the reference record passed to the pump. |
| 1467 | `ExecuteSchedulerSimpleAi` (1458) | kind 2 | same | same | Same as 812. |
| 719 | `ExecuteSchedulerCommand` (681) | every host command with delta | `scheduler_advance` (~5713) | scheduler (shadow/live) | Not traced in this step. The live projectile is the executor and the native staged record before each command was not yet compared with the live state. |
| 3828 / 3834 | `ExecuteKillCommand` (2963), kinds 5/7 | kind 5/7 via the kill executor | `kill_step` | not traced | Not traced; the executor does not receive the native state record, so a checkpoint needs `KillRun` to pass `state.record` through. |

**Mismatch with the plan table (stop).** Plan 50 lists "the kind 6/7/44/45/46/49 tape arms" under site 2236. I checked each
handler body in `KillRun` (kind 6 at 2238, kind 44 at 2350, 45 at 2354, 46 at 2358, 49 at 2370): none assigns
`HasProjectileDelta` or a `Record`, and `kill_step` adopts only kinds 5, 7 and 47 (line 6593). Kinds 6, 44, 45, 46 and 49 are
not handoffs, so they are excluded from the checkpoint set. Kind 47 at 2362 is the real lightning handoff and matches the table's
2364 row.

Baseline (plan 50 step 0) runs: see `reports/projectile-abi25/kill-audit/base5-*`. The plan stops here before any checkpoint
edit because of the table mismatch above.

### Plan 50 step 1, completed: 719, 3828/3834, and what the non-checkpointable sites would need

**3828 / 3834 (`ExecuteKillCommand`, kinds 5 and 7).** Called only in live mode (`KillRun`, the `if(live)` branch near line 2232).
That branch applies the native staged record to the managed projectile (`Apply(projectile, ref staged, ...)`) and then calls
`ExecuteKillCommand`. So at the handoff, the managed pre-service record is the `Apply`/`Pack` round trip of the native record:
a checkpoint there compares the native record with itself and proves nothing. Verdict: **covered by the shadow tape checkpoints**
for the same command kinds (kind 5 at 2236 for 3828; kind 7 at 2244 for 3834), since shadow runs the same command through the
tape-producing reference. Live-only sites need no separate checkpoint, per plan 50 step 3.2.

**719 (`ExecuteSchedulerCommand`, every host command, called from `UpdateAll` near line 630).** The first statement of
`ExecuteSchedulerCommand` (line 683) applies `state->Record` to the live projectile before the command runs. So at the handoff, the
managed record equals the native record by construction. A checkpoint would be a round trip, the same tautology as 3828/3834.
Verdict: **not checkpointable per command**. The only independent managed comparison is whole-update: `RunNativeUpdate`
(line 673) and the harness comparison at about line 4967 (`__PortDiagUpdateReference(4)` against a native update). Mid-update native changes
that are overwritten by an adopted delta are not compared by that whole-update check. This is the same defect shape as the
removed whitelist, and it stays open for 719.

**1851 (`KillCommonSweepBody`, kind 5 census).** The managed `Kill()` already ran before the pump (line 1823, `p.Kill()`), so no
managed record exists at the damage handoff. What it would need: a managed record captured inside the managed `Damage()` of that same
kill, from `ReferenceDamage` (the producer that already feeds `DamageRecords` near 2515). That means the census must run its managed
Kill with a `KillTape` pushed (as `KillRun` does at about 2160), so the damage producer can Pack before `Damage()`. Then the census
can compare the native staged record against that tape entry at kind 5.

**812 and 1467 (`ExecuteSchedulerContextAi`, `ExecuteSchedulerSimpleAi`, kind 2).** The managed `Kill()` is executed on the pump's own
projectile after `Apply(projectile, ref staged, ...)`, so a Pack after `Apply` is not independent. The laboratory's managed reference
(`RunAiContextCaseSeeded`, `reference.__PortDiagAI()`) reaches its own `Kill()` through the hook, and `KillRun` already Packs that
reference's record as `before` (about 2140). What it would need: capture that `before` record (or the reference's pre-Kill Pack) into a
static keyed by tick and type, then compare the native staged record against it at the kind-2 command, before `Apply` and `Kill()`.
The pump itself would not be restructured.

### Plan 50 step 2, kind-5 tape checkpoint (site 2236): added, one new Fail, stopped for classification

**Baselines (plan 50 step 0, valid).** Shadow: 621 s, no suspend in its window, hash = `54776527...` (baseline), killUnsupported=9,
`reports/projectile-abi25/kill-audit/base6-shadow.txt`. Live: 650 s, no suspend, hash = `54776527...`, killUnsupported=9,
`reports/projectile-abi25/kill-audit/base6-live.txt`. The earlier shadow/live "hangs" are explained by a laptop suspend (17:40:41 to
22:31:13, `journalctl`), not by the tree.

**Checkpoint added (one site, kind 5 only).** `KillTape` gained `DamagePreRecords`/`DamagePreAux`. `ReferenceDamage` Packs the
managed record before `reference()` (the managed `Damage()`), and stores it next to the existing post-service entry. At the kind-5
replay (`KillRun`, the `command.Kind==5` tape branch) the native `state.Record`/`state.Aux` are compared with that pre-service entry
before the adopted result is built. A mismatch is reported through `Fail` as `Kill damage checkpoint command=5 type=... recordByte=...
auxByte=...`. Build: `csc exit=0 errors=0 warnings=700`. The first build failed on `ref` to a list indexer (fixed with locals).

**AI-only shadow repro** (`reports/projectile-abi25/kill-audit/cp1-repro.log`, server `reports/run-server-271270.log`): PASS, zero
MISMATCH, zero checkpoint failures. The laboratory's kill fixtures do not reach the kind-5 tape, so this run does not exercise it.

**Shadow arm** (`reports/projectile-abi25/kill-audit/cp1-shadow.log`, server `reports/run-server-271543.log`): hash equals the baseline
(`54776527...`), killUnsupported=9, no suspend in its window, 615 s. **One new Fail:**
`[PROJECTILE] MISMATCH tick -1 Kill damage checkpoint command=5 type=283 recordByte=8 auxByte=-1`.
- recordByte 8 is inside `PositionX` (bytes 6-9) of the record layout (see Follow-up 4).
- Pristine: type 283 is `aiStyle = 1` (SetDefaults, Projectile.cs 3702-3704). The style-1 branch of `Kill()` (71900-71915) only
  spawns particles (`Main.rand` plus `RequestParticleSpawn`), with no position write. The `aiStyle == 48` block (71844) does not apply.
- The classification (step 3: a/b/c/d) is **not established**: I have not captured the two float values, and I have not shown
  which managed write before `Damage()` moves `position`, or whether the native state lacks it. Per the plan this is a stop; I
  did not fix anything and did not classify.
- Next evidence needed: log the managed and native `PositionX` values for type 283 at the checkpoint, and trace the managed writes to
  `position` between the managed `Kill()` entry and `Damage()`.

**Status.** The checkpoint stays in the working tree as a diagnostic. It makes the shadow arm's `Fail` count non-zero, though the
hash still matches. Step 2 for kinds 7 (2244) and 47 (2362) has not started. Step 4 control for kind 5 has not been run.

**Checks.** `cargo test -p terraria_rs`: 438 passed. Saves: unchanged. No TerrariaServer left. `git status --short`: unchanged set,
plus the new `plans/50` untracked file. No commits.

### Plan 50 step 2, kind 5 (2236) closed: the type-283/286 PositionX checkpoint Fail was a real Rust defect

**Trace (temporary, removed).** At the kind-5 checkpoint for type 283 the values were: native `px=10 py=20.75`, managed
`px=9.5 py=20.25`, both `w=80 h=80` after the resize, and `before px=47.5 py=58.25` (the record at `KillRun` entry, before any
managed or native kill step). Floats are `41200000` (native) vs `41180000` (managed) for PositionX.

**Cause (class a, Rust).** Pristine `Kill()` for type 283 (Projectile.cs 77570-77575) and type 286 (77656-77661) moves the
record to its centre with C# integer division: `position.X += width / 2; ... width = 80; position.X -= width / 2`. The
managed record had width 5, so `width / 2` is 2, but the Rust arm (`resize_projectile_record`) used the exact half (`width as f32 * 0.5 = 2.5`).
Both sides then differ by 0.5 in X and Y, which is exactly what was seen. The Rust first-difference report is recordByte 8 (PositionX).

**Fix (Rust only).** `projectile.rs`, the 283/286 effect step: for types 283 and 286 the arm now applies the pristine order with integer
halves (`position += (width/2)`, `width = 80`, `position -= 80/2`). Other types keep `resize_projectile_record`.

**Test (fails before, passes after).** `kill_pump_type_283_resize_uses_integer_half_width_like_pristine` loops over 283 and 286:
width and height 5, position (47.5, 58.25). Before the fix: `left: 10.0, right: 9.5` (reproduces the traced native value). After: passes.

**Checkpoint results after the fix.** Shadow arm (`reports/projectile-abi25/kill-audit/fix286-shadow.log`, server
`reports/run-server-283998.log`): zero checkpoint Fails, zero MISMATCH, hash `54776527...` (baseline), killUnsupported=9, no suspend
in the run window, 617 s. An earlier intermediate run (`fix283-shadow`, server `reports/run-server-280765.log`) showed the same
defect on type 286, which led to the extension above. The three intermediate builds are quoted in `build-cdylib-after-283-fix.txt` and
`build-cdylib-after-286-fix.txt`.

**Mutation control (kind 5).** `position_x += 0.25` for type 283 after the resize (`MUTATION-K5-CONTROL`). Shadow run
`reports/projectile-abi25/kill-audit/k5control-shadow.log`, server `reports/run-server-286444.log`: `MISMATCH tick -1 Kill damage
checkpoint command=5 type=283 recordByte=8 auxByte=-1`, so the checkpoint fires. recordByte 8 is inside `PositionX` (bytes 6-9).
Restored: `cmp` ok to the saved copy, marker count 0, rebuild quoted in `build-cdylib-after-k5-restore.txt` (cdylib `Finished`, server
`csc exit=0 errors=0 warnings=700`).

**Status.** Kind 5 is closed. Kind 7 (2244) and kind 47 (2362) checkpoints are not yet added, and their controls and the three guarded
arms are still to do. The 1851, 812, 1467 and 719 sites remain uncovered as recorded in the step 1 notes. No gate, admission or mask
changed. Test count 439. Saves unchanged. No servers left. `git status --short`: unchanged set, plus untracked `plans/49` and `plans/50`.

### Plan 50 closed (2026-11-26): kinds 5, 7 and 47 checkpoints, controls, final arms

**Site map (step 1, from the earlier entry; unchanged).** Covered: 2236 (kind 5), 2244 (kind 7), 2362 (kind 47), and 3828/3834 via
the shadow tape checkpoints (live-only executors). Not covered as-is: 1851 (census: needs a KillTape pushed around its managed Kill),
812 and 1467 (scheduler kind 2: needs the reference's pre-Kill record passed to the pump), 719 (whole-update reference only).

**Kind 5 (2236).** Checkpoint added (pre-service Pack in `ReferenceDamage`, compared at the replay). The first shadow run found a
real Rust defect in the centre resize for types 283 and 286. Pristine `Kill()` uses C# integer halves (77570-77575 for 283;
77656-77661 for 286); Rust used the exact half. The fix (types 283 and 286 only) and the test
`kill_pump_type_283_resize_uses_integer_half_width_like_pristine` (loops over 283 and 286, width 5) fail before and pass after.
Mutation control (`position_x += 0.25` for 283 after the resize): `MISMATCH ... command=5 type=283 recordByte=8` (PositionX bytes 6-9),
so the checkpoint fires. Restored with `cmp`; rebuild quoted in `build-cdylib-after-k5-restore.txt`.

**Kind 7 (2244).** Checkpoint added (`ReferenceSelfHurt` pre-Pack; compared at the kind-7 replay). Shadow run
(`reports/projectile-abi25/kill-audit/k7-shadow.log`, server `reports/run-server-290041.log`): zero checkpoint lines, hash equal to baseline,
killUnsupported 9, no suspend. Mutation control: `position_x += 0.25` at the type-1117 self-hurt arm (`MUTATION-K7-CONTROL`),
shadow run `k7control-shadow.log` (server `reports/run-server-292230.log`): **zero checkpoint lines**. The control did not fire, so under
plan 49 rule 4 the type-1117 self-hurt branch (`local_ai[0]==3`, owner == my_player) is not executed by the 600-tick shadow arm. Kind 7 is
**not exercised by the arms**; the checkpoint is correct but unverified in the arms. Restored with `cmp`; rebuild in
`build-cdylib-after-k7-restore.txt`.

**Kind 47 (2362).** Checkpoint added (pre-Pack before `PrepareLightningDeath`; compared at the kind-47 replay).
Shadow run (`k47-shadow.log`, server `reports/run-server-294831.log`): zero checkpoint lines, hash equal to baseline, killUnsupported 9,
no suspend. Mutation control: `position_x += 0.25` at the lightning-prepare arm (`MUTATION-K47-CONTROL`), shadow run `k47control-shadow.log`
(server `reports/run-server-297011.log`): **`MISMATCH tick -1 Kill lightning checkpoint command=47 type=1122 recordByte=8`** (PositionX), 2 lines.
So the kind-47 path does run in shadow, and the unmutated checkpoint passes. Restored with `cmp`; rebuild in `build-cdylib-after-k47-restore.txt`.

**Final guarded arms** (600 ticks, `ORACLE_WAIT_CAP=900`, `PROJECTILE_LAB_GUARD=1`, one at a time). Suspend check per window: 0 in each
(default 00:52:26-00:52:47, shadow 00:52:47-01:02:53, live 01:02:53-01:13:27).
- default: `final6-default.txt`, hash `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71` (= baseline). Server `reports/run-server-299197.log`. No counter.
- shadow: `final6-shadow.txt`, same hash. Server `reports/run-server-299305.log`. killUnsupported=9, checkpoint fails 0.
- live: `final6-live.txt`, same hash. Server `reports/run-server-300814.log`. killUnsupported=9.
- Plan grep (`unexpectedly unsupported|Exception|FATAL`) over the arm logs and server logs: empty. No MISMATCH lines.

**Checks.** `cargo test -p terraria_rs`: 439 passed, 0 failed. Saves: unchanged (path-normalized). No TerrariaServer left. No
mutation marker in either source. `git status --short`: LOG.md, PORT_PLAN.md, STEPS.md, ProjectileBridge.cs, plans/48, projectile.rs
modified; plans/49 and plans/50 untracked. No commits. Admissions of 73 and 85 unchanged.

**Open findings (carried forward).**
1. **Resize pattern.** `resize_projectile_record` (Rust) has 62 call sites and uses the float half everywhere. Pristine uses C#
   integer halves at 74 idiom lines (`position.X += width / 2; ... position.X -= width / 2`) and float or Center-based forms at 110.
   Only 283 and 286 have been verified and fixed. The other 60 call sites are **unaudited**. Planned as a separate item B: per-site
   table in this log, one helper with an explicit mode, one test per type with an odd starting size.
2. **Kind 7 unexercised.** The self-hurt checkpoint has no arm coverage (control did not fire). Needs a laboratory fixture for type 1117
   with `local_ai[0]==3` and owner == my_player.
3. **Uncovered sites** (not checkpointable as-is): 1851, 812, 1467, 719. Sourcing as stated in the step 1 entry.

### Plan 50 part A addendum: kind-7 laboratory fixture (2026-11-26)

**Fixture.** `KillCommonSweepBody` (Bridge ~1832-1890): new block `style-1117-selfhurt-liquid-center`. Pristine `Kill()` sets
`localAI[0]=3` for type 1117 only when the final Center tile has liquid (Projectile.cs 71967-71970), then the self-hurt branch
(71978) needs owner == Main.myPlayer. The fixture puts liquid in the 3x3 tiles around a spawn-area tile, kills a type-1117
projectile at that centre (owner 0, Main.myPlayer 0), and restores the tile values and Main.myPlayer in `finally`. The earlier
fixture (preset `localAI[0]=3`) did not work: Kill() overwrites `localAI[0]`, which is why the first control did not fire.

**Reaches kind 7 (evidence).** Mutation control (`position_x += 0.25` at the self-hurt arm): shadow run `k7c-control-shadow.log`
(server `reports/run-server-307002.log`): `MISMATCH tick -1 Kill self-hurt checkpoint command=7 type=1117 recordByte=6 auxByte=-1`.
recordByte 6 is the first byte of `PositionX` (bytes 6-9). Restored with `cmp`; rebuild in `build-cdylib-after-k7b-restore.txt`.

**Unmutated checks.** AI-only repro (`repro-k7fixture.log`, server `reports/run-server-309133.log`): PASS, zero MISMATCH, zero checkpoint
lines. Shadow arm (`k7final-shadow.log`, server `reports/run-server-309386.log`): hash = baseline, killUnsupported 9, zero checkpoint
lines, zero MISMATCH, suspend count 0 in the window. Kind 7 is now exercised in the arm by this fixture; the arm's checkpoint passes.

**Part A status: closed.** Kind 5 (fix and control), kind 7 (fixture and control), kind 47 (control) are checkpointed and verified.

### Part B (resize audit): started, table not yet complete

`resize_projectile_record` call sites in `projectile.rs`: 62, enumerated by line with size arguments and nearest type context:
6385 (prepare_bomb_to_blow 128); 6389, 6393, 6397, 6401 (773); 6404 (681 80); 6407-6429 (102: 128, 48, 128, 250, 128, 48, 200);
6457 (717|718 240, size var); 6835, 6847 (34 96/128, size var); 6956 (711 140); 6965 (669 144); 6995 (452 30); 7001 (454 208);
7006 (467|468 176); 7158 (459|709 144); 7211 (448 112); 7347 (1049 112/64 var); 7946 (1078 64); 8091, 8092 (1120 112, 22);
8097, 8099 (121..126,597 160, 22); 8125 (281 128); 8129, 8131 (162 64, 144/96); 8202 (283|286 80, now integer-half branch);
8462 (635 50); 8500, 8513 (644 60, width var); 8637 (617 176); 8685 (616 80); 8708 (661 160); 8733 (596 60); 8757 (659 80);
8782 (664|666|668|706 size var); 8859 (681 22); 8870, 8872 (29 200; 1086|1087 240); 8874 (773 80); 8879 (139..144,340,341 80);
8881, 8883 (793..798,808,809 50, 22); 8896 (681 22); 8907, 8909, 8911, 8916, 8918, 8920 (same types as 8870-8883);
8933, 8945 (773 10; 29|108|139.. 10); 8947 (1086|1087 22); 8949 (75|102 128); 8987 (780|781|782|783 22); 8995 (12 80).

Per-site pristine mapping (the idiom column) is **not yet done**. Reliable mapping needs each Rust site matched to its pristine
block by type, which a text heuristic cannot do (873 of 904 pristine `width = N` lines have no nearby idiom: most are SetDefaults).
Next: map each enumerated site by hand to its pristine block, then the table, then the helper and tests.

### Part B resize table (final, 2026-11-26; supersedes the in-progress table and its revision)

Rust lines are `projectile.rs` as of the part B closure. Pristine lines are `pristine/Terraria/Projectile.cs` (cited only).
Forms: **int** = inline `position += width / 2; width = N; position -= width / 2` (C# integer division);
**Resize** = `Projectile.Resize` (22558, float half via `Entity.Center`, Entity.cs 50-58); **Center** = `position = Center; width = (height = N); Center = position`
or `Size = new Vector2(N)` (float half). Rust **IntHalf** = `resize_projectile_record_mode(.., IntHalf)`; **Float** = `resize_projectile_record` or `.., FloatHalf`.

| Rust line | type(s) | target size | pristine line | form | Rust matches? |
|---|---|---|---|---|---|
| 6405 | 28, 37, 516, 519 | 128 | 47646 (PrepareBombToBlow) | Resize | yes (Float) |
| 6409 | 773 | 48x96 | 47652 (PrepareBombToBlow) | Resize | yes (Float) |
| 6413 | 29, 470, 637 | 250 | 47658 (PrepareBombToBlow) | Resize | yes (Float) |
| 6417 | 1086, 1087 | 280 | 47664 (PrepareBombToBlow) | Resize | yes (Float) |
| 6421 | 30, 397, 517, 588 | 128 | 47670 (PrepareBombToBlow) | Resize | yes (Float) |
| 6424 | 681 | 80 | 47675 (PrepareBombToBlow) | Resize | yes (Float) |
| 6427 | 102 | 128 | 47680 (PrepareBombToBlow) | Resize | yes (Float) |
| 6431 | 779, 783, 862, 863 | 48 | 47686 (PrepareBombToBlow) | Resize | yes (Float) |
| 6434 | 133-138, 338, 339, 930 | 128 | 47691 (PrepareBombToBlow) | Resize | yes (Float) |
| 6437 | 793-798, 808 | 250 | 47696 (PrepareBombToBlow; pristine tests 808 twice, so 809 is excluded on both sides) | Resize | yes (Float) |
| 6440 | 776-778, 780-782, 803, 804 | 128 | 47701 (PrepareBombToBlow) | Resize | yes (Float) |
| 6446 | 784-792, 799-801, 805-807, 810, 903-906, 910, 911 | 48 | 47710 (PrepareBombToBlow) | Resize | yes (Float) |
| 6449 | 139-144, 340, 341 | 200 | 47715 (PrepareBombToBlow) | Resize | yes (Float) |
| 6477 | 715, 716 / 717, 718 | 128 / 240 | 75057 / 75060 (Kill) | Center | yes (Float); helper not yet called by the production pump |
| 6855 | 79, 16 / 34 | 128 / 96 | 72448, 72526 / 72620 (Kill) | Resize | yes (Float) |
| 6867 | 79, 16, 34 (restore) | host size | 72452, 72530, 72624 (Kill) | Resize | yes (Float) |
| 6976 | 711 | 140 | 73015 (Kill, block 72906) | Center (Size) | yes (Float) |
| 6985 | 669 | 144 | 73234 (Kill, size var 73233 = 144) | Resize | yes (Float) |
| 7015 | 452 | 30 | 74346 (144) then 74370 (30) (Kill) | Resize x2 | yes (Float): Rust does one centre-preserving resize where pristine does two; both float, same centre |
| 7021 | 454 | 208 | 74376-74379 (Kill) | mixed: `position = Center`, then int half of the new size | yes (Float): old half is float in both; new size 208 is even, so its int half is exact |
| 7026 | 467 / 468 | 176 | 74411 / 74463 (Kill) | Center | yes (Float) |
| 7178 | 459, 709 | 144 | 74740 (Kill) | Center | yes (Float) |
| 7231 | 448 | 112 | 75025 (Kill) | Center | yes (Float) |
| 7367 | 1049 / 1037 | 112 / 64 | 75316 / 75320 (Kill) | Resize | yes (Float) |
| 7966 | 1078 | 64 | 76541 (Kill) | Resize | yes (Float) |
| 8111 | 1120 | 112 | 76987 (Kill, size var 76985 = 112) | Resize | yes (Float) |
| 8112 | 1120 | 22 | 77001 (Kill) | Resize | yes (Float) |
| 8117 | 121-126, 597 | 160 | 77053 (Kill, size var 77050 = 160) | Resize | yes (Float) |
| 8119 | 121-126, 597 | 22 | 77070 (Kill) | Resize | yes (Float) |
| 8145 | 281 | 128 | 77396 (Kill) | int | yes (IntHalf) |
| 8149 | 162 | 64 | 77413 (Kill) | int | yes (IntHalf) |
| 8151 | 162 / 240 | 144 / 96 | 77460 / 77507 (Kill) | int | yes (IntHalf; 240 changed from Float in this closure) |
| 8222 | 283, 286 | 80 | 77570, 77656 (Kill) | int | yes (IntHalf; first found by the kind-5 checkpoint) |
| 8482 | 635 | 50 | 73284 (Kill, size var 73266 = 50) | Center | yes (Float) |
| 8520 | 644 | 60 | 73445 (Kill) | Center | yes (Float) |
| 8533 | 644 (restore) | host size | 73452 (Kill) | Center | yes (Float) |
| 8657 | 617 | 176 | 73574 (Kill) | Center | yes (Float) |
| 8705 | 616 | 80 | 75071 (Kill) | Center | yes (Float) |
| 8728 | 661 | 160 | 73514 (Kill) | Center | yes (Float) |
| 8753 | 596 | 60 | 73784 (Kill) | Center | yes (Float) |
| 8777 | 659 | 80 | 73822 (Kill, size var 73820 = 80) | Center | yes (Float) |
| 8802 | 664, 666, 668, 706 | 96 / 208 | 73092 (Kill, 16 x (6 or 6+7)) | Center | yes (Float) |
| 8879, 8917 | 681 | 22 | 73157 (Kill) | int | yes (IntHalf) |
| 8890, 8928 | 29 | 200 | 80149 (Kill_Bombs_DoUsualKillCode) | int | yes (IntHalf) |
| 8892, 8930 | 1086, 1087 | 240 | 80158 (Kill_Bombs) | int | yes (IntHalf) |
| 8894, 8932 | 773 | 80 | 79984 (Kill_Bombs) | Resize | yes (Float) |
| 8899, 8937 | 139-144, 340, 341 | 80 | 79910 (Kill_Bombs) | int | yes (IntHalf) |
| 8901, 8939 | 793-798, 808, 809 | 50 | 79659 (Kill_Bombs) | Resize | yes (Float) |
| 8904, 8942 | 133-138, 303, 338, 339, 930 | 22 | 79858 (Kill_Bombs) | int | yes (IntHalf; changed from Float in this closure) |
| 8904, 8942 | other non-large bomb types: 1077; 910, 911; 784-792, 799-801, 805-807, 810, 903-906; 779, 783, 862, 863; 776-778, 780-782, 803, 804; 28, 30, 37, 75, 102, 164, 397, 516, 517, 519; 588 | 22 | 79402 (+ no-op int at 79406 on an already 22-wide box); 79448; 79486/79531/79571/79611; 79740; 79780; 80092; 80213 (Kill_Bombs) | Resize / Center | yes (Float) |
| 8955 | 773 | 10 | 80058 (Kill_Bombs) | Resize | yes (Float) |
| 8968 | 139-144, 340, 341 | 10 | 79964 (Kill_Bombs) | int | yes (IntHalf; changed from Float in this closure) |
| 8968 | 29, 108, 470, 637, 1002 | 10 | 80197-80199 (Kill_Bombs) | int | yes (IntHalf; changed from Float in this closure) |
| 8968 | 793-798, 808, 809 | 10 | 79736 (Kill_Bombs) | Resize | yes (Float) |
| 8970 | 1086, 1087 | 22 | 80197-80205 (Kill_Bombs: int to 10, then 22 before the subtract) | int | yes (IntHalf; changed from Float in this closure) |
| 8972 | 102 / 75 | 128 | 80130 / 80137 (Kill_Bombs) | Resize | yes (Float) |
| 9010 | 102, 75 (after damage) | 22 | 80133 / 80141 (Kill_Bombs) | Resize | yes (Float) |
| 9018 | 681 | 80 | 73205 (Kill, before Damage 73211) | int | yes (IntHalf; changed from Float in this closure) |

Counts: 62 call sites (52 `resize_projectile_record` before this closure's edits, 10 `_mode`; now 45 Float-only and 17 `_mode`
lines, 3 of which split by type). Every Rust resize site has a pristine counterpart. **No Rust-only resize was found.**

Reverse check (every pristine int-half idiom, 34 lines found with `position.X += ... width / 2` followed by `width = `):
the 15 kill-path idioms above map to IntHalf sites; the other kill-path idioms are already inline int-half in Rust (1053 at 76412/76450 →
Rust 7800/7817; 1078 at 76535 → 7960; 1037/1049 at 75308 → 7359; 424-426 at 75255 → 7293 block; 41 at 77995 → 8177; 514 at 78032 → 8183;
418 group at 78568 → 8196; 1023 at 78580, 312 at 78605/78655, 246 at 78687 → 8205-8212); 249 at 78738 is executed by the host (Rust hands the size
to a host command at 9360). AI-path idioms: 386 (29928) and 669 (30719, aiStyle 68) are inline int-half in the native AI (Rust 1737, 1378);
303 (48029, AI_016) and 313 (62453, 65010, 65068, AI_026) have no native Rust AI.

### Kind-7 fixture regression (reg7), recorded 2026-11-26

Built from the part A tree (kind-7 fixture), before the part B source change was built. Both arms `PROJECTILE_LAB_GUARD=1`,
600 ticks, `ORACLE_WAIT_CAP=900`. Summary in `reports/projectile-abi25/kill-audit/reg7-summary.txt`.
- default (`reg7-default.txt`, 01:50:15-01:50:35): hash `54776527...2a71` (= baseline), suspend 0.
- live (`reg7-live.txt`, server `reports/run-server-311868.log`, PID 311890, 01:50:35-02:01:14): hash `54776527...2a71` (= baseline),
  killUnsupported=9, wall 639 s, not capped, 600 ticks recorded, grep `unexpectedly unsupported|Exception|FATAL` empty, 0 MISMATCH,
  suspend 0 in the window. Valid.

### Plan 50 part B closed (2026-11-26): resize half-mode audit

**Step 1, IntHalf list verified against pristine (cited lines only).** Every listed site mirrors the inline int-half idiom
(`position += width / 2; width = N; position -= width / 2`, C# integer division) at the same type and size: 8145 (281; Kill 77396),
8149 (162, 64; 77413), 8151 (162, 144; 77460), 8222 (283/286; 77570/77656), 8879/8917 (681, 22; 73157), 8890/8928 (29; Kill_Bombs 80149),
8892/8930 (1086/1087, 240; 80158), 8899/8937 (139-group; 79910). None needed reverting (6424, prepare_bomb_to_blow 681 80, was already
FloatHalf and matches PrepareBombToBlow 47675 Resize).
**The reverse check found six more kill-path sites where pristine uses the int-half idiom and Rust used the float half.** They are the
same defect class and the same fix, so they were set to IntHalf (decision flagged for review):
- 8151, type 240 (96): pristine 77507 (the earlier edit had kept 240 at FloatHalf).
- 9018, type 681 (80, before Damage): pristine 73205-73211 (this is the site the in-progress table mislabelled as "8995, type 12").
- 8904/8942, the non-large 22 resize: IntHalf for 133-138, 303, 338, 339, 930 only (pristine 79858); FloatHalf for every other type there
  (Resize at 79402, 79448, 79486, 79531, 79571, 79611, 79740, 79780, 80092; Center at 80213).
- 8968, the 10 resize: IntHalf for 29, 108, 139-144, 340, 341, 470, 637, 1002 (pristine 79964 and 80197-80199); FloatHalf for 793-798,
  808, 809 (Resize 79736).
- 8970, 1086/1087 (22): pristine 80197-80205 (int half of the old size, width 10 then 22, then the int half of 22).
With an even old size the two modes give the same result, so these only matter for odd starting sizes. The old size per type was not
checked (by construction the site now follows pristine for any start). The arms did not change, so none of the six was observably wrong in them.
The test `resize_int_half_matches_pristine_for_each_matched_type_with_odd_start` now covers 16 (type, size) pairs, including the new ones,
with a 5x5 start. It checks the helper per pair, not the wiring of each site; the wiring was checked by reading each site against pristine.
The stray `plan50Mode` local was removed. `cargo test -p terraria_rs`: 440 passed, 0 failed.

**Step 2, build and repro.** Build output (`reports/projectile-abi25/kill-audit/build-cdylib-partB.txt`, `build-server-partB.txt`):
`Finished release profile [optimized] target(s) in 4.25s`; `resources: 95`, `csc exit=0 errors=0 warnings=700`. AI-only repro
(`repro-partB.log`, server `reports/run-server-321531.log`): `[PROJECTILE-CRITERION] unexpected=0 expected_registered=1 expected_seen=1
expected_set_matched=true result=PASS`, 0 MISMATCH, no suspend.

**Step 3, mutation control.** FloatHalf forced at 8222 (283/286, marker `MUTATION-PARTB-CONTROL`); build `Finished ... in 4.31s`,
`csc exit=0 errors=0 warnings=700` (`build-*-partB-control.txt`). Shadow arm (`partB-control-shadow.log`, server
`reports/run-server-322521.log`, 02:05:57-02:16, 605 s, not capped, no suspend): exactly one line,
`MISMATCH tick -1 Kill damage checkpoint command=5 type=283 recordByte=8 auxByte=-1`. recordByte 8 is in PositionX (bytes 6-9). The control
fires. Restored from the saved copy: `cmp` ok, marker count 0 in the file and in `git diff`. Rebuild (`build-*-partB-restore.txt`):
`Finished release profile [optimized] target(s) in 4.43s`; `resources: 95`, `csc exit=0 errors=0 warnings=700`; library mtime 02:16:23
after the source's 02:16:19.

**Step 4, guarded arms on the final tree** (600 ticks, `ORACLE_WAIT_CAP=900`, `PROJECTILE_LAB_GUARD=1`, one at a time; summary
`reports/projectile-abi25/kill-audit/partB-summary.txt`):
- default `partB-default.txt` (server `run-server-324707.log`, 02:16:47-02:17:07): `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`.
- shadow `partB-shadow.txt` (server `run-server-324845.log`, 02:17:07-02:27:10, 603 s): same hash, killUnsupported=9, 0 MISMATCH.
- live `partB-live.txt` (server `run-server-326371.log`, 02:27:10-02:37:51, 641 s): same hash, killUnsupported=9, 0 MISMATCH.
None capped, suspend count 0 in every window, `unexpectedly unsupported|Exception|FATAL` empty in all logs; 23 known `Invariant Failed`
lines in shadow and live.

**Step 5, unmatched sites.** The table above (final) replaces the in-progress table and its revision. All 45 float-only sites match a
pristine `Resize` or `Center`/`Size` float form at the same type and size. Two notes, neither a mismatch: 7015 (452) does one resize where
pristine does two (74346 then 74370), both centre-preserving float; 7021 (454) mirrors a mixed form (74376-74379: float old half, int half
of the even new size 208). **No Rust-only resize was found.** No code change in this step.

**Step 6, checks.** 440 tests passed. Saves unchanged (path-normalized compare against `saves-before.sha256`). No TerrariaServer left.
`git status --short`: LOG.md, PORT_PLAN.md, STEPS.md, ProjectileBridge.cs, plans/48, projectile.rs modified; plans/49 and plans/50 untracked.
No mutation marker or trace output in the sources. No admission, gate, mask or adoption change. No commits.

### The 23 "Invariant Failed" lines in shadow/live: harness artifacts of KillCommonSweep (diagnosis only, 2026-11-26)

**Method.** A temporary env-gated trace (`PORT_INVARIANT_TRACE=1`, marker `TEMP-INVARIANT-TRACE`) was added to the server tree's
`server/Terraria/Testing/Invariant.cs`. It printed a trimmed `Environment.StackTrace` before the existing print. One shadow arm was run
(`reports/projectile-abi25/kill-audit/inv-trace-shadow.*`, server `reports/run-server-336122.log`, 04:08:32-04:18:34, 602 s, not capped,
suspend 0). Hash `54776527...2a71` (= baseline), killUnsupported 9, 0 MISMATCH. 23/23 traced stacks run
`Oracle.Init → ProjectileBridge.KillCommonSweep → KillCommonSweepBody → Projectile.Kill → ProjectileBridge.Kill → LaboratoryGuard.Run →
KillRun → Projectile.KillCSharp` (the managed reference run) and then a bridge `Reference*` host hook. Rust is not on any of these stacks.
Restored: `cmp` ok against the saved copy, and the file is identical to pristine `Testing/Invariant.cs`. No trace text is left under `server/`,
`csharp/` or `rust/crates`. Server rebuilt (`build-server-inv-restore.txt`: `resources: 95`, `csc exit=0 errors=0 warnings=700`); the cdylib
is unchanged (`Finished ... in 0.00s`). (`server/` is git-ignored, so `git diff` cannot show it; `cmp` is the proof.)

| count | assert | trigger (bridge) | fixture | class |
|---|---|---|---|---|
| 13 | NetMessage 782 (SyncProjectile, msg 27) | `ReferenceProjectileNetUpdate` (Bridge 2836), called from KillCSharp at the net-update sites (pristine 75305 for 1037/1049, 76378 for the type-99 group) | main sweep loop (Bridge 1832-1878), types 1037, 1049, 99, 1013, 727, 1014, 1021, 1048, 1053, 1055, 1057 once and 1054 twice (it appears twice in the list) = 13; `p.owner=Main.myPlayer` (largeDamageType / type99Group), `p.whoAmI=778` | **harness artifact** |
| 8 | WorldItem 303 (ReserveForLocalPlayer, no local player) | `ReferenceHelperItemReturn` (Bridge 2744) from Kill_ExplodeTiles (pristine 79326-79363) | helper sweep (Bridge 1913): types 171, 475, 505, 506, each with ai[1] 0 and 5, `p.owner=Main.myPlayer`, `p.whoAmI=796` | **harness artifact** |
| 2 | WorldItem 303 | `ReferenceGeodeDrop` (Bridge 2931), both of its items (pristine 80331-80332) | main sweep loop, type 772 (`owner=Main.myPlayer` list) | **harness artifact** |

**Why these are artifacts.**
- *SyncProjectile.* The sweep kills a detached `new Projectile()` with `whoAmI=778`. `Main.projectile` is the disposable swap array of
  fresh `new Projectile()` objects (Bridge ~1794), so `SendData(27, 778)` reads a placeholder: type 0, owner 255 (field default), and a
  default `key` (Spawner 0). In the real game `whoAmI` always indexes the projectile itself, and NewProjectile sets `key.Spawner` from the
  owner. Even a server-owned (owner 255) boulder would pass. The "Type: 0" in the message is the giveaway.
- *ReserveForLocalPlayer.* On the dedicated server `Main.myPlayer` is 255. The fixtures set `owner=Main.myPlayer`, so the `owner == myPlayer`
  guards (Kill_ExplodeTiles 79016; the geode drop) pass on the server and the item spawn runs with netMode 2 and local player 255. That is
  exactly the condition at WorldItem 303. In the real game these types (rope coils, geode) are owned by a client, and the server skips the
  branch.
- No native code is involved: the stacks are in the managed reference run, and the native kill result matches.

**Why live as well.** `ProjectileBridge.On` is true for `PROJECTILE_SHADOW`, `PROJECTILE_LIVE` or `RUST_LIVE` (Bridge 466), and
`Oracle.Init` runs `KillCommonSweep` whenever On. `PROJECTILE_LAB_GUARD` only brackets it. Default: On is false, so the sweep returns, and
the count is 0. AI-only (`PROJECTILE_AI_ONLY=1`): `Oracle.Init` runs only `AiDispatchSweep` and returns before the sweeps, so the count is 0
(repro `run-server-321531.log`).

**Tick count vs fixture set.** All 23 fire in `Oracle.Init` (the startup sweep), so the count does not depend on ticks. It depends on
the fixture set: older 1-tick shadow runs show other counts (for example `run-server-100138.log` S=2, `run-server-112558.log` R=2),
filtered runs (`PROJECTILE_KILL_LAB_FILTER`) show 0, and every unfiltered shadow/live run since p23-final-c shows 10/13.

**Minimal harness-side fixes (not applied).**
(1) SyncProjectile: place the fixture projectile in `Main.projectile[p.whoAmI]` of the swap array (and set `p.key` with Spawner = owner)
before `Kill()`, or set the placeholder slot's `owner`/`key.Spawner` to match.
(2) ReserveForLocalPlayer: run these fixtures as the owner's client (`Main.netMode=1` and `Main.myPlayer=owner`, restored in `finally`, as
the 1085/1054 fixtures already do), or give the reference hook a local player context. Either changes the managed reference path, so
it needs the arms re-run, and possibly tape adjustments.

Checks: no TerrariaServer left, saves unchanged, `git status --short` unchanged set, no trace text in the sources.

### Invariant fixture fixes (user-approved): attempted, stopped on new laboratory mismatches, reverted (2026-11-26)

**Applied (bridge only).**
- Fix 1 (main kill-sweep loop): each fixture is placed in the throwaway `Main.projectile[778]` with `key=new ProjectileKey(owner,778,1)`, and
  the placeholder is restored after the loop.
- Fix 2: type 772 runs as the owner's client (`Main.netMode=1; Main.myPlayer=p.owner`), next to the 1085 line and restored by the same
  `finally` (the existing 1085/1054 pattern, Bridge ~1838). The helper sweep's 171/475/505/506 cases run as the owner's client, with a
  try/finally restore around `p.Kill()` (Bridge ~1913).
- Server build `resources: 95`, `csc exit=0 errors=0 warnings=700` (`build-server-fixture-fix.txt`).

**Results.**
- AI-only repro (`run-server-345725.log`): PASS, 0 MISMATCH.
- Arms `fixfix-*` (`fixfix-summary.txt`): default, shadow and live all hash `54776527...2a71`, killUnsupported 9, not capped, suspend 0.
  **Invariant Failed: 0** in shadow and live (was 23).
- Rule 6 counts are unchanged: killProjectileNetUpdateCommands 13, killHelperItemReturnCommands 12, killGeodeDropCommands 1.
- **But shadow and live now report `mismatches=396`** (baseline 0). The first one is `MISMATCH tick -1 Kill type=1080 commit status=0
  recordByte=1 auxByte=-1` (servers `run-server-346039.log`, `run-server-349351.log`).

**Cause (harness, from fix 1).** recordByte 1 is `Active`. With `PROJECTILE_LAB_GUARD=1`, `LaboratoryGuard` deep-captures every
`Main.projectile` element before a guarded Kill and restores each object's fields afterwards (`ArraySection`, deep unless `shallow-clone`,
LaboratoryGuard.cs ~250 and ~276-315). Once the fixture sits in slot 778, the guard restores the fixture itself to its pre-Kill state
(Active=1) before the sweep packs the managed result. The managed record then differs from Rust's (Active=0) for every main-loop type
(1080 is the first one run, and only the first Fail is printed). This is a fixture/guard interaction, not a native divergence. Per the
stop rule, nothing was adjusted.

**Reverted.** The bridge was restored from the pre-fix copy (`cmp` ok; the fix markers count 0) and the server rebuilt
(`build-server-fixture-revert.txt`: `resources: 95`, `csc exit=0 errors=0 warnings=700`). The attempted version is kept outside the tree.

**Options for fix 1 (decision needed).**
(a) Keep the fixture out of the array and instead give the placeholder in slot 778 `owner=p.owner` and a matching `key`. Smallest change,
but the synced slot is still a type-0 stand-in.
(b) Place the fixture in the slot but exclude that slot from the guard's deep restore for the bracketed Kill. This changes guard behaviour,
so it needs its own control.
(c) Place it in the slot and take the managed `csharp` Pack inside the guarded body, before the restore.
Fix 2 looked correct in isolation (all ReserveForLocalPlayer lines gone, helper and geode counts unchanged), but it was not run separately
from fix 1, so it has no clean arm evidence of its own.
Checks: no TerrariaServer left, saves unchanged, `git status --short` unchanged set, Invariant.cs identical to pristine.

## Plan 51: the four open kill sites, closed by laboratory checkpoints and two sweeps (2026-11-26)

The user decided to fix the four sites plan 50 left open (1851, 812, 1467, 719) rather than accept them. Method and
reasoning: `plans/51-kill-site-closure.md`. Evidence: `reports/projectile-abi25/plan51/`. Baseline before any edit:
AI-only repro `result=PASS`, 0 MISMATCH (`base-repro.log`, server `run-server-354901.log`), saves recorded in
`plan51/saves-before.sha256`.

### What was added (comparisons only; no adoption semantics changed)

- **AI kill checkpoint (812, 1467, and the 145/192 pumps at 770/776).** The bridge's `Kill` hook captures the
  laboratory's managed reference at `Kill()` entry. Both AI runners compare `state.Record`/`state.Aux` with it at the
  native kill command, before the host `Kill`, kill for kill, and fail on a count mismatch. The simple runner used to
  throw on a kill command, so no simple-pump kill had ever been compared; it now handles it like the context runner.
- **`SchedulerAiRoute`**: the routing decision of `ExecuteSchedulerAi`, extracted so production and the sweep share it.
- **AI kill sweep** (AI-only runs): every type that production routes to a native AI pump, run tick by tick from the
  managed state until the managed AI kills it (budget 180 ticks).
- **Census (1851).** A direct comparison against the managed tape disagreed on 4 of 126 handoffs (types 283 twice, 162,
  681). All four are census harness, not Rust: its pump answers non-damage commands with empty results, runs on a
  context built once for another projectile, and hands kind 5 the managed *final* record, so its own commit comparison
  agrees by construction for every damage type. The census's `p.Kill()` runs through `KillRun`, whose plan-50 kind-5
  checkpoint compares the same kill. The census now requires that checkpoint to have run for each of its damage
  handoffs and fails otherwise.
- **Update-boundary sweep (719).** Rewriter pass `projectile-update-boundaries` turns `Projectile.AI()` and
  `Projectile.Damage()` into bridge wrappers over `AICSharp`/`DamageCSharp` (both trees; bodies moved unchanged;
  zero-edit fixed point afterwards). The bridge captures the managed record where `Update` reaches `AI()`, `Damage()`
  and `Kill()` at top level, and the native `state->Record` at scheduler commands 200, 201 and 203/100 before `Apply`.
  Each type is updated once by the managed reference and once by the production batch scheduler (`RunBatchScheduler`,
  extracted from `UpdateAll`), in a fresh projectile array with the subject at slot 777, same record and seed, tick by
  tick from the managed result (budget 60 ticks). Owner 0's `numMinions`/`slotsMinions` are restored between the runs.
  Commands with no managed method boundary (202, 204-207, 101-117) are not boundary-compared (limit, in plan 51).

### Defects found and fixed

1. **Style 11 routed to the wrong pump (production crash in live).** `ExecuteSchedulerAi` sent style 11 (light pets:
   types 18, 72, 86, 87, ...) to the simple pump, which has no style-11 arm and answers `-4`; live then throws
   "ABI-25 simple AI failed style=11" and the batch scheduler fails. Rust implements style 11 only in the context pump
   (`projectile_ai11_advance`), and its fixture `style-11-blue-fairy` runs through the context runner, so the fixture
   passed while production could not run the style. Fix: `SchedulerAiRoute` sends 11 to the context pump (170 stays
   simple). Found by the kill sweep, whose route comes from production.
2. **Non-tile-colliding projectiles moved twice per update in live (ABI-24 scheduler).** Scheduler phase 8
   (`final_position_with_grid`) is pristine `UpdatePosition`, applied to every non-excluded projectile (Projectile.cs
   19975, 20551). Phase 22 then called `update_common` phase 3, which advances non-tile-colliding projectiles again.
   After `HandleMovement` pristine only updates direction (17123). Fix: phase 22 does only the direction update.
   Test `p51_scheduler_advances_a_non_colliding_projectile_once`: fails before (`moved to (102,99)`), passes after.
   It went unseen because the guarded arms' 29 projectile ticks contain no moving non-collider, and the scheduler's
   own laboratory case (`ExperimentalSchedulerCase`) uses velocity 0. Found by the update sweep: 20,270 boundary
   failures before the fix, 1,354 after.

### Results (AI-only repro with both sweeps, `u7-repro.log`, server `run-server-374479.log`, 1065 s)

- `result=PASS`, `unexpected=0`.
- AI kill checkpoints: **131, all agree**, covering 57 styles (2,3,4,12,24,27,30,36,40,42,44,50,69,73,76,85,86,89,91,
  101,103,104,109,110,111,114,115,119,126,128,133,135,136,139,141,143,148,153,157,161,162,167,168,175,176,178,180,182,
  186,187,188,189,191,193,198,203,209). Before plan 51: 37 checkpoints, 14 styles, all from fixtures.
- Kill sweep: 376 types, 54,659 ticks, 94 types killed. One type skipped: 456 (style 85), whose managed AI indexes
  `Main.npc` with its unset target (setup limit).
- Census (1-tick shadow, `c3-shadow1.log`, server `run-server-362565.log`): `censusDamageCovered=126
  censusDamageUncovered=0`, 0 mismatches, killUnsupported 9.
- Update sweep: 1,135 types, 55,749 ticks, **144,344 boundaries agree**; 1,354 boundary failures in 21 styles
  (ledger below). Harness control `PROJECTILE_UPDATE_SWEEP_CONTROL=managed-twice` (`u6-twice.log`, server
  `run-server-373387.log`): 147,658 boundaries agree and 1 type differs (535, style 100), the sweep's noise floor.

### Controls

- AI kill checkpoint, Rust mutation: `time_left+=7` immediately before both style-76 kill commands (arms (76,0) and
  (76,1)). Pristine `Kill()` sets `timeLeft = 0` (Projectile.cs 71788), so the post-kill comparison cannot see it.
  Result (`ctl-ai76.log`, server `run-server-378382.log`): `AI kill checkpoint style-76-mount-aim type=441 kill=0
  recordByte=75` (TimeLeft), `result=FAIL`, and no post-kill record mismatch, which shows the earlier comparison was
  blind to it. Restored from the saved copy (`cmp` identical, 0 markers), cdylib rebuilt
  (`build-cdylib-restored.txt`), 441 tests pass.
- Census: `PROJECTILE_PLAN51_CONTROL=census-uncounted` stops counting KillRun's checkpoint for the census target.
  Result (`ctl-census.log`, server `run-server-378096.log`): `Kill census damage handoff type=79 damage=0 has no KillRun
  checkpoint (0 ran)`, `censusDamageUncovered=126`.
- Update sweep: the managed-twice control above is the negative control; defect 2 is a positive one (a real native
  divergence detected, then confirmed by a failing Rust test).

### Ledgers: divergences the sweeps report but do not fail (decision for the user)

The sweeps' per-tick *state* differences are pre-existing AI and scheduler divergences, not kill handoffs. They are
printed (`SWEEP-DIVERGENCE`, `UPDATE-BOUNDARY`, `UPDATE-FINAL`, first per type) and counted in the sweep summary
lines, but do not fail the run; kill checkpoints and the census assertion do fail. Making them fail would hold the
AI-only criterion at FAIL until every one is repaired.

- AI kill sweep, 43 types: style 20 (24 types, `Rotation` 1 ULP at tick 4: one shared cause, likely); 52, 65, 80, 107,
  174 (`VelocityY` 1-3 ULP); 152, 180 (rotation/velocity ULP); 145 (`LocalAi[1]`); 161, 191 (`Alpha`); 11 (light pets,
  large velocity difference at tick 0); 167, 186; simple types 856 (`PositionY`), 950 (`Alpha`).
- Update sweep, 21 styles. Mostly the same AI ULP divergences seen at the pre-Damage boundary (20, 52, 65, 80, 107,
  152, 161, 174, 180, 191). New:
  - **Style 149 (golf balls 721, 739-752): still advance twice** (managed 2.97, native 5.94). The golf rule is loaded
    correctly from `IsAGolfBall` and phase 8 excludes golf balls, so the second step is elsewhere in the style-149
    path. Not diagnosed.
  - **Style 99 (yoyos 556-561, 1079): native issues Kill at tick 14** where managed runs two more substeps
    (`managed=200/201/200/201 native=200/203`). Not diagnosed.
  - 193 (trail `OldPosX[2]`), 71 (type 409), 59, 110, 129, 166: one type each. 100 (type 535) is the control's noise.

### Checks

- Guarded arms (600 ticks, `PROJECTILE_LAB_GUARD=1`, `ORACLE_WAIT_CAP=900`, 07:37:08-07:58:46, no `PM: suspend`):
  default (`run-server-379327.log`), shadow (`run-server-379437.log`, 629 s) and live (`run-server-381364.log`, 648 s)
  all hash `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71` = `oracle/mybase.txt`. killUnsupported 9
  in shadow and live, 0 MISMATCH, no exception, unsupported or FATAL line; the known 23 "Invariant Failed" lines.
  The live arm includes both production fixes.
- `cargo test -p terraria_rs`: 441 passed. Builds: server `csc exit=0 errors=0 warnings=700`, host `errors=0`.
- Rewriter fixed points: `projectile-update-boundaries`, `projectile-update`, `projectile-kill-foundation`,
  `projectile-kill-damage-tape` and `projectile-bomb-prepare` report 0 edits on both trees; `check-lifecycle.sh` passes.
  A machine restoring the private trees must also apply `projectile-update-boundaries` (the bridge calls its wrappers).
- Saves unchanged against `plan51/saves-before.sha256`; no Terraria process left; `git diff --check` clean. Not committed.

## P25-AI-005 phase B: type 503 end to end (blocks 3, 5, 6, 7), passed (2026-11-26)

Style 5 is not routed to native in production (`SchedulerAiRoute` gives 0), so this phase changes no production path.
Evidence: `reports/projectile-abi25/ai005b/`.

- **Rust** (`ai5_advance_a`, phases 8-12): block 7 (pristine 24207-24223) writes nothing. For type 503 it requests
  `Next(16)` and, on 0, presentation 538 (dust 58; its vector comes from two `NextDouble` draws made by the host, per
  plan 48's host-side-double rule), then `Next(48)` and, on 0, presentation 539 (gore 16). Both carry the native
  position, velocity and size. Host values outside the requested range are refused (`-2`). Other types finish after
  block 6 as before. Test `p25_style5_phase_b_orders_type_503_dust_and_gore_draws`. Suite: 442 passed.
- **Bridge**: executors 538/539 in `ExecuteStyle3Presentation`, and the presentation range is widened to 539 in both
  the live context pump and the laboratory runner.
- **Fixtures** (`RunAi5PhaseBCases`, 13 cases): block 3 above/on the threshold (tileCollide set/clear), block 5 floors
  0 and 150 including the 165/164 boundary and an unclamped case, block 6 in a second quadrant, block 4's sound draw
  ahead of the dust, and block 7's dust, gore, both, quiet, and two range-edge cases. `ai[1]` is never 1, so block 8's
  `ai[1] == 1` branch (phase C) stays inert; blocks 9-12 return for 503. Block 7 runs as a client: at `netMode` 2
  `Dust.NewDust` and `Gore.NewGore` return before creating anything (Dust.cs/Gore.cs guards), so only the two
  `NextDouble` draws would be observable. Seeds come from `FindAi5Seed`, which runs the managed AI on a scratch
  projectile and keeps the first seed that makes exactly the dust and gore the case name claims. The two range-edge
  seeds come from `FindSampleSeed`: a first sample in [1/16, 1/15) and a second in [1/48, 1/47).
- **Result**: AI-only `result=PASS`, `unexpected=0` (`b3.log`, server `run-server-388603.log`). One-tick shadow and
  live (`run-server-392505.log`, `run-server-392711.log`) are identical and match `oracle/mybase.txt` at tick 0,
  0 mismatches, killUnsupported 9.
- **Controls** (`controls.txt`; each a Rust mutation in `ai5_advance_a`, rebuilt and run, all `result=FAIL`):
  - block 3 `>` → `>=`: on-threshold case, Flags0 (byte 206);
  - fade 15 → 16: every case with no clamp, Alpha (123);
  - floor 150 → 151: the 165 and 164 cases;
  - `>=` → `>`: on-threshold case, Alpha;
  - localAI speed ×2: every case, LocalAi[0] (231);
  - rotation `-π/2` → `+π/2`: every case, Rotation (111);
  - `Next(16)` → `Next(15)`: **only** the dust range-edge case (dust and RNG tail);
  - `Next(48)` → `Next(47)`: **only** the gore range-edge case (gore and RNG tail);
  - 538 and 539 payloads (velocity components swapped): the dust and gore cases.

  The two `Next` bounds draw one sample either way, so without the range-edge cases they would be equivalent mutants.
  Source restored (`cmp` against the saved copy) and cdylib rebuilt.
- Note: the dust/gore/RNG-tail messages are labelled `style-2` by the shared comparator; the case names are style 5's.

**Next:** phase C (block 8, pristine 24225-24321). It needs the screen rectangle and `Main.tenthAnniversaryWorld` as
context inputs. Its 723-family test reads `type == 726 || type == 725 || type == 726 || type == 1133`, so 724 is
excluded, and the port must keep that.

## P25-AI-005 phase C: block 8 and the types it carries, passed (2026-11-26)

Evidence: `reports/projectile-abi25/ai005c/`. Style 5 remains unrouted in production.

- **Context inputs** (both sides of the `repr(C)` struct, checked by the existing layout probe): `screen_x`, `screen_y`,
  `screen_width`, `screen_height` (`Main.screenPosition`, `Main.screenWidth/Height`) and `tenth_anniversary`
  (`Main.tenthAnniversaryWorld`). Block 8's on-screen gate decides whether a draw is made at all, so Rust needs them.
- **Rust** (`ai5_advance_a` phases 13-42, helpers `ai5_on_screen`, `ai5_draw`, `ai5_check`, `ai5_present`): the
  else-if chain 12/955 → 723 family → 9 → `ai[1] == 1 || 92`. Rust makes each RNG gate (`Next(6/20/15/24/6/3/6/20/4/10/20)`)
  and writes `light = 0.9` where pristine does. The host recipes 540-548 make the draws pristine makes inside each effect
  (`SelectRandom`, `Next(16, 18)`, `Next(2)`, dust and gore creation), in order. Pristine's 723-family test is
  `726 || 725 || 726 || 1133`, so 724 is excluded, and the port keeps that. Test
  `p25_style5_phase_c_orders_block_8_draws_and_recipes_by_type` pins every requested bound and recipe per branch.
- **Fixtures** (`RunAi5PhaseCCases`, 26 cases). Under the type-level rule the phase owns 12, 955, 723-726, 1133, 9, 92
  and `ai[1] == 1` through every block: block 2's kill (12 by day with damage 1000, and 955 and night as non-kills),
  block 3's else / 9 / 92 / 723-family branches, block 5's fade and floors, then block 8's effects as a client. Seeds come
  from `FindAi5SeedWhere`, which keeps the first seed whose managed run creates the dust and gore counts the case claims;
  the off-screen anniversary case uses exact sample ranges. The type-12 kill reaches the AI kill checkpoint
  (aiKillCheckpoints 37 → 39, style 5 now listed).
- **Result**: AI-only `result=PASS`, `unexpected=0` (`c1.log`, server `run-server-395953.log`). Suite 443.
- **Controls** (`controls.txt`; Rust mutations, each `result=FAIL`):
  - light 0.9 → 0.8 in the 12/955 branch: every 12/955 case (Light, byte 199);
  - the same in branch D: the 92 and 503 `ai[1] == 1` cases;
  - 725 dropped from the inner set: only the 725 cases (dust, gore, RNG);
  - 724 added: only the 724 cases (RNG);
  - on-screen test inverted: every on-screen case;
  - anniversary `Next(15)` removed: the two anniversary cases;
  - recipe 544 → 543: the 725 and 1133 dust;
  - 723 loop skipped: the 723 cases;
  - branch D's `ai[1] == 1` → `== 2`: the 503 `ai[1] == 1` case;
  - type 9's dust recipe 548 → 541: the 9 cases.

  Source restored (`cmp`) and cdylib rebuilt.
- Bounds of the `Next` gates: one sample is drawn whatever the bound, so a laboratory mutation of a bound is an
  equivalent mutant without a range-edge seed. Phase C pins every bound in the Rust sequence test instead; phase B's
  two bounds additionally have laboratory range-edge cases.

## P25-AI-005 phase D: blocks 9-12 and types 1037/1049, passed; style 5 ready for admission (2026-11-26)

Evidence: `reports/projectile-abi25/ai005d/`.

- **Rust** (`ai5_advance_a` phases 99-104): block 9 returns for every type but 1037/1049. Blocks 10-11 are two `Next(2)`
  gates for the side dusts (recipes 549/550: the host draws `Next(4)` for the dust type inside the call, then two
  `NextFloat`), and block 12 is the ring dust unless wet (551, `NextVector2Circular`). No record writes. Test
  `p25_style5_phase_d_orders_1037_and_1049_tail`. Suite: 444 passed.
- **Fixtures** (`RunAi5PhaseDCases`, 12 cases): 1049's server counter (wrapping at 60 and below it), 1037's block-3
  assignment (sets, clears, and the bottom exactly on `ai[1]`), 1049's open-air test leading into block 8's
  `ai[1] == 1` branch, the 1037/1049 fade floor without the sound, and as a client: both sides with the ring, one side,
  ring only, wet without the ring, and wet and quiet.
- **Result**: AI-only `result=PASS` (`d2.log`, server `run-server-404947.log`). One-tick shadow and live
  (`run-server-405815.log`, `run-server-406035.log`) are identical and match `oracle/mybase.txt` at tick 0, 0 mismatches,
  killUnsupported 9. Saves unchanged; no process left; `git diff --check` clean.
- **Controls** (`controls.txt`):
  - 549 → 550: the two-side cases (dust);
  - ring condition inverted: every case;
  - second side gate skipped: every case;
  - block 9 gate 1037-only: only the 1049 cases;
  - block 1 limit 60 → 61: only the wrapping case (byte 206, netUpdate);
  - fade 10 → 11: every 1037/1049 case above the floor;
  - floor 0 → 1: the floor case.
  - **Block 3's 1037 `>=` → `>` first PASSED**: the branch ran, but no case had the bottom exactly on `ai[1]`, so it was
    an equivalent mutant on those fixtures. The case `1037-block3-bottom-on-threshold` was added; the control rerun
    fails on it (byte 206) and nothing else (`ctl2-b3.log`, server `run-server-404645.log`).

  Source restored (`cmp`), cdylib rebuilt, clean run PASS.

**Style 5 status.** Phases A-D cover every block and every type (1, 9, 12, 92, 503, 723-726, 955, 1037, 1049, 1133).
What remains is the admission row: route style 5 to the context pump in `SchedulerAiRoute`, then run the AI kill and
update sweeps and the guarded arms on the routed style. Per STEPS.md, admission waits on the user's decision about the
plan-51 divergence ledgers.

## Plan-51 ledger repair, round 1 (2026-11-26): AI sweep clean; update sweep reduced

The user chose to repair the plan-51 divergence ledgers rather than keep them. Evidence: `reports/projectile-abi25/ledger/`.
Reference arithmetic was taken from pristine (line numbers below) and, for FNA, from `ilspycmd` on the game's own
`runtime/FNA.dll`: `Vector2.Normalize` multiplies by `1f / (float)Math.Sqrt(...)`; `MathHelper.ToRadians` is
`(float)((double)degrees * (Math.PI / 180.0))`; `Clamp` tests the upper bound first; `Lerp` is `a + (b - a) * t`;
`CatmullRom` is mostly double. The game ships Mono 6.13, where float arithmetic is 32-bit, so every divergence below is a
Rust formula that differs from pristine's operation order, not a runtime effect.

**Shared helpers (each affects every caller):**
- `safe_normalize`: divided by the length. Now FNA `Normalize` (reciprocal multiply), returning the default for a zero
  or NaN vector, as `Utils.SafeNormalize` does. Added `safe_normalize_or(default)` and `direction_to` (`Entity.DirectionTo`,
  UnitY on NaN); the division forms in styles 107, 123, 129, 130, 134, 137, 152, 208 now use them.
- `to_rotation`: pristine never uses a float atan2 (`ToRotation` is `(float)Math.Atan2`). Five sites called Rust's
  `f32::atan2`: styles 18, 80, 208, collision response D3, and `kill_step`.
- `p25_angle_towards`: was a different algorithm. Now pristine `Utils.AngleTowards` (2174): wrap both, adjust by 2π,
  clamp, wrap (styles 18 and 174).
- `p25_lerp_value` / `p25_remap`: divided before clamping, so an empty range gave ±inf → 1. Now pristine's clamped
  `GetLerpValue` (315), which tests the bounds first (style 187's local remap now uses it).
- `xna_catmull_rom`, `xna_to_radians`: new, FNA-exact.

**Per-style fixes:**
- 20: rotation adds 1.57 in double before narrowing (pristine 25891, the only such site); test
  `p51_style20_rotation_adds_in_double_like_pristine`.
- 52: `dx * (4 / distance)`, not `dx * 4 / distance` (pristine `num393 = num390 / num393`).
- 65: `(float)(Math.Cos(x) - 0.5)`, subtracted in double; FNA normalize.
- 80: both angles are `ToRotation` floats, subtracted as floats.
- 161: empty-range opacity; type 1127's travel limit uses the updated `num` (pristine reassigns it first); the offset is
  `(rotation - π/2).ToRotationVector2() * 10`.
- 167: `Vector2.CatmullRom`.
- 174: `SafeNormalize` clamp, `ToRadians(5f)` (1 ULP below `PI/36`).
- 180: `progress * (PI / 9)`, the constant rounded first.
- 186: alpha through `Opacity = Remap(...)`.
- 191: `num4 = num3 + 15` and `MathHelper.Lerp(num3, num4, 0.5)`.
- 11 (light pets): centre used an integer half of the width; the fairy clamp uses `SafeNormalize`.
- 145, a **live behaviour bug**: Rust set `soundDelay = -1` before the presentation that starts the twister loop sound,
  so in live mode the sound never played. Rust now passes a start bit (64); the laboratory runs recipe 475 on the native
  record and adopts the sound slot, as the live pump does.

**Production defect found on the way:** `trs_projectile_clear_all` reset the whole Rust store, including the per-type
tables imported once at `Ensure` (update rules, cracked-brick and toy tiles). Production calls `ClearAll` on world load,
so live mode ran without the golf, pet, wind, trailing, phaseblade and water-destruction rules. It now keeps them.
Test `p51_clear_all_keeps_imported_type_tables` fails without the fix (`None`) and passes with it.

**Results.**
- AI kill sweep (`l4.log`, server `run-server-423282.log`): **0 divergences** across 376 types and 54,659 ticks (was 43
  types in 14 styles), 133 kill checkpoints all agreeing, `result=PASS`. Suite: 446 passed.
- Update-boundary sweep (`u2.log`, server `run-server-435798.log`): 145,456 boundaries agree; boundary failures **974 in
  8 styles** (was 1,354 in 21). Still open:
  - **149 golf balls**: still advance twice. This is not the rules defect; the scheduler leaves a non-colliding golf ball
    in place when the rule is loaded (checked with a temporary test). The second step is on the tile-colliding path.
  - **99 yoyos**: native Kill at tick 14 (`200/203` against `200/201/200/201`).
  - 59, 110, 166: 1-3 ULP velocity after AI (same class as above, not yet traced).
  - 71 (type 409): a large velocity difference.
  - 193: trail (`OldPosX[2]`).
  - 100: the control's noise floor.
- End-of-update-only differences (after the last boundary), not yet traced: 1, 9, 29, 31, 43, 48, 194, 198 (mostly
  `PositionX` or the trail buffer).
- **Audit class left open:** about 15 remaining `x / length * s` sites. Pristine uses three forms (`Normalize() * s`,
  `s / len` then multiply, plain division), so each needs its pristine line checked.
- **Guarded arms** after all round-1 fixes (10:32:26-10:53:30, no suspend): default (`run-server-439396.log`), shadow
  (`run-server-439475.log`) and live (`run-server-441125.log`) all hash `54776527...2a71` = `oracle/mybase.txt`.
  killUnsupported 9, 0 MISMATCH, no exception line; the known 23 "Invariant Failed" lines. Saves unchanged; no process
  left; `git diff --check` clean; 446 tests. Not committed.

## Plan-51 ledger repair, round 2 (2026-11-26): update sweep clean apart from the known noise floor

Evidence: `reports/projectile-abi25/ledger/` (`u3`-`u6`, `c6`, filtered `f1`-`f4`, builds `build-*-r2*.txt`). New
laboratory filter `PROJECTILE_SWEEP_TYPES` (e.g. `721,739-752`) narrows both sweeps to a list of types and ranges;
`UPDATE-FINAL` lines now print both records' position, velocity, active, flags0 and the managed boundary kinds.

**Production defects (live mode):**
- `trs_projectile_import_all` (the managed-to-native sync) rebuilt the Rust store and dropped the per-type tables
  imported at startup, like `clear_all` did in round 1. Live mode ran without the golf, pet, wind, trailing,
  phaseblade and water rules; this was the golf-ball double move (149). Test `p51_clear_all_keeps_imported_type_tables`
  now also syncs and fails without the fix.
- The scheduler passed `old_velocity` (set before AI) as the collision responses' `lastVelocity`. Pristine takes a local
  copy after AI (17698). Every D1/D2/D3 bounce on a tick where AI changed the velocity was wrong (yoyos 99, and 100).
- After a Kill with extra updates left, pristine continues the loop (17318): AI is skipped (16880) but HandleMovement runs
  before `if (!active) return` (17134), so the inactive projectile moves once more. Rust stopped. Pristine's early
  returns also skip the post-loop `netUpdate = false`; Rust cleared it on every exit (198, and the minion world-bounds
  exit). Phase 14 now runs the remaining substeps, phase 3 skips AI when inactive, and the early exits go to phase 16.
  Test `p52_a_projectile_killed_mid_loop_moves_in_its_remaining_substeps` fails without either fix.
- Yoyo wall hits (pristine 18513) were missing from D2, so they fell through to the ordinary "move and Kill". A released
  yoyo now dies (HitTiles, sound, Kill) and a counterweight bounces toward its owner; the owner's centre is a new
  `ProjectileCollisionResponseInput` field (`OwnerCenterX/Y`, both sides). Test `p52_yoyo_tile_collision_bounces_or_dies_like_pristine`.
- Trailing mode 3 smoothed the trail from the head; pristine walks from the tail (17265). The existing test had
  encoded the wrong order; its expectation is now pristine's (13.5) and the laboratory's expected trail was corrected
  the same way.

**Server-tree defect (the managed reference was not pristine):** plan 15's Stage B turned the Entity struct fields into
properties, and Stage A classified struct method calls as reads. `velocity.Normalize()` on a property normalises a
copy, so 25 calls in Projectile, NPC and PortalHelper were silent no-ops in the server build and in the reference the
sweeps compare against. Style 71's Rust had been fitted to that broken reference (the AI sweep passed it). New
rewriter mode `entity-struct-calls` gives every void instance call on a Stage-B property (one with a `_name` backing
field) Stage A's copy-in/copy-out block: 25 edits, 0 manual, fixed point (second run 0 edits). Pristine properties are
reported and left alone: `entity.Hitbox.Inflate(2, 2)` (Collision.cs) is a no-op in the original game too. A first
version also rewrote that call and made `StepConveyorBelt` disagree with Rust; it was restricted and the line restored.
A machine restoring the private trees must apply `entity-struct-calls` after Stage B.

**Arithmetic order (Rust against pristine and FNA):**
- Scaled directions, audited at every site: styles 1 (types 270, 207/837, 275/276, 616, 479 split, harpy-charm homing,
  which now uses `rotateTowards` = `AngleTowards` instead of pointing straight at the target), 3 (383), 18, 20, 32, 33,
  51, 55, 59 (two copies), 82 (amount now uses the clamped Remap), 90, 91, 93, 109, 110, 166 (sine argument in float),
  170, 176, 195, 203 (`MoveTowards` uses `< 32`), 196, the 634/635 homing, segmented tile collision, D3 aim (lead
  uses the unclamped GetLerpValue and a double normalise), the rainbow-boulder jump and the gem-staff bounce (which also
  writes `ai[2]` on every client).
- Style 71: Rust multiplied the un-normalised velocity by `speed + 0.0025`; its target search measured from the
  projectile instead of the best target so far; its manhattan check used float halves.
- `Math.Sign` returns 0 for zero where `f32::signum` returns 1: styles 18, 63, 101, 119 and the two DD2 towers use a
  new `math_sign`. Style 36's default target uses integer halves. New helper `rotated_by` (Utils.RotatedBy, +0 result).

**Left open, recorded:** pristine writes `0f - lastVelocity` (a subtraction) in about 35 D1/D2 branches where Rust
negates; the two differ only for a +0 component, which needs an unchanged-component collision. The chase solver drops
NaN where C# `Math.Max`/`Min` propagate it (only when the two speeds are equal).

**Results.**
- AI kill sweep (`u6.log`, server `run-server-509363.log`): 0 divergences over 376 types and 54,659 ticks, 94 killed.
- Update-boundary sweep (same run): 148,064 boundaries agree; **1 boundary failure** (type 535, style 100) and 1 final
  divergence (the same type), against 974 in 8 styles after round 1. 0 MISMATCH lines, criterion `PASS`.
- Control `PROJECTILE_UPDATE_SWEEP_CONTROL=managed-twice` (`c6.log`, `run-server-512429.log`): the same type 535
  boundary with identical values, so it is the harness's noise floor (state the two runs share), not Rust. Run alone
  (`f2`) it agrees. Kept as the documented noise floor.
- Suite: 448 passed.
- **Guarded arms** after all round-2 fixes (20:40:52-21:02:16, no suspend): default (`run-server-515374.log`), shadow
  (`run-server-515504.log`) and live (`run-server-517572.log`) all hash `54776527...2a71` = `oracle/mybase.txt`.
  killUnsupported 9, 0 MISMATCH, no exception line; the known 23 "Invariant Failed" lines in shadow and live. Saves
  unchanged against `plan51/saves-before.sha256`; no `TerrariaServer` process left; `git diff --check` clean. Builds:
  cdylib `build-cdylib-r2g.txt`, server `csc exit=0 errors=0 warnings=700`. Not committed.
- **A first set of arms was invalid and is discarded** (`arm2-*`): the loop passed the variables as one zsh string to
  `env`, so every arm ran unguarded with one malformed `PROJECTILE_LAB_GUARD` value (the `run-config` line shows it). In
  that set one unguarded default run differed from `mybase` at tick 537 in `rng` only (30 against 34 calls), with every
  hashed field identical through tick 599. That is the known rng intermittent (STEPS.md); per the standing rule it was
  repeated: three more unguarded default runs (`ung1`-`ung3`) all hash `mybase`.

## P25-AI-005 (style 5): admitted (2026-11-27)

Style 5 is routed to the context pump (`SchedulerAiRoute`: `aiStyle==5 → 1`). Evidence `reports/projectile-abi25/ai005-admit/`:
- Filtered sweeps on its 12 types (`PROJECTILE_SWEEP_TYPES`): AI kill sweep 0 divergences, update sweep 0 failures.
- Full AI-only sweep (`run-server-4156.log`): **388 types** (376 + style 5's 12), 56,819 ticks, 0 divergences; update sweep
  148,064 boundaries with only the type 535 noise floor; `result=PASS`.
- Four guarded 600-tick arms on build `45172f53f04d` (00:29-01:18): default `run-server-7124.log`, shadow `7222`,
  projectile-live `8299` (718 authoritative transactions), rust-live `9195`; all hash `54776527…2a71` = `oracle/mybase.txt`,
  0 MISMATCH, killUnsupported 9, the known 23 invariant lines. `schedulerFatalProofs=1` is the proof counter, not a
  failure. Host build 0 errors; `check-lifecycle.sh` passes on both trees; saves unchanged; no suspend; no survivor.

## Checkpoint method changed: per-style evidence, hash arms at checkpoints (2026-11-27)

The user asked whether every style needs the four guarded arms. Plan 41 makes them mandatory for `CP`-prefixed rows and
"optional in ordinary slices", and the 600-tick trace contains no projectile of any style still to admit (29 of 600
ticks have a projectile). From style 6 on, each style row carries its laboratory fixtures, controls behind every phase,
and the AI and update sweeps filtered to its types. The full sweeps and the four guarded arms run at each `CP25-`
checkpoint, and immediately after any change to shared code (scheduler, collision, bridge plumbing, rewriter).

## Oracle runs in parallel slots (2026-11-27)

`tools/run-oracle-server.sh` gained `ORACLE_SLOT=1..8`: the run uses its own runtime copy (`runtime-slots/slotN`), its
own sandbox copy (`~/.cache/ref-sandbox-slots/slotN`, refreshed from `ref-sandbox-1` each run, so the real sandbox is
only read) and port 7777+N. The Rust library is copied into the slot and the slot's `dllmap` points at the copy, so a
run is a snapshot of the build it started with; building while slots run is safe. The surviving-server guard and the
cap kill now match servers by working directory, so a slot only sees its own server (a serial run only `runtime/`).
`ORACLE_SLOT_FROZEN=1` reruns the build already frozen in a slot. `tools/run-oracle-parallel.sh <jobs>` runs a batch
under a sleep inhibitor; `tools/run-controls.sh <dir> <slots…>` runs a style's mutants in parallel slots. Unset
`ORACLE_SLOT` keeps the original serial behaviour.

**Incident, contained.** The first install of the slot changes rewrote the script in place while a serial arm was in its
wait loop. Bash reads a running script by byte offset, and the new slot block (with `rm -rf "$SANDBOX"`) sat before that
offset; in serial mode `$SANDBOX` is the real sandbox. The original bytes were restored into the same inode before the
loop ended, and the arm's `run-config` line confirms it started on the original script; the sandbox was intact. Script
changes are now installed by writing a new file and `mv` (a new inode).

**Validation, batch 1** (build `45172f53f04d`, the five style-5 admission jobs at once, while other laboratory work also
ran: up to nine servers): all four arm traces byte-identical to the serial runs and to `mybase`, snapshot count lines
identical, 0 MISMATCH, real saves unchanged. The `[RUST] unified_random: N calls` count differed, but it is not a
stable metric even serially (two unguarded default runs on one build: 6,538,299 and 6,517,205 calls, identical hashes);
it is masked in the comparison and its `0 mismatches` is compared. The sweep hit its 1,500 s cap under that load and is
not evidence. Batch 2 reruns all five on the frozen serial build with nothing else competing.

## P25-AI-006 (style 6, powders): passed at style level (2026-11-27)

Pristine 24367-24499 (types 10, 11, 463, 1019, 1051), simple pump. Rust owns the velocity decay, the `ai[0] == 180`
Kill (the AI continues after it, as pristine does), the burst (counts 30/40/50, dust types, 1051's `Next(3)` before each
dust), the tile walk (bounds, overlap, `nactive` read before Convert, the sapling type read after it), the remix gate, the
underground flag and the 15-tile addon, and the slow Kill. C# executes: presentation 552 (one dust of the burst),
`WorldGen.Convert` (command 9) and `WorldGen.AttemptToGrowTreeFromSapling` (new command 31). These two are the deferred
`WorldGen` dependencies the row had to name; `TileID.Sets.CommonSapling` is imported at `Ensure` and kept by
`clear_all`/`import_all`. The simple input gained `remix_world` and `world_surface`. The simple pump's runaway cap is
1,024 commands (was 16; a burst issues up to 100).
- **Laboratory** (`RunAi6Cases`, AI-only): each case runs managed and native from one record, seed and tile window and
  compares the record, every tile in the window, the live dust by value and the kill checkpoints; `changed` asserts the
  case reached its branch. 47 cases per tick, 0 mismatches. Dust needs the screen centred on the fixture (`Dust.NewDust`
  drops far-off dust). Rust test `p25_style6_orders_burst_conversion_and_sapling_growth`.
- **Controls** (`reports/projectile-abi25/ai006/`, 12 mutants in parallel slots): 11 fail exactly the cases behind their
  constant (decay, Kill at 180, 1051 count, 309 dust, dust type, Convert id, remix gate, addon, underground flag, sapling
  test, slow-Kill threshold). `m06-bound` (the walk's left margin −1 → 0) passes: an equivalent mutant, since a cell left
  of `(int)(px/16)` cannot satisfy `i*16+16 > px`, so the margin can never contribute.
- **Sweeps** filtered to the five types: AI kill sweep 0 divergences (612 ticks, all five killed and checked), update
  sweep 502 boundaries, 0 failures. Routed: `SchedulerAiRoute` `aiStyle==6 → 2`.

**Validation, batch 2** (`reports/parallel-validation/`, all five jobs on the frozen serial build `45172f53f04d` with
`ORACLE_SLOT_FROZEN=1`, while three style-7 control servers also ran): **PASS**. Default, shadow, projectile-live and
rust-live traces are byte-identical to the serial runs and to `mybase`; the snapshot count lines and the `[RUST]` lines
(call count masked) are identical; 0 MISMATCH. The sweep's AI kill sweep line, update boundary line, every
`UPDATE-BOUNDARY` line (type 535) and the criterion line are identical to the serial sweep. Real saves unchanged.
Throughput on this machine (12 cores, each server ~2 cores): the arms took ~1,050-1,100 s in parallel against ~630 s
serial and the sweep 1,996 s against 1,089 s, so the batch's wall time was ~33 min against ~50 min serial. Parallel slots
are adopted for checkpoints and controls. A further gain is available by splitting the full sweep into type ranges across
slots (`PROJECTILE_SWEEP_TYPES`); the type 535 noise floor depends on earlier types' world state, so a sharded sweep's
noise floor must be re-established with the `managed-twice` control before sharding is used.

## P25-AI-007 (style 7, grappling hooks): passed at style level (2026-11-27)

Pristine `AI_007_GrapplingHooks` (53493-53805) and `AI_007_GrapplingHooks_CanTileBeLatchedOnTo`, context pump. Rust owns
the dead/CCed Kill, the rotation (865's latched snap rounds half to even, as `Math.Round` does), the cracked-brick roll
(`Next(16)` on the hook's tile, owner only), the 2,500 range Kill, 256's rotation, 446's light counter, 652's frames, the
per-type range table, the latch scan (10×10 box, `nactive`, `Main.tileSolid`, 314, 865's trunks and palms, 403's tracks
only), the hook count and the oldest-hook choice over the peers (the hook itself counted through its own slot, as
pristine does), the latch snap and the tile's visual hitbox (half bricks, palm `frameY`), the retraction speeds and the
close Kill, and the latched re-check. C# keeps the owner's grapple state behind typed host commands that Rust issues in
source order: 32 cracked-brick `KillTile` (+ `SendData` 17), 33 the blacklist query, 34 grapple registration, 35 the latch
`KillTile(effectOnly)` and sound, 36 the owner's blacklist update, 935's Queen Slime teleport and `SendData` 13;
presentation 553 is the 446/646-649 lights. The peer record gained `ai_style` and `ai_0`; `TileID.Sets.IsATreeTrunk` is
imported at `Ensure` and kept by `clear_all`/`import_all`; Rust reads the tile solid table it already holds.
- **Laboratory** (`RunAi7Cases`): the hook sits in its own `Main.projectile` slot with peer hooks in theirs; managed and
  native each run from the same record, seed, tiles and player state, and the comparison covers the record, the owner's
  `grapCount`, `grappling[0..9]` and grapple blacklist, the peers' `active`/`timeLeft`, the tile window and one trailing
  `Main.rand` draw. 77 cases per tick, 0 mismatches.
- **Controls** (21 mutants, `reports/projectile-abi25/ai007/`, `tools/run-controls.sh`). The first round showed the
  shooting fixtures never latched (the tile sat one cell outside the 10×10 box) and that the crack roll's seed gave 0 for
  both `Next(16)` and `Next(15)`; both were fixed (tile under the hook's centre; a boundary seed with a sample in
  [1/16, 1/15)). Second round: 20 fail exactly their cases. `m13-snap8` (latch snap +8 → +9) passes and is equivalent: a
  hook only latches an `nactive` tile, and `GetTileVisualHitbox` returns a rectangle exactly for `nactive` tiles, so the
  hitbox centring always overwrites the snap.
- **Sweeps** (`PROJECTILE_SWEEP_STYLES=7`, a new filter): 32 types, AI kill sweep 5,760 ticks 0 divergences, update sweep
  4,167 boundaries 0 failures. Routed: `SchedulerAiRoute` `aiStyle==7 → 1`.

## CP25-155: PASSED (2026-11-27)

Styles 5, 6 and 7 complete the batch; 155 of 210 styles are admitted. Run in parallel slots 1-5 (02:23-02:47, 23.5 min,
`reports/projectile-abi25/checkpoint-155/`, build `e5f49ce8f992`):
- Full AI-only sweep: 425 types, 63,191 ticks, 99 killed, **0 divergences**; update sweep 148,064 boundaries, only the
  type 535 noise floor; `result=PASS`.
- Guarded arms: default (26 s), shadow (831 s), projectile-live (875 s) and rust-live (866 s) hash
  `54776527…2a71` = `oracle/mybase.txt`; 0 MISMATCH, no unsupported or exception line, killUnsupported 9, the known 23
  invariant lines, 718 authoritative transactions in both live arms.
- Host build 0 errors; `check-lifecycle.sh` passes on both trees; saves unchanged; no suspend; no survivor; 449 tests.

## P25-AI-039 (style 39, type 190, the Piranha Gun's piranha): passed at style level (2026-11-27)

Pristine 27909-28175, context pump. Rust owns the alpha fade, the owner Kill (inactive, dead, beyond 2,000), the turn
decision (`flag18`: 64-pixel lead and travel direction), the release and the 1,500 reset, the latched branch (16 speed,
the third-speed rotation, the NPC drift, 190's peer separation within 8, the owner's `ai[0]` switch), the owner's
retarget search (Manhattan 3,000 with line of sight, 16 speed), the 700 switch, the return (20 speed, the close Kill
after which the AI continues with the velocity computed before it, the owner's drift), frames, and the held-item
rotation value. C# applies three owner writes: 37 `SetDummyItemTime(5)`, 38 `ChangeDir`, 39 `itemRotation`.
- **Laboratory** (`RunAi39Cases`, on the style 7 runner, which now also compares the owner's direction, item animation
  and time and item rotation, and takes NPC fixtures in their own `Main.npc` slots): 18 cases, 0 mismatches.
- **Controls** (20 mutants): all fail exactly their cases. Two first passed as fixture gaps, not equivalents: the peer
  separation mutant used a threshold above the fixture's 0.7 px distance (now 0.5), and no case reached the frame wrap
  (a case starting at counter 3 was added).
- **Sweeps** (`PROJECTILE_SWEEP_STYLES=39,7`): the generic context runner now executes the style 7/39 host services (it
  threw on command 37); 33 types, AI kill sweep 5,940 ticks 0 divergences, update sweep 4,287 boundaries 0 failures.
  Routed: `aiStyle==39 → 1`.

## P25-AI-160 (style 160, kites): passed at style level (2026-11-27)

Pristine `AI_160_Kites` and `KiteLogic` (49359-49587), 24 kite types (`DefaultToKite`, `extraUpdates = 60`), context pump.
Rust owns the Kill checks (crowd control, no items, wrong held item, pulley, dead, beyond 2,000), the reel length
(channel −5, use +5 when not animating, clamped to [4, 500], netUpdate), the reel memory and the reel sound decision with
its pitch value, `InAPlaceWithWind` (natively from the tile grid's liquid and walls with `WallID.Sets.AllowsWind`
imported at `Ensure`, the surface test inverted in a remix world), the wind and cloud drift, the extra-update back-off,
the lift and its clamp, the anchor pull and the reel-in Kill (with the owner's AFK reset), the turn decision, the
rotation, the frame rules (824/839/840/853 re-roll with `Next(4)`) and the buff decision. C# applies: 40 `heldProj`,
41 the AFK reset, 38 `ChangeDir`, 12 the buff, and presentation 554 (`Projectile.kiteSoundPitch`, a static, and the reel
sound). New context inputs: the owner's arm position (`GetArmPosition`, player geometry that stays in C#), pulley, item
animation, selected item's `shoot`, `Main.cloudAlpha`, `Main.GlobalTimeWrappedHourly` and `Main.worldSurface` as a double.
- **Defect found by the laboratory:** `KiteLogic`'s early returns (the extra-update back-off and the reel-in Kill) leave
  only `KiteLogic`; `AI_160_Kites` still runs the buff check. Rust had ended the AI at both points.
- **Laboratory** (`RunAi160Cases` on the style 7 runner, which now also saves, resets and compares the owner's
  `heldProj`, AFK counters, pulley, `controlUseItem`, buffs and `kiteSoundPitch`): 69 cases, 0 mismatches.
- **Controls** (28 mutants). Round 1 exposed a fixture leak: the pulley case set `owner.pulley` and the runner did not
  reset it, so every later case (and the next tick) died at once on both sides; the runner now resets and restores it.
  Rounds 2-4 added boundary cases until every mutant fails exactly its cases (reel initialisation, winds 0.25 and 0.45,
  the ±2 lift clamp, the 0.8 pull dot, the turn ratio swept across the hand offset, a non-zero calm rotation, the frame
  speed bands, the 824-family re-roll threshold). All 28 fail.
- **Sweeps** (`PROJECTILE_SWEEP_STYLES=160`): 24 types; in the sweep the owner holds no kite, so every kite takes the
  Kill path on its first tick and the kill checkpoints agree; 0 divergences, 0 boundary failures. Routed `aiStyle==160 → 1`.

## P25-AI-156 (style 156: Bat of Light 755, Terraprisma 946): passed at style level (2026-11-27)

Pristine `AI_156_BatOfLight`, `AI_156_Think`, `AI_156_GetIdlePosition`, `AI_156_TryAttackingNPCs`,
`AI_GetMyGroupIndexAndFillBlackList` (52502-52861), context pump. The blacklist pristine threads through is never
filled, so it is always empty. Rust owns the summon time refresh, 755's frames and facing, the 2,000 reset, the group
index (from the peer snapshot, the projectile's own slot included, as pristine reads `Main.projectile[i]`), both idle
positions (755's fan, 946's orbit with `miscCounterNormalized`), the returning move (`MoveTowards` 32, `AngleLerp` 0.2,
arrival within 2), the idle `SmoothStep` 0.45 (FNA's double Hermite, new helper `xna_smooth_step`), the `Next(20)` attack
roll, the target search (the owner's focus first, then the nearest chaseable NPC within 1,000, with
`CanHitWithOwnBody` natively: range, `CanHit` and the three `CanHitLine` probes; types 755/946 have no extended range),
`StartAttack` (the local immunity reset on the aux record), 755's swoop (wind-up, the saved point, the owner-tracking
half, the key-index wobble, the re-target at the end), 946's two-stage attack (spin, then lift and dash with
`AngleTowards` π/5 and the 60-150 clamp) and its `NextFromList` draws. C# keeps the owner's summon flag reset on death
(command 42) and the light (presentation 555, `AI_156_GetColor` and `CastLightOpen`).
- **Laboratory** (`RunAi156Cases`; the style 7 runner now also compares the aux record and the owner's summon flags,
  and can seed a non-zero local immunity): 51 cases, 0 mismatches.
- **Controls** (26 mutants): all fail exactly their cases after two rounds of boundary cases (arrival 2.5 px short after
  a 32 px move, the owner's focus beyond a nearer live NPC, a non-zero key index, a stage-1 point within 60 of the target
  with the full lift, a non-zero immunity before an attack).
- **Sweep harness fix (all styles):** the AI sweep's context and simple runners now put the reference projectile in its
  own `Main.projectile` slot for both sides, as production always has it. Before, a style that reads its own slot
  (156's group count) saw an empty projectile: pristine produced a NaN position (755) or threw on `% 0` (946). A zero
  group now returns an error in Rust instead of panicking. Filtered sweep over styles 156, 160, 39, 7, 6 and 5: 76 types,
  9,096 AI ticks, 0 divergences, 0 skipped; 6,853 update boundaries, 0 failures. Routed `aiStyle==156 → 1`.

## P25-AI-035 (style 35, rope coils): passed at style level (2026-11-27)

Pristine 27582-27684 (types 171, 475, 505, 506), context pump. Rust owns the fall, drag, cap and spin, the owner's landing
test (`TileCollision` natively, and the bottom-slope else-branch with its snap), the column walk (`WorldGen.IsRope` and
`GetRopeEnds` ported natively; platforms and 314 toggle, cuttable tiles and 165 are cut, empty cells take a rope, up to
10), `ai[1]`, and the Kill. C# executes 43 `KillTile` + `SendData` 17 and 44 `PlaceTile` + `SendData` 17; Rust re-reads
the tile grid after each, so a cut cell then takes a rope exactly as in pristine. A per-tile-type flags table (rope,
platform, cuttable) is imported natively.
- **Defect found:** `Main.tileRope` and `Main.tileCut` are filled in `Main.Initialize`, after the first `Ensure`, so the
  flags first imported as all false (the `TileID.Sets` tables are static and were fine). The flags are now imported at
  `Ensure`, at `ClearAll`, and at the first context packing after initialisation (`Main.tileRope[213]` set).
- **Harness findings:** `TileCollision` scans only from the row above the coil, so a ceiling must be the row directly above
  it; the style 7 runner's tile window only reached 8 rows down and the rope column runs 10, so ropes the managed side
  placed below the window survived into the native side (the window is 24 rows down for these cases); a plant without
  ground breaks when the rope above it is framed, so the cut fixture stands on grass.
- **Laboratory** (`RunAi35Cases`): 32 cases, 0 mismatches, including a searched geometry for each bottom slope where
  `TileCollision` leaves the velocity alone but the cell ahead is a bottom slope.
- **Controls** (17 mutants): all fail exactly their cases.
- **Sweeps** (styles 35, 156, 160, 39, 7, 6, 5): 80 types, 9,816 AI ticks, 0 divergences; 7,333 update boundaries,
  0 failures. Routed `aiStyle==35 → 1`.

## P25-AI-079 (style 79, the Martian Saucer deathray 447): passed at style level (2026-11-27)

Pristine 31325-31447, context pump. Rust owns the saucer/core validity chain (392 and 395, the core's firing window
`ai[3] % 120 >= 60` with `ai[0] == 2`, the 1/−1/−2 states, the chain skipped at slot 199) and the Kill, the beam anchor
(+46), the target's feet (the saucer redirects to its core's target), the solid scan down to 150 rows (natively:
`nactive`, `tileSolid`, not `tileSolidTop`), the height and its end trim, the `Next(5)` smoke roll and the frames. C#
draws the two dust kinds (presentation 556). The NPC snapshot gained `ai[3]` and `target`.
- **Defect found:** `NPC.target` defaults to −1 and `Main.player` has 256 entries, so pristine throws on an unset target;
  Rust had skipped it silently. Rust now fails exactly where pristine throws (outside 0..=255).
- **Incident:** a fixture that reached that throw crashed the managed reference in the laboratory; the eight control
  servers then crashed and each opened a Terraria crash window on the user's desktop and hung on it. They were stopped by
  PID, the control script stopped, and both Rust sources restored from their clean copies and rebuilt. Fixes: oracle
  runs start without `DISPLAY`/`WAYLAND_DISPLAY`; the style 7 runner catches a pristine exception, logs it and requires
  the native side to fail too; `PROJECTILE_CASE_TRACE=1` names each case before it runs; `tools/run-controls.sh` also
  restores `tile_grid.rs`; the style 7 runner centres the screen for client cases and compares the live dust.
- **Laboratory** (`RunAi79Cases`): 24 cases, 0 mismatches. **Controls** (16 mutants): all fail exactly their cases
  after one round of boundary cases (ground between the beam's top and the target's feet, a 170-row clear column, ground
  on the start row, client dust with the screen on the fixture). **Sweeps** (styles 79, 35, 156, 160, 39, 7, 6, 5): 81
  types, 9,817 AI ticks, 0 divergences; 7,334 update boundaries, 0 failures. Routed `aiStyle==79 → 1`.

## CP25-160: PASSED (2026-11-27)

Styles 39, 160, 156, 35 and 79 complete the batch; 160 of 210 styles are admitted. Run in parallel slots 1-5 (07:52-08:16,
24.6 min, `reports/projectile-abi25/checkpoint-160/`, build `619a5b4fcc22`):
- Full AI-only sweep: 457 types, 64,476 ticks, 124 killed, **0 divergences**; update sweep 148,064 boundaries, only the
  type 535 noise floor; `result=PASS`.
- Guarded arms: default (23 s), shadow (876 s), projectile-live (875 s) and rust-live (895 s) hash
  `54776527…2a71` = `oracle/mybase.txt`; 0 MISMATCH, no unsupported or exception line, killUnsupported 9, 718
  authoritative transactions in both live arms.
- Invariant lines: the known 23 plus two new ones in each non-default arm, `Expected Type: 535, got: 536` and
  `Expected Type: 617, got: 618`. They come from the harness, not the port: since P25-AI-156 the AI kill sweep puts the
  reference projectile in its own slot, so a 536/618 child whose fixture key names that slot finds itself and pristine
  `ProjectileKey.TryGetActive` asserts before returning false. The native side asks the same managed lookup (command 14),
  so both sides see `false` and the cases compare equal. The known count is now 25.
- Host build 0 errors; `check-lifecycle.sh` passes; saves unchanged; no suspend; no survivor; 449 tests.

## P25-AI-163 (style 163, Chum 820): lab-validated (2026-11-27)

Pristine `AI_163_Chum`, context pump. Rust owns the same-type separation (Manhattan below width / 2), the wet movement
with `AI_061_FishingBobber_GetWaterLine` (liquid above, at and below the centre's row), the dry drag and gravity, the
first-frame roll, the splash counter, scale, rotation, the trail roll, and the 60-tick timer with netUpdate. C# runs
presentations 557 (splash gores), 558 (trail gore) and 559 (`ChumBucketProjectileHelper.AddChumLocation`). The style 7
runner now also compares gores (with slot 600, where a server's `NewGore` lands) and the chum helper's pending locations.
- **Laboratory** (`RunAi163Cases`): 80 cases, 0 mismatches.
- **Controls** (25 mutants, one round): 20 fail. m24 (look-ahead column direction) and m25 (liquid of absent tiles) are
  equivalents: the column only feeds a bounds check that the world-edge kill makes unreachable, and absent grid
  records are zero-filled. m09, m10 and m20 were fixture gaps; three cases were added (shallow liquid above with the
  clamp, liquid 1 in the centre's row, a seed with Next(90) = 1 and Next(80) = 0). The second control round was not
  run because the method changed (below). Filtered sweeps were not run. Routed `aiStyle==163 → 1`.

## Port first, validate later (2026-11-27)

User decision: from here on, styles are ported and must work. Precision checks come in a later pass. Per style: port,
library and host builds, route, commit. Every five styles: an AI-only smoke run (no crash, exception or hang), then
push. Deferred to a validation pass before `P25-FINAL`: mutant controls, filtered sweeps and the four guarded 600-tick
arms. Styles awaiting that pass:
- 163 (lab done; the m09/m10/m20 control re-run and its sweeps are still owed)
- 150 (golf club helper 722): ported, not validated. Rust: ball search near the owner, the aim, direction and item time;
  C# host commands 45 tee placement, 46 swing (ValidateShot, dust, HitGolfBall, sync), 47 right-click cancel resets.
- 169 (Smolstars 864): ported, not validated. Rust: the orbit (group index, global time), the follow speed, a new
  `minion_find_target` (Minion_FindTargetInRange: owner's target, IsInRangeOfMeOrMyOwner with CanHitWithOwnBody and
  CanHitWithMeleeWeapon, the 1920x1200 view rectangle or boss), the chase, the -1 recoil timing and the separation.
  C#: command 42 clears `smolstar`, host command 48 runs the recoil sound, dusts and random kick. The NPC context row
  gained `boss`, the context input `owner_smolstar`.
- 206 (Forbidden minion 1119): ported, not validated. Rust: the formation (group index with 1119's localAI[0] match, the
  owned-count phase, the set-bonus spread), the target search with the CanHitLine custom check, the aim, the attack timer,
  the Next(105, 115) shot spawning 1120 with GemStaffFeatures.FastThenSlow (ai[0] bits 2), the recoil, movement and
  frames. C#: command 42 clears `forbiddenMinion`. The peer row gained `local_ai_0`, the input the owner's
  `forbiddenMinion` and `setForbidden`.
- 142 (Monk staff 699, 708): ported, not validated. Rust: heldProj, the anchor, the death Kill, alpha, the swing
  geometry and rotation, the end-of-swing Kill. C#: presentations 560 (699 dusts), 561 (708 light), 562 (708 dusts), host
  commands 49 (708 shot with its random spread and 709 spawn) and 50 (reuseDelay). Input gained the owner's
  `itemAnimationMax` and `frozen`. Styles 169 and 206 now take rotations through `to_rotation` (double atan2).

## Smoke 165: PASSED (2026-11-27)

Styles 163, 150, 169, 206 and 142 (165 of 210). Port-first batch check in parallel slots, build `15198b37f8c4`,
`reports/projectile-abi25/smoke-165/`: AI-only run with every laboratory and the sweep filtered to the five styles
(6 types, 930 AI ticks, 0 divergences, 424 update boundaries, 0 failures, `result=PASS`, 0 MISMATCH lines, no exception);
default 600-tick arm hashes `mybase` (21 s). Not run (deferred by the method): controls, the full sweeps, the shadow
and live arms.

Port-first styles after smoke 165 (awaiting validation):
- 197 (ceiling turret 1025, hover turret 1027): ported, not validated. Rust: the first-tick setup, the lift test, the
  backpack pickup, the 15-tile ceiling scan, frames, movement, a new `sentry_npc_targeting`
  (AI_053_HandleSentryNPCTargeting, reusable for style 53) and the 1026 shot. C#: presentation 563 (1025's dust burst),
  host command 51 (the carried positioning, AI_197_HandleTileCollision and the heavy-sling reposition, returning the
  projectile).
- 177 (Cool Whip slicer 917, twister 969): ported, not validated. Rust: the owner checks, 969's lifetime, fade and
  Kill, the older-twister scan, FindTargetWithinRange (969 with CanHitLine), the homing lerp, rotation and frames. C#:
  command 42 clears `coolWhipBuff`, host commands 52 (the tracked loop sound, returning the projectile) and 53 (a peer's
  ai[1] and netUpdate), presentations 565 and 566 (dusts). The peer row gained `ai_1`, the input `owner_cool_whip_buff`.
- 100 (Medusa head 535): ported, not validated. Rust: the timers, frames, direction, sound timing and the channel Kill.
  C#: host commands 54 (the gaze: slow-magic period, target list sorted by pristine's comparer, mana, the 536 spawns
  with Damage, the random spread) and 55 (the held-out placement through OffsetsPlayerOnhand and RotatedRelativePoint,
  ChangeDir, heldProj, SetDummyItemTime(2)), both returning the projectile; presentations 567 (light) and 568 (sound).
- 118 (Nebula Arcanum orb 617): ported, not validated. Rust: the timer, the two modes, fade and spin, the fast mode's
  slowdown, the slow mode's targeting (CanHit from the centre, the ai[1] lock) and homing, the 600-tick Kill. C#:
  presentations 569 (the mode's dusts) and 570 (light), host command 56 (the 618 burst at a random angle, ai[1] = the
  parent's key). The NPC row gained `chaseable_ignore_dont_take_damage`.
- 155 (Mystic snake coil 754): ported, not validated. Rust: the rise, the trail roll (Next(6)), fade and frames, the rope
  column test (InWorld 40, solid non-cut tiles, the 100-tile limit), the anchoring, and the lifetime with its Kills. C#:
  host commands 58 (AI_155_RemoveRope), 59 (the 504 PlaceTile loop), 60 (the AI_155_SpawnRopeIn sweep), presentations
  571-573 (dusts).

## Smoke 170: PASSED (2026-11-27)

Styles 197, 177, 100, 118 and 155 (170 of 210). Build `7ad172ffd0f0`, `reports/projectile-abi25/smoke-170/`: AI-only
run with every laboratory and the sweep filtered to the five styles (6 types, 1,080 AI ticks, 720 update boundaries,
0 failures, `result=PASS`, 0 MISMATCH lines, no exception); default 600-tick arm hashes `mybase`. The sweep reported
180 divergent ticks for type 969 (style 177). They came from the sweep harness, not the port: its reference projectile
has already run the managed AI, and host commands that return the projectile (48, 51, 52, 54, 55) ran on it, so 969's
tracked-sound command handed back the managed state and the timers advanced twice. Those commands now run on a copy
of the native staged state (`HostDeltaCommand`/`Staged`). A filtered recheck (styles 177 and 158, build `b24ba166efd3`)
gives 3 types, 540 AI ticks, 0 divergences.

Port-first styles after smoke 170 (awaiting validation):
- 158 (Baby Bird 759): ported, not validated. Rust: the frames, the target search with the owner-distance cut, the
  attack (contact, chase, close orbit, separation), the return to the perch with its speed curve and separation. C#
  supplies the home spot (AI_158_GetHomeLocation) and the group index in the input, and command 42 clears `babyBird`.
- 29 (gem staffs, 619/620/521/522/731 and kin): ported, not validated. Rust: 620/522's sparks and Kill, 521's fade,
  731's hop with its Next(4), and the gem staffs' homing (new `find_target_with_line_of_sight`, `rotate_towards`,
  `angle_towards`), twin swirl, fast-then-slow decay with its Kill, and rotation. C#: presentations 574-579
  (`ExecuteStyle29Presentation`: dusts, the first-tick sound with 1120's ring, lights).
- 117 (bursts 612/953/978, 624, 1044): ported, not validated. Rust: growth, the lifetime Kill, frames and hide, fade,
  the first-tick resize around the centre and Damage (command 13). C#: presentations 580 (light) and 581
  (`ExecuteStyle117Burst`: the fiery, the 624 shader-dyed and the 1044 particle bursts).
- 140 (Monk staff tier 1, 697 and 707): ported, not validated. Rust: the spin, the end and release Kills with
  reuseDelay (command 50), the mid-swing turn toward the mouse (command 38), the held position and the owner writes
  (38, 40, 37, 39). C#: presentations 582-584 (dusts, 707's light), host command 61 (the 698 ground impact with
  bonusCritChance and its tracked sound).
- 61 (fishing bobbers): ported, not validated. Rust: the rod check result, the reel-in (chum pool, the 3,000 Kill, the
  homing pull, the pickup Kill), the cast's float on the water line, the shimmer buff, the bite timer (fishing level
  rolls) and the struggle. The rod checks and the owner's fishing level and bait come in the input. C#: host commands
  62, 64, 65 and 66 (FishingCheck, returning the projectile), presentations 585-587.

## Smoke 175: PASSED (2026-11-27)

Styles 158, 29, 117, 140 and 61 (175 of 210). Build `f08849630c17`, `reports/projectile-abi25/smoke-175/`: AI-only
run with every laboratory and the sweep filtered to the five styles (40 types, 2,314 AI ticks, 0 divergences, 2,000
update boundaries, 0 failures, `result=PASS`, 0 MISMATCH lines, no exception); default 600-tick arm hashes `mybase`;
client host build 0 errors. Known sweep gap: style 117's five types are skipped because the AI kill sweep does not
execute Damage (command 13); production executes it. Validation for 117 must cover Damage outside the sweep.

Port-first styles after smoke 175 (awaiting validation):
- 147 (Celebration Mk2 rockets): ported, not validated. Rust: the timer, rotation and the seven rocket kinds' flight
  (bursting fall, jump, delayed gravity, homing with the ai[1] lock, weave). C#: host command 67 (AI_147_Explosion,
  returning the projectile), presentations 588 (light) and 589 (ring dusts).
- 19 (spears): ported, not validated. Rust: heldProj, the anchor and thrust (the offset from the input), the held
  spears' fade and channel hold, the per-type spawns (130, 730, 342 with CanHit, 222), rotation and the end-of-thrust
  Kill. C#: the offset input (AI_019_Spears_GetSpearOffsetRelativeToPlayer on a probe), host commands 68
  (MatchItemTimeToItemAnimation) and 69 (367's random 1107-1109 spread), presentation 591 (`ExecuteStyle19Dust`).
- 81 (type 451 and kin): ported, not validated. Rust: the glide and pulse modes, the fade-out with its nearest-target
  teleport (P25_AI_RNG_FLOAT for the angle) and Kills, the strike with target tracking. C#: presentations 592-595.
- 102 (NPC-linked shots 539, 573, 574): ported, not validated. Rust: the parent check (574 dies with it), the follow
  through the parent's oldPos[1], the drift, frames, 574's aim, the launch target (the parent's or Player.FindClosest
  via host command 70), the four aim rolls, the dash or 574's 576 shot, and the flight. C#: presentations 596 and 597.
  The NPC row gained `old_pos1_x`/`old_pos1_y`.
- 53 (sentries 308, 377, 966): ported, not validated. Rust: the first-tick setup, the backpack pickup, the fall, sentry
  targeting, the aim frames and the shot (309, 378, 967) from the aim's muzzle offset, the cooldown. C#: host command
  71 (the carried block, returning the projectile), presentation 598.

## Smoke 180: PASSED after a centre fix (2026-11-27)

Styles 147, 19, 81, 102 and 53 (180 of 210). Build `8e706c59361c`, `reports/projectile-abi25/smoke-180/`: no crash or
exception, default 600-tick arm hashes `mybase`, client host build 0 errors. The filtered sweep found 12 divergent types
in style 19, all at record byte 6 with positions +0.5: a porting bug in this session's styles, not in the harness.
`Entity.Center` (and `Top`) use float halves (`width / 2f`); the port-first styles wrote integer halves
`(width/2) as f32`, which is wrong for odd sizes. Every centre in the port-first functions now uses `width as f32/2.0`;
the places where pristine writes `(float)(width / 2)` explicitly keep integer halves (style 147's homing distances,
style 61's owner centre, style 163's push reach, style 118's CanHit point). Recheck over all 21 port-first styles
(build `9cf683dc89fc`): 88 types, 6,866 AI ticks, 0 divergences, 5,806 update boundaries, 0 failures, `result=PASS`,
0 MISMATCH lines; style 117 still skipped by the sweep (Damage, see smoke 175).

Port-first styles after smoke 180 (awaiting validation):
- 9 (magic missiles 16, 34, and kin): ported, not validated; type 491 still runs AI_009_MagicMissiles_Old in C# (host
  command 72, returning the projectile) and must be ported before P25-FINAL. Rust: 34's frames and charge, the owner's
  steering to the reach-limited mouse point (input), the release with FindTargetWithLineOfSight, homing, the 32-speed
  cruise, rotation and the sharp-turn test. The NaN Kill is applied after the AI (pristine kills mid-way). C#:
  presentations 599-601.
- 45 (rain and blood clouds 237/243, 238/244, drops 239/245/264): ported, not validated. Rust: the thrown cloud's stop
  and Kill, the raining cloud (open sky through a new `projectile_solid_tiles_box`, Collision.SolidTiles(Vector2, w,
  h)), the fade and Kill, the drop roll and spawn, the oldest-cloud cull (host command 53), the drops' shimmer bounce.
- 112 (836 ghost, 590 light, 644 rainbow crystal): ported, not validated. Rust: 836's wind-and-player drift, 590's
  frames, fade and bob, 644's key check (command 14), first-tick rolls, spin, fade, scale, the 60-tick Kill. C#: host
  command 73 (the tick-30 blast with the owner's 60x60 Damage, returning the projectile), presentations 602-605.
- 22 (Ice Rod block): ported, not validated. Rust: the failed bolt, the placed block's timer, support Kill and melt,
  the flying bolt's tile, lava and shimmer Kills, the target-tile nudge (new `projectile_worldgen_solid_tile`) and the
  placement; new `projectile_tile_solid_block`. C#: host commands 74 (KillTile, client sync) and 75 (PlaceTile for the
  owner, client sync, success), presentations 606-608.
- 190 (sword swings 972, 982, 983, 984, 997, 1043, 1126): ported, not validated. Rust: progress, rotation (with the
  owner's fullRotation from the input), the anchor, scale, 972/1043's thrust extension, the ai[2] scale and the end
  Kill. C#: presentation 609 (984's sound), host command 76 (`ExecuteStyle190Effects`: dusts, lights, 1126's spore
  clouds and 1128 shots).

## Smoke 185: PASSED (2026-11-27)

Styles 9, 45, 112, 22 and 190 (185 of 210). Build `ebb7d41be31c`, `reports/projectile-abi25/smoke-185/`: AI-only run with
every laboratory and the sweep filtered to the five styles (22 types, 2,587 AI ticks, 0 divergences, 2,167 update
boundaries, 0 failures, `result=PASS`, 0 MISMATCH lines, no exception); default 600-tick arm hashes `mybase`; client host
build 0 errors.

Port-first styles after smoke 185 (awaiting validation):
- 121 (Stardust Dragon 625-628): ported, not validated; the body segments' parent link still runs in C# (host command
  77, `ExecuteStyle121Body`, returning the projectile) and must be ported before P25-FINAL. Rust: the sync pulse
  (timeForVisualEffects input), owner checks, the head's targeting, homing and idle flight, rotation, growth, fade and
  the world clamp. C#: command 42 clears `stardustDragon`, presentations 610 and 611.
- 10 (falling blocks and spheres): ported, not validated. Rust: 736-738's first-tick rolls, the owner's channel steering
  (mouse world point, reversed for flipped gravity) or the drop, per-type gravity, the owner's tile pass with pristine's
  live loop bounds (fragile tiles killed via host command 78, top slopes flattened via host command 79 and the lift),
  rotation and the fall cap. C#: presentation 612 (`ExecuteStyle10Dust`).
- 92 (smoke 511-513, gas trap 1007, spore cloud 1128): ported, not validated. Rust: 1128's frame roll, lifetime and the
  post-Kill ai[0], growth and opacity, spin and drag, the peer push (host command 80 per touching peer), the wall dodge
  (new `projectile_world_point_solid`), 1007's pulse timer. C#: host command 81 (the poison pulse), presentation 613.
- 144 (pets 701-703, 764, 1050): ported, not validated. Rust: the per-type timers, bobbing and opacity, the follow
  spot (with the tentacle/ghost side shift), the catch-up teleport, glide, rotation and frames. The owner's pet flags
  come in the input. C#: host command 82 (1050's tree search and shake with its drops, returning the projectile and the
  found tile), presentations 614 (702's dust and lights) and 615 (764's dusts).
- 88 (storm orb 465, lightning bolts 466 and 580): ported, not validated. Rust: the orb's fade, Kill, volley timer and
  frames; the bolts' settle Kill (trail-settled flag in the input), the zigzag with a native UnifiedRandom seeded from
  ai[1], the stall and 580's branch roll with CanHitLine and spawn. C#: host command 83 (the orb's volley),
  presentations 616-619.

## Smoke 190: PASSED (2026-11-27)

Styles 121, 10, 92, 144 and 88 (190 of 210). Build `cb11166d0178`, `reports/projectile-abi25/smoke-190/`: AI-only run
with every laboratory and the sweep filtered to the five styles (40 types, 7,101 AI ticks, 0 divergences, 6,240 update
boundaries, 0 failures, `result=PASS`, 0 MISMATCH lines, no exception); default 600-tick arm hashes `mybase`; client host
build 0 errors. The user confirmed keeping a smoke every five styles.

Port-first styles after smoke 190 (awaiting validation):
- 120 (Stardust Guardian 623): ported, not validated. Rust: the guard spot, the follow, rest-point, attack and return
  modes, the nearest-to-owner target search, the burst timing. The owner's guardian flag and minion rest point come in
  the input. C#: command 42 clears `stardustGuardian`, host command 84 (tankPet), presentations 620-622.
- 204 (Digtoise pals 1098, 1123): ported, not validated. Rust: the world-edge Kill, gravity, the mode machine (idle,
  dig down/left/right, rest, petted), the held-item Kill, the dig motion, wall clamp, frames and timers. C#: host
  commands 85 (owner checks, sync pulse, section/loaded check, petting), 86 (DoPalAppearEffect), 87 (SolidTile3 probes),
  88 (the PickTile dig), presentations 623-627.
- 113 (sticking projectiles 598, 614, 636, 971, 975, 1024): ported, not validated. Rust: the fade, 614's homing, the
  gravity, 1024's frame roll and wave, the stuck state (NPC follow with its gfxOffY, lifetime, 1024's tile check and
  return), the return to the owner, AI_113_UpdateDrawLayer. The NPC row gained `gfx_off_y` and `behind_tiles`. C#: host
  commands 89 (HitEffect) and 90 (ResetLocalNPCHitImmunity and Damage, returning the projectile), presentations 628-632.
- 108 (portals 578, 579, 813): ported, not validated. Rust: the timers, 578's aim at the closest player (command 70 with
  the centre box), the open/hold/close scale, alpha and spin, 579's ai[1] mark, the close Kill. C#: presentations
  633-640 (sounds and stage dusts), host command 91 (the tick-90 release: 580 bolt, two 427s, or 619).
- 60 (sprays 358, 406, 1042): ported, not validated. Rust: the shrink and its Kill (velocity x5 into oldVelocity), the
  timer and gravity. C#: host command 92 (`ExecuteStyle60Contact`, the owner's contact pass, returning the projectile),
  presentation 641 (`ExecuteStyle60Dust`).

## Smoke 195: PASSED after two fixes (2026-11-27)

Styles 120, 204, 113, 108 and 60 (195 of 210). Build `f27e0015b06c`, `reports/projectile-abi25/smoke-195/`: no crash or
exception, 0 MISMATCH lines, default 600-tick arm hashes `mybase`, client host build 0 errors. The filtered sweep (15
types, 2,182 AI ticks) found two port bugs in style 204, both fixed: host command 86 (DoPalAppearEffect) changes the
projectile's alpha but did not return it, and the dig branch read `ai[0]` after the idle-to-dig switch, while pristine's
dig flags come from `ai[0]` at the start of the tick (now kept in scratch_1). Recheck (styles 204 and 99): style 204 0
divergences. Known harness gap: style 108's tick-89 lines (types 579, 813) match the record exactly (`recordByte=-1`) and
are flagged by the NPC snapshot going stale after the portal's NPC spawns.

Port-first styles after smoke 195 (awaiting validation):
- 99 (yoyos): ported, not validated; the counterweights (556-561, 1079) still run AI_099_1_Counterweights in C# (host
  command 96, returning the projectile) and must be ported before P25-FINAL. Rust: the second-yoyo test, the owner
  writes, steering to the mouse within range, the overreach recall, the magic-string clone, the falling yoyo's penetrate
  roll, the return and spin. Inputs: range, top speed, yoyo and magic strings. C#: host commands 93 (lifetime and recall),
  94 (Amarok's 604), 95 (AI_AdjustPlayerItemRotationToFaceProjectile), presentation 642. Filtered sweep: 28 types, 5,040
  AI ticks, 0 divergences.
- 84 (lasers 455, 461, 537, 632, 642): ported, not validated. Rust: the lifetimes and scales, rotation, the LaserScan
  (new `projectile_laser_scan` over the native collision code), 455's line-of-sight stretch, the beam length. C#: host
  command 97 (the anchoring to the parent NPC or projectile, returning the projectile and the sampling point; a Kill there
  is reported back and issued by Rust so the kill checkpoints line up), presentations 643 (dusts, lights, 632's ripple)
  and 644 (455's sound). Filtered sweep: 5 types, 0 divergences; its fixtures have no parent, so only the Kill path is
  exercised there.
- 205 (remote-control car 1080): ported, not validated. Rust: the Kills, the wall swim and the ground mode (slope tilt
  from the new `projectile_tile_block_type`, jump, air spin, the new `projectile_walk_down_slope`, the TileCollision dust
  probe), frames, the speed cap. C#: host commands 98 (input bits, jump toggle, drone camera), 99 (the tracked RCCar
  loop), 100 (CheckSectionsInCaseOwnerIsWatching), presentations 645-647.
- 25 (boulders): ported, not validated. Rust: the timers and sync pulse, 1014's frame (input), 1055's chase of the
  closest player, the wall nudge, the roll, speeds, gravity and the wet Kills. C#: presentations 648 and 649, host commands
  101 (1054's cobwebs) and 102 (1047's rainbow lights, collision flag, smart bounce, particle; returning the projectile).

## Smoke 199: PASSED (2026-11-27)

Styles 99, 84, 205 and 25 (199 of 210). `reports/projectile-abi25/smoke-200/`: AI-only run with every laboratory and the
sweep filtered to the four styles (47 types, 7,565 AI ticks, 0 divergences, 6,005 update boundaries, 0 failures,
`result=PASS`, 0 MISMATCH lines, no exception); default 600-tick arm hashes `mybase`; client host build 0 errors.
Remaining for ABI 25: styles 1, 14, 15, 16, 26, 62, 66, 67, 75, 124, 165, and the three pieces still in C#
(type 491's AI_009_MagicMissiles_Old, the Stardust Dragon body link, the yoyo counterweights).

Port-first styles after smoke 199 (awaiting validation):
- 15 (flails): ported, not validated. Rust: the six states (spin, throw, retract, drag, bounce, fall) with per-type reach
  and speed scaled by melee speed, hit cooldowns, ResetLocalNPCHitImmunity, the 928 and 248 spawns, rotation and the owner
  writes. Inputs: Main.mapFullscreen, 26/35's reversed throw. C#: host command 103 (the Flower Pow's petal volley),
  presentation 650 (AI_015_Flails_Dust). Filtered sweep: 10 types, 1,800 AI ticks, 0 divergences.
- 14 (thrown fire, glowsticks, grenades, bombs; about 20 types): ported, not validated. Rust: the per-type prelude
  (352's pulse, 346's frame, 53's tile stop and toy break from the imported tables, 277's fade and expert chase), the
  motion by type with its Kills (483's Next(20, 130)), the post effects' state, 870's switch to style 170 at tick end
  (the dispatcher routes each resume by ai_style), the fall cap. C#: host commands 104 (473's spelunker spot) and 105
  (346's burst), presentations 651-655 and 657; command 70 gained the (Center, 1, 1) box. Filtered sweep: 29 types,
  5,094 AI ticks, 0 divergences.
- 66 (Twins 387/388, Deadly Sphere 533): ported, not validated. Rust: owner flags, separation, 388's dash and 533's attack
  modes and frames, the target search (owner's target, CanHitLine), the return, rotation, frames, the attack timers
  (Next(1, 4)), the intercepts (GetChaseResults via `p25_chase_velocity`). C#: command 42 clears `twinsMinion` /
  `DeadlySphereMinion`, host command 106 (387's 389 shot with timeLeft 300), presentations 663-665.

## Smoke 202: PASSED (2026-11-27)

Styles 15, 14 and 66 (202 of 210). `reports/projectile-abi25/smoke-205/`: AI-only run with every laboratory and the
sweep filtered to the three styles (42 types, 7,434 AI ticks, 0 divergences, 3,958 update boundaries, 0 failures,
`result=PASS`, 0 MISMATCH lines, no exception); default 600-tick arm hashes `mybase`; client host build 0 errors.

Port-first styles after smoke 202 (awaiting validation):
- 165 (whips): ported, not validated. Rust: 1035's first-tick roll, rotation, the timer, the anchor at the owner's arm
  (GetArmPosition now in the input for style 165) plus the extension, the sprite side, the end Kill, the owner writes or
  the draw layer. Input: GetWhipSettings' timeToFlyOut. C#: host command 107 (1035's clone volley), presentations 667
  (crack sound), 668 (1104's tip burst) and 666 (`ExecuteStyle165Effects`: pristine's per-type effects block lifted
  mechanically, `this` to `p` and bare members prefixed by the compiler's CS0103 list). Filtered sweep: 18 types, 0
  divergences, but its fixtures end at tick 0, so only the Kill path is exercised there.
- 16 (bombs, grenades, dynamite, rockets; 82 types): ported, not validated. Rust: the wet fuse-out, the platform,
  proximity and timeout Kills, the tile stop with 911's nudges, 773's dig aim and frames, 519's fuse frames, 102's fall,
  303's blast resize, the damage clear, the rockets' fade and homing, the launch speed-up, the frame rolls (1088,
  779/783/862/863), the per-type gravity and rotation. Input: Main.noTrapsWorld. C#: host commands 108 (the fuse loop) and
  109 (75's player proximity), presentations 669 (the dust-type roll, kept for the tick so the random stream stays in
  pristine order), 670-680. Filtered sweep: 82 types, 14,760 AI ticks, 0 divergences.
- 124 (pets 650, 882, 888, 895, 896, 898, 957): ported, not validated. Rust: the Kill, the follow spot (owned counts of
  650/888/895 in the input), catch-up, glide, rotation and frames (896's Next(15), 957's rest cycle with Next(150)). Pet
  flags extended in the input bitfield (bits 6-11). C#: presentations 681-683, host commands 110 (957's floor probe), 111
  (650's spelunker search) and 112 (650's eye, which reads raw NPC fields the context row does not carry).

## Smoke 205: PASSED (2026-11-27)

Styles 165, 16 and 124 (205 of 210). `reports/projectile-abi25/smoke-205b/`: AI-only run with every laboratory and the
sweep filtered to the three styles (107 types, 16,038 AI ticks, 0 divergences, 10,353 update boundaries, 0 failures,
`result=PASS`, 0 MISMATCH lines, no exception); default 600-tick arm hashes `mybase`; client host build 0 errors.
Remaining for ABI 25: styles 1, 26, 62, 67, 75, and the three pieces still in C# (491's legacy missile, the Stardust
Dragon body link, the yoyo counterweights).

Port-first styles after smoke 205 (awaiting validation):
- 62 (minions 373 Hornet, 375 Imp, 407 Sharknado, 423 UFO, 613 Stardust Cell, 963 Abigail): ported, not validated.
  Rust: the dashes, separation, targeting (two variants: owner-relative for 407/423/613, self-relative otherwise; CanHit
  for Abigail), the leash, Abigail's swirl, the attack/chase/return modes, frames, the attack timers with their rolls,
  the shots (command 4 for 423; command 106 with timeLeft 300 and netUpdate otherwise, 613 carrying its target in ai[1]).
  FNA vector division is a reciprocal multiply (`/= 5f`, `/ 3f`). Inputs: minion flags, Abigail's counter damage, the
  970 count, strongBees. C#: command 42 clears the six minion flags, presentations 684-693; command 106 gained knockback,
  ai[0], ai[1] and the netUpdate flag. Filtered sweep: 6 types, 1,080 AI ticks, 0 divergences.
- 75 (held weapons 439, 445, 460, 595, 600, 611, 615, 630, 633, 705, 714, 735, 927): skeleton ported, not validated; the
  per-weapon branches (mana, ammo, tile targeting, spawns: about 1,200 of the 1,260 lines) still run in C# as a lifted
  block (host command 113, `ExecuteStyle75Weapons`) and must be ported before P25-FINAL. Rust: the shared hold, rotation,
  sprite side, lifetime and the tail (460/611's arm anchor, 615/714's lift, 927's random localAI[0]). C#: host commands
  114 (owner writes with 927's offset) and 115 (927's itemAnimation), presentation 694. Filtered sweep: 13 types, 2,040
  AI ticks, 0 record divergences; 2 kill-checkpoint MISMATCH lines (types 600, 611) because their Kills happen inside the
  lifted C# block rather than through the native Kill command.

## Smoke 207: PASSED (2026-11-27)

Styles 62 and 75. `reports/projectile-abi25/smoke-207/`: AI-only run with the sweep filtered to the two styles (19
types, 3,120 AI ticks, 0 divergences, 2,158 update boundaries, 0 failures), no crash or hang; default 600-tick arm
hashes `mybase`. The criterion line reads `unexpected=2`: the two known style-75 kill-checkpoint lines (types 600 and
611, Kills inside the lifted C# block), nothing new.

## P25-AI-067: walking minions and pets, ported (port first, validate later)

User decision 2026-11-27: port 67, 1 and 26 fully (not as C# skeletons). Style 67 (pirates 393-395, 500, 653, 758,
833-835, 951, 1018, 1022, 1036, 1056, 1090, 1093/1112, 1118; pristine `AI_067_FreakingPirates` with
`TryJumpingToTarget`): ported, not validated. Rust owns the summon-flag and lifetime chain, the petting timers, the
target search (`Minion_FindTargetInRange` with skipIfCannotHitWithOwnBody, and 1036 ignoring the owner's target), the
tiger's pounce and its tile column scan, 1022's leap back with its 1044, the fly-back mode (1090's random heading),
the swing (`ai[0]` 2), the pirates' dive (`ai[0]` 5), the attack approach and jumps (pirate and Pal leaps with their
`NextFloatDirection * NextFloat` kicks), the rest-spot search (solid scan, `Collision.TileCollision` from the owner,
the leash walk-back), walking with `StepUp`, the jump table, every frame table and the 1090 tail. New native helper:
`tile_grid::projectile_tile_bits` (Main.tile active, inActive, halfBrick, slope, platform). Inputs: the type's summon
flag, petting, the owner's hidden mount, the storm tiger gem damage. C#: command 42 clears the fifteen new flags; host
commands 116 (653's cooldown, lava and scream), 117 (653's darkness bite), 118 (`AI_067_TigerSpecialAttack`), 119/120
(the Pals' `TryAssigningHelp` / `HitIntention`, which need the player's intention guesser and pickaxe), 121 (random
velocities: `RotatedByRandom` and `NextVector2CircularEdge` draw doubles); presentations 695-707. 1018's landing dust
is deferred to the end of the tick (nothing after it draws from the random stream for that type).
`reports/projectile-abi25/smoke-208/`: filtered sweep 18 types, 3,240 AI ticks, 0 divergences, 2,160 update
boundaries, 0 failures, `result=PASS`; default arm hashes `mybase`; host and server builds 0 errors.

## P25-AI-001 and P25-AI-026: the last two styles, ported (port first, validate later)

210 of 210 styles now run through Rust. Parity notes for the validation pass: `plans/p25-validation-notes.md`.

- **Style 1.** The A-G state machine written earlier (`ai001_prelude_advance`) now runs through the context pump:
  `ai1_context_advance` keeps it in the handle store between yields and syncs the record both ways. Its presentation
  ids are routed by aiStyle to `ProjectileStyle1.cs`, which lifts pristine's visual blocks per segment (first-tick
  effects inferred by a per-slot tracker); 479's split spawn carries `IchorDartUpdatePenetrate`; 706's sound slot
  returns through the presentation result. Fixed on the way: phase F ran its default gravity for the types phase E
  handles (pristine runs E and F as one else-if chain).
- **Style 26.** Split into segments of one phase machine (contract above `ai26_advance`): entry, leash and tail in
  projectile.rs; segments A (the Pal block and the flying pets), B (rejoin and fly-back), C (walking), D1/D2 (frames)
  in `projectile/ai26_*.rs` with C# in `ProjectileStyle26*.cs`. `ProjectileAiContextState` gained `extra[8]`
  cross-yield slots. The Pals' held block (1094/1113) still runs as a lifted C# block (host command 130).
  Command 42 clears the 67 style-26 summon flags.
- `reports/projectile-abi25/smoke-210b/`: sweep filtered to styles 1 and 26, 232 types, 41,126 AI ticks, no crash or
  skip; 188 divergences on 3 style-1 types (467, 468, 706) and one 437 kill-checkpoint line, 0 on style 26; default
  arm hashes `mybase`; host and server builds 0 errors; 449 Rust tests pass.

## ABI 25: four C#-held pieces moved into Rust (smoke checks only)

User decision 2026-11-27: parity checks wait until the user asks for them; only smoke runs gate the work (memory
`port-now-validate-later`). Moved to Rust:
- **491** (style 9, `AI_009_MagicMissiles_Old`): steering toward the reachable mouse, release, the return home, the
  two Kills, rotation; presentation 900 keeps the dust roll. Pristine sets `flag` on every 491 tick, so the final
  rotation override never applies (found by the smoke sweep).
- **Stardust Dragon body link** (style 121): the steering, size and placement are in Rust; the parent lookup (180), the
  parent's localAI writes (181) and the owner's relink search (182) stay as services; 628 on a 625 parent kills both
  (peer kill 17, then Kill).
- **Yoyo counterweights** (style 99, 556-561/1079): tether, mouse push (input `mouse_delta_x/y`), homing, speed band,
  the magic-string clone, the -2 fall and the return home. `num4 *= 0.5` applies on every tether tick (found by the
  smoke sweep).
- **Style 26's Pal held block**: aim, facing, hold position, owner writes through commands 37-40, the 1106 shot
  (command 133 sets its idStaticNPCHitCooldown), the ai[0] cycle.
Smoke `reports/projectile-abi25/smoke-211` / `smoke-211b`: styles 9, 121, 99, 26 sweep with no crash or skip; 9 and 99
re-swept at 0 divergences after the two fixes; default arm hashes `mybase`; builds 0 errors; 449 tests. Left in C#:
style 75's per-weapon branches.

## P25-AI-075: the per-weapon branches moved into Rust (smoke checks only)

Style 75 now runs entirely in Rust (`ai75_advance`): all 13 weapon branches, aim (mouse, gravDir flip, 445's tile
target), every random draw in pristine order (NextDouble rebuilt from a raw `Next()`, host command 184), spawns,
kills. Managed services stay for what needs the player or the entity source: 185 CheckMana, 186 PickAmmo, 187 weapon
damage/knockback, 188/189 ammo-sourced spawns, 190/191 owner fields; presentations 901-909 in
`ProjectileStyle75.cs`; thirteen `ai75_*` inputs. `ExecuteStyle75Weapons` and command 113 are gone.
`reports/projectile-abi25/smoke-212/`: 13 types, 2,040 AI ticks, 0 divergences, 0 skipped, 2 kills through the native
Kill; 1,438 boundaries, 0 failures; builds 0 errors; 449 tests. No C#-held AI pieces remain.

## P25-FINAL: PASSED, ABI 25 closed (2026-11-27)

Method (user, 2026-11-27): smoke checks only; parity waits until the user asks. `P25-FINAL` needed a production census
because the 600-tick arms carry a projectile in only a few ticks. `ProjectileCensus.cs` (env `PROJECTILE_AI_CENSUS=1`,
hooked in `Oracle.cs`) spawns one projectile of every type, 50 per 20-tick batch, through the live update loop, and counts
per style the AI calls that went to a native route (`CountLiveAi` in `ExecuteSchedulerAi`) or to managed AI.
- The census found a real production crash: server-owned projectiles (owner 255, as NPC shots are on a server) failed in
  native styles because the context player table has 255 entries. The context pump now appends an inactive default
  player for owner 255 (`Main.player[255]`), owner checks use the table length, the simple pump accepts it, and style 1's
  337/424-426 read y 0 there. A sweep with `PROJECTILE_SWEEP_OWNER=255` (new) now has no native failure.
- Type 456 is skipped (it needs its spawner's NPC index; pristine itself indexes `Main.npc[-1]` when spawned bare).
- Style 3 was admitted earlier but its route line was missing; it is routed now (36 types, 0 divergences).
- `reports/projectile-abi25/p25-final-4/`: projectile-live and rust-live census arms, 600 ticks, no crash: 1,129 of 1,135
  types spawned, 208 styles, 22,666 native AI calls, **0 managed calls**. Seven minion styles had no AI call because the
  never-updated owner's minion slots fill after the first minion; `p25-final-minions3/` (those styles, one per batch, the
  owner's slots reset) gives `missing=none`, 0 managed.
- `reports/projectile-abi25/p25-final/`: default and projectile-live arms hash `mybase`.
- `trs_abi_version` and both hosts' `ExpectedAbi` are now 25. Builds 0 errors; 449 tests.
ABI 26 (damage and interactions) may begin.

## ABI 26 opened; P26-001 (damage gate and hitbox) ported, smoke passes (2026-11-27)

User decision 2026-11-27: ABI 26 the same way as the end of ABI 25 (smoke checks only, same cadence). `Projectile.Damage`
now runs through Rust from the scheduler's damage step (command 201 → `ExecuteSchedulerDamage`): Rust owns
`Damage_CanDealDamage` (input `proj_pet`) and `Damage_GetHitbox` (with 301/383/262's localAI[0] reset); host command 230
runs the rest with that hitbox through the new rewriter adapter `__PortDiagDamageRest` (CutTiles, powders, the
projectile-specific multiplier, PvE, PvP, EvP). New exports `trs_projectile_damage_start/resume` reuse the context state.
The AI pumps' command 13 still calls managed `Damage`. Rewriter applied to both trees (adapter only).
`reports/projectile-abi26/smoke-p26-001/`: default, projectile-live and rust-live arms hash `mybase`, 0 MISMATCH; the live
census (every type, Damage included) runs with no crash. Builds 0 errors; 449 tests.

## P26-002/003: PvE eligibility, iteration and collision in Rust, smoke passes (2026-11-27)

`projectile_damage_advance` now runs `Damage()` in pristine order: gate, hitbox, CutTiles/powders (host 231, Rust decides
the CutTiles condition), then for the local owner the projectile-specific multiplier (`damage_multiplier`) and the PvE
loop (`damage_pve_scan`: melee-hit-cooldown flag, the damage <= 0 exit, local/ID-static immunity (626-628 use the
dragon head's array, host 234), dontTakeDamage/ZappingJellyfish, aiStyle 112, the opening gates of `Damage_PVE_Inner`,
`CanHitWithMeleeWeapon`, the 414 inflate, netOffset), and `Colliding` (`damage_colliding`). Branches that need managed
state ask the host to run `Colliding` (235: whips, 871, aiStyle 137/19/203, and 15/697/707 with a non-player owner);
236 checks another flail, 237 the non-player-owner melee check. A colliding NPC gets the managed rest of
`Damage_PVE_Inner` through host 232 (adapter `__PortDiagDamagePveHit`, returning keepIterating); PvP and EvP through 233
(`__PortDiagDamageOther`). New NPC fields (ai_style, ai_2, dont_take_damage_from_hostiles, trap_immune, immortal,
no_tile_collide, owner_melee_hit_ok, id_static_ready, can_be_hit_by_owner, alt_immunity, net_offset) and inputs
(owner_kill_guide, owner_kill_clothier, difficulty_value); the damage pump packs only the owner and active NPCs.
`reports/projectile-abi26/smoke-p26-003/`: default, projectile-live, rust-live hash `mybase`, 0 MISMATCH; census, no
crash. Not counted: how many hits reach command 232 in the live arms (the evidence is the matching hashes).

## P26-004: the PvE hit in Rust, smoke passes (2026-11-27)

The rest of `Damage_PVE_Inner` after Colliding (pristine 12681-14349) runs in Rust (`projectile/damage_hit.rs`, damage-pump
phases 100-251, cross-yield locals in the new `ProjectileAiContextState.hit[16]`). Rust owns the decisions and arithmetic in
pristine order: zapping-jellyfish gate, reflection decision, 442/963/283/1091 branches, knockback, armor penetration, num7
multipliers (Stardust Dragon, Storm Tiger, 818, 963, 301, bees), crit rolls (melee/ranged/magic, monk sets, golem backpack),
`Main.DamageVar` with luck, every per-type damage/direction/velocity reaction (aiStyle 3/16/39/50/68/93/99/113, 509's burst,
951, 497, 624, phaseblades, expert and cultist resistances...), the per-hit damage falloff table, `checkArmorPenetration`,
melee enchantments 6/7, flag10, the Harpy charm bits, the lucky coin rolls, immunity decisions (local array written by Rust;
`immune[owner]`, ID-static and the dragon head's array through 263), penetration, `numHits` and the after-hit state chain.
Random draws go through commands 1/5 (order kept). Managed services (adapter `__PortDiagDamageHit`, kinds 238-269):
jellyfish damage, 876's chaos block, ReflectProjectile, 1091's seed heal, timer crit, tag ModifyHit/Apply/OnHit, StatusNPC,
Counterweight, KeyBrand, 710's WorldUtils.Find, LightDisc_Bounce, AI_113_UpdateDrawLayer, banner, EverySomeYoyoHits,
snapping-stone strikes, parry clear, TryDoingOnHitEffects, UpdateNPC_BuffSetFlags, the strike (StrikeNPC + kill attempt +
DPS + tag OnHit), Horseman's pumpkin, lucky-coin item, 999's bee, the 545/554/546/555 yoyo procs block, the flag10
lifesteal/set-bonus/whip proc block, javelins, Betsy sharpnel, FindTargetWithLineOfSight, owner writes, 699/728/477;
presentations 1000-1003. Command 232 (`__PortDiagDamagePveHit`) is retired. New NPC fields (defense, knock_back_resist,
hit_bits; life/life_max/velocity now packed), input fields `dmg_*` (filled per projectile in `FillDamageInput`).
Census: `PROJECTILE_DAMAGE_CENSUS=1` (with the AI census) puts a blue slime on every census projectile;
`[PROJECTILE-DAMAGE-CENSUS] nativePveHits=` counts strikes issued by the native path.
`reports/projectile-abi26/smoke-p26-004b/`: default, projectile-live, rust-live hash `mybase`, 0 MISMATCH; census and damage
census, no crash or exception (their 1 MISMATCH is the known SetDefaults type-242 line, as in p26-003). Native PvE hits:
3 in the plain census, **993** in the damage census (1,129 slime targets). Builds 0 errors; 450 Rust tests (new
`arrow_hit_walks_the_native_pipeline`). Not validated against managed Inner (port first, validate later).

## P26-005: CutTiles, powders, PvP and EvP in Rust; commands 231/233 retired, smoke passes (2026-11-27)

The rest of `Projectile.Damage` runs in Rust (`projectile/damage_other.rs`), in `Damage()`'s order: gate, hitbox, CutTiles
(phases 20-23), powders (30-31), the PvE pack (270) and PvE when owner == myPlayer, then `Damage_PVP` (300-320) and
`Damage_EVP` (400-420; `Main.DamageVar` as a shared sub-machine, 600-602). Rust owns:
- CutTiles: `CanCutTiles`, the branch choice and geometry (461/632/642, 756, 927, 802..., 611, 697/707, style 190/191 lines;
  style 19's `AI_019_Spears_GetExtensionHitbox`; the position box), `Utils.PlotTileLine`/`PlotLine`'s visit order with
  `DelegateMethods.CutTiles`' stop rule, `CutTilesAt`'s box and per-tile decision (tileCut, `TileCutIgnore` for
  dontHurtNature, 1052's trunks/323, 1047's 231) and `WorldGen.CanCutTile`, read from the write-through tile grid.
- Powders (10, 11, 463): which NPCs intersect and which reaction applies.
- PvP: the hostile/team/immunity/playerImmune gates, CanHitWithMeleeWeapon, Colliding, the style 3/16/68 reactions, gravestone
  death-reason index, 41's timeLeft, the melee crit roll, DamageVar with luck, 856's Stellar Tune, 476/950 direction, the
  289 enchant spawn, `playerImmune[i] = 40`, penetrate and the style 7/13/69 after-hit state.
- EvP: SkipDamage_EVP, the cooldown kind, the 281/1073/1078 gates, Colliding, the hit direction, the damage chain (DamageVar
  with -luck, banner factor, resistCold, hostileDamageScaling unless reflected, x2, Dead Man's Sweater), 961's own damage,
  dodgeable, and 435/436/437/681/682's after-hit state.
Host services (C# `DamageOtherService`, kinds 270-288): 270 PvE pack, 271/272 the whip's collision points
(`FillWhipControlPoints`), 273 the tile break (`KillTile` + `SendData(17)` with `CurrentlyMining`), 274 the powder reactions
(`Transform`, smoke/unlock, `AttemptToConvertNPCToEvil`), 275 pack players, 276 `StatusPvP`, 277 `TryDoingOnHitEffects`,
278 `Player.Hurt` (pvp, with the death reason), 279/280 ghost/vampire heal, 281 `SendPlayerHurt`, 282 pack the local player
(+ its noAggro/spaceGun/resistCold/deadMansSweater bits and the projectile's hostileDamageScaling sample), 283
`CanParryAgainst`, 284 1091's `Heal(80)`, 285 banner effect, 286 `Player.Hurt` (EvP), 287 `StatusPlayer`, 288 the trap source;
presentation 1004 (`SpawnHitVisuals` on the local player). New rewriter adapter `__PortDiagDamagePlayerHit` (the private
`SpawnHitVisuals`/`TryDoingOnHitEffects` on a player), applied to both trees; `__PortDiagDamageCut`/`__PortDiagDamageOther`
are unused now. Players are packed only for PvP (all, when Main.player[myPlayer] is hostile and damage > 0; the victim again
after its strike) and EvP (the local player). New input fields `dmg_item_animation`, `dmg_item_animation_max`,
`dmg_melee_speed`; new OB bits 8192 dontHurtNature, 16384 ghostHeal; SET bits 512 IsAGravestone, 1024 SkipDamage_EVP, 2048
IsAGolfBall; tile flag bit 3 `TileCutIgnore.IgnoreDontHurtNature`. The damage census also plants cuttable grass (tile 3) in
the empty cells around each census projectile.
`reports/projectile-abi26/smoke-p26-005/`: default, projectile-live, rust-live hash `mybase`, 0 MISMATCH; census and damage
census, no crash or exception (1 MISMATCH each: the known SetDefaults recordByte 163 (minionPos) line, first hit on type 188
in the damage census). Damage census: nativePveHits=988, tilesCut=859 (7,369 plants placed); the plain census cut 12 world
tiles natively. nativePvpHits=0 and nativeEvpHits=0: the oracle is a dedicated server (myPlayer 255, netMode 2), so EvP never
runs and PvP needs a hostile client player; neither is exercised yet. Builds 0 errors; 453 Rust tests (new
`plot_line_matches_pristine_order`, `spear_extension_box`, `arrow_pvp_strike_walks_the_native_pipeline`). Not validated.

## P26-FINAL: PASSED, ABI 26 closed (2026-11-27)

The AI pumps' command 13 and the scheduler's damage component now go through `ExecuteSchedulerDamage` too (it restores the
shared context source, since a damage pump can run inside an AI pump); the only managed `Damage()` call left is the sweep
fixture's reference. `trs_abi_version` and both hosts' `ExpectedAbi` are 26.
`reports/projectile-abi26/p26-final/`: default, projectile-live and rust-live hash `mybase`, 0 MISMATCH; the AI census
(1,129 types, 0 managed AI calls) and the damage census (997 native PvE hits, 864 tiles cut) run with no crash. PvP and
enemy-vs-player hits are untested in game (dedicated-server oracle; see `plans/p25-validation-notes.md`). The roadmap's
client-owned hit demonstration is left for a play test. Builds 0 errors; 453 tests.

## ABI 27 opened; P27-001..003 (fishing context, rolls, bobber results) in Rust, smoke passes (2026-11-27)

`Projectile.FishingCheck` runs in Rust (`projectile/fishing.rs`, style 61 phases 200-298, entered from the bite timer in
place of host command 66, which is retired along with its managed `FishingCheck()` call). Rust owns, in pristine draw order
(Main.rand through commands 1/5): the pond census (`GetFishingPondWidth`/`GetFishingPondState` over the native grid, new
reader `tile_grid::projectile_fishing_cell`), `TryBuildFishingContext` (owner-underwater gate, notTheBees honey roll, the
75-tile floor, the truffle-worm Duke roll and its bobber state, chum bonus, atmosphere/water quality, luck, height level
with the remix variant, junk), `FishingCheck_RollDropLevels` (pristine divides by a level that can scale down to 0 and
throws; clamped to 1 here), `FishingCheck_ProbeForQuestFish`, `PrepareFishingContext`'s biome rolls, `SpawnFakeFishInWater`'s
decisions, the bite roll, `FishingCheck_RollEnemySpawns`, the whole `FishDropsDB` (`RULES`: all 158 rules of
`GameContentFishDropPopulator` in order, `TryGetItemDropType` and `GetDisplayableDrops`) drawn from the fishing context's own
UnifiedRandom (Rust-owned `CONTEXT_RNG`; pristine seeds it from Environment.TickCount, Rust from a fixed seed), and
`SetFishingCheckResults`' writes (ai[1], localAI[1]/[2], netUpdate, the lava bonus). `FishingCheck_RollItemDropOld` has no
caller in pristine and is not ported. Cross-yield state lives in a Rust side store keyed by whoAmI for one AI call.
C# (`csharp/common/PortDiag/ProjectileFishing.cs`): inputs `fish_*` appended to the context input (owner geometry for player
255, mounted-center Y, pole type, luck, FB_* bits (lava pole/bait/accessory, crate/sonar potions, quest item held, angler
and Duke present, quest finished, chums recorded, notTheBees, blood moon, hardmode, red slime unlocked, Skeletron, combat
book, owner wet), FZ_* zones, the angler quest item, rockLayer), filled only for bobbers; host 300 (chums per pond column,
only when any chum is recorded), 301 (`displayedFishingInfo` texts), 302 (lava achievement); presentations 1100 (lake
sparkle), 1101 (fake fish and its jump draws), 1102 (rolled-item particles), 1103/1104 (sonar popups). Bobbers owned by
player 255 now read `Main.player[255]` (`FishOwner`; `AiOwner` still excludes it). The live context pump's step cap is 4096
(a FishingCheck issues up to ~200 commands). No rewriter adapter needed; all rewriter modes 0 edits on both trees,
check-lifecycle PASS.
Fix found by the census: the native scheduler kept HandleMovement's pre-AI `wetVelocity` for wet projectiles (phase 6 dropped
the movement core's `velocity * 0.5/0.375/0.25`), so a floating bobber rang around the water line and never settled (and
never fished). Phase 6 now passes the movement core's wet velocity to UpdatePosition and the D3 response.
Census: `PROJECTILE_FISHING_CENSUS=1` (with PROJECTILE_LIVE=1; `_TRACE=1` prints bobber state) arms player 255 (the only
owner a dedicated server fishes for: pristine rolls the bite for Main.myPlayer only) with a Golden Fishing Rod, Master Bait
and the sonar flag, seals a 31x13 water pond in stone above the spawn and casts eight bobbers.
`reports/projectile-abi27/smoke-p27-003/`: default, projectile-live and rust-live hash `mybase`, 0 MISMATCH; AI census and
damage census no crash or exception (the known 1 SetDefaults recordByte 163 line each; 1,009 native PvE hits); fishing census
`nativeChecks=23 itemCatches=23` (2290 x22, 3196 x1), 74 sparkles, 50 fake fish, no exception. Builds 0 errors; 456 Rust
tests (new `pond_census_and_crate_catch_walk_the_native_pipeline`, `rule_list_keeps_pristine_size_and_stoppers`,
`bobber_float_step_targets_the_water_line`). Not validated against managed FishingCheck; enemy catches, lava/honey ponds,
quest fish, chums and the truffle worm are not exercised by the census. Stays managed: the catch delivery on Kill
(`KillBobberReward`/`GiveItemToPlayer`, including 3196/3197's stack rolls; ABI 24 decides it natively) and the reel-in in
`Player.ItemCheck`.

## P27-004..006: reflection, Shimmer and golf in Rust, smoke passes (2026-11-27)

- **P27-004 reflection** (`projectile/damage_hit.rs`, damage-pump phases 230-233): `CanBeReflected`, `NPC.CanReflectProjectile`
  (the two hitboxes, victim moved by its netOffset; 618's mouth lookup has no effect) and `NPC.ReflectProjectile`'s projectile
  writes (reflected/hostile on, friendly off, the velocity from the owner's Center, oldVelocity and the two `Main.rand.Next(-100,
  101)` draws through command 1, damage /2 /2, penetrate 1) run in Rust for both pristine sites (Inner's first site ends the
  hit with keepIterating false; the 676 site adds the penetrate). Presentation 1150 is the sound and three dusts. Command 240 is
  retired (its adapter case stays unused). `NPC.ReflectProjectiles` (NPC AI) stays managed: it is NPC code.
- **P27-005 Shimmer** (`projectile/shimmer.rs`): the scheduler's liquid component (domain 2, kind 12) calls the new pump
  `trs_projectile_shimmer_start/resume` (`ExecuteShimmer`, `csharp/common/PortDiag/ProjectileShimmer.cs`) instead of the adapter
  `__PortDiagShimmer`. Rust owns the gate, every branch's velocity/timeLeft/ai/wet/netUpdate writes, the shimmer-cell test on the
  native grid and the Kill decision. Host: 2 Kill, 332 "rainbow slime still locked", 333 unlock + `NPC.NewNPC(681)` + SendData(7)
  + achievement check. Input: the context input's my_player, net_mode, max tiles, self_phaseblade.
- **P27-006 golf** (`projectile/golf.rs`): `GolfHelper.StepGolfBall` (BallCollision.Step + ContactListener: pass-through
  dampening, edge search with slopes/half bricks/platforms, reflection, impact dampening, conveyors 421/422, the cup 476, the
  toy breaker) runs natively for style 149 (command 26 retired; phases 10-12). The listener's effects are issued after the step
  in order and before its writes (pristine writes the ball only at the end of Step): presentation 1151 (collision dust + its
  NextVector2CircularEdge draw), service 330 (PutBallInCup's scoring part) then Kill, Kill (toy breaker). Style 150's swing runs
  natively (command 46 retired; phases 20-21): the ball loop, `ValidateShot`, `CalculateShotStrength`/`GetClubProperties`/
  `FindVectorOnOval`, `HitGolfBall`'s tile dampening and values; presentation 1152 (swing sound), 1153 (one ball's dust ring
  + NextFloatDirection draw + sound), service 331 (the hit's writes on ball j, `LocalGolfState.RecordSwing`, SendData(27)).
  Stays managed: 45 (the tee placement; the peers are repacked after it), 47 (the cancel's player resets), GolfState/score/chat.
  New: `trs_projectile_golf_materials` (TileMaterials' golf numbers, imported once), `tile_grid::projectile_golf_cell`, input
  field `golf_owner` (a `ProjectileAiPlayer` appended to `ProjectileAiContextInput`: Main.player[255] for a style 150 helper
  owned by the server's player, which the 255-entry player table lacks). C#: `ProjectileGolf.cs`. No rewriter adapter.
- Census `PROJECTILE_MISC_CENSUS=1` (with PROJECTILE_LIVE=1): a sealed shimmer pool, a pinned blue slime with
  `reflectsProjectiles` forced on, player 255 marked active with a golf club next to a cup (476); every 20 ticks 15 projectile
  types into the shimmer, three arrows at the slime, a ball at the player's feet + a club helper, a rolled ball and one dropped on
  the cup. Player 255 is forced active only in this arm (pristine AI_150 kills the helper for an inactive owner).
- `reports/projectile-abi27/smoke-p27-006/`: default, projectile-live, rust-live hash `mybase`, 0 MISMATCH; AI census, damage census
  (1,009 native PvE hits, 871 tiles cut) and fishing census (nativeChecks=23) keep their p27-003 hashes and counts, no exception
  (the known SetDefaults recordByte 163 line in census/dcensus). Misc census (`smoke-p27-006m/`, after moving the cup drop low
  enough to land within a batch): shimmerRuns=7779 shimmerKills=150 rainbowSlimes=1 reflections=90 golfSteps=2827 golfDust=30
  golfCups=30 golfSwings=30 golfShots=30, no exception. Builds 0 errors; 459 Rust tests (new `shot_math_follows_the_club_table`,
  `a_ball_dropped_on_a_cup_lands_in_it`, `shimmer_branches_write_the_projectile`; the style 149 test now steps natively). All
  rewriter modes 0 edits on both trees, check-lifecycle PASS. Not validated against managed Step/Shimmer/ReflectProjectile.

## P27-007..009: targeting utilities, interruption and the yoyo/storm-orb helpers in Rust, smoke passes (2026-11-28)

- **Audit** (`plans/53-abi27-remaining-managed.md`): every host command/service in `csharp/common/PortDiag/` (style,
  fishing, golf, shimmer and census partials excluded) that still decides projectile gameplay in C#, with file:line, what it
  decides and what a port needs; presentation, net sync, owner/NPC/world effects and lookups are listed as managed by design.
- **Interruption**: `Projectile.IsInterruptible/Interrupt` (pristine 22372-22393) decided in Rust (`projectile/targeting.rs`,
  exports `trs_projectile_is_interruptible` / `trs_projectile_interrupt`: bits 1 Kill, 2 owner heldProj/itemAnimation/itemTime
  resets). The rewriter's projectile-update mode now replaces the two method bodies with calls to
  `ProjectileBridge.IsInterruptible/Interrupt` (`ProjectileTargeting.cs`); Player.cs is untouched. Applied to both trees.
- **Moved** (all in `targeting.rs` plus the style pumps): host 70 `Player.FindClosest` (styles 14/25/102/108, inline),
  109 75's proximity test (new `ProjectileAiPlayer.ghost`), 83 the storm orb's targets and spread (ai88 phases 40-43:
  Next(100), RotatedByRandom's two NextDouble as raw samples 184, spawn 4), 93 the yoyo lifetime and recall (ai99 460-462;
  new host **380** writes another yoyo's ai[0] = -1 + netUpdate; new input `yoyo_lifetime`, `my_player_yoyo_string`), 94
  Amarok's 604 shot (ai99 450-454: kick draws, the search, spawn), and the damage pump's 266 `FindTargetWithLineOfSight`
  (damage_hit.rs; `PackDamageContext` now packs `Chaseable = CanBeChasedBy(projectile)`, refreshed for the victim after the
  strike; the victim keeps its netOffset as in Inner). The context AI loop answers 184 (raw `Main.rand.Next()`) for every
  style. C# cases 70/83/93/94/109 removed; the adapter's 266 case is unused.
- **Left managed** (plan 53): the small helpers 103/105/69/49/121/48/107/110/116/11 (next slice, mechanical), Medusa 54,
  axe fairy 82, Digtoise 85/87/88, rainbow boulder 102, the reflection blocks 118-120/72/73/67/71/51/28, the lifted blocks
  77/97/92/111/112/76/666, the PostMovement/PostDamage adapter decisions (need new adapter names), Colliding (235); 96 is dead.
- `reports/projectile-abi27/smoke-p27-009/`: default, projectile-live, rust-live hash `mybase`, 0 MISMATCH; AI census and
  damage census keep their p27-006 hashes and counts (nativeCalls 22666/21096, managedCalls 0, 1,009 native PvE hits, 871
  tiles cut; the known recordByte 163 line each), fishing census unchanged (nativeChecks=23), misc census same counts as
  p27-006m (golfCups=30, reflections=90); no exception anywhere. Builds 0 errors; 460 Rust tests (new
  `closest_player_and_interrupt_follow_pristine`). All rewriter modes 0 edits on both trees, check-lifecycle PASS. Not
  validated against the managed helpers; interruption is not exercised by any census (needs a client using a kite).

## P27-010: plan 53's managed projectile decisions ported into the native pumps, smoke passes (2026-11-28)

Rust owns each decision, its arithmetic and the random-draw order; C# keeps spawns, other entities, world/player effects,
presentation and net sync. New module `projectile/managed_ports.rs`, C# `ProjectileManagedPorts.cs`; plan 53 now lists
what moved and what stays (with the reason) per kind.
- **Small group**: 103 (1058 petals), 105 (346's 347 burst), 69 (367's spread), 49 (708's shot), 121 (1090 return and the
  attack kick), 48 (smolstar recoil kick; presentation 1250 for its sound/dusts), 107 (1035 clone volley), 110 (957's floor
  probe on the native grid: new `tile_grid::projectile_worldgen_solid` for any `WG_SOLID_TILE_*`), 116 (653's lava counter
  and Kill; 431 keeps the private static scream cooldown), 11 (style 87's duplicate check over the peer table). 96's dead C#
  case deleted; 77's dead case and `ExecuteStyle121Body` too (180-182 were already native).
- **New data/services**: Medusa 54 (cadence, sight, target sort, spread; 432 CheckMana, 433 the 536 strike/spawn), axe fairy
  82 (tile flag 16 `IsShakeable`, the shake gate and drop roll; 434 drop, presentation 1251), Digtoise 85/87/88 (Kill, pulse,
  SolidTile3 probes, dig cells and "blocked"; 435 section/petting, 436 one PickTile cell), damage 236 (flail sibling over a
  damage peer table packed by 437 through new export `trs_projectile_set_damage_peers`).
- **Private methods**: 118 `AI_067_TigerSpecialAttack` (whole decision; input `mp_owned_831`), 119 `TryAssigningHelp`'s
  writes (438 answers the IntentionGuesser/SmartCursorHelper), 120 `HitIntention` (436 pick, presentation 1253), 73 (644's
  resize dance around command 13; presentation 1252), 102 (1047's frames, tileCollide/ai[1] and bounce gates; 440 keeps
  `PerformSmartBounce`, presentations 1255/1256), 51 (the turret's first-carry collision decision; presentation 1254, 439
  the HeavySlingReposition).
- **Lifted blocks**: 92 (spray contact: who it touches, the Kills, the cells; 441 buffs, 442 TryToggleLight, 443 torch
  restyle), 111/112 (tentacle search and eye; tile flag 32 `tileSpelunker`, NPC field `raw_chaseable` and `immortal`
  packed for the AI context; presentations 1257/1258).
- **Adapters**: the scheduler decides magicQuiver's arrow `extraUpdates` (new scheduler input `owner_magic_quiver`) and
  434's first-update writes; new adapters `__PortDiagPostMovementPresentation` (kind 208) and `__PortDiagPostDamageSwitchTiles`
  (kind 209, only for the switch types) in tools/rewriter (applied to both trees); 206/207 are unused now.
- **Colliding (235)**: aiStyle 137 (Rectangle.Distance + AI_137_LightningAura_CanHit) and 19 (spear extension boxes) natively.
- New context-input fields `mp_slow_magic_scalar`, `mp_owner_no_building`, `mp_update_mod60`, `mp_best_pick`,
  `mp_owned_831`; tile flags now allow 6 bits.
- **Left managed** (plan 53): 67 (presentation only), 72 (legacy 491 block), 71/28 (sentry placement is player geometry,
  like 55), 97 (needs NPC localAI), 76/666 (mixed per-type effects), 98, 117 (lighting), the dragon repair adapter, the
  rest of Colliding (whips, 871, 203, ownerless 15/697/707) and the P26-004 damage services.
- Fix found by the smoke: the startup scheduler self-test expected 5 host steps per substep; it is 4 now (post-damage is
  only issued for the switch types).
- `reports/projectile-abi27/smoke-p27-010/`: default, projectile-live, rust-live hash `mybase`, 0 MISMATCH; AI census
  (nativeCalls 22666, managedCalls 0) and damage census (1,009 native PvE hits, 871 tiles cut) keep their counts (hashes
  changed: f356f31c / 22c42e08, the ported draws), fishing census nativeChecks=23 and misc census golfCups=30/reflections=90
  unchanged; the known recordByte 163 line in census/dcensus; no exception. Style sweep (`smoke-p27-010s/`, styles
  15,14,19,142,169,67,165,124,87,100,144,204,112,197,25,60): 135 types, divergences=0, skipped=0, boundaryFailures=0 (its two
  exception lines are the style 79 lab case, as before). Builds 0 errors; 461 Rust tests (new
  `managed_port_helpers_follow_pristine`; two scheduler tests now expect the presentation kind and 4 steps per substep).
  All rewriter modes 0 edits on both trees, check-lifecycle PASS. Not validated against the managed code (port first).

## P27-011: one-call projectile update and the compatibility-view contract, smoke passes (2026-11-28)

`ProjectileBridge.UpdateAll` now drives one native entry point, `trs_projectile_update_all` (resumable command loop,
`RunUpdateAll`), instead of the P24 batch scheduler. Native owns the 0..999 order, the inactive skip, each slot's
scheduler (extraUpdates loop, substeps, every host-command order unchanged) and the commit points; C# only answers.
- **Commands**: 298 snapshot (pack that slot's record/aux/input just before its update; also sets
  `Main.ProjectileUpdateLoopIndex = slot` as pristine 18194 does, which the live path never did; it only matters to type
  639's Kill), the unchanged scheduler services, and new **480 commit** (apply `state.scheduler.record/aux` once, then
  refresh the later slots' active flags, the only other-slot state the seek reads). New `ProjectileUpdateAllState`
  (Rust/C# same order), `trs_projectile_update_all_layout` checked in `Ensure`. Rust receives no host arrays; the
  P24 batch exports stay for their tests, no C# caller left.
- **Churn removed**: every tick used to pack all 1,000 records/aux and build 1,000 scheduler inputs (FindClosest, tile
  read, 1047 reflection each), and re-pack all later slots after every host command. Now: one bool per slot at begin,
  one bool per later slot per commit, packs only for updating slots. Apply/Pack around each host command and the
  per-resume player/section/D3 context are unchanged (order-sensitive).
- **Sync contract**: `Main.projectile` stays the authority between native calls; nothing native caches projectile
  state across calls (lifecycle ops `SyncFromManaged`, Kill packs at begin, AI/damage pumps pack their context), so
  NewProjectile/Kill from NPC/player/item code and net receive are seen at the next pack. Table and outside-writer
  list in the new `plans/54-projectile-one-call-update.md`, with what remains (persistent native authority, folding the
  AI/damage pumps into the walk, narrowing per-resume context packing, Apply/Pack around pure commands, per-spawn full
  import, pristine's per-slot exception handler). WIRING.md has a P27-011 section.
- `[PROJECTILE-UPDATE]` now prints `updateAllCalls/Snapshots/Commits/Micros/MicrosPerCall`. Before (same timing code on
  the old path, `reports/projectile-abi27/smoke-p27-011-before/`): plive 7,614 us per UpdateAll, rlive 7,959, AI census
  559,840 (census wall 519 s). After: plive 112, rlive 93, census 25,774 (wall 207 s), dcensus 62,996, fcensus 5,813,
  mcensus 26,401.
- `reports/projectile-abi27/smoke-p27-011/`: default, plive, rlive hash `mybase`, 0 MISMATCH, no exception; census
  (f356f31c, nativeCalls 22666, managedCalls 0), dcensus (22c42e08, 1,009 PvE hits, 871 tiles cut), fcensus
  (nativeChecks=23), mcensus (golfCups=30, reflections=90) keep the p27-010 hashes and counts; the known recordByte 163
  line in census/dcensus. Builds 0 errors; 462 Rust tests (new `p27_update_all_walks_active_slots_commits_and_rejects_bad_input`).
  All rewriter modes 0 edits on both trees (no rewriter change), check-lifecycle PASS.

## P27-FINAL: PASSED, ABI 27 closed; the projectile module is complete (2026-11-28)

`trs_abi_version` and both hosts' `ExpectedAbi` are 27. `reports/projectile-abi27/p27-final/`: default, projectile-live and
rust-live hash `mybase`, 0 MISMATCH; AI census (1,129 types, 22,666 native calls, 0 managed), damage census (1,009 native
PvE hits, 871 tiles cut), fishing census (23 checks and catches) and misc census (90 reflections, 30 golf cups and shots,
7,779 shimmer runs) run with no crash. Builds 0 errors; 462 tests. Still managed by design or deferred: presentation,
player/NPC/world effects and net sync; the items listed in plans/53 and plans/54. Untested in game (no client player on
the oracle): PvP and enemy-vs-player hits, kite interruption, normal player fishing and golf.

## Play-test slowdown fixed: environment switches cached (2026-11-28)

The first client play test (`tools/run-playtest.sh`, plans/55) was unplayably slow. Profiling the projectile-live oracle
arm with mono's SIGQUIT thread dumps put the main thread in `TileGridBridge.get_Live` → `Environment.GetEnvironmentVariable`
in 6 of 15 samples: every tile getter (`type`, `wall`, `liquid`, ...) checks `TileGridBridge.Live`, and every bridge
flag re-read its environment variable on each call. New `csharp/common/PortDiag/PortDiagEnv.cs` reads RUST_LIVE,
PROJECTILE_LIVE, PROJECTILE_SHADOW, TILE_GRID_LIVE and TILE_GRID_SHADOW once (113 sites) and caches every other variable
(128 sites); nothing sets them at runtime. Alone, 600 ticks: projectile-live 80 s → 25 s, rust-live 28 s, default 20 s;
all three still hash `mybase`. Builds 0 errors; 462 tests.

## Automated client play test of the projectile port; three client-only bugs fixed (2026-11-28)

New `tools/run-projectile-playtest-auto.sh` and `csharp/client/PortDiag/ProjectilePlaytest.cs` (PROJECTILE_PLAYTEST=1, hooked
next to ProjectileDemo in `Oracle.Tick`/`Oracle.Input`): builds Rust release and the client, installs it, copies
`~/.cache/ref-sandbox-1` to `~/.cache/terraria-playtest-auto/<stamp>/` (windowed 1280x720), runs the client with
PROJECTILE_LIVE=1 and writes `reports/playtest-auto-<stamp>/` (REPORT.md, demo-result.txt, phases.txt, client.log, 20
screenshots). It builds an arena above the spawn and drives the LOCAL player through the real input path (left mouse,
mouse position, hotbar keys) in seven scenarios, each with explicit pass conditions on the native-path counters (new read-only
`csharp/common/PortDiag/ProjectilePlaytestProbe.cs`; IsInterruptible/Interrupt now count `_nativeInterruptChecks/_nativeInterrupts`;
`PROJECTILE_MISMATCH_ALL=1` prints every MISMATCH, not only the first; unsupported Kill types are collected).
`PROJECTILE_PLAYTEST_ONLY=<phase prefixes>` runs a subset. PvP is out of scope (two clients).

Bugs the client exposed (the dedicated-server oracle has no local player, so none could show there):
- **Style 53 sentries died on landing** (Frost Hydra 308, Queen Spider 377, Houndius Shootius 966): pristine's collision
  chain wraps every later branch in `else if (type != 308 && type != 377 && type != 966)`, so these land with no response;
  native d2 had no case for them and fell through to the ordinary-impact Kill. Fixed in `collision_response_d2`
  (`rust/crates/terraria_rs/src/projectile.rs`), test `p24_007d2_style53_sentries_land_without_response`.
- **Item-summoned minions were not restored after the local player's death**: `Apply` always cleared
  `Projectile.MinionSpawnInfo` (a managed object; the record only mirrors its presence), and native spawn init never set the
  flag, so every live update dropped it and `MinionRespawner` had nothing to restore. Apply now clears it only when the flag
  is 0, and NewProjectile copies the managed flag (host-owned) into the native record. Repro before the fix:
  `reports/playtest-auto-20261128-035401-minion-bug-repro/` (spawn info false, 0 minions after respawn); after: restored.
- **Style 20 (drills/chainsaws) on release**: pristine AI_020 calls Kill() when the owner (= myPlayer) stops channelling and
  does NOT return; the hold block still runs (ChangeDir, heldProj, SetDummyItemTime(2), position, rotation, itemRotation,
  the velocity-jitter and dust draws). Native stopped after the Kill. Phase 2 now runs the same hold tail (`ai20_hold`).
  The style-20-drill lab case (it runs with player 0 = the real local player in a client) now matches position, rotation
  and player effects; one velocity-jitter draw still differs in that lab case (RNG offset from the lab's Kill; parity note).

Results: `reports/playtest-auto-20261128-040053/` **PASS** (exit 0, 231 s): EvP nativeEvpHits=10, life lost 328, immunity 40;
PvE all 11 weapons hit natively (bow/gun/magic/thrown/yoyo/flail/spear/whip/drill/minion/sentry, 113 hits, 10 tiles cut,
On Fire applied); fishing water 6 checks/5 bites/5 catches delivered, lava 7 checks, honey 7 checks/1 bite; golf 2 shots,
1 cup; kite flew, released on item switch, flew again, released by Interrupt (vanilla never calls TryInterruptingItemUsage;
the script does); shimmer 4,414 runs, 10 reflections (1 reflected arrow hit the player), 3 tiles cut, powders converted 4/4
and 3/3; 6 minions + pets/light pets in 5 rotations, sentry alive, minion restored after death. AI census for the session:
28 styles, 52,295 native calls, 0 managed. 0 exceptions, 0 native failures, 0 new MISMATCH (known: SetDefaults
recordByte 163, the drill lab residual). killUnsupported=61 (28 types run the managed Kill by design). Saves unchanged.
Server smoke `reports/projectile-abi27/smoke-playtest-fix/`: default, plive, rlive hash `mybase`, 0 MISMATCH; fishing and misc
census unchanged (nativeChecks=23; golfCups=30, reflections=90); census and damage census hashes changed by the fixes
(census f356f31c → 2fdaeaf4, nativeCalls 22,666 → 22,653: the drill's post-Kill draws; dcensus 22c42e08 → 0b88a6d5, 1,018
PvE hits, 875 tiles cut: drill + sentries now alive, attribution run `smoke-playtest-fix/attrib-drill-only/`); the known
recordByte 163 line only; no exception. Builds 0 errors (host and server); 463 Rust tests.

## N28-001..003: NPC module foundation (record, pump, native RNG sync, helpers), smoke passes (2026-11-28)

Plan: `plans/56-npc-module-roadmap.md`. ABI 27 → 28. No AI style is admitted yet (N28-004); the default arm is unchanged.

- **Record (N28-001).** `NpcRecord` (`rust/crates/terraria_rs/src/npc.rs`, 630 bytes, `repr(C, packed)`): Entity fields,
  type/netID/aiStyle/aiAction, `ai[4]`, `localAI[4]`, target/oldTarget/targetRect/targetSetFrame, directions, life and
  stats, timers, home/door tiles, frame/frameCounter/color, 36 one-byte flags, `buffType/buffTime[20]`, `oldPos/oldRot[10]`.
  `NpcBridge.Pack`/`Apply` (`csharp/common/PortDiag/NpcBridge.cs`); layout checked against `trs_npc_layout` at first use.
- **Pump (N28-002).** `trs_npc_ai_start/resume` over `NpcAiState`; `NpcCommand` (kind u16, `ints[8]`, `floats[8]`), kinds
  numbered once in npc.rs (0 done, 1-3 RNG fallback, 10 kill, 11 presentation, 12 spawn NPC, 13 spawn projectile,
  14 sound, 15 SendData, 16 strike NPC, 17 hit player, 18 tile op, 19 service) with the per-family id ranges.
  Native RNG: the host passes `Main.rand`'s (`inext`, `SeedArray`) at start and with every resume; the pump draws from a
  native `UnifiedRandom` and returns the state on every yield and at the end, which the loop writes into `Main.rand`
  (and re-imports into the shadow handle) before running the command. New `UnifiedRandom::from_state/export_state`,
  `trs_rng_export_state`, `UnifiedRandomBridge.ReadManagedState/WriteManagedState/ExportShadowToManaged`.
  `NpcBridge.RunAi(npc, managed)`: native only when `NPC_LIVE=1` (or `RUST_LIVE=1`, new `PortDiagEnv.NpcLive`) and
  `trs_npc_ai_route(style)` (empty table); a native failure restores the record and `Main.rand`, logs once per style
  (`[NPC]`), counts, and runs managed. Rewriter mode `npc-update-boundaries` (applied to `server/` and `host/`):
  `NPC.AI()` → `NpcBridge.RunAi(this, AICSharp)`; restoring the private trees needs it too.
- **Helpers (N28-003).** Context tables `NpcPlayer[255]`/`NpcPeer[200]` packed at the first native call of a tick,
  bounds-checked lookups; native `TargetClosest`, `TargetClosest_WOF`, `FaceTarget`, `HasValidTarget`, `Center`;
  wrappers for TileCollision, SlopeCollision, SolidCollision, WetCollision, StepUp/StepDown, CanHit; `fna_div`,
  `xna_normalize`, `to_rotation`, `rotated_by`. `NPC_LIVE` also turns on the native tile-grid mirror.
- **Self-checks (NPC_LIVE).** At first use: `[NPC] record round trip: 696 types, 0 differ, 0 SetDefaults threw` and
  `[NPC] pump self-check ok (status=0 executed=1 draw=5/5 serviceDraw=1206269142/1206269142 stream=same)` (self-test
  style -1: one native draw, a service echo that draws from the exported stream, done; `Main.rand` restored after).

Checks: `cargo test --release -p terraria_rs` 474 passed (463 + 11). Builds: server `errors=0 warnings=700`, host
`errors=0 warnings=703`. Rewriter fixed points (both trees, 0 edits): `npc-update-boundaries`,
`projectile-update-boundaries`, `projectile-update`, `projectile-kill-foundation`, `projectile-kill-damage-tape`,
`projectile-bomb-prepare`, `entity-struct-calls`; `check-lifecycle.sh` passes. Smoke
`reports/npc-abi28/foundation-smoke/` (600 ticks): default, nlive (`NPC_LIVE=1`), rlive (`RUST_LIVE=1`) all hash
`54776527fc73ef34` = `mybase`, 0 MISMATCH, 0 exceptions; nlive/rlive `[NPC] ai: native=0 managed=4278 failures=0`.
Committed as the foundation commit.

### N28-004/005: first NPC styles and the NPC census (ABI 28 closed, 2026-11-28)

Styles 0, 1 (`AI_001_Slimes`, every item/shooter/rainbow branch), 2 (floating eye) and 5 (eater of souls, probes,
hornets) ported to `npc/ai_000.rs`, `ai_001.rs`, `ai_002.rs`, `ai_005.rs` with C# partials `NpcStyle{0,1,2,5}.cs`;
`NPC_AI_ADMITTED = [0, 1, 2, 5]`. `PresentationFamilies`/`ServiceFamilies` now call one partial pair per style.
`NpcCensus.cs`: `NPC_AI_CENSUS=1` spawns types 1..696 and netIDs -1..-65 in 40-type batches. 494 Rust tests; both
builds errors=0. Smoke `reports/npc-abi28/n004-smoke/` and `n004-rlive/`: default, nlive (native=1704 managed=2574
failures=0) and rlive all hash `mybase`; census arm `types=761 spawned=761 spawnFailed=0 styles=126 nativeCalls=2180
failures=0`, 0 exceptions.

### ABI 29: every NPC AI style native (2026-11-28)

All 128 NPC AI styles are ported and admitted. Each style lives in its own `npc/ai_NNN.rs` (plus batch `kit.rs`
helpers) and C# partial `NpcStyleN.cs`, written by ten parallel helper agents after pre-wiring every style. Smoke fixes
after the merge: styles 25 and 75 and the style-6 batch kit read `Main.player[255]` / `Main.npc[200]` as pristine's
dummies instead of failing. 771 Rust tests; server and host builds errors=0. Smoke `reports/npc-abi29/smoke5/`: default
and nlive hash `mybase` (nlive `native=4278 managed=0 failures=0`); census `types=761 spawned=761 styles=126
nativeCalls=22797 managedCalls=0 failures=0`, 0 exceptions. Two harness flakes (one startup RNG-sweep crash and one
default-arm divergence, both under 4 parallel servers, neither repeated) and the porting approximations are in
`plans/npc-validation-notes.md`.

## Automated client play test of the native NPC AI (2026-11-28)

New `tools/run-npc-playtest-auto.sh` and `csharp/client/PortDiag/NpcPlaytest.cs` (`NPC_PLAYTEST=1`, called from `Oracle.Tick`
next to ProjectilePlaytest; `NPC_PLAYTEST_ONLY=<phase prefixes>`, `PLAYTEST_SKIP_BUILD=1`, and `PLAYTEST_MANAGED=1` for a
managed baseline). The new read-only `csharp/common/PortDiag/NpcPlaytestProbe.cs` exposes the per-style
native/managed/failure counters. It uses the same save copy and hash guard, screenshot method, phase log and
REPORT.md layout as the projectile play test. The local player is healed every tick but not invulnerable, and natural
spawns are suppressed. Eight scenarios (plans/57): surface night mobs, cave
ranged/caster/bat/worm mobs, town NPCs in a two-door house built at the spawn, critters, 7 pre-hardmode and 12 hardmode
bosses (life pushed to 60%/30%, BoC creepers removed, Moon Lord hands/head killed), goblin/pirate/martian/pumpkin/frost
groups and the four pillars, death and respawn among hostiles.

Result `reports/npc-playtest-auto-20261128-094339`: **PASS**, all eight scenarios; `[NPC] ai: native=536028 managed=0
failures=0`, 0 exceptions, canonical saves unchanged. 71 of the 128 styles ran in the play test; the other 57 are
listed in plans/57 and are covered only by the census. No bug was found in the native NPC AI; no Rust or `NpcStyleN.cs`
change. The first run (`-090143`) failed four behaviour checks. A managed baseline (`-091304-managed`) showed the same
behaviour, so all four were script design problems:
- the worms despawn above the surface (scenario 2 moved to a cave pocket);
- the Wall of Flesh and Plantera states are not in ai[0] (the check now uses ai[0..2], and Plantera's tentacles mark
  her phase 2);
- the kamikaze Martian Drone explodes on contact;
- the pumpkin-moon enemies need `Main.pumpkinMoon`.

A screenshot showed the Guide stuck in the house floor (fixed in the script by lifting NPCs onto the new floor). Checks:
`cargo test --release -p terraria_rs` 771 passed; host and server builds errors=0; smoke `reports/npc-playtest/smoke/`:
default and nlive hash `mybase`, census 761/761 spawned, 22797 native calls, 0 failures, 0 exceptions.


## N30-001: ABI 30 scaffolding: update / strike / death / contact pump, eight pre-wired units (2026-11-28)

Plan: `plans/56-npc-module-roadmap.md` (ABI 30 rows) and the porter brief `plans/npc-update-brief.md`. ABI 28 → 30
(`trs_abi_version`, both `ExpectedAbi`; ABI 29 had no export change).

- **Record and tables.**
  - `NpcRecord` is 630 → 2,486 bytes. Trails now hold 64 slots plus `trail_length`, because `TrailCacheLength`
    reaches 60.
  - Appended: the buff flags, life regen and counters, movement speeds, `immune[256]`, and bit sets for `buffImmune`
    and `playerInteraction`.
  - `NpcPeer` gains damage, coldDamage, spriteDirection and netOffset.
  - `NpcAiInput` gains gravity, trailingMode, type and world flag bits, invasionType, the despawn rectangles,
    smoothing range and offSetDelayTime.
  - `NpcAiState` gains `args` (the update entry and its arguments).
  - Pack/Apply and the round trip are updated: `696 types, 0 differ`.
- **Pump.**
  - New `trs_npc_update_start/resume/route` (`npc/update.rs`, state version 2), sharing the command kinds, the RNG sync
    and the tables with the AI pump.
  - New kind 20 CALL (`NPC_CALL_*`, 36 managed NPC methods called by name through their wrappers).
  - DONE carries return values.
  - Shared services 1/2 set/get the private static `NPC.gravity`.
  - Startup prints `[NPC] update pump self-check ok`: a native draw, a service echo and a CALL round trip.
- **Hook.** New rewriter mode `npc-unit-boundaries`, applied to `server/` and `host/` (fixed point 0 edits). It wraps
  21 entry methods as `NpcBridge.RunUnit*(this, NpcEntry.X, .., <Name>CSharp)`:
  - `UpdateNPC`;
  - the buff, DOT and regen helpers;
  - `UpdateCollision`, the water and lava checks, `CheckDrowning`;
  - `CheckActive`, the trails;
  - `StrikeNPC_Inner`, `checkDead`;
  - `DoDeathEvents(_BeforeLoot)`;
  - `GetHurtByOtherNPCs`, `Player.Update_NPCCollision`.

  The hooks live in `csharp/common/PortDiag/NpcUpdateBridge.cs`. Each runs native when `NPC_LIVE`/`RUST_LIVE` is set
  and the entry is admitted, and the managed body otherwise. It keeps RunAi's restore-and-fall-back.
  `NPC_UPDATE_OFF=1` forces managed.
- **Units.** Eight units are pre-wired: body, buffs, collision, water, despawn, strike, death, contact.
  - Rust: `npc/update/uN_<name>.rs`, with `ADMITTED` and per-entry `admits`.
  - C#: `NpcUnitN<Name>.cs`.
  - Ids: `150000 + unit * 1000 + n`.
  - `UpdateNPC_UpdateTrails` is ported (5 tests) and admitted. Every other entry is a stub.
- **Counters.** A new `[NPC] update:` summary line (native/managed/failures per unit) and an `[NPC-CENSUS] update`
  per-entry line.

Checks:
- `cargo test --release -p terraria_rs`: 780 passed.
- Builds: server errors=0 warnings=700, host errors=0 warnings=703.
- Smoke `reports/npc-abi30/scaffold/`:
  - default and nlive hash `54776527fc73ef34` = `mybase`; nlive `[NPC] update: native=4278 managed=188586 failures=0`;
  - census `types=761 spawned=761 nativeCalls=22797 failures=0`, update failures=0, 0 exceptions, hash
    `ed04a3fdeaf93914` (= the ABI 29 census hash);
  - `extra/`: rlive and nlive with `NPC_UPDATE_OFF=1` hash `mybase`.

A first version also refreshed the NPC's peer row after each native unit. With nothing else changed, that alone moved
the census hash; an experiment with the refresh off restored it. It was removed: peers are refreshed after AI only,
as in ABI 29.

## N30-002..009: ABI 30 units ported and admitted (2026-11-28)

All eight update units (body, buffs, collision, water, despawn, strike, death, contact) ported in parallel and admitted.
834 Rust tests; server and host errors=0. Smoke `reports/npc-abi30/units/`: default and nlive hash mybase; census 761
types, AI and update failures=0 for every entry, 0 exceptions. Approximations recorded in `plans/npc-validation-notes.md`.

## ABI 30 play test (2026-11-28)

`tools/run-npc-playtest-auto.sh` with every ABI 30 unit admitted: 8/8 PASS, saves unchanged, 0 exceptions, AI 507,125
native calls and update 11,921,392 native calls, 0 managed, 0 failures (`reports/npc-playtest-auto-20261128-104711-abi30`).

## N31-001/002: ABI 31 spawn scaffolding and the one-call NPC update (2026-11-28)

"Start ABI 31" (plan 56). ABI 30 → 31 (`trs_abi_version`, both `ExpectedAbi`).

- **Spawning is pre-wired, not ported.** `NPC.Spawner` is 5,874 pristine lines; with the boss spawns, about 5,500
  lines are scoped into six units, each a stub that runs managed:
  - 9 spawn flow;
  - 10 spawn tile and bosses;
  - 11-14: the four segments of the `SpawnAnNPC` select chain, admitted only together.

  Brief: `plans/npc-spawn-brief.md`.
  - **Hooks.** `npc-unit-boundaries` now also wraps nine methods: static `NPC.SpawnNPC`, `SpawnOnPlayer`,
    `SpawnBoss`, `SpawnWOF`, `SpawnSkeletron`, and `Spawner.FindSpawnTile`, `PostCheckChosenSpawnTile`,
    `SetSpawnFlagsForChosenTile`, `SpawnAnNPC`. The rewriter learned nested classes, static methods and `out`
    parameters.
  - **Record.** `NpcAiState` gains `spawner` (`NpcSpawner`, 441 bytes: Spawner fields, a native working set, one
    player's facts, the world facts), so the state is 3,014 → 3,455 bytes.
  - **Renamed reserved fields** (layout unchanged): `NpcPlayer.inside_unbreakable_walls` and
    `NpcHostResult.walk_abandon`.
  - **Exports.** New `trs_npc_spawn_start`, `trs_npc_spawn_layout` and `trs_npc_spawn_set_tables`. Command kinds
    21-23 are the walk's. SPAWN_NPC sources 3 (boss) and 4 (town) are new. CALLs 64-69 are spawn CALLs.
  - **Kit.** `npc/update/spawn_kit.rs` holds the tables, cell reads and the shared helpers, ported here once (see the
    roadmap). New tile-grid accessors: `npc_spawn_cell`, `npc_worldgen_solid_tile`, `npc_solid_tiles`.
  - **Self-check.** `[NPC] spawn pump self-check ok` (entry 145).
- **One-call update.** `trs_npc_update_all` + `NpcUpdateAll.cs` follow plan 54. The rewriter guards
  `Main.UpdateWorld_NPCs`'s loop with `NpcBridge.UpdateAll(ref anyActiveBossNPC)`.
  - Per slot: snapshot, the entry-16 pump, commit. Inactive slots are skipped and only get `whoAmI`.
  - A native error falls back to managed for that NPC; a failure of the walk itself finishes the tick per NPC.
  - On by default under `NPC_LIVE`; `NPC_ONE_CALL=0` turns it off. Counted in the `[NPC] walk:` line.
- **Test fix.** `npc::ai_062::tests::far_target_closes_in` now holds its own 200x200 grid. It had failed when run
  alone (another test's grid or none); it now passes alone and in the suite.

Checks:
- `cargo test --release -p terraria_rs`: 841 passed.
- Builds: server errors=0 (702 warnings), host errors=0 (705 warnings).
- Rewriter fixed point on both trees: `npc-unit-boundaries` 10 edits, then 0; `npc-update-boundaries` 0.
- Smoke `reports/npc-abi31/scaffold/{a,b,c}` (two arms per run):
  - default, nlive (walk on), `NPC_ONE_CALL=0` and `NPC_ONE_CALL=1` all hash `54776527fc73ef34` = mybase;
  - census with and without the walk: `47f4895280c2148c`, the ABI 30 census hash. AI and update failures=0,
    0 exceptions, `[NPC] walk: on calls=718 slots=22802 skipped=120798 fallbacks=0 abandons=0 aborts=0`.
- A first 5-arm parallel run (`parallel5/`) diverged late (default at tick 551, walk at 514). Both matched when
  rerun, which is the known load-dependent harness divergence.

## N31-009: NPC play test with native spawning (2026-11-28)

The play test (plans/57) gains scenario 10, which runs native spawning with a real player. Natural spawning is on,
at raised rates and with the battle buff. The player is held in twelve places: surface day, surface night, cavern,
jungle, snow, desert, ocean edge, crimson, dungeon, underworld, a blood moon, and a boss summon
(`NPC.SpawnOnPlayer(EyeofCthulhu)` → `SpawnBoss`, then `NPC.SpawnSkeletron`). The places are found by a tile scan
of the disposable world copy. Per phase, the scenario checks that entries 144/160/161/162/176 ran natively
(163/164 for the boss), that there were 0 spawn failures and that at least one NPC spawned naturally, and it logs
the spawned types. Per-entry update/spawn counters and the `[NPC] walk:` line are now in REPORT.md.
`tools/run-npc-playtest-auto.sh` was replaced by a new file + mv.

Result: `reports/npc-playtest-auto-20261128-120406-abi31` **PASS**, all nine scenarios. 0 exceptions, 0 native
failures, saves unchanged.
- Spawn entries: `144:44436 160:486 161:434 162:391 163:1 164:1 165:1 166:1 176:391` native, 0 managed, 0 failures.
- `[NPC] walk: on calls=44555 slots=806057 skipped=8104943 fallbacks=0 abandons=0 aborts=0`.
- The spawned types fit every biome (table in plan 57).

This world's oceans hold no water, so the ocean phase stands on the dry beach. No port bug was found.

Kit service 165004 now accepts index 200, as pristine announces the spare slot too.

Checks: 862 Rust tests passed; server build errors=0. Smoke `reports/npc-abi31/playtest-smoke/`: default and nlive
hash `54776527fc73ef34`.

## Play tests use a world with liquid (2026-11-28)

The sandbox world behind `oracle/mybase.txt` has had 0 water since early November (cause unrecorded; its `.wld.bak2` and
the real save still hold ~310k liquid cells; the port loads the file correctly). The automated play tests now copy the
real save's world, read only, into their disposable directory (`PLAYTEST_DRY_WORLD=1` keeps the old one); smoke runs and
`mybase` are unchanged. NPC play test on it: 9/9 PASS, 0 failures, ocean spawns (jellyfish, crab, dolphin, seagull,
angler) (`reports/npc-playtest-auto-20261128-122457-abi31-wet`).

## Projectile play test: unfocused window blocked item use; kite stand on a pillar (2026-11-28)

The projectile play test went from 7/7 (`reports/playtest-auto-20261128-040053`) to 5-6 FAIL after the NPC module
(`reports/playtest-auto-20261128-131225` dry, `-130755` watered): no item the script "clicked" was ever used (no casts
reached the water, no golf swings, no kite, no powders, no item-summoned minion). Not a port regression and not the NPC
commits: `FocusHelper.UpdateFocus` (pristine) sets `LocalPlayer.delayUseItem = true` every frame while the window is
not the active application, and `TriggersSet.CopyInto` then clears `controlUseItem`. The 04:00 run had the game window
focused; the later runs were launched in the background and never were (the new per-phase `unfocusedTicks` counter
shows every tick unfocused). Reproduced with `PROJECTILE_PLAYTEST_HONOR_FOCUS=1 PROJECTILE_PLAYTEST_ONLY=04,05`
(`-131949`, FAIL, unfocusedTicks=1081) and fixed with the same subset (`-132040`, PASS, counters identical to the
04:00 run).

Fix (`csharp/client/PortDiag/ProjectilePlaytest.cs`, script only): `Input()` undoes `delayUseItem` while
`!FocusHelper.AllowInputProcessing` (the script owns the input; `PROJECTILE_PLAYTEST_HONOR_FOCUS=1` keeps vanilla
behaviour); `phases.txt` shows `unfocusedTicks` per phase and demo-result/REPORT a `window_focus=` line.

The watered world then failed only `flewA` once (`-132618`): with the string at full length and the wind across, the
kite sinks to about the anchor's height and on the bare floor touches a tile and dies. It depends on the GlobalTime bob
phase, not the map (a rerun on the same world passed). The kite stand is now an 8-tile stone pillar built for 05-kite
and removed after it.

Result: dry `reports/playtest-auto-20261128-133545` 7/7 PASS, watered `-133926` 7/7 PASS; 0 exceptions, 0 native
failures, 0 new MISMATCH, saves unchanged. Checks: 862 Rust tests; server and client builds errors=0; smoke
`reports/playtest-focus-fix/smoke/` default and nlive hash `54776527fc73ef34`; NPC play test 9/9 PASS (`reports/npc-playtest-auto-20261128-134409-postfix`).

## N32-001..003: Player module started, ABI 32 foundation (2026-11-28)

"Start Player module" (PORT_PLAN §5 module 6). Roadmap `plans/58-player-module-roadmap.md`; porter brief
`plans/player-unit-brief.md`; notes `plans/player-validation-notes.md`. ABI 31 → 32 (`trs_abi_version`, both
`ExpectedAbi`).

- **Size.** Pristine `Player.cs` is 57,911 lines, not the 35,789 in PORT_PLAN §5.
  - About 35,000 lines will be ported, in four ABIs:
    - 32: the `Update` body (3,992 lines) and movement (3,900);
    - 33: ItemCheck (~17,170, ~15,700 native);
    - 34: buffs, equipment and regen (~8,900);
    - 35: hurt, death and respawn (~3,300), plus the one-call update and the play test.
  - The rest stays managed: input, UI and tile-interaction UI (3,597), presentation (5,930), saves (1,176), loot bags
    (2,987, the item drop database), inventory (module 7).
- **Record, generated.** `tools/gen-player-record.py` generates the record from pristine's field declarations:
  `player/record.rs` (`PlayerRecord`, 1,002 fields, 8,269 bytes) and `PlayerRecord.g.cs` (`NativePlayerRecord`,
  `Pack`/`Apply` and a layout table). Re-running it is a fixed point (`--check`). Next to the record:
  - `PlayerFacts` (held item, armor slots, mount, helper objects; read-only);
  - `PlayerStatics` (`jumpHeight`, `jumpSpeed`, `tileTargetX/Y`, ...: `Player`'s mutable statics, written back
    like the NPC spawner's fields).
- **Pump.**
  - New `trs_player_update_start/resume/route/layout` over `PlayerState`, state version 32.
  - It reuses the NPC command struct and kinds 0..=20, and the native RNG import/export.
  - Context: the NPC module's player and NPC rows, plus a new projectile row.
  - CALL is table-driven: 144 ids, mapped by name and signature in `PlayerCalls.cs`. They cover every method
    `Update` calls, the mount operations and the helper objects.
  - The host result gains `ints[8]` / `floats[8]` for multi-valued answers. Host buffers are unmanaged, one set per
    nesting depth.
- **Hooks.** New rewriter mode `player-unit-boundaries`, applied to `server/` and `host/`: 43 edits each, then 0.
  - It moves `Update`'s local-input block into `Update_ReadInput(int i)`. The move is checked to be pure; reading
    input stays managed.
  - It wraps 42 entry methods as `PlayerBridge.Run*(this, PlayerEntry.X, .., <Name>CSharp)`.
  - `PLAYER_LIVE=1` (or `RUST_LIVE=1`) turns the native path and the tile-grid mirror on; `PLAYER_UPDATE_OFF=1` keeps
    every entry managed.
  - Restore-and-fall-back on error, logged once per entry. The `[PLAYER] update:` line has per-unit and per-entry
    counters.
- **Startup.**
  - `[PLAYER] layout ok`;
  - `[PLAYER] record self-check: 1002 fields, round trip same, per-field mapping same`. The mapping check fills every
    field with a distinct value of its kind, applies it to a fresh player and packs it back;
  - `[PLAYER] pump self-check ok`: a draw, a service echo, a CALL, a record write and a static write-back.
- **Units pre-wired.**
  - Twelve units, each with its own Rust file (`ADMITTED`/`admits`), C# partial pair and id block
    (`200000 + unit * 1000`).
  - Units 1-5 are the five segments of `Update` (`player/body.rs`, admitted only together; only `flag19`/`flag20`
    cross a boundary). Units 6-12 are horizontal, jump, dash, wings, grapple, liquid and tiles.
  - Seven small entries are ported and admitted per entry: `UpdateJumpHeight`, `RefreshDoubleJumps`,
    `CancelAllJumpVisualEffects`, `SlopeDownMovement`, `ResizeHitbox`, `UpdateControlHolds`, `ResetFloorFlags`.
- **Shared files touched.**
  - `NpcBridge.cs`: `PackPlayer`, `PackPeer`, `ReadRng`, `WriteRng` and `SameBytes` are now internal.
  - `tile_grid.rs`: new `player_tile_collision` (every `Collision.TileCollision` argument).
  - `TileGridBridge.cs` (client and server): also on under `PLAYER_LIVE`.

Checks:
- `cargo test --release -p terraria_rs`: 876 passed (was 862).
- Builds: server errors=0 (702 warnings), host errors=0 (705 warnings).
- Smoke `reports/player-abi32/foundation/{a,b,c,d}`, two arms per run, 0 exceptions, 0 MISMATCH:
  - default, `PLAYER_LIVE=1`, `NPC_LIVE=1`, `RUST_LIVE=1` and `PLAYER_LIVE=1 PLAYER_UPDATE_OFF=1` all hash
    `54776527fc73ef34` = `mybase`;
  - `PLAYER_LIVE=1`: `[PLAYER] update: native=4193 managed=11163 failures=0`, from the seven admitted entries;
  - `ORACLE_INPUT=1` with and without `PLAYER_LIVE`: the same hash (`81405c1502ba42c5`) and the same mining result.
- The first default arm (`a/`) diverged at tick 534 and matched on rerun (`b/`). This is the known load-dependent
  harness divergence.

## N32-012: private Player fields, the player census, body-segment counters (2026-11-28)

"Finish the player": five decisions accepted and recorded in `plans/58-player-module-roadmap.md` ("Decisions"):
WorldGen tile-grid ops are ported (only `StartRoomCheck`, `StartImpendingDoom`, `spawnEye` stay managed); the 233
NetMessage sends stay managed services; ItemCheck gets a generated `ItemRecord`; mounts get their own row (NM-001);
private fields are reached through a rewriter mode.

- **Private fields.** New rewriter mode `player-private-fields`: `private` → `internal` on Player's private instance
  fields. 47 edits on `server/` and on `host/`, then 0 (fixed point); `_channelShotCache` stays private (private nested
  type). `tools/gen-player-record.py` now reads Player's private declarations too, with three more arrays
  (`nearbyTorch` bits, `unlitTorchX/Y[200]`): 1,043 fields, 10,013 bytes (was 1,002 / 8,269); `PlayerState` 11,129.
  `[PLAYER] record self-check: 1043 fields, round trip same, per-field mapping same` (the bit-set fill knows
  `nearbyTorch`'s length).
- **Census.** `PLAYER_CENSUS=1` (`csharp/server/PortDiag/PlayerCensus.cs`, called from `Oracle.Activity` and the exit
  path): builds an arena in the run's own world copy at tick 35, then 18 phases (2,190 ticks) set the synthetic
  player's controls every tick: walk, run, jumps, slopes/stairs, platform drop, spikes, a long fall, a latched hook
  (spawned as MessageBuffer case 27 would), a rope, double jump, wings, carpet, dash, water, lava (Obsidian Skin), honey,
  shimmer (buff added as a client would sync it), death and `Spawn`. `[PLAYER-CENSUS]` lines: n/m/f per entry (managed
  calls counted on the non-live arm too), unreached entries, per-unit totals, one line per phase with what was seen.
  31 of 42 entries reached; the other 11 need the local player, wind or mounts.
- **Counters.** Units 1-5 share entry 16: the summary now shows them as `1-body1-5` plus `bodySegments(yielded/failed)`
  (segments a native `Update` run yielded from; a failure is charged to the segment of its last phase).
- Brief (`plans/player-unit-brief.md`): private fields in the record, the decisions, a "Smoke" section on running and
  reading the census. Notes: remote-player limits, arena, the flake.

Checks:
- `cargo test --release -p terraria_rs`: 876 passed. Builds: server errors=0 (702 warnings), host errors=0 (705).
- `reports/player-abi32/census/base/`: default and `PLAYER_LIVE=1` (600 ticks) both `54776527fc73ef34` = `mybase`.
- `reports/player-abi32/census/final2/`: `PLAYER_CENSUS=1` and `PLAYER_LIVE=1 PLAYER_CENSUS=1` (2,300 ticks) both
  `ea99d2dfc05db8b3`; 0 exceptions, 0 MISMATCH, failures=0; live arm native=16022 managed=40331.
- Harness flake: 3 of 8 long census arms had a few extra `Main.rand` draws in one tick (`t2/`, `t3/`, `final/`);
  reruns match.

## N33-001: Player ABI 33 scaffolding: ItemRecord, item table, 117 item hooks, 12 pre-wired units (2026-11-28)

"Finish the player": the shared scaffolding for `ItemCheck` (plan 58, decision 3), so the twelve ItemCheck units can be
ported in parallel. Brief: `plans/player-itemcheck-brief.md`; roadmap rows N33-001..012.

- **ItemRecord.** `tools/gen-item-record.py` generates `rust/crates/terraria_rs/src/item_record.rs` and
  `csharp/common/PortDiag/ItemRecord.g.cs` from pristine `Item.cs` (a fixed point, `--check`): 105 fields, 258 bytes, Pack,
  Apply, a layout table, `ItemRecord::new_item()` (= `new Item()`), `trs_item_record_layout` / `_new_item`. The family
  touches at least 52 of the fields. Startup `[ITEM] record self-check: 105 fields, 258 bytes, round trip same,
  per-field mapping same, new Item() same` (`ItemRecordBridge.cs`).
- **Item table.** Item entries get 61 rows (`PlayerItemRow`, 298 bytes: record + 33 `ItemID.Sets`/derived bits + 3
  int sets): inventory 0..58 (the held item is row `selectedItem`) and two loose-argument rows. Host memory per nesting
  depth, a new pointer on `trs_player_update_start/resume`; native writes through `set_item` mark `state.item_dirty`,
  the host applies dirty rows before every command and at DONE, repacks after every command, and restores all rows on a
  native failure. `PlayerState` 11,137 bytes (state version 33).
- **Hooks.** `player-unit-boundaries` also wraps 116 item entries with wrappers generated from their parameter types
  (the argument rule; outputs = return value then each ref/out) and `ItemCheckWrapped` with an int hook: 117 edits on
  `server/` and on `host/`, then 0; `player-private-fields` still 0. Entry CALLs (`1000 + entry`), 48 reflected CALLs
  (512..559) and 11 item specials (147..157). Startup `[PLAYER] item entries: 117 hooked, 48 reflected CALLs, ok`. A
  native failure now logs the first stack frames of an exception.
- **Units.** 13 use, 14 gate, 15 styles, 16 melee, 17..19 shoot A/B/C (`ItemCheck_Shoot` as a three-segment chain,
  `player/shoot.rs`), 20 mining, 21 place tiles, 22 place misc, 23 tools, 24 owner: own Rust file (`ADMITTED`/`admits`),
  C# partial pair, id block 213000..224999; ~13,500 pristine lines. Shared item-time helpers ported in
  `player/item_use.rs`. Twelve small entries ported and admitted: ApplyReuseDelay, TryAllowingItemReuse,
  ItemCheck_ApplyManaRegenDelay, GetWeaponKnockback, GetWeaponCrit, HasAmmo, GetSlowMagicUseTime,
  Reset/UpdateMeleeHitCooldowns, CanHitNPCWithMeleeHit, SetMeleeHitCooldown, ApplyAttackCooldown().
- **Census.** `PLAYER_CENSUS=1` adds 16 item phases (sword, bow, magic, throw, potion, place, pickaxe, axe, hammer,
  summon, channel, whip, spear, flail, bucket, wrench; run 4,200 ticks). Owner-only item code never runs for a remote
  player on a server, so during those phases the census acts as the player's client for the length of its
  `ItemCheckWrapped` (`PlayerBridge.ItemUseScope`: `Main.myPlayer`, mouse, tile target, a client view matrix) and
  reports exceptions leaving it. A yoyo throw cannot run there (`AchievementsHelper` needs `Main.Achievements`).
- ABI 33 (`trs_abi_version`, `ExpectedAbi` in both `Rust.cs`).

Checks:
- `cargo test --release -p terraria_rs`: 966 passed (was 959).
- Builds: server errors=0 (702 warnings), host errors=0 (705 warnings).
- `reports/player-abi33/scaffold/base/`: default and `PLAYER_LIVE=1` (600 ticks) both `54776527fc73ef34` = `mybase`,
  0 exceptions; live `native=13928 failures=0`.
- `reports/player-abi33/scaffold/final1/`, `final2/`: `PLAYER_CENSUS=1` and `PLAYER_LIVE=1 PLAYER_CENSUS=1` (4,200
  ticks): 0 exceptions, 0 MISMATCH, failures=0, every phase's `seen=` flags equal; the arms are identical except the
  `rng=` column (validation notes: the harness flake, now in most long runs), so the file hashes differ
  (`03231f52746863dd` / `ecccc2f4f76368e4`; without `rng=` both `4a8af3ccffd582cb`). Live arm native=98,862; the
  ported item entries ran natively (213:1790, 214:3, 227:125, 230:21, 233:58, 262:58, 263:520, 265:2334). 80 of 117
  item entries reached.
- Earlier tries: `census1/`-`census3/` found the `Main.Camera` view-matrix NRE (fixed in the scope) and the yoyo
  achievement NRE (phase replaced); `census4/`, `census5/`, `seq1/`, `seq2/` are the flake.

## 2026-11-28: managed oracle determinism; RNG thread attribution; build-id record correction

**Conclusion of the investigation (diagnosis only; nothing fixed).**
- With the native path off and the census off, two managed arms of one binary are identical at 600 and 2,000 ticks, and
  both 600-tick arms reproduce `oracle/mybase.txt`. They diverge by 4,000 and 8,000 ticks. The onset tick varies between
  pairs (2304 and 2675), so there is no sharp boundary.
- The divergence begins in the draw count (`rng`) with every state column equal at that tick, then propagates to state.
  The first state difference in the 4,000-tick pair is an item count (32 against 31) at tick 3100.
- Not the cause: the census (census-off arms diverge too); the wall clock and update scheduling (`time` and `guc` match at
  the first divergence); a non-main thread drawing inside the counted window (see below).
- Unexplained: the managed code path that draws `Main.rand` differently between runs.
- **Evidence ceiling: 600 ticks.** It is the only length shown reproducible across runs. A single match at any longer length
  establishes nothing on its own.
- Consequence: the Player module's 8,000-tick hash claims for ABIs 33 and 34 (the `4a8af3cc` matches) must be restated against
  this ceiling. The projectile and NPC evidence stands: all of it was 600-tick, and each arm reproduced `mybase`.

**RNG thread attribution (instrumented, managed, census off, 4,000 ticks; audit build `5d2226060420`).**
- The main thread made 11,109,682 draws, 10,413,343 of them on `Main.rand`.
- Thread 10 made 2,370 draws, none on `Main.rand`, all before tick 0 (last at game update 65,640; tick 0 is 65,655).
- Thread 4 made 19 draws, 8 on `Main.rand`, all at game update 0 (startup).
- No non-main draw falls inside the counted window. The `NpcBridge.ReadRng`/`WriteRng` concern is closed for the counted window.
- Thread 4's startup draws on `Main.rand` are harmless **for the oracle's counted stream**, for this reason: the oracle
  reseeds `Main.rand` in `PinRandom()` (csharp/server/PortDiag/Oracle.cs, called from `Init()` after the settle gate of 120
  hook calls), which discards everything drawn before it, and game update 0 is before that gate.
- They are **not** harmless in shipped code. Production does not reseed, and `Main.rand` is an unsynchronised generator
  shared across threads (Netplay, world load via `WorldFile.LoadWorld` which reseeds from `DateTime.Now.Ticks`, and the main
  update). Concurrent draws can corrupt the generator's internal state, not merely reorder it. This is a real race, open, and
  for the user to decide. Nothing was fixed here.
- The audit covers only draws through `UnifiedRandomBridge`, so the thread list is a lower bound. Counts vary between runs
  (thread 10: 2,391, then 2,370).

**Build identity: correction to the record (affects every hash claim in the project).**
- `build=` in `[run-config]` is a hash of the executable. It changes on every rebuild of identical source (one tree produced
  `39b3f2c7bca0` and then `47cd1a300aff`).
- So `build=` identifies a **binary**, not a **source**. Two runs with the same `build=` came from the same binary, and that
  claim is sufficient. Differing `build=` values do **not** imply differing source: that inference is unsafe.
- Source identity must be cited as a git commit (and tree) alongside the binary hash. Earlier "same build" statements hold
  only because no rebuild occurred between the runs compared.

## 2026-11-28: identity of the non-main RNG threads; entry 566 un-admitted

**Thread identity (instrumented, managed, census off, 4,000 ticks; build `7a5487c43f13`; restored and proven).**
- Thread 4 is a **Thread Pool Worker**. Its first `Main.rand` draw is inside the server's world-load task: `Main.cs:5800`
  calls `WorldGen.serverLoadWorld()` (pristine `WorldGen.cs:6885`), whose `LoadWorld` (`IO/WorldFile.cs`) calls
  `LoadWorldFlags`, which calls `UnifiedRandom.Next(min,max)`. This is Terraria's own startup code. **Pre-existing race, not
  introduced by this project.**
- Thread 10 is an unnamed background thread running `Program.ForceLoadThread` (pristine `Program.cs:68`), which force-loads
  assemblies and runs static constructors (`NoiseHelper..cctor`). Its first draw is on a private generator, not `Main.rand`.
  **Vanilla code, not ours.**
- So neither non-main draw thread is introduced by the project. Finding: pre-existing vanilla race in the startup of
  shipped code (Thread 4's startup draws on `Main.rand` while the main thread waits on the load task). The oracle is unaffected
  for its counted stream because of `PinRandom()`, as recorded above.

**Entry 566 un-admitted** (owner decision, recorded in `plans/player-abi34-brief.md`). `RollBadLuckExtreme` has no caller in
pristine. The code is retained, `admits()` omits 566, and a test asserts it stays un-admitted. ABI 34's distinct admitted
entries: 20.

## 2026-11-28: the startup RNG race is vanilla's, not ours (closed)

The non-main `Main.rand` draws the audit found at startup are both Terraria's own code, not this project's:
- Thread 4, a Thread Pool Worker, draws inside `WorldGen.serverLoadWorld()` → `WorldFile.LoadWorld` → `LoadWorldFlags`
  → `UnifiedRandom.Next(min,max)`, started by `Main.cs:5800`. A pre-existing race in vanilla's startup.
- Thread 10 runs `Program.ForceLoadThread` and its static constructors on a private generator, not `Main.rand`.

The project's only contribution in this area is the oracle's `PinRandom`, which reseeds `Main.rand` after the settle gate
and makes the counted stream deterministic. The race is noted here and not fixed. It is vanilla's and is outside this
module.

## 2026-11-28: apparatus change: per-family routing for GrantArmorBenefits (entry 496), approved

Adds `PLAYER_ERR_DECLINED` (-9), a per-call decline. `PlayerBridge.RunNative` treats it as a decline, not a failure, and
counts it in `_declined`. The census prints the declined count per entry. Routing is per call: each `GrantArmorBenefits`
call is wholly native or wholly managed, because every branch keys on the one item's type. Rust answers the per-type
question; C# keeps no type list. Approved by the plan owner. Documented in `plans/player-abi34-brief.md`.

## 2026-11-28: unit 31 phase 1 partial: apparatus additions and two prologue defects

- Apparatus (approved): per-family routing and counting for entry 496 (`PLAYER_ERR_DECLINED`, `_declined`); a short census
  mode `PLAYER_CENSUS_ONLY` for iteration only; per-type native counting read through `trs_player_armor_native_count`.
- Port defects, both in the unconditional prologue, both caught by the census with loud failure and rollback: the
  helper CALLs were unregistered (fixed: reflected CALLs 580/581), and type 5001 went through the switch (fixed).
- Final full 9,000-tick live run (`reports/run-server-579096.log`, build `d1638a00ebfe`): entry 496 native 25, managed 3,160
  declined, failures 0; per-type native sum 25; 25 of 26 families zero.
- Phase 1 is not done: the 25 switch types are not reached by the census, and no value comparison has been made.

## 2026-11-28: unit 31 phase 1: per-type differential, all 26 family-1 types agree on one input

Apparatus addition, approved for this phase: `PLAYER_ARMOR_FIXTURE=1`. It runs managed and native `GrantArmorBenefits` on a
scratch player for each family-1 type and compares the packed records. Result: 26 of 26 native, managed changed the record for
each, records byte-identical. Limits: one input per type, no mutant control, no sound or dust comparison. The census's
switch-type coverage gap is recorded as an open census limitation, not debugged.

## 2026-11-28: unit 31 phase 2: the `if` groups 13343-14050

- 128 groups generated into native code (159 types), in four cluster-safe sub-phases. Group 5100 stays managed (a spawn call).
- Per-type differential over all 185 family types: same=185, differ=0.
- Within one 9,000-tick live arm: entry 496 native 925, declined 2,260, failures 0; per-type sum 925; 37 of 185 non-zero.
- Open: 5100 (managed spawn); the tenth-anniversary TRUE side is not compared.

## 2026-12-03: where the record continues (plans 58-64)

LOG.md and STEPS.md stop on 2026-11-28. Since then each step has its own document in `plans/`, and that is the record:

| Plan | What it covers |
|---|---|
| 58 | the player module roadmap |
| 59, 60 | the item module and its handoff |
| 61 | mounts (ABI 42) |
| 62 | the mod-readiness pass (platform step 0b) |
| 63 | the simulation interface (platform step 1) |
| 64 | the automated gameplay test and the projectile × NPC spatial hash (platform step 2) |
| 65 | the SDL3 window, Vulkan bootstrap and `Renderer` trait (platform step 3) |
| 66 | assets: XNB textures, fonts, the atlas (platform step 4) |
| 67 | world layers: the world reader, content tables, framing, draw selection and zoom (platform step 5) |
| 68 | lighting: vanilla's colour engine, sky colours, lit drawing, the GPU blur (platform step 6; its Handoff section is the current state) |

From step 1 on, validation follows `VALIDATION_RULES.md`: the same input gives the same gameplay and visuals (outside
the user's decisions and the announced engine-design differences), checked by the gameplay test. Oracle hashes are not
a gate any more. `PLATFORM_ARCHITECTURE.md` §11 has the status of each platform step.
