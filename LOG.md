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
