# Platform architecture: the rewrite after the simulation

## Read this first

This document is the full context for the second half of the project: everything that is **rewritten** rather than
migrated. It covers multithreading, the Vulkan renderer, SDL3 (window, input, audio output), assets, audio, UI and the
mod API, with the reasoning and the expected performance gains, so an agent can pick the work up without the chat
history. Written 2026-12-01.

How it relates to the other documents:

| Document | What it owns |
|---|---|
| `PORT_PLAN.md` | The overall plan, tiers A–D, module order (§5), "this tree is the engine" (§6), deliberate determinism loss (§7). **It wins on any conflict.** |
| `FUTURE_CHUNK_OPTIMIZATION_GUIDE.md` | Post-migration optimization experiments, flags, promotion rules, benchmark protocol. |
| `NETCODE_AND_WORLDGEN_GUIDE.md` | The netcode architecture and why world generation is not rewritten. |
| `plans/56-…`, `plans/58-…` | Module roadmaps (NPC done; Player in progress). |
| **This file** | The platform architecture: threads, renderer, platform, assets, audio, UI, mods; order and gates. |

**Version scope (decided by the user, 2026-12-01).** Version 1.0 ports the presentation to Vulkan **to keep vanilla's
look**: same sprites, UI, lighting look and effects, on the new renderer. Visual enhancements (voxelization, ray
tracing, new lighting models and similar) are **out of scope for 1.0** and belong to a future 2.0. Where this document
weighs a faithful option against a different-looking one, 1.0 takes the faithful one.

**Mods are in 1.0 (decided by the user, 2026-12-01).** The engine ships with a mod loader that can change any part
of the game, as tModLoader does for vanilla (content, vanilla behaviour, world generation, UI, drawing, audio, saves).
Existing tModLoader mods do not need to work. It is part of the project, not an add-on after it, so the port has to
be built mod-ready now (§10, "Rules the port follows now").

**Status of everything below:** a design, not work in progress. None of it starts until the simulation modules it
depends on are native (§11). Decisions marked **open** need the user.

**The donor.** The user's earlier project `luissantana1/terraria-port-engine` (private GitHub; read with
`gh api 'repos/luissantana1/terraria-port-engine/contents/<path>' -H 'Accept: application/vnd.github.raw'`; key docs
`docs/ARCHITECTURE.md`, `docs/phases/02…10`, `docs/benchmarks/*.md`) built a working Rust engine with this exact stack.
`PORT_PLAN.md` §6 treats it as **a reference for technique only, never a source of code and never for game
behaviour**: it is an independent reimplementation with simplified gameplay that did not play like the original. This
document reuses its *architecture and measured lessons*, and says each time where our situation differs.

---

## 1. Where the project is

- **The simulation is being migrated in place.** `rust/crates/terraria_rs` exports ~217 `trs_*` functions. Native
  today: `UnifiedRandom`, the tile grid and collision, liquids, projectiles (all AI styles, update, kill, one-call
  update), NPCs (all 128 AI styles, update, strike, death, contact, spawning, one-call update), and the Player module
  in progress (Update, movement and ItemCheck done; buffs/equipment/regen, hurt/death/respawn, mounts remaining).
  Then Item/Recipe (module 7).
- **The C# host still runs everything else.** The game loop, input, FNA drawing, UI, audio, content loading, saves,
  netcode (`SendData`) and world generation are the decompiled C#, patched by the rewriter (`tools/rewriter`) and
  built from `server/` and `host/`.
- **The native code talks to C# through resumable pumps.** Each native entry yields commands: RNG sync, presentation
  ids (dust, gore, sound, light), service ids (ask C# a fact or do a C# side effect), CALL (run a managed method),
  SendData, spawn, strike, tile op. That command vocabulary is the seed of the simulation interface (§3).
- **Verification so far:** tier A hashes against `oracle/mybase.txt` on a headless server, censuses, and automated
  client play tests (`tools/run-*-playtest-auto.sh`). A known harness flake (extra `Main.rand` draws under load or in
  long runs) must be found before the parity passes.

---

## 2. Why the platform is rewritten, and what it buys

### What vanilla spends its time on

Measured on the user's machine (i7-1255U, Iris Xe, 1920×1080) with the game's own timers
(`terraria-reference/reports/profiling/profiling-report.md`):

| ms per frame | Idle | 180 torches | 152 NPCs | NPCs + arrows | 5,300 water cells |
|---|---:|---:|---:|---:|---:|
| **Frame** | 5.79 | 6.19 | 7.23 | 9.28 | 6.28 |
| Update (all simulation) | 1.19 | 1.27 | 2.46 | 3.47 | 1.32 |
| Main-thread lighting | 0.93 | 0.91 | 0.90 | 0.87 | 0.76 |
| **Draw** | **4.55** | **4.88** | **4.73** | **5.77** | **4.92** |
| · solid tiles / liquid tiles / walls | 1.09 / 0.63 / 0.16 | 1.14 / 0.61 / 0.47 | 0.88 / 0.55 / 0.15 | 0.87 / 0.52 / 0.14 | 0.94 / **1.25** / 0.09 |

Other measured facts:
- **Vanilla is single-thread bound:** main thread 55–71% of a core normally, **113% (saturated)** in the heaviest
  scene; worker threads 0–3%.
- **Drawing is 70–80% of the CPU frame.** Tile drawing costs ~0.12 µs per tile for ~8,000 visible tiles through
  `SpriteBatch`; drawing water costs 10× simulating it.
- **The one budget-breaking case is projectile × NPC collision:** 400 projectiles through 136 NPCs → **12.9 ms** of
  projectile update, **22 ms** frame (132% of budget), because every projectile tests all 200 NPC slots (P × N,
  ~0.2 µs per pair). (Upper bound: the test arrows pierced forever.)
- NPC AI ~7.6–9 µs per NPC per tick; dust ~1.2 ms per 3,600 particles (0.37 update + 0.79 draw); liquids
  0.10–0.13 ms; lighting 0.9 ms, and vanilla's own `FastParallel` only reaches 1.4–2.1× on its sub-millisecond stages.

### The consequence (Amdahl)

In typical scenes simulation is only 18–34% of the frame. **Perfectly parallel simulation alone caps the speedup at
~1.2–1.5×.** Large gains need the frame's main cost removed: **a GPU-driven renderer**. In 1.0 threading's value is
*frame pacing* (a slow tick never drops a frame, a slow frame never slows the tick) and taking order-independent work
off the main thread, not FPS at vanilla content sizes. Its other value, *headroom* for far more entities, is not used
in 1.0: **entity caps stay vanilla's** (decided 2026-12-01, §4.4).

### What the donor engine measured with this architecture (same machine)

| Scenario | Vanilla frame | Donor frame mean / p99 | Vanilla's dominant cost → donor's same subsystem |
|---|---:|---:|---|
| Idle surface | 5.7 ms | 1.48 / 2.95 ms | drawing 4.5 ms → whole frame 1.48 ms |
| 180 torches | 5.9 ms | 1.46 / 2.87 ms | lighting 0.9 ms CPU → 0.36–0.41 ms GPU |
| 150 NPCs | 6.6–7.2 ms | 1.47 / 3.02 ms | NPC AI 1.0–1.3 ms → AI + move 0.057 ms |
| 400 projectiles + 136 NPCs | 22.0 ms | 1.51 / 3.02 ms | collision 12.9 ms → hits 0.077 ms |
| 5,500 water cells | 6.3–7.2 ms | 1.45 / 2.96 ms | liquid draw 1.1–1.25 ms → in the GPU frame; step 0.12 ms |
| Same scenes ×10 entities | — | 1.29–1.80 ms | sim tick 0.2–4.0 ms on its own thread |

The donor's frame is bound by GPU and presentation (~1.4 ms even idle) and drew ~22% fewer pixels (1745×925).

**How much of that transfers to us** (this matters; do not quote the donor's ratios as ours):
- **Renderer, lighting, particles, liquid drawing: mostly transfers.** These are rewritten in both projects, so the
  same techniques give the same order of gains, *minus* the extra content vanilla draws that the donor did not
  (backgrounds, layered sprites, shaders, full UI; §6).
- **Collision: transfers in shape.** A spatial hash skips distant pairs. The per-hit work (strike, buffs, immunity)
  stays as costly as vanilla's because we port it faithfully.
- **NPC/projectile AI: does not transfer.** The donor's NPC AI was a small rule interpreter (0.2 µs per NPC). Ours is
  vanilla's real AI (e.g. `AI_003_Fighters`, ~4,500 lines, ~97 random draws). Expect roughly vanilla-order cost
  per NPC once the C# round trips are gone, not 40× less. **Not measured yet for our port** (§12).

### Expected gains for this project (estimates, to be measured)

| Area | Vanilla | Expected after the rewrite | Basis |
|---|---:|---:|---|
| Typical frame (idle, torches, 150 NPCs) | 5.7–7.2 ms | ~1.5–2.5 ms | GPU renderer removes most of 4.5 ms draw; lighting to GPU; donor's 1.5 ms plus extra vanilla content |
| Worst measured frame (arrows × NPCs) | 22 ms | ~3–6 ms | spatial hash removes the P × N scan; faithful hit handling remains |
| Lighting | 0.9 ms CPU | ~0.4 ms GPU, ~0 CPU | donor measurement for a GPU light pass; vanilla's algorithm on compute (§6.5) |
| Dust 3,600 | 1.2 ms | ~0.15–0.3 ms | pooled parallel update, instanced draw |
| Frame pacing | tick and frame share one thread | independent | simulation thread + triple buffer (donor stall tests) |
| Entity caps | 200 NPC / 1,000 projectiles / 6,000 dust | **unchanged in 1.0** (user decision); headroom exists if a 2.0 raises them | donor ×10 scenes held 554 FPS |

---

## 3. The simulation interface (the first deliverable)

`PORT_PLAN.md` §9 step 4 asks for this and it was never written. Everything else in this document plugs into it.

```
          input commands (per tick)            effects (ordered)          snapshot (per tick)
platform ───────────────────────────► SIM ─────────────────────────► audio, particles, UI events
                                       │ └──────────────────────────► renderer, UI, netcode encoders
                                       └── changed chunks (ordered channel) ► renderer, netcode
```

- **Tick API.** `Sim::tick(inputs) -> TickOutput` at a fixed 60 Hz. Owns world, entities, RNG streams, time, events.
- **Input commands.** Per player per tick: control bits, aim/mouse world position, selected slot, the item-use and UI
  actions that change simulation state (inventory moves, crafting, chest actions, buying). Today these come from
  `Player.Update_ReadInput` (kept managed) and `MessageBuffer`. They become a typed command list stamped with the tick.
- **Effects.** Everything the simulation emits for presentation: today's presentation ids (dust, gore, light,
  combat text, particles, camera shake), SOUND commands, achievements and chat. They become ordered
  `Effect { kind, payload, tick }` events; the simulation never calls audio, renderer or UI.
- **Snapshot.** Read-only state for presentation and netcode: entity positions *before and after* the tick (for
  interpolation), animation inputs (`frame`, `direction`, `rotation`, `ai[]` where drawing reads it), player draw
  state (equipment, dyes, held item, arm poses), NPC/projectile draw inputs, world time, events, light sources. Built
  once per tick and published through a triple buffer.
- **Changed chunks.** Tile and wall edits go through a separate **ordered** channel, because a snapshot can be
  overwritten before the renderer reads it and an edit must not be lost (donor lesson).
- **What must change in today's design to get there:** C# services that *return* values to native code (facts the
  record lacks, host-side lists) must become native data or deferred commands, and presentation ids must become
  effects. The roadmap notes per module list the cheapest ones ("fields I wish I had").

**Gate:** the C# host runs on top of this interface (packing a snapshot each tick, consuming effects) with the oracle
still hashing `mybase`. Only then can the renderer and the sim thread be built against it.

---

## 4. Multithreading

Decided 2026-11-18 (`PORT_PLAN.md` §6): **`rayon` for parallelism inside a tick phase, `crossbeam-channel` between
long-lived threads, no `tokio` in the simulation** (an async runtime is fine for netcode I/O).

### 4.1 Threads

| Thread | Responsibility |
|---|---|
| Main | SDL event pump (macOS requires it) **and** Vulkan command recording and submission |
| Simulation | fixed 60 Hz loop, scheduler, command application, snapshot publication |
| Worker pool | `rayon` workers for parallel system jobs |
| Audio | SDL3 audio stream callback pulling blocks from the mixer; a music decoder thread |
| Assets | background reading and decoding of XNB content, atlas packing |
| Network | socket I/O, decode/encode (`NETCODE_AND_WORLDGEN_GUIDE.md`) |

- **Tick loop:** fixed 1/60 s accumulator, at most **8 catch-up ticks**, then drop the backlog and count dropped ticks.
- **Rendering stays on the main thread** (donor deviation that worked): SDL video must stay there; decoupling comes
  from the sim thread plus the triple buffer. A render thread can be split off later behind the `Renderer` trait.
- **Donor stall tests to reproduce as acceptance:** 100 ms frames keep ~60 ticks/s; 41 ms ticks keep 60 FPS.

### 4.2 Scheduler and command buffers

- Systems declare **read and write masks** over state columns; two systems conflict if one writes what the other reads
  or writes. Stages are built once, deterministically, in id order; a one-system stage runs inline, larger ones in
  `rayon::scope`.
- **Jobs never mutate shared state.** Each job writes its own columns and emits commands into its own buffer; buffers
  merge sorted by (system id, job index, sequence) and apply single-threaded. Completion order can never matter.
- **Column access is checked:** a failed `try_lock` is a scheduler bug and panics in every build (no `unsafe`).
- **Our difference:** the donor designed its entity storage from scratch. Ours is the migrated record layout
  (`NpcRecord`, `ProjectileRecord`, `PlayerRecord`, `ItemRecord`, the tile grid). The scheduler wraps the migrated
  per-entity functions; it does not redesign the data. Structure-of-arrays or hot/cold splits are later optimizations
  (`FUTURE_CHUNK_OPTIMIZATION_GUIDE.md`), each behind a flag and measured.

### 4.3 What to parallelize, and when it pays

| Work | Parallel from | Note |
|---|---|---|
| Projectile × NPC candidates | always (spatial hash) | the hash is the win; threads barely help at 400×150 or 4,000×1,500 |
| Dust / gore | > 16,384 particles | visual only, outside determinism; per-chunk light buffers merged by max |
| Liquids | > 2,048 active cells | checkerboard of 32-tile chunks covers the ±3 tile stencil |
| NPC AI | ~2,000 NPCs | at vanilla's 200 cap one job is faster than waking threads |
| Lighting | — | on the GPU, not CPU threads |
| Entity movement | rarely | memory-bound |

At vanilla caps the profitable steps are: **the spatial hash, the simulation thread, the GPU renderer**. Parallel AI
only matters beyond vanilla's entity caps, and 1.0 keeps those caps, so **1.0 does not parallelize NPC or projectile
AI** (§4.4).

### 4.4 Determinism, and where it is given up (from `PORT_PLAN.md` §7)

- Each module stays single-threaded at **tier A** until it passes; then it is threaded and **tier C** (distributions
  over many runs, ranges written *before* the change) replaces tier A for that module. Keep a single-threaded debug
  mode while cheap.
- `rayon` keeps tick order fixed; only order *inside* a phase changes. Order-independent work stays bit-exact.
- **What breaks tier A:** shared RNG draws, shared accumulators, writes to the same slot. **The shared `Main.rand` is
  the main one**: parallel AI needs per-entity seeded streams and previous-tick snapshot reads instead of vanilla's
  mixed this-tick/last-tick reads. Those are **behaviour changes**, so they go in a separately named gameplay-change
  proposal, never inside a performance step (`FUTURE_CHUNK_OPTIMIZATION_GUIDE.md`).
- **Decided (user, 2026-12-01): 1.0 keeps vanilla's entity caps and vanilla's serial AI.** NPCs and projectiles keep
  updating one at a time in slot order, reading the live (mixed this-tick/last-tick) state and drawing from the shared
  `Main.rand`, exactly as vanilla. Why: parallel AI only pays from ~2,000 NPCs (at 200 one job is faster than waking the
  pool), and the changes it needs (snapshot reads, per-entity RNG, writes to other entities as commands) alter
  behaviour: different random sequences for a seed and one-tick lags where vanilla relied on update order (worm
  segments following the head, NPCs reacting to each other, homing on last tick's position). 1.0 parallelizes only
  order-independent work: collision candidates, dust and particles, liquids by checkerboard, lighting on the GPU, and the
  whole tick moved to the simulation thread. Raising the caps and parallel AI are a possible 2.0 change, to be
  proposed as a named gameplay change with a strict vanilla mode kept for comparison.
- Rules from day one: no `HashMap` iteration order in simulation code, no parallel float reductions, no wall clock
  in simulation, command application sorted by id.

### 4.5 Spatial hash for entity collision

Uniform grid rebuilt each tick as a sorted `(cell, slot)` array (no hash-map iteration), deterministic insertion by
slot. Candidate pairs generated in parallel, read-only, sorted by (projectile, target); hits applied serially in that
order through commands, so immunity frames and pierce counts behave as vanilla's serial loop. Acceptance: the
candidate set equals brute force on generated and gameplay corpora, and the oracle hash is unchanged
(`FUTURE_CHUNK_OPTIMIZATION_GUIDE.md` "Spatial entity index"). It can be built before the simulation thread.

---

## 5. Platform layer (SDL3)

- `sdl3` crate, built from source and linked statically; **no SDL types outside the platform crate**, so a fallback
  (sdl2, winit) stays cheap.
- Window: windowed, borderless, exclusive fullscreen; HiDPI drawable size in pixels; frame cap 60/120/144/240/none.
  SDL provides the Vulkan instance extensions and creates the surface from the `ash` instance.
- **Events carry actions, not scancodes.** Bindings map keys, mouse and gamepad to actions; gamepad hotplug; capture
  mode for rebinding.
- **Our difference:** vanilla's input semantics (`PlayerInput`, `TriggersSet`, smart cursor, quick actions, gamepad
  UI navigation, the `delayUseItem` focus rule found by the play tests) are part of feel. Port vanilla's input layer
  (`Terraria/GameInput`) as the binding/action layer instead of the donor's simplified bindings; SDL only supplies raw
  events.
- **Main-thread rule:** SDL video and event calls only on the main thread.
- Audio output: an SDL3 playback stream, 48 kHz stereo f32 (donor pitfall: the crate counts f32 samples, not bytes).

---

## 6. Renderer (Vulkan, `ash`)

### 6.1 Foundations

- `ash` + `gpu-allocator`; staging buffer uploads; Vulkan 1.1 baseline with runtime feature queries; **dynamic
  rendering required** (core 1.3, extension on 1.2), no render-pass fallback.
- One graphics+present queue; 2 frames in flight, each with its own command pool, fence and semaphores.
- Shaders in GLSL 450, compiled to SPIR-V in `build.rs` by `naga` (no Vulkan SDK needed), checked by `spirv-val` in
  tests. Known `naga` workarounds: drop `ADJUST_COORDINATE_SPACE`; separate `texture2D` + `sampler`; strip the
  subgroup flag from `barrier()` and the forbidden `ArrayStride` on workgroup arrays.
- A `Renderer` trait (`resize`, `render(Scene)`, `stats`) keeps a `wgpu` fallback possible.
- macOS via MoltenVK: portability extensions, no async compute, no bindless, no geometry/tessellation shaders. **The
  donor never ran its renderer on Windows or macOS**; test early on real hardware.

### 6.2 World layers (GPU-driven)

- **Walls, tiles, liquid: one instanced draw per layer.** Per-chunk storage buffers (32×32): tiles as two u32
  (type, frame X/Y as raw i16), walls as type + frame, liquid as amount + kind. The vertex shader expands instances;
  a CPU-built visible-chunk table (view + one chunk margin); 1,024 resident chunk slots with LRU eviction; at most
  192 chunk uploads per frame.
- **Frames are data:** framing runs on load and on edits (dirty 3×3 neighbourhoods), never per frame.
- **Our difference:** the donor reimplemented framing from the sprite sheets and missed blend frames, inner corners,
  slopes, paint, actuators, tree tops and waterfalls. **Use the ported `WorldGen.TileFrame` / `SquareTileFrame` as
  the framing pass** (they are tile-grid code, ported anyway), and port `TileDrawing.DrawSingleTile`'s *selection*
  logic (variants, colours, slopes, half bricks, paint, special tiles) into data the shaders read. The SpriteBatch
  calls are what disappears.

### 6.3 Entities, particles, effects

- Instanced quads interpolated in the vertex shader (`mix(prev, cur, alpha)`), one pipeline per blend mode; particles
  as a second instance of the entity pipeline.
- **This is where vanilla's look lives and the donor did least** (it drew NPCs as boxes). Needed:
  - **Player drawing:** `PlayerDrawLayers` (~4,440 lines): body parts, armour, dyes, held items, wings, mounts,
    shader-coloured layers. Port the layer logic as presentation code producing draw commands.
  - **NPC and projectile frames:** `NPC.FindFrame` (~10,777 lines) and the projectile draw code stay managed today;
    they are presentation and are ported as pure functions of the snapshot.
  - **Dust and gore:** pooled, updated in parallel off the simulation (visual only), drawn instanced.
  - **Backgrounds and skies:** parallax backgrounds, `GameContent/Skies` (~5,800 lines), weather, the moon and sun.
  - **Shaders:** vanilla's effects are compiled HLSL in `Content/PixelShader.xnb`, `TileShader.xnb`,
    `ScreenShader.xnb` plus armour/hair dye and screen filters (`GameContent/Shaders`, `Graphics`). They cannot be
    loaded by Vulkan and must be **rewritten in GLSL**, one by one, checked by frame comparison.
- Presentation code size to rewrite or port, for scale: `GameContent/Drawing` ~15,900 lines, `Graphics` ~15,200,
  `GameContent/Skies` ~5,800, plus the draw half of `Main.cs` (68,000 lines in total).

### 6.4 Texture atlas

Whole sheets shelf-packed, tallest first, onto 4096² pages with 2 px extruded padding (separate images, each its own
descriptor set: growing an array texture copied every layer and caused 40-175 ms frames; `plans/66-assets.md`);
premultiplied alpha; **upload budget 4 MB per frame** (this fixed the donor's 40–70 ms first-second spikes; worst
frame after the fix 23–25 ms in the first second). Per-id `(origin, page)` tables tell shaders which ids have art;
placeholder colours meanwhile.

### 6.5 Lighting

- Donor design: a compute pass over the visible chunks every frame: seed from the chunk buffers and per-id tables,
  inject particle lights, then 8 dispatches × 4 Jacobi relaxation steps (32 tiles of reach) in 24×24 shared-memory
  tiles; 0.40 ms GPU at zoom 1; draws sample it bilinearly. Matches its own CPU reference within 1e-4.
- **Risk for us: it is not vanilla's algorithm.** Vanilla's `LightingEngine` refreshes over 4 frames (tile scan,
  decay, per-frame lights, column/row blur); light shape and reach in tunnels can look different.
- **Decided (user, 2026-12-01): vanilla's lighting algorithm, ported to GPU compute shaders.** The tile scan, decay,
  per-frame lights and the two-pass column/row blur are all parallel-friendly. Validate against vanilla frames at
  matched states; this is a Phase 11 gate item. The donor's relaxation scheme is used only if it passes the same frame
  comparison.
- **No multithreaded CPU lighting path.** Lighting is ~0.9 ms of vanilla's 5.8–7 ms frame (1.36 ms single-threaded);
  vanilla's own `FastParallel` reaches only 1.4–2.1× because its stages are sub-millisecond. A threaded CPU port would
  still cost CPU time and need a per-frame light-map upload, so it is not worth building. The GPU path costs ~0 CPU
  and ~0.4 ms GPU (donor measurement), and the light map is already where the draws read it.
- **Keep a single-threaded CPU implementation of the same algorithm as the test reference** (the donor's GPU result
  matched its CPU reference within 1e-4), not as a runtime path.
- **Gameplay reads of lighting are few and client-side:** `Lighting.GetColor` in gameplay code is used for the
  gold-critter sparkle (`NPC.UpdateNPC_CastLights`), one pet's darkness behaviour (`Projectile.cs` ~50430, owner only,
  never on a server), and wing dust brightness (`Player.cs` ~30952). The server never computes lighting. Serve these
  from a small readback of the light map or a CPU lookup at those points; the simulation does not depend on the GPU.
- If the GPU port cannot reach vanilla's look, stop and bring it back to the user rather than switching models.

### 6.6 Expected renderer cost

Donor measurements: tile renderer 0.3–0.8 ms per frame at zoom 0.5–4 (3.2 ms at zoom 0.25), lighting 0.4 ms GPU,
whole idle frame 1.48 ms GPU/present-bound. Vanilla: draw 4.2–5.8 ms CPU. Expect our frame to land above the donor's
because of the extra vanilla content (backgrounds, layered sprites, shaders, full UI), still well under vanilla.

---

## 7. Assets

- **Read the game's content from the user's install at runtime; never redistribute it** (`~/.local/share/Steam/
  steamapps/common/Terraria/Content`). It holds ~16,000 `.xnb` files (Images, Fonts, shaders) plus XACT audio:
  `Wave Bank.xwb`, `Sound Bank.xsb`, `TerrariaMusic.xgs` and the `Sounds/` folder.
- **Steam is needed once, to extract the content (user, 2026-12-10).** `trs-extract-assets` (`trs_assets`) copies the
  install's `Content/` to the port's own folder (`~/.local/share/terraria-rs/Content`, or `$TRS_DATA/Content`);
  `AssetRoot::find` looks there before the Steam paths, so the port runs with no Steam install afterwards. The copy
  stays on the user's machine. **The user's own check, later:** once every step that reads assets is done (7's
  shaders, 8's UI and audio, 9's input), the user plays with no Steam install reachable. Not run before then.
- **XNB:** versions 4–5, LZX-compressed (flags 0x81), decoded with `lzxd` and XNB block framing. Types needed:
  `Texture2D` (premultiplied RGBA8), `SoundEffect` (16-bit PCM), `SpriteFont` (fonts; the donor did not do these),
  and the compiled `Effect` files only as a reference for the GLSL rewrite.
- Path resolution: exact first, then a cached case-insensitive scan; reject `..`.
- **Streaming:** one asset thread reads, decodes and pads; per world ~245 sheets (20 Mpx) decode in 130–180 ms. A
  missing install prints the searched paths and keeps placeholder art; never crash or download.
- **Our difference:** IDs are vanilla's own (`TileID`, `ItemID`, `NPCID`, …), not a new registry, because the
  migrated simulation uses them. A name registry (`namespace:name`) is only needed for mod content (§10).

---

## 8. Audio

- **Mixer** independent of SDL: 64 voices, linear-interpolated pitch, equal-power pan, distance falloff relative to
  the camera, quietest-voice stealing, `(sound, tick)` deduplication, soft clip; no allocation, locks or I/O in the mix
  loop. The SDL callback pulls 512-frame blocks. The donor ran 0 underruns over a soak test.
- **Sound events come from the simulation's effects** (§3); the simulation never calls audio.
- **Music:** XACT v46 wave banks (MS-ADPCM) and sound bank cues; two decks crossfading, fed by a decoder thread ahead
  of playback.
- **Our difference:** port vanilla's audio logic, not the donor's four-rule music table: `Main.UpdateAudio` and the
  music selection rules (biomes, events, bosses, time, the "music box" items), `SoundEngine` / `LegacySoundStyle`
  variants and volumes (`Terraria/Audio`, ~3,400 lines). The mixer is new; the decisions are ported.

---

## 9. UI

- Vanilla's UI is large: `Terraria/UI` ~14,200 lines, `GameContent/UI` ~34,200 lines, plus the interface half of
  `Main.cs` (inventory, crafting, chests, shops, NPC chat, map, settings, the main menu, chat, achievements, the
  bestiary, emote and building menus).
- The donor chose **egui** for its game UI (hotbar, inventory, crafting, menus; 0.09–0.19 ms per frame) and never
  built chests, coins, equipment, the main menu, the minimap or controller navigation.
- **Decided (user, 2026-12-01): port vanilla's UI to the Vulkan renderer to keep its look.** Look parity is the gate. egui *can* be made to look like Terraria, but only by
  bypassing its widgets, styling and text layout and painting vanilla's textures and bitmap glyphs through its low-level
  painter, at which point it is just a quad layer with input routing. Terraria's UI is sprite-based: panel and slot
  textures, nine-slice frames, XNB `SpriteFont` bitmap glyphs drawn with an outline, hand-placed coordinates in
  `Main.DrawInventory` and friends, and the `UIState`/`UIElement` tree for newer screens, all scaled by the UI scale
  setting. So port vanilla's UI logic (layout, state, interaction) as presentation code drawing through a small 2D
  sprite layer on the Vulkan renderer (textured quads, nine-slice panels, `SpriteFont` text, scissoring). Keep egui for
  the debug overlay, where its widgets are an asset. UI actions that change simulation state become input commands
  (§3).

---

## 10. Modding: changing the whole game

### Goal (decided by the user, 2026-12-01)

The engine must let the user **change any part of the game**, as tModLoader does for vanilla Terraria: add content,
change or remove vanilla content, replace vanilla behaviour, and change the world generator, UI, drawing, audio,
saves and multiplayer. **Existing tModLoader mods do not need to work.** Nothing here has to load C# assemblies or copy
tModLoader's API; only its *reach* is the target.

### How tModLoader gets its reach, and what replaces each part here

tModLoader reaches the whole game in three ways. This engine has no runtime code patching, so each one gets an
equivalent:

| tModLoader mechanism | What it gives | Equivalent here |
|---|---|---|
| **Content and hook classes** (`ModItem`, `GlobalNPC`, `ModPlayer`, `ModSystem`, …) | New content, plus hooks before, after or instead of vanilla logic | **Registry + hook dispatch** (layers 1–2 below) |
| **Vanilla reworked to be moddable** (dynamic ID arrays, `DamageClass`, shop/spawn/biome/music lists) | Mods can change vanilla content, not just add to it | **Vanilla is registered like a mod** (layer 1): every vanilla entry lives in the same tables mods edit |
| **Detours and IL edits** (MonoMod `On.` / `IL.`) | Change *any* method, including the ones with no hook | **Replaceable systems** (layer 3) and, as a last resort, **engine patches** (layer 4) |

The key design choice is that **vanilla is not special**: vanilla's items, NPCs, AI styles, generation passes, UI
layers and so on are registered through the same registry and dispatch tables a mod uses. A mod changes vanilla by
editing or replacing those entries. That is what makes "the whole game" reachable without patching code.

### The four layers

**Layer 1: data.** Every piece of content is a registry entry with plain data that mods can read, change or remove at
load time: item/NPC/projectile/tile/wall/buff/mount/prefix stats, recipes, drop rules, shop contents, spawn rules, set
flags (the `*ID.Sets` tables), tooltips, localization. No code needed for balance changes, recipe edits or loot edits.

**Layer 2: hooks and content code** (the `modapi` crate). New content brings code (an AI, an item use, a tile's
behaviour); `Global*`-style hooks run before, after or **instead of** vanilla's code for any type (`pre_ai` returning
"skip vanilla" is how a mod replaces one NPC's AI). Runs baked or in WASM.

**Layer 3: replaceable systems.** Every vanilla subsystem is a named entry in the scheduler or a dispatch table
(e.g. `npc.spawn`, `player.update_biomes`, `audio.pick_music`, `ui.layer.hotbar`, `worldgen.pass.caves`,
`draw.player.layer.armor`). A mod can insert a system before/after one, wrap it, or replace it. This covers what
tModLoader mods use detours for. Baked only at first (it needs engine data access; see "Two access levels").

**Layer 4: engine patches.** For anything layers 1–3 cannot reach, a mod can ship a patch against the engine source,
applied at build time. This is the honest equivalent of an IL edit: total power, breaks when the engine changes.
Kept as an escape hatch, and every recurring patch is a sign a hook or replaceable system is missing; add it to the
engine instead.

### Two access levels

| | Stable API (`modapi`) | Engine API (`engine_api`) |
|---|---|---|
| Who | Content mods, balance mods, most gameplay mods | Overhaul / total-conversion mods |
| Runs | Baked or WASM (sandboxed) | Baked only (compiled into the engine) |
| Sees | Read views + commands (the donor boundary) | The engine's records, tables and systems directly |
| Stability | Versioned; old mods keep working | Changes with the engine; mods recompile and may need fixes |
| Layers | 1, 2 | 1, 2, 3 (4 is a source patch, not an API) |

Since the user does not need other people's mods to work, **baked is the primary backend**: a mod is a Rust crate in
the workspace, built into the binary with full speed and the engine API available. WASM stays for mods that should be
sandboxed or shared without rebuilding the engine. The donor's baked/WASM design below is kept as is.

### What each part of the game needs

How vanilla does each thing today (in `pristine/`), and what the native port must provide so a mod can change it:

| Area | Vanilla today | What the engine needs |
|---|---|---|
| Item / NPC / projectile defaults | Giant `SetDefaults` switches (`Item.cs` ~6,300 `case`s, `NPC.cs` ~1,900, `Projectile.cs` ~900) | Port the defaults as **data tables** extracted mechanically (vanilla's `ContentSamples` already instantiates every type), keep code only for non-field logic; mods edit rows or add new ones |
| ID sets | `ItemID.Sets`, `NPCID.Sets`, … static arrays sized to vanilla counts | Sized from the registry at load; mods set flags for any ID |
| AI, item use, buffs, tile behaviour | Switches on `aiStyle` / `type` | One dispatch table per behaviour (vanilla's entries registered first); per-type hook lists for pre/post/instead |
| Player stats and damage types | Fixed fields (`meleeDamage`, `rangedCrit`, …) | Generic stat modifiers keyed by damage class (tModLoader added `DamageClass` for this); vanilla classes are registry entries |
| Tiles and walls | `TileObjectData`, `Main.tileSolid`-style arrays, `KillTile` / `TileFrame` switches | Arrays from the registry; drops, framing, placement and random update through dispatch |
| Recipes | `Recipe` list | Already a list; mods add/edit/remove entries after vanilla's are registered |
| Drops | `ItemDropDatabase` (rule objects) | Already rule-based; port as data, mods add/remove rules per NPC or globally |
| Shops | `Chest.SetupShop` switch | Shop table per NPC, entries with conditions |
| NPC spawning | `NPC.SpawnNPC` (one huge method) | A spawn pool: vanilla's rules as weighted entries with conditions; mods add entries or edit weights |
| Biomes, scene, music | `Player.UpdateBiomes`, `SceneMetrics`, `Main.UpdateAudio_DecideOnNewMusic` | Biome registry (detection, priority, music, backgrounds, water style); music picked by priority list |
| Bosses, invasions, events | Flags in `NPC` / `Main` and special cases | Event registry with start/stop/progress; downed flags keyed by name |
| World generation | `WorldGenerator` pass list (already a list) | Native port keeps the list; mods insert, remove, replace or reorder passes (requires step 15) |
| UI | `Main._gameInterfaceLayers` (already a list of `GameInterfaceLayer`), `UIState` screens | Layer list exposed (insert/replace/hide); screens and the main menu registrable |
| Player and entity drawing | `PlayerDrawLayers` (already a list), per-type draw code | Draw layer list exposed; pre/post/instead draw hooks per entity type |
| Skies, filters, shaders | `SkyManager`, `Filters`, `ArmorShaderDataSet` | Registries; mod shaders are GLSL/SPIR-V in the package |
| Assets | XNB by path | Path-based lookup with overrides: a mod can **replace** any vanilla texture, sound or font, or add new ones |
| Text | `LanguageManager` | Mod localization files; overrides of vanilla keys |
| Bestiary, Journey mode | `BestiaryDatabase`, `CreativePowerManager`, sacrifice `.tsv` | Registry entries for mod content |
| Tile entities, mounts, prefixes | ID-based classes | Registry entries with code |
| Input, configs, chat commands | Hard-coded | Keybind, config and command registries |
| Saves | `.wld` / `.plr` | Vanilla files stay loadable without mods; modded data in side files keyed by `mod:name` (never numeric IDs) |
| Multiplayer | `NetMessage` | Own netcode with mod list + content fingerprint in the handshake, ID map sync, and custom mod messages |

### Loader infrastructure

- **Load lifecycle**, in order: discover mods and sort by dependencies → register vanilla → each mod registers content
  → set static data → mods edit any entry (vanilla's included) → recipes and cross-content links → **freeze**. After
  the freeze IDs and tables never change during play, so the hot path reads plain arrays as it does now.
- **IDs:** vanilla keeps its numeric IDs; mod content gets IDs after them, assigned in a stable order. Saves and the
  network always use `mod:name`, mapped to numbers at load.
- **Hook cost:** hook lists are resolved per type at freeze. A type with no hooks pays one branch; vanilla speed is
  unchanged when no mod is loaded. WASM hooks are batched per type per tick, not called per entity, to keep the
  donor's measured per-call costs.
- **Ordering and conflicts:** hooks run in dependency then load order. Two mods replacing the same entry or system is
  reported at load (last one wins unless a mod declares the conflict).
- **Determinism:** hooks run in the serial phase where vanilla's code ran, so slot order and the shared RNG are kept
  (§4.4). Mod systems that run in parallel follow the scheduler's rules.
- **Errors:** a WASM mod that traps is disabled; a baked mod that panics stops the game with the mod named.
- **Tools:** a mod template crate, a `mods/` folder with an enable list, per-world mod list, a load report (what each
  mod changed), and the debug overlay listing active hooks and replaced systems.

### Rules the port follows now (mod-readiness)

The loader is built at §11 step 14, but layers 1–3 depend on how each module is ported. Every module ported from now
on follows these rules; finished modules are brought in line once (step 0b):

1. **No compile-time content counts.** Type tables and `*.Sets` are sized from the registry; range checks use the
   registry's count. Known places: `BUFF_ID_COUNT = 401` (`player/u2_body_b.rs`), `ITEM_ID_COUNT = 6196`
   (`player/u14_gate.rs`). Entity slot caps (200 NPCs, 1,000 projectiles) are different and stay vanilla (§4.4).
2. **Content data as tables, not code,** where vanilla sets plain fields (defaults, sets, recipes, drops, shops).
3. **One dispatch point per type-switched behaviour** (AI style, item use, buff effect, tile drop/frame/update),
   with vanilla's cases as the registered entries.
4. **Subsystems are named and separate.** Spawning, biome detection, music choice, UI layers, draw layers and
   generation passes stay distinct entry points that the scheduler or a table calls, so layer 3 can replace them.
   Do not inline them into each other.
5. **Every record has an extension slot** (an index into per-mod side storage): `PlayerRecord`, `ItemRecord`, NPC,
   projectile, tile entity, world.
6. **Changes to other entities go through ordered commands** (§4.2).
7. **Saves and the network use names for content**, with side files for modded data.

Rules 1–5 are cheap while a module is being ported and expensive afterwards.

### Donor design (built and measured there; kept)

- **One source, two backends.** Mods are written once against a small `modapi` crate (versioned, no engine
  internals). Built for `wasm32-unknown-unknown` they run sandboxed in **wasmtime**; built with a `static` feature
  they are **baked** into the engine binary (fat LTO, `target-cpu=native`). Both register the same system
  description into the same scheduler and can be mixed.
- **Boundary:** only the declared columns are copied into the guest and written ones copied back; mods **emit
  commands, never mutate**; plain `#[repr(C)]` data, no pointers/`usize`/`bool`/`String`; the only import is a log
  function (no WASI, files, sockets, threads or clock). Mods get a tick counter and a seeded RNG.
- **Limits:** one instance per worker, 64 MiB memory, epoch interruption with a 1 ms ticker and a per-call budget
  (the donor raised 2 ms to 20 ms for large legitimate systems); a trap, timeout or malformed output disables the
  system. Compiled modules cached as `.cwasm`.
- **Measured penalty:** WASM 1.7–2.9× baked at realistic sizes; all four test workloads stayed under the 1 ms per tick
  threshold at 10,000 entities (chase 0.26 ms, branchy 0.09, commands 0.42, light 0.004). Copy-in grows with total
  entities, so partial views are the next optimization.
- Baked and WASM results bit-identical over 600 ticks (no FMA; `+ - * /` and sqrt only).
- The donor only had layer-2-style systems over generic columns; layers 1, 3 and 4, the registry and the Terraria
  content model above are new work.

### Build order inside step 14

| Sub-step | Done when |
|---|---|
| 14a. Registry, load lifecycle, vanilla registered through it, name-keyed save side files | vanilla plays identically with an empty mod list; `mybase` hash unchanged |
| 14b. Layer 1 data editing | a test mod changes vanilla item stats, a recipe, a drop and a shop |
| 14c. Layer 2 content and hooks (baked) | a test mod adds an item, NPC, projectile, tile, buff; replaces one vanilla NPC's AI |
| 14d. Layer 3 replaceable systems + engine API | a test mod replaces spawning, music choice, a UI layer, a draw layer, a generation pass |
| 14e. Assets, localization, shaders, configs, keybinds | a test mod retextures vanilla items and adds a sky shader |
| 14f. Multiplayer (after step 13) | modded client and server agree on IDs; custom message round-trips |
| 14g. WASM backend for layers 1–2 | baked and WASM bit-identical on the test mods |

---

## 11. Order of work and gates

| Step | Depends on | Done when |
|---|---|---|
| 0. Finish the simulation modules (Player, Item/Recipe), following the mod-readiness rules (§10) | — | each module's roadmap closed; play tests pass |
| 0b. Mod-readiness pass over finished modules (NPC, projectile, finished Player units) | 0 | §10 rules 1–7 hold: no compile-time content counts; defaults as tables; dispatch points; named subsystems; extension slots |
| 1. Simulation interface (§3) | 0 | C# host runs on it; the gameplay test passes (`VALIDATION_RULES.md`) |
| 2. Spatial hash for projectile × NPC (§4.5) | projectiles, NPCs native (now) | candidate sets equal brute force; gameplay unchanged; collision time drops |
| 3. SDL3 window + Vulkan bootstrap + `Renderer` trait (§5, §6.1) | 1 | window, swapchain, validation-clean frame on Linux, then Windows and macOS |
| 4. Assets: XNB textures, fonts, atlas (§7) | 3 | world sheets load in the background with no frame over the spike budget |
| 5. World layers + framing from ported `TileFrame` (§6.2) | 1, 4 | frame comparison against vanilla at matched states (tiles, walls, liquid) |
| 6. Lighting (§6.5) | 5 | vanilla-algorithm compute passes frame comparison |
| 7. Entities, dust, backgrounds, shaders (§6.3) | 5 | frame comparison per category |
| 8. UI (§9) and audio (§8) | 3, 4 | feature parity checklist; play test |
| 9. Input layer on SDL (§5) | 3 | play tests drive the new client |
| 10a. **Retire FNA and the C# client** (drawing, UI, audio, input, content loading) | 5–9 | the native client plays the play-test scenarios |
| 10b. **Gameplay fully native** (plan 63's `Host` table): the remaining Player/NPC/projectile CALLs into managed methods, the services (queries and side effects), `Main.rand` round trips (native streams per phase), the native tile grid authoritative, the managed tick phases (time, gores, floating text, leashed entities) | 1, 10a | plan 63's `Host` table empty except network (13) and world generation (15); the gameplay test passes |
| 11. Simulation thread + triple buffer (§4.1) | 1, 10b | stall tests pass; hashes unchanged single-threaded |
| 12. Scheduler, command buffers, parallel phases (§4.2–4.4) | 11 | identical hashes at 1/2/8 workers for order-independent phases; tier C ranges recorded for the rest |
| 13. Netcode rewrite, own protocol (`NETCODE_AND_WORLDGEN_GUIDE.md`) | 11 | loss/reorder tests; multiplayer play test; C# `NetMessage` no longer used |
| 14. Mod loader (§10, sub-steps 14a–14g) | 0b, 12 (13 for 14f; 15 for generation passes) | every sub-step's test mod passes; vanilla unchanged with no mods |
| 15. World generation off the C# host, with pass hooks | 1; needed by 14's world generation hooks | faithful port; world hash equal per seed; a test mod inserts a pass |
| 15b. **No C# left** (user's goal, 2026-12-10: all the C# migrated to Rust). Whatever no earlier step owns: saving `.wld` / `.plr`, the dedicated server's loop and console, wiring, chat commands, achievements (local), the cloud and settings files, and the tests moved to the native build. The tools that run vanilla itself (probes, oracle) stay as an outside reference, not part of the game. Planned removal by this step (user, 2026-12-19; plan 72 "Doc corrections and planned items"): `host/`, `tools/build-host.sh`, the client arm of `Oracle.cs` and `Rust.cs`, and the three `*PlaytestProbe.cs` classes, once the probes are rebuilt from `pristine/` | 10b, 13, 15 | the game, the dedicated server and the native tests build and run with `server/` and `host/` removed; no C# in the shipped build. Steam/social (Workshop, lobbies, Steam Cloud) is not ported: not needed (user, 2026-12-10) |
| 1.0 release | 0–15b | the native client plays with and without the test mods |
| 16. Optimization experiments | 12 | `FUTURE_CHUNK_OPTIMIZATION_GUIDE.md` rules |
| Phase 11 look parity, Phase 12 behaviour parity | all | per the user's rule: finish first, parity later |

**Status (2026-12-05; steps 7 and 8 added 2026-12-13):**
- 0b is done: `plans/62-mod-readiness-audit.md`.
- 1 is done: `plans/63-simulation-interface.md`, including the deferred player effects (1d parts 5-8). Its "Open" list
  keeps what belongs to later steps (damage-pump hit visuals, native snapshot copies, moving phases native).
- 2 is done: `plans/64-gameplay-test-and-spatial-hash.md`. The candidates equal brute force and gameplay is unchanged.
  The speed-up is open until the grid is built once per tick (steps 10-12).
- The automated gameplay test exists (plan 64). The visual validation and the client play tests wait for the user's
  quiet machine.
- 3 is done on Linux: `plans/65-window-and-vulkan.md`. A window, swapchain rebuilds and validation-clean frames on
  Wayland and X11; a headless frame read back pixel by pixel. Windows and macOS wait for real hardware.
- 4 is done: `plans/66-assets.md`. All 16,005 XNB files decode; the 1,131 tile and wall sheets stream in 1.6 s with
  the worst frame 25-28 ms (budget 33.3 ms). Atlas pages are separate images, not an array texture (§6.4 changed by
  measurement; plan 66 has why).
- 5 is done except its gate: `plans/67-world-layers.md` (zoom 1-2× included). The framing port equals vanilla tile for tile on two
  worlds; walls, tiles and liquid draw from ported selection code at 60 fps, built on the CPU each frame (§6.2's GPU
  chunk buffers were not needed at vanilla's zoom range; plan 67 has the measurement). The frame comparison against
  vanilla's client waits for the user's quiet machine.
- 6 is done except its gate: `plans/68-lighting.md`. Vanilla's colour engine, the sky colours and the lit drawing are
  ported; vanilla's own engine, run headless, gives the same light map bit for bit (106,848 cells over seven areas of
  two worlds) and the same sky colours (1,044 times). The blur runs on GPU compute, bit-equal to the CPU reference;
  measured, the synchronous GPU blur costs about 0.8 ms per frame more than the CPU one; the user kept the GPU blur as
  the default (2026-12-05). The frame comparison against vanilla's client waits for the user's quiet machine.
- 7 is closed for headless checks (2026-12-10, leftovers L1-L4 done 2026-12-11): `plans/69-entities-dust-backgrounds-shaders.md`,
  "7g7 status" and the L1-L4 sections. NPCs 693/697 and projectiles 1114 draw equal to vanilla per call (1117 on the
  multiplayer probe); player, backgrounds, sky, weather, dust, gore, the shader passes and the per-frame light list
  are ported. Open: the sky filters that need zone and weather inputs, projectile 37017's filters, 9 unexplained light
  differences, tree tops and waterfalls, and the on-screen checks (the user's quiet machine).
- 8 is in progress (status 2026-12-13): `plans/70-ui-and-audio.md`. Done: 8a (UI and audio recorders), 8b1-8b5 (2D
  sprite layer, UI core, widgets, text and fonts, English localisation), 8c1 (in-world overlays), 8c2 (bars and HUD),
  8d1 part 0, 8d1a1 and 8d1a2 (item table, hotbar). Each port is compared per draw call against vanilla's recorded
  draws. Snapshot is at v45. The sim now has a per-player input channel (plan 70 decision 29), meant for 8d2's
  inventory actions. Paused by the user: the smart cursor's switch from the C# service to the Rust lookup (ported,
  equal to vanilla on 3,692 states). Nothing of step 8 is wired into the client window yet; the user looks at it once
  the native client plays (step 10a).
- Next: the rest of step 8 (8d1b1 on), then 9 (input; the smart cursor part is already ported in 8c1).

Validation from step 1 on follows `VALIDATION_RULES.md`: the same input gives the same gameplay and visuals, except for
the user's decisions and the announced engine-design differences. Oracle hashes are not a gate any more.

Rules that hold throughout:
- Every step behind a flag until it passes its gate; the old path stays runnable for comparison.
- Mechanical edits to the decompiled C# only through the rewriter; never hand-edit `server/` or `host/`.
- Never write the user's real saves; play tests use disposable copies and hash the originals.
- Record every behaviour change (RNG streams, snapshot reads, parallel order) as a named decision, never inside a
  performance step.

---

## 12. Measurements still needed

- **Our port's per-entity cost** vs vanilla's (~8 µs per NPC): time the native NPC and projectile updates in a play
  test against `PLAYTEST_MANAGED=1`. This decides how much the C# round trips cost and which services to make native
  first.
- **Vanilla's draw remainder** (draw total minus tiles/walls/liquid/dust): not broken down in the profiling report.
- **Vanilla's UI cost** with inventory, chests and map open.
- **Vanilla's server networking cost** with 4/16/64 simulated clients.
- **Vanilla's world generation time** per pass for a large world.
- **The harness `rng=` flake**: fix before using long runs as evidence.

## 13. Open decisions for the user

1. ~~UI~~ **Decided 2026-12-01:** port vanilla's UI to Vulkan on a 2D sprite layer, keeping its look; egui only for
   the debug overlay.
2. ~~Lighting~~ **Decided 2026-12-01:** vanilla's algorithm on GPU compute; no multithreaded CPU path; a
   single-threaded CPU copy only as the test reference. New lighting models are 2.0.
3. ~~Netcode~~ **Decided 2026-12-02:** the netcode is rewritten with our own protocol, because of the multithreaded
   engine (network threads, parallel per-client encoding from the tick snapshot) and the in-engine mod system (mod
   list and content fingerprint in the handshake, name-to-ID sync, custom mod messages). Retail Terraria clients and
   tools such as TShock will not be able to join; accepted. Design in `NETCODE_AND_WORLDGEN_GUIDE.md` Part 1.
4. ~~Parallel behaviour~~ **Decided 2026-12-01:** 1.0 keeps vanilla's entity caps and serial AI; only
   order-independent work runs in parallel. Raised caps and parallel AI are a possible 2.0 change.
5. ~~Mod API scope~~ **Decided 2026-12-01:** 1.0 includes modding that can change the whole game, as tModLoader
   does (four layers: data, hooks, replaceable systems, engine patches; vanilla registered like a mod). Baked Rust
   mods are the primary backend, WASM secondary. Existing tModLoader mods do not need to work. The loader is built at
   step 14; the port follows the mod-readiness rules (§10) from now on.
6. ~~Platforms~~ **Decided 2026-12-01:** develop and test on Linux; Windows and macOS (MoltenVK) are tested on real
   hardware later. Keep the portability rules of §6.1 from the start so that testing is cheap when it comes.
7. **Heavy-mod performance, decided 2026-12-21** (the user's goal: vanilla already runs well on low to mid range machines; the
   problem is heavy content mods such as Calamity or Fargo's, where frame rate and performance drop badly):
   - **Entity AI under heavy mod load (decision 4 stands for now):** tested directly once the simulation thread and the
     parallel phases are integrated (steps 11-12), with a heavy-mod-like load (many projectiles and NPCs, bullet-hell boss
     scenes, the "x10 entities" scenes of §2). Whether mod entity types may opt into parallel AI is decided from those
     measurements.
   - **Mod drawing:** mods submit batched draw commands (sprite, blend mode, shader, layer) into the instanced pipelines of
     §6.3; a slower immediate path exists for custom render targets and full-screen shaders, measured and reported per mod.
   - **Mod particles:** the shared pooled, parallel, instanced particle system (dust and gore) is extensible: mods register
     their own particle types (update rule, texture, blend mode) in the shared pool instead of keeping their own lists.
   - **Mod backend (revises decision 5's order):** mods run in WASM by default; the user may choose to compile a mod natively
     (baked). To be checked by measurement at step 14: whether baking gives a real speed gain over WASM for a heavy mod,
     including the cost of loading a separate runtime into the build. Hook dispatch stays as in §10 (hook lists per type at
     freeze, WASM hooks batched per type per tick).
8. **tModLoader mods, decided 2026-12-21:** tModLoader mods cannot run on this engine (C#/.NET against vanilla's classes,
   MonoMod IL edits and detours, immediate `SpriteBatch` drawing); to be usable they must be migrated. Not by a runtime layer
   (per-call record copies, the .NET runtime and its collector, serial access, detours impossible), but by a **source
   translator**, a semi-automatic C#-to-Rust tool (Roslyn front end, output against `modapi`, reviewed by hand; IL edits mapped
   to replaceable systems or engine patches by hand; each migrated mod compared against tModLoader). It is a **separate
   project** that depends only on the versioned `modapi` crate. It starts **after step 14 (the mod loader) is done and WASM and
   baked mods are tested**. Until then: keep `modapi` close to tModLoader's shape (classes, hook names and order) so the
   translation stays mechanical. Licences: each translated mod keeps its own; sharing a translation needs the authors' consent. Tool shape (2026-12-21): the translator is a **C# project** (Roslyn gives the full semantic model; `tools/rewriter` already uses it) that emits a **Rust source crate** depending on `modapi`, not WASM directly; `cargo` then builds that crate for `wasm32-unknown-unknown` (the default) or with the `static` feature (baked), so one reviewed source serves both backends. Agent-friendly by design (user, 2026-12-21): the tool does the bulk deterministically and leaves judgment to an agent, through machine-readable output: `TODO` markers with source spans and a reason code per untranslated construct; a per-mod report (coverage, API use, optional dependencies such as `ModLoader.TryGetMod` and `Mod.Call`); and a **cross-mod overlap report** (two or more mods touching the same vanilla method by IL edit or detour, replacing the same entry or system, or hooking the same entity type with replace semantics), which the loader's own load-time conflict report (§10) checks again. The agent judges whether an overlap really breaks, and what fixes it: hook order, a compatibility patch, or marking the pair incompatible. The overlap check goes past detection (user, 2026-12-21): per overlap the tool logs **what each mod reads and writes** there (static read/write sets over fields, entries, data tables and the RNG stream, in hook and load order) and a generated description of the likely break ("A writes `npc.damage` in `PostAI`, B overwrites it later in load order: A's change is lost"; "both edit the same branch of vanilla method M"); and a **runtime check** runs a scripted scene with each mod alone and with both together, and diffs the results (the same capture-and-compare harness as the port). The log is the evidence; the user or the agent decides whether the interaction is a real break or intended, and which fix is right. Limits: static sets are approximate where code uses reflection, `dynamic` or shared references; those overlaps are flagged "needs runtime check". **Mod-set validation before the game opens (user, 2026-12-21; a loader feature for step 14, used by the translator too):** the
   user should never have to launch the game to learn that a mod set is broken (a failing of tModLoader and most loaders). When
   the mod list or any mod version changes, the launcher runs the set **headless** (the simulation without a window, like the
   oracle and census runs) and only then offers Play. Two tiers: (1) always, quick: load in dependency order, the registry and
   conflict report, missing or wrong-version dependencies, a WASM trap or baked panic during load and freeze, then a smoke pass
   that spawns every modded NPC and projectile, uses every modded item, and ticks briefly; (2) a deep pass (in the background or
   on demand): scripted scenes with each mod alone and the set together, diffed, plus each mod's tick cost against a budget (the
   heavy-mod performance goal, decision 7). The result is a compatibility report in the mod menu (ok, warning with the logged
   reason, broken with the failing mod and scene) and is cached by the set's content fingerprint (the same one the netcode
   handshake uses), so it reruns only when the set changes. It proves only what its scenes reach; the report says what was
   exercised. **In the translator's integration flow too (user, 2026-12-21):** a translated mod is not done until it passes the same
   validation, run by the translator project through the same headless engine: translate → hand or agent fixes for the `TODO`
   markers → build (WASM and baked) → **headless equivalence run, the mod alone** (the same scripted scenes on a tModLoader
   dedicated server with the original mod and on the engine headless with the translation, the world state diffed tick by
   tick; both keep vanilla's single random stream, so draws line up; a pass means the translation behaves as the original,
   before any other mod is involved; it covers the simulation; drawing, dust and other client-only code need a client capture
   pair) → quick tier → deep tier against the other mods of the target set (overlaps, cost) → the report and the overlap log
   feed the next fix. The translator calls the
   engine's validation; it does not keep a copy of it.
