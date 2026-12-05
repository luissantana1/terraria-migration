> Tracked copy. The working original is `../PORT_PLAN.md`, outside this repository and untracked.
> Copied 2026-11-25 so the port plan is versioned with the work it governs. If the two diverge,
> this tracked copy is the one to trust, and the untracked original should be refreshed from it.

# Port plan (revision 3, 2026-11-18)

Supersedes revision 2 and the function-by-function strategy of `RUST_MIGRATION_GUIDE.md`.

## The goal, stated correctly

**Same look and feel. Not identical behaviour.**

The finished product is a Rust game that plays like Terraria, on an engine that is deliberately
different underneath: multithreaded, Vulkan, moddable, with its own netcode. Those changes *will*
change the game's internals, and that is intended.

This is not a weakening of the goal, it is the removal of a contradiction. **Multithreading and
bit-exact fidelity are mutually exclusive.** Once the simulation is scheduled across threads, update
and draw order stop being fixed, and a per-tick byte-identical state hash can never pass again. The
strict criterion was not merely expensive — it was incompatible with the destination.

## Why the work happens in the C# code

`terraria-port/` is **a separate project, built from the ground up. It is not close to the original
and it is not the product.** It was tried and it does not look or play like Terraria.

So the authoritative source for feel and play is **the decompiled C#**, and that is where this work
happens. Writing a game from observation has already been attempted here and produced something that
plays differently; the way to get the feel is to migrate the logic that produces it. That is the
whole argument, and it is empirical rather than philosophical.

**And there is only one tree.** `terraria-migration/` is the engine — the same tree where the first
fourteen functions were replaced. It becomes Rust in place. Nothing is adopted from another project
and nothing is restarted from scratch; the features `terraria-port/` demonstrates are built here,
later, with that project read as a reference for technique only. See §6.

**And it reprices tier A below.** Tier A is not a cheap bonus taken while the port happens to be
deterministic — it is the guard against reintroducing the exact failure mode that killed the previous
attempt. Accumulated small divergences are invisible to tier D and fatal to the product.

---

## 1. What "same look and feel" means operationally

The old criterion was mechanical: one hash, equal or not. The new one has to be defined or it will
drift into "seems fine". Four tiers, strongest first, each used where it is cheap:

| Tier | Criterion | Where it applies |
|---|---|---|
| **A. Byte-identical** | per-tick state hash equals `oracle/mybase.txt` | **Single-threaded development only, and the most valuable tier — not a bonus.** It is the only thing that catches the accumulated small divergences that made the previous reimplementation feel wrong. Hold every module here until its own threading forces it out, deliberately and recorded. |
| **B. Arithmetic equality** | a sweep over inputs, exact comparison | Pure functions and tables. Cheap, no determinism needed, survives multithreading. This is the tier that keeps working forever. |
| **C. Statistical equivalence** | distributions over many runs: damage spreads, drop rates, spawn rates, mining times | Anything RNG-driven once draw order stops matching. Replaces "the cursor matched" with "the game behaves the same on average", which is what a player experiences. |
| **D. Observable parity** | trajectory traces, frame comparison at matched states, structured play-test | Whole modules, and the final gate. **Defined in §4** — it is a method, not an impression. |

**The honest risk, and the mitigation.** Tier D hides a lot — "plays about the same" can mask a
wrong constant for months, and **that is precisely how the previous reimplementation failed**: it
would have passed tier D inspection while feeling wrong in play. So: **keep tier A for every module
until that module's threading forces it out**, and when it goes, replace it with tier C for that
module rather than dropping to D. **Never let a module move from A straight to D** — that path is the
one already known to produce something that does not feel like Terraria.

---

## 2. What this retires

Each of these was a real cost, and each is now unnecessary:

- **RNG draw-order fidelity.** The dominant cost of the project. No more cursor matching, no more
  draw-count acceptance, no more repeat rule. *(The cursor was broken anyway: `Oracle.cs:717` reads
  `inext`, a position in a 56-entry ring, so it aliases modulo 55 — two runs differing by exactly 55
  draws compared equal.)*
- **The four unexplained rng differences.** No longer load-bearing. Record them as closed by scope
  change, not by discovery.
- **Bit-exact worldgen.** Identical worlds from a seed is no longer required; the engine's `world`
  crate (2,572 lines) becomes viable against `WorldGen.cs`'s 54,173.
- **Vanilla-client netcode compatibility.** Unless you want to play with unmodified Terraria clients,
  the engine's `net` (4,008 lines) replaces `MessageBuffer`/`NetMessage` entirely.
- **In-situ coverage as a blocker.** The headless server cannot decide player actions
  (`Player.cs:43173`, `:43754`, `Projectile.cs:12521`), which made five of six recent units
  arithmetic-only. Under tier C/D, play-testing covers what the server cannot.
- **Mutation testing against byte-identical baselines**, beyond tier A's window.

**What is kept, because it is cheap and still catches bugs:** the headless oracle for single-threaded
development, sweeps, pinned seeds for reproducible test runs, the Roslyn rewriter, and the standing
rules — nothing decompiled committed, real saves untouched, never `pkill -f`.

---

## 3. The RNG, repositioned

Still port `UnifiedRandom` (163 lines, bit-exact, no `Math.*` calls) — but now for a different reason.
Not to prove draw-order equality, but because:

- It removes ~7,900 boundary crossings per run once modules are native.
- **Pinned seeds give reproducible development runs**, which is what makes tier A usable at all.
- Rust owning the stream means a module can be re-run against the same seed while being written.

The **draw tape** (record the sequence, replay it) stays in the plan as a **development tool**: it
makes a port reproducible while you iterate, and it localises a divergence to a draw rather than a
tick. It is no longer an acceptance criterion. Brief:
`terraria-migration/plans/17-unified-random.md` — keep it, drop its "`rng` must match" acceptance.

---

## 4. How look and feel are actually compared

"Scripted scenarios and play-testing" is a placeholder, not a method. The realisation that makes this
tractable: **most of "feel" is a time series of a few scalars**, so it is objective and cheap, and it
compares with *tolerances* — which means it keeps working after threading has destroyed determinism.

### Feel: trajectory traces

Record per tick in both builds and diff the curves. "Feels floaty" is `y(t)` over a jump; "feels
sluggish" is `vx(t)` over an acceleration ramp.

| Property | Measured as | Tolerance |
|---|---|---|
| jump arc, height, airtime | `y(t)`, 60 ticks from a jump | tier A exact; tier C ≤1 px peak deviation |
| acceleration, max speed, friction | `vx(t)` on ground, ice, water | ≤1% on max speed, ≤2 ticks to reach it |
| fall speed, terminal velocity | `vy(t)` off a cliff | ≤1% |
| slopes, steps, platforms | `y(t)` along a fixed terrain strip | ≤1 px |
| attack cadence | `itemAnimation` over time; swings per 600 ticks | exact count |
| mining | swings to break, per tile type × pick power | exact count |
| damage, knockback | damage distribution; NPC `velocity` after a hit | distribution overlap; ≤1% on knockback |
| enemy behaviour | NPC `position`/`velocity` traces, aggro distance, jump cadence | ≤1 px, exact cadence |
| invulnerability | ticks between successive `Player.Hurt` | exact |

**Most of this is already instrumented.** `Oracle.cs` hashes player and NPC state every tick; emitting
the series instead of folding it into a hash is a small change. The scripted player already exists.

### Look: frame comparison at matched states

Not pixel equality — the C# client cannot be made bit-deterministic, because its draw path consumes
`Main.rand`. Instead: drive both builds to the same scripted state with a fixed seed and replayed
input, screenshot at fixed ticks, and compare **structurally** — sprite choice, position offset,
palette, frame index.

Read `terraria-port/engine/crates/visual_diff` (436 lines) before writing anything new; it was
presumably built for this.

The errors being hunted are the class that sank the from-scratch attempt: right sprite wrong offset,
right animation wrong cadence, right colour wrong lighting falloff.

### The play-test is the integrator, and needs structure

A human catches what neither instrument does, but **"feels fine" is not a gate.** A fixed checklist
against named sensations, same scenario, same order, every time, so answers compare across months:
does the grapple retract at the right speed, does the yoyo return on time, does a slime bounce the
same height, does dirt take the swings you expect.

### Capture the baselines now — this is the one task where delay destroys the data

Every number above must be measured from the current C# oracle, **and where possible from the retail
Steam build, which is the true reference**, before any module is threaded. Once internals change there
is nothing left to measure against and "did it always feel like this?" becomes unanswerable.

No dependencies, a few days of work, and it gates nothing — which is exactly why it will get
postponed unless it is done first.

## 5. Modules, and the order

**`UnifiedRandom` → one small module as a measurement → tile grid → entities → AI.**

| # | Module | C# lines | Tier | Notes |
|---|---|---|---|---|
| 1 | `UnifiedRandom` | 163 | B | Reproducible runs; removes the boundary cost. |
| 2 | `Liquid` or `Dust` | 961 / 1,686 | A → C | **A measurement, not a milestone.** First whole module end to end, to get a real lines-per-day for verified module work. |
| 3 | Tile grid (`Tile`, `Collision`) | 3,291 | A → C | Gates most AI. The aliasing blocker (51 confirmed, 779 unresolved) **matters much less now**: without bit-exact behaviour, a stale-binding difference is a behaviour difference to assess, not an automatic failure. Re-price before paying for a Roslyn call graph. |
| 4 | `Projectile` | 56,786 | A → C | `Entity` and `Item` already interceptable. |
| 5 | `NPC` | 68,779 | A → C | Largest reference surface: 172 fields, 15 references, 25 detached instances. |
| 6 | `Player` | 57,911 (measured 2026-11-28; ~35,000 to port) | C → D | Input-driven; the server never decides player actions. Play-testing is the real gate here, and that is now legitimate rather than a gap. |
| 7 | `Item` / `Recipe` | 48,439 / 16,325 | B | Inventory and crafting. Sweeps plus play-testing. |
| — | `WorldGen` | 54,173 | — | **Decision open.** Worlds are a large part of how the game feels, so "not bit-exact" does not mean "anything will do". §7. |
| — | draw path, UI, audio | ~24,000+ | D | **Not migrated — rewritten later, in this tree**, targeting Vulkan rather than FNA parity. Look parity is the gate. §6. |
| — | netcode | ~8,000 | — | **Rewrite** with our own protocol (decided 2026-12-02). §7. |

Rules that still pay for themselves: **instrument first, read second** (five diagnoses by reading,
four wrong); **greps are lower bounds** (3× under for `Entity`, 7× for `Item`); **anything mechanical
goes through the rewriter**, never by hand.

---

## 6. Target architecture: this tree is the engine

**There is no second project and no host to adopt.** `terraria-migration/` is the engine. Its C#
becomes Rust in place: `terraria_rs` grows until it owns the simulation, and then multithreading,
Vulkan, the mod API and online are built **into this tree**.

`terraria-port/` is a **reference for technique and nothing else** — how a Vulkan renderer is
structured, how a tick loop threads, how a mod host is shaped. Never a host, never a source of code,
and for simulation behaviour not even a reference: it is the project that does not play like the
original.

### Its stack, verified from its `Cargo.toml` files

Worth recording because these are the choices the platform work will face, and they came out of a
working implementation rather than a survey:

| Concern | Crate | Notes |
|---|---|---|
| Vulkan | **`ash`** | raw bindings, not `wgpu` or `vulkano` — so the renderer is hand-written against the Vulkan API |
| Input, audio | **`sdl3`** | 2 crates |
| Parallelism | **`rayon`** (6 crates), **`crossbeam-channel`** (5) | data-parallel work stealing plus message passing |
| Mods | **`wasmtime`** | WebAssembly sandbox, 10 references |
| Math | `glam` | the `Vector2`/`Vector3` equivalent |

**Decided, 2026-11-18: `rayon` for in-tick parallelism, `crossbeam-channel` for cross-thread
messaging. Not `tokio`.** (`tokio` does not appear in the reference project at all — not a
dependency, not referenced in any source file.) The two imply different designs and only one fits a
tick loop: `rayon` is a work-stealing pool for "update 1,000 projectiles this tick", while `tokio` is
an async I/O runtime that would suit netcode and suit a simulation badly.

The division of labour that follows:

- **`rayon`** parallelises *within* a tick phase — `par_iter()` over an entity array, joined before
  the phase ends. The tick loop keeps its shape.
- **`crossbeam-channel`** passes messages *between* long-lived threads — renderer, asset loading,
  networking — where a queue is wanted rather than a fork-join.

### What that means for each layer

| Layer | Now | End state | How it gets there |
|---|---|---|---|
| Simulation | C# decompile, 14 Rust exports | Rust | **Migrated** module by module (§5), tiers A→C |
| RNG | C# `UnifiedRandom` | Rust | Migrated, module 1 |
| Rendering | C# + FNA | **Vulkan, written here** | **Rewritten, not ported.** The goal is Vulkan, so `TileDrawing.cs` is not translated line for line — a new renderer draws the same thing, gated on look parity (tier D). Reference: `terraria-port/engine/crates/render_vk`. |
| Threading | single-threaded | multithreaded | **Added** after a module is at tier A, per §7 |
| Mod API | none | mod host | **New work** in this tree. Reference: `crates/modapi`, `modhost`, `modtool` |
| Netcode | C# `MessageBuffer`/`NetMessage` | own netcode | **Rewrite**, own protocol (decided 2026-12-02) |
| UI, audio, assets | C# + FNA | Rust | **Rewritten** alongside the renderer, look parity as the gate |
| Worldgen | C# `WorldGen.cs`, 54,173 lines | ? | **Decision open** (§7) |

**So the simulation is migrated and the platform is rewritten.** Those are different kinds of work
with different gates: migration is verified against the decompile (tiers A–C), while a rewritten
renderer or mod API is verified against *look parity and the feature working* — there is nothing in
the C# to be bit-equal to once the target is Vulkan rather than FNA.

**The seam to define before module 4** is still the simulation's own interface: what the tick loop
calls, and what the renderer reads. It matters more now, not less, because the renderer on the other
side of it will eventually be replaced wholesale.

## 7. Where determinism is abandoned, deliberately

Record this per module rather than discovering it:

1. A module is ported single-threaded and held at **tier A** until it passes.
2. **Then** it is threaded, tier A is dropped for it, and **tier C** replaces it — distributions over
   many runs, with the ranges written down **before** the change.
3. A single-threaded debug mode is kept as long as it is cheap, because tier A is the only thing that
   ever localises a porting bug precisely.

**`rayon` makes this staging far better than it would otherwise be**, and that is the main reason the
choice matters. Because it parallelises *inside* a tick phase and joins before the phase ends, **tick
order stays fixed and only the order within a phase becomes nondeterministic.** So:

- Determinism is lost **per module**, not globally. A threaded `Projectile` does not stop `NPC` being
  comparable at tier A.
- Anything **order-independent inside a phase stays bit-exact even when parallel** — the same values
  computed in a different order, then written to distinct slots. Tier A can survive threading for
  those modules, which is worth checking per module rather than assumed lost.
- What breaks tier A is **order-dependent accumulation**: a shared RNG draw, a shared accumulator, or
  writes to the same slot. Those are the cases to find before threading a module, and the guide's own
  Step 5 rule applies — apply writes in a deterministic order, sorted by index rather than by thread
  completion.
- **The RNG is the main one.** A parallel phase drawing from one stream has no fixed draw order, which
  is exactly why §3 drops draw-order matching. If a module needs reproducibility while parallel, give
  it a per-entity seeded generator rather than the shared stream.

Decisions still open, each cheap now and expensive to drift into:

- **`WorldGen`** — **DEFERRED (2026-11-25).** Migrate 54,173 lines, or generate worlds some other
  way? Worlds are a large part of how the game feels, so "not bit-exact" does not mean "anything will
  do" — this needs its own decision, not a default. The user's decision is that this needs its own
  code-level investigation and is deferred until the current work has to touch it.
- **Netcode** — **DECIDED (2026-12-02): rewritten with our own protocol**, because of the
  multithreaded engine (network threads, parallel per-client encoding from the tick snapshot) and the
  in-engine mod system (mod handshake, name-to-ID sync, mod messages). Vanilla-client compatibility is
  given up. `MessageBuffer`/`NetMessage` are not migrated; until the rewrite (after the simulation
  thread) they stay as ordered managed `SendData` services. Details: `NETCODE_AND_WORLDGEN_GUIDE.md`.
- **Order of platform work**: renderer, threading, mods and netcode all come after the simulation
  is native. Which first, and whether any is worth starting earlier for its own sake. (Threading is
  settled as `rayon`; *when* is not.)
- **Tier C ranges**: who writes the acceptable distributions, and from what baseline? Do this from
  the *current* C# oracle while it still exists, because afterwards there is nothing to measure
  against.

### What "has to touch it" means, by capability and not by class name

Both deferrals hold only if the boundary is drawn by *capability*. The `WorldGen` class is largely a
junk drawer of tile-grid operations, so a grep for `WorldGen.` overstates the dependency by two orders
of magnitude. Measured on the projectile surface, in the **pristine** reference tree
(`pristine/Terraria/Projectile.cs`, the unmodified decompiled source; the rewritten `server/` tree differs
because the rewriter can duplicate bodies, so counts from it are not comparable):

| Calls | Count | Actually |
|---|---|---|
| `SolidTile`, `SolidOrSlopedTile`, `TileEmpty`, `IsTileLoaded`, `ActiveAndWalkableTile`, ... | ~85 | tile-grid queries — module 3, already ported |
| `InWorld` | 52 | a world-bounds check |
| `KillTile`, `PlaceTile`, `CanCutTile`, `SlopeTile`, `KillWall`, ... | ~40 | tile mutation — ABI 26 tile cutting |
| `Convert` | 7 | **biome conversion**: tile and wall rewrites driven by biome tables. Mutates tiles, but what it changes is biome membership, which is deferred-module territory. Ordered managed service; no native `Convert`. |
| `AttemptToGrowTreeFromSapling` | 2 | **world generation** (`Projectile.cs:25897`, `:25899`) |
| `CheckAchievement_RealEstateAndTownSlimes` | 1 | achievement logic |

So of 204 `WorldGen.` call sites in `pristine/Terraria/Projectile.cs`, **nine** are the deferred module: 2 `AttemptToGrowTreeFromSapling` and 7 `Convert`. The `Convert` classification is a judgement call under the capability rule, recorded in `plans/48` (style 6 row). The rule:

- A tile-grid read or write is **tile grid**, whatever class it lives in. Port it natively. It is not
  blocked on this decision, and it must not become a host round-trip to avoid the question.
- **World generation** is terrain, biome, ore and structure generation. If a row needs one — as the two
  `AttemptToGrowTreeFromSapling` sites do — keep it an ordered managed service and name it in the row's
  plan as a deferred-`WorldGen` dependency. Do not migrate it opportunistically.
- Netcode likewise: writing `netUpdate`/`netSpam` is **projectile net state** and is ABI 24's, already
  owned. `NetMessage.Send*` stays an ordered managed service (43 sites in the projectile surface).
  Only `MessageBuffer` parsing is the deferred decision, and only vanilla-client compatibility forces it.
- When a row cannot proceed without one of the deferred modules, stop and say so. Do not decide it
  inside a row.
---

## 8. Schedule

Observed rate for Rust simulation code in this project: the engine, **62,035 lines in 30 days**, of
which `sim` is 17,309 — ~577 lines/day. Compression from decompiled C# to idiomatic Rust ≈ **10:1**.

Simulation modules 1–7 total ~228,000 C# lines → **~23,000–45,000 lines of Rust** (fidelity now means
"behaves the same", not "every branch bit-exact", so the 3–5× fidelity multiplier from revision 2
drops out).

- At 577 lines/day: **40–78 days** of writing.
- Verification multiplier: still unmeasured, but much smaller than revision 2 assumed — tiers C and D
  cost far less than per-call sweeps and mutation proofs. Assume **1.5×**.

**Estimate: 2–4 months for the simulation**, against revision 2's 6–12. The reduction comes from
dropping bit-exact fidelity and from not translating rendering line for line.

**That figure is the simulation only.** The platform work — Vulkan renderer, threading, mod API,
netcode, UI, audio — is *additional*, and it is **rewrite work rather than port work**, so the
10:1 compression and the C# line counts do not price it. It is also not estimated here, because the
honest input is how long a Vulkan renderer takes, and `terraria-port/`'s `render_vk` (8,022 lines,
inside a 30-day project) is the only datum available. Treat the simulation estimate as the part that
can be forecast and the platform as a second project that follows it.

**Module 2 still exists to replace the assumed 1.5× with a measurement.** Do it before committing.

---

## 9. Immediate next steps

1. **Capture the look-and-feel baselines (§4) from the current C# build and the retail game.** First,
   because it is the only task where waiting destroys the data rather than postponing it.
2. Rewrite `plans/17` acceptance: drop "`rng` must match"; keep the `UnifiedRandom` port for
   reproducible runs and the boundary cost.
3. Module 2 (`Liquid`) end to end at tier A, then threaded at tier C, with lines-per-day recorded —
   the measurement that replaces the schedule's assumed 1.5×.
4. Define the `sim` interface, which is also what makes the §6 platform decision measurable.
5. Re-price the tile-grid aliasing blocker under the relaxed criterion before paying for a call graph.
