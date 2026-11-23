# Future resident-world chunk optimization guide

## Status and decision

This document describes a **future optimization**, not current migration work. Do not begin it while
Projectile, NPC, Player, WorldGen, wiring, saving, networking, or rendering still depend on temporary
C#/Rust ownership boundaries.

The target game has fixed Terraria-sized worlds. The complete world remains resident in memory after
loading. This guide does **not** propose infinite worlds, procedural expansion, disk-backed world
streaming, or unloading distant chunks.

The intended progression is:

1. Organize the resident tile grid into addressable chunks.
2. Track active, visible, and dirty chunks.
3. Skip work for chunks that have no relevant activity.
4. Cache unchanged render data and upload only changed regions.
5. Consider cold-chunk compression only if measurements show that tile memory is a real problem.

Chunking is the foundation. Activity tracking primarily saves CPU time, visibility and render caching
save CPU/GPU work, and compression primarily saves RAM. These are separate optimizations and must be
measured separately.

## Goals

- Preserve fixed-size worlds and normal Terraria world semantics.
- Keep any tile address available synchronously; no gameplay query may wait for disk I/O.
- Avoid scanning dormant world regions simply to discover that no work is required.
- Avoid rebuilding or uploading unchanged visible geometry.
- Give simulation, lighting, liquids, rendering, saving, and networking a common chunk identity.
- Improve performance without introducing visible activation boundaries or frame-time spikes.
- Retain deterministic results at every supported worker count.
- Make every optimization independently switchable for A/B measurements and rollback.

## Non-goals

- Infinite or continuously generated worlds.
- Disk streaming or eviction of world chunks.
- Changing Terraria's tile behavior to make parallelism easier.
- Simplifying distant gameplay state.
- Reducing visual detail as a first implementation.
- Compressing active chunks.
- Introducing chunk locks around individual tile accesses.
- Treating lower RAM use as proof of higher frame rate.

## Terminology

| Term | Meaning |
|---|---|
| Resident world | Every tile is available in memory after world load. |
| Chunk | A fixed rectangular group of tiles used for indexing, activity, dirty state, and rendering. |
| Active chunk | A chunk with simulation work scheduled for a specific reason. |
| Visible chunk | A chunk intersecting the camera's visible tile range plus an explicit margin. |
| Dirty chunk | A chunk whose derived data must be rebuilt or uploaded. |
| Hot chunk | Expanded tile data used directly by active gameplay. |
| Cold chunk | Optional compressed in-memory data for a long-inactive chunk. |
| Streaming | Loading and unloading chunks from disk during play. It is outside this plan. |
| LOD | A lower-detail visual representation. Ordinary chunk activity is not LOD. |

## Required prerequisites

Do not implement this guide until all of the following are true:

- Rust owns the authoritative tile grid without per-property or per-tile ABI calls.
- Production gameplay does not run both C# and Rust copies of a hot path.
- Projectile, NPC, Player, WorldGen, liquids, wiring, saving, and networking have documented tile-access
  boundaries.
- The renderer consumes stable Rust snapshots or tile-change journals.
- A deterministic recorded-input benchmark can run headlessly for a fixed number of ticks.
- CPU scopes, GPU timestamps, allocation counters, and memory measurements can be recorded together.
- Correctness can be checked with per-tick state hashes and fixed-scene image comparisons.

If these conditions are not met, profiling will mostly measure migration bridges and duplicated work,
not the value of chunking.

## Baseline tile representation

Start with the entire world resident and expanded. Chunking should initially be metadata over the existing
tile allocation, not a new storage format.

```text
WorldTiles
├── width, height
├── expanded tile records for every coordinate
└── ChunkMeta[]
    ├── bounds
    ├── activity reasons
    ├── dirty flags and dirty rectangle
    ├── last-active tick
    ├── content generation
    └── render generation last uploaded
```

A tile coordinate maps to a chunk without allocation:

```text
chunk_x = tile_x / CHUNK_WIDTH
chunk_y = tile_y / CHUNK_HEIGHT
local_x = tile_x % CHUNK_WIDTH
local_y = tile_y % CHUNK_HEIGHT
```

Benchmark at least `32×32` and `64×64` tiles. Smaller chunks improve culling and dirty precision but
increase metadata, scheduling, and draw overhead. Larger chunks reduce overhead but rebuild more unchanged
data. Do not select a size by intuition alone.

## Chunk metadata

The simulation thread should own ordinary metadata writes. Do not use atomics merely because workers exist;
workers should produce ordered results that the owner commits.

Recommended logical metadata:

```rust
struct ChunkMeta {
    active_reasons: ActiveReasons,
    dirty: DirtyFlags,
    dirty_bounds: Option<LocalRect>,
    last_active_tick: u64,
    tile_generation: u64,
    render_generation: u64,
}
```

Recommended activity reasons include:

- active liquid cells;
- wiring or mechanical work;
- tile framing or growth work;
- nearby-player environmental work;
- WorldGen mutation;
- entity or projectile tile interaction;
- scheduled random-tile work;
- save or network change collection.

Recommended dirty flags include:

- tile framing;
- walls;
- foreground tiles;
- liquids;
- lighting inputs;
- collision acceleration data;
- minimap;
- save data;
- network data.

One mutation may set several flags. Centralize this mapping so a caller cannot update a tile while forgetting
to invalidate one of its consumers.

## Activation and deactivation rules

Chunks must wake because of concrete work, not merely because they are visible. Rendering visibility and
simulation activity are independent.

A chunk becomes active when:

- work is enqueued inside it;
- a neighbor operation can cross into it;
- a player-local system explicitly requires it;
- WorldGen, wiring, liquid, or entity commands target it;
- a scheduled rule requires examining it.

Use halos for algorithms that read neighboring tiles. If a system reads three tiles beyond its write region,
its job receives at least a three-tile read halo. Workers may read the halo but write only their assigned
interior or emit commands for ordered application.

Do not deactivate a chunk immediately when the last operation finishes. Use a short inactivity delay to avoid
thrashing at camera, liquid, or mechanism boundaries. The delay is a performance parameter and must not alter
gameplay results.

Random tile updates require special care. If the original behavior samples coordinates globally, retain that
sampling. A sampled dormant chunk can be read directly because the world remains resident; it does not justify
scanning every dormant chunk.

## Simulation optimization

Chunking saves simulation CPU only when a system currently scans regions that can be skipped. Systems already
using sparse queues, such as active liquids, should keep those queues. Wrapping a sparse algorithm in a chunk
loop can make it slower.

For each system, document:

1. Its current iteration source: all tiles, visible tiles, entities, active queue, timer, or event.
2. The reason a chunk must be considered.
3. Its read halo and write region.
4. How cross-chunk work is enqueued.
5. Its deterministic ordering requirements.
6. The minimum amount of work that justifies a worker job.

Parallel workers should calculate independent results or command buffers. Mutations with observable ordering
must be committed in a stable order. A safe general pattern is:

```text
simulation owner creates ordered chunk jobs
        ↓
workers read immutable state and calculate results
        ↓
results sorted by system, chunk, tile, and local operation order
        ↓
simulation owner commits mutations
```

Do not create one worker task per small chunk. Group adjacent chunks until the measured job duration is large
enough to amortize scheduler overhead.

## Renderer optimization

The renderer should operate on visible and dirty chunks rather than walking every world tile each frame.

For every camera frame:

1. Convert the camera rectangle to a tile range.
2. Expand it by the required animation, lighting, and edge margin.
3. Derive a stable list of visible chunks.
4. Rebuild only chunks whose relevant generation changed.
5. Upload only changed ranges.
6. Draw visible cached chunks.

Keep simulation and GPU representations separate. The GPU may use compact instance records even when the CPU
uses expanded tile records. Candidate GPU records include tile ID, frame, paint, slope, wall, liquid, and local
position, packed only as tightly as profiling justifies.

Measure these alternatives rather than assuming one is best:

- one buffer allocation per chunk versus suballocation from a large arena;
- one draw per visible chunk versus indirect multi-draw;
- rebuilding a complete dirty chunk versus updating its dirty rectangle;
- CPU-generated instances versus GPU expansion from compact tile records;
- CPU lighting uploads versus compute-shader lighting.

Off-screen culling, dirty-buffer caching, and compact GPU data are useful without cold CPU compression.

## Optional cold-chunk compression

Compression is a later, separately accepted phase. Implement it only if profiling shows that resident tile
memory is materially constraining the supported machines or world sizes.

Candidate formats:

- uniform chunk plus sparse exceptions;
- per-chunk palette with bit-packed indices;
- run-length encoding for repeated rows or columns;
- separate sparse streams for uncommon paint, wire, actuator, slope, and liquid fields;
- a hybrid encoder choosing the smallest representation per chunk.

Required properties:

- exact lossless round trip for every tile field;
- deterministic encoded bytes;
- bounded decode time;
- no compression of chunks with active simulation;
- background encoding from an immutable snapshot;
- generation check before committing encoded output;
- cancellation when the source chunk changes;
- no disk dependency;
- immediate safe fallback to the expanded representation.

Cold storage will normally reduce RAM, not GPU work. It may improve cache pressure, but it can also add CPU
cost and wake-up spikes. Do not enable it by default unless its own acceptance gates pass.

## Concurrency rules

- The simulation owner is the only authority that changes chunk state.
- Workers never retain raw tile pointers beyond their job lifetime.
- Renderer snapshots are immutable once published.
- Tile mutations produce ordered change records with chunk and generation identity.
- A background compression result commits only if its source generation still matches.
- Cross-chunk effects are commands, not direct writes into another worker's region.
- No gameplay result may depend on worker completion order.
- Thread-count determinism must be tested at `1`, `2`, and the target maximum worker count.
- Shutdown must cancel or join every chunk, renderer, and compression job.

## Instrumentation required before optimization

Add instrumentation without changing behavior. At minimum, record:

### CPU

- complete simulation tick mean, median, p95, p99, and maximum;
- time per gameplay system;
- render-thread CPU preparation time;
- chunk scheduling and command-merge time;
- tile iteration count per system;
- active, visible, dirty, rebuilt, and uploaded chunk counts;
- worker utilization and job duration distribution;
- compression/decompression time and wake count, if enabled.

### GPU

- GPU frame time using timestamp queries;
- wall, tile, liquid, lighting, entity, particle, and UI pass times;
- draw and dispatch counts;
- bytes uploaded per frame;
- number of chunk buffers or arena ranges rebuilt;
- VRAM used by tile and lighting data.

### Memory

- tile-grid logical bytes;
- tile-grid allocated bytes;
- chunk metadata bytes;
- cached CPU render data;
- GPU tile buffers;
- process resident set size and peak resident set size;
- cold compression ratio and temporary encoding memory.

### Responsiveness and correctness

- input-to-visible-response latency;
- world-load and first-playable-frame time;
- per-tick deterministic state hash;
- fixed-camera screenshot hashes or image comparisons;
- missing or stale chunk-update counters;
- queue backlog high-water marks.

## Benchmark scenarios

Use deterministic recorded input and fixed seeds. Include at least the following scenarios:

| Scenario | Purpose |
|---|---|
| Idle enclosed room | Measures framework overhead when almost nothing changes. |
| Normal exploration | Representative camera movement, entities, lighting, and ordinary tile visibility changes. |
| Fast horizontal traversal | Stresses visible-set changes, chunk rebuilds, and uploads. |
| Fast vertical traversal | Stresses layer/biome changes and chunk-boundary behavior. |
| Maximum zoom-out | Maximizes visible chunks and tile rendering pressure. |
| Dense construction and mining | Produces frequent small dirty regions and framing work. |
| Explosives | Produces large bursts of tile mutations across chunk boundaries. |
| Liquid laboratory | Exercises persistent active cells and cross-boundary liquid propagation. |
| Long wiring activation | Exercises ordered work spanning many chunks. |
| Entity/projectile stress | Separates tile optimization gains from entity-system costs. |
| Large standard world, distant idle regions | Measures whether dormant regions truly cost nearly zero CPU. |
| Multiplayer players far apart | Validates multiple active and visible regions without world streaming. |

Run both ordinary Terraria-scale content and a deliberately stressful but fixed-size world. Do not use an
infinite-world workload to justify this work.

## Reproducible performance protocol

Future implementation should add a launcher such as `tools/run-chunk-bench.sh` and place ignored evidence in
`reports/chunk-bench-YYYYMMDD-HHMMSS/`. The script must support a feature toggle so baseline and candidate can
be built from the same source revision.

For every comparison:

1. Use a release build with identical compiler options.
2. Record the commit, feature flags, CPU, GPU, driver, OS, resolution, zoom, worker count, and world hash.
3. Disable vsync and external frame limiting for throughput tests; run a separate normal-vsync test for frame
   pacing.
4. Close unrelated heavy applications and confirm that no previous game or server process survives.
5. Use the same disposable save and restore it before every arm.
6. Warm up for at least 10 seconds or 600 ticks before measuring.
7. Measure at least 60 seconds or 3,600 ticks per arm.
8. Alternate baseline and candidate order to reduce temperature and background-load bias.
9. Run at least five paired repetitions; use more when the difference is close to the noise floor.
10. Preserve raw per-frame and per-tick samples, not only averages.
11. Report medians across paired runs plus p95/p99 frame and tick times.
12. Compare state hashes, final world hashes, screenshots, and save hashes before accepting performance data.

Measure one optimization at a time:

```text
A: resident grid, no chunk skipping, current renderer
B: chunk metadata only
C: B + active simulation filtering
D: C + visible-chunk render caching
E: D + dirty-rectangle uploads
F: E + optional cold compression
```

This prevents a memory improvement from being incorrectly credited as a GPU improvement or a renderer change
from hiding simulation overhead.

## Acceptance gates

Exact thresholds may be adjusted before implementation, but never after seeing a disappointing result without
recording the original outcome. Recommended initial gates follow.

### Metadata-only foundation

- Per-tick state hashes and final world hashes are identical.
- No missing tile, liquid, lighting, wiring, save, or network invalidations.
- Normal-scene simulation median and p99 do not regress by more than 3%.
- Peak resident memory does not grow by more than the documented metadata budget.

### Active-chunk simulation

- Every correctness and determinism test passes at 1, 2, and maximum worker count.
- Dormant-region tile visits fall by at least 90% in the distant-idle scenario.
- The targeted system's CPU time improves by at least 15% in a scenario where it was previously significant.
- Complete normal-scene simulation improves measurably or remains within 3% while enabling a demonstrated
  stress-scene gain.
- Activation and boundary transitions create no p99 spike above the baseline by more than 5%.

### Visible/dirty render chunks

- Fixed-scene output matches the approved image reference.
- Unchanged-camera tile uploads approach zero after warm-up.
- Tile preparation or tile-pass CPU time improves by at least 20% in the normal and zoomed-out scenarios.
- GPU frame time does not regress by more than 3%.
- Frame-time p99 improves, or at minimum stays within 3% while upload bytes and CPU preparation fall materially.

### Cold compression

- Every tile field survives encode/decode and save/reload exactly.
- Tile-grid allocated memory falls by at least 25% on representative worlds.
- Normal gameplay simulation and render p99 regress by no more than 3%.
- A foreground decode does not create a frame or tick over the established hitch budget.
- Background compression uses bounded memory and cannot accumulate an unbounded queue.
- If these gates fail, leave compression disabled or remove it. Chunk activation and rendering do not depend on it.

An optimization that only improves a synthetic case while materially harming normal play is not accepted.
Likewise, a change that reduces RAM but does not solve an actual memory constraint should remain optional.

## Correctness test matrix

Tests must cover:

- every tile field at chunk corners and world boundaries;
- negative and invalid coordinates at public interfaces;
- mutations on all four sides of a chunk boundary;
- liquids entering, leaving, and remaining active across chunks;
- wire paths and mechanisms spanning multiple chunks;
- slopes, platforms, actuators, paint, walls, and tile entities;
- explosions and WorldGen edits crossing several chunks;
- camera movement and zoom with no stale or missing geometry;
- lighting changes on a neighboring chunk;
- save, reload, and network replication of dirty chunks;
- multiple distant players creating disjoint active regions;
- deterministic results at different worker counts;
- shutdown while jobs are queued;
- optional compression cancellation after a concurrent generation change;
- long soak runs that repeatedly activate and deactivate the same boundaries.

Use mutation tests for invalidation: intentionally omit each dirty flag once and confirm an automated test or
visual comparison fails. A dirty system without tests for forgotten invalidation is not reliable.

## Broader v1.2 optimization experiments

Chunking should be one part of a measured post-migration optimization release, not an isolated rewrite. The
following candidates may be integrated after native gameplay ownership is complete. Every candidate starts
behind its own runtime or build-time feature flag, is tested independently, and is removed or left disabled if
it does not improve representative play.

| Candidate | Intended benefit | Principal risk | Minimum evidence for promotion |
|---|---|---|---|
| Dedicated simulation thread and triple-buffered render snapshots | Decouple frame pacing from the fixed simulation tick | Snapshot bandwidth, input latency, shutdown races | Better p95/p99 frame pacing with unchanged tick results and no input-latency regression |
| Deterministic dependency-aware worker scheduler | Scale large independent systems across cores | Dispatch overhead and incorrect read/write declarations | Faster measured heavy systems at 2/4/8 workers, identical hashes at every worker count, serial fast path remains faster for small loads |
| Ordered per-worker command buffers | Allow parallel decisions without shared mutation | Merge cost, delayed effects, ordering mistakes | Identical ordered command tapes and lower wall time in command-producing stress scenarios |
| Spatial entity index | Replace projectile/NPC and nearby-entity all-pairs searches | Missed large or boundary-crossing entities | Exact equality with brute force on generated and gameplay corpora, with material collision-time reduction |
| Sparse active-slot lists | Avoid visiting inactive Projectile, NPC, item, particle, and tile-entity slots | Stale membership after spawn, transform, or destruction | Active-set census equals full-slot census every tick and iteration cost falls in sparse scenes |
| Hot/cold component separation | Improve cache locality for frequently updated entity fields | Synchronization complexity and additional indirection | Lower cache misses and system time without increasing total state-copy cost |
| Delta snapshots and change journals | Avoid copying complete entity and tile state every tick | Lost updates and renderer divergence | Snapshot bytes fall materially, forced full snapshots reconcile exactly, and no stale presentation state appears in soak tests |
| Incremental or compute-shader lighting | Reduce visible-area CPU work and update only affected regions | Boundary artifacts, propagation lag, GPU stalls | Fixed-scene image tolerance passes, dirty-region tests pass, and CPU/GPU frame time improves in lit scenes |
| GPU-driven tile, wall, and liquid rendering | Remove per-tile CPU sprite preparation | Buffer lifetime, atlas, shader, and synchronization errors | Large reduction in tile-render CPU time and upload traffic with approved screenshot parity |
| Persistent upload arenas and indirect drawing | Reduce allocation, mapping, and draw submission overhead | Fragmentation and synchronization mistakes | Fewer allocations/draw calls and better render-thread time without worse GPU time or memory growth |
| Reusable tick/frame arenas | Remove transient heap allocations | Retained peak capacity and accidental lifetime extension | Near-zero steady-state allocations and bounded memory in long sessions |
| Faster deterministic command merging | Reduce sorting overhead for effect-heavy systems | Incorrect ordering under mixed systems/jobs | Byte-identical command order and lower merge time in worst-case command workloads |
| Background asset decoding and save preparation | Remove loading and save stalls from the simulation thread | Unbounded queues, incomplete shutdown, false save completion | Lower hitch times, bounded queues, durable-save tests, and clean cancellation on exit |
| Network delta batching and interest indexing | Reduce serialization and packet volume | Missing updates and excessive latency | Packet replay equality, loss/reorder recovery, lower bytes per tick, and no increased correction rate |
| SIMD, LTO, and profile-guided optimization | Improve mature hot loops after architecture stabilizes | Platform-specific regressions and misleading synthetic gains | Repeatable whole-game improvement across supported CPUs with no correctness changes |

### Architecture integration rules

The earlier `terraria-port-engine` is a useful experimental donor for the simulation thread, triple buffer,
dependency scheduler, ordered command buffers, spatial grid, Vulkan paths, and benchmark structure. Reuse is
not automatic acceptance. Each part must be integrated behind an isolated flag and measured against the
completed native game.

The first implementation should preserve gameplay outcomes. An optimization that intentionally changes AI,
RNG, liquids, wiring, spawn timing, or entity ordering belongs in a separately named gameplay-change proposal,
with new reference behavior and multiplayer compatibility rules. It must not be hidden inside a performance
checkpoint.

Do not parallelize a system merely because it has a chunk or entity loop. First measure its serial cost and
minimum profitable job size. The scheduler must retain a serial path for ordinary workloads below that size.

### Experiment isolation

Assign one independent feature flag and one report section to each candidate. Suggested flags are descriptive
rather than versioned, for example:

```text
OPT_SIM_THREAD
OPT_PARALLEL_SCHEDULER
OPT_SPATIAL_INDEX
OPT_SPARSE_ACTIVE_LISTS
OPT_DELTA_SNAPSHOTS
OPT_INCREMENTAL_LIGHTING
OPT_GPU_TILE_PATH
OPT_COLD_CHUNKS
```

The exact public names may change during implementation, but the independence requirement may not. A test
launcher must be able to run the baseline, one candidate, and accepted candidates together. This exposes both
the candidate's isolated value and interactions such as a delta snapshot helping the renderer while hurting the
simulation thread.

For every experiment, record:

- the hypothesis and subsystem bottleneck it addresses;
- the baseline profile proving that bottleneck exists;
- affected state ownership and thread boundaries;
- the feature flag and fallback path;
- correctness, performance, memory, and latency results;
- normal-play results separately from stress results;
- whether gains remain when combined with already accepted optimizations;
- a final decision: accepted, accepted but optional, deferred, or rejected.

### Intensive validation matrix

Every candidate must pass all applicable layers below. Passing only a microbenchmark is insufficient.

#### 1. Unit and property tests

- Exercise empty, minimum, typical, maximum, and invalid inputs.
- Compare optimized searches and transforms against a simple reference implementation.
- Randomly generate boundary-heavy tiles and entity layouts with reproducible seeds.
- Test capacity retry and transactional failure without partial output.
- Verify packed layouts, generation counters, and integer/float boundary behavior.

#### 2. Differential simulation

- Run baseline and candidate from identical snapshots and recorded inputs.
- Compare every changed entity, tile, queue, RNG stream, command, and external effect per tick.
- Run at least 600-tick focused tests and a 36,000-tick extended deterministic test.
- Repeat at worker counts `1`, `2`, `4`, and the machine maximum where parallel work applies.
- Report the first mismatch and total mismatches without resynchronizing the two runs.

#### 3. Render and visual validation

- Capture fixed cameras for surface, underground, liquids, weather, particles, UI, and maximum zoom-out.
- Compare exact pixels where possible and use a predeclared tolerance only for intentional floating-point or
  temporal rendering differences.
- Record CPU preparation time, GPU timestamps, upload bytes, draw/dispatch counts, and VRAM.
- Exercise camera movement across chunk boundaries and rapid zoom changes.

#### 4. Stress and adversarial scenarios

- Maximum supported active NPC, projectile, item, dust, gore, and tile-entity counts.
- Large explosions and construction bursts spanning many chunks.
- Long wires, repeated actuators, pumps, and liquid interactions crossing boundaries.
- Multiple distant multiplayer players with independent active regions.
- Slow renderer, slow storage, delayed network, and temporarily saturated worker-pool conditions.
- Queue-capacity exhaustion, allocation failure simulation where supported, and cancellation during shutdown.

#### 5. Soak and lifecycle tests

- Minimum eight-hour automated mixed-gameplay soak for an individual accepted candidate.
- Twenty-four-hour combined soak before the v1.2 release candidate.
- Repeated world load, play, save, unload, and reload cycles.
- Repeated fullscreen/window changes, device recreation where supported, and renderer restart tests.
- Confirm bounded RSS, VRAM, queue depths, cached chunk counts, handles, threads, and file descriptors.
- Confirm no worker, audio, asset, save, network, client, or server process survives normal shutdown.

#### 6. Save and multiplayer compatibility

- Hash normal saves before and after disposable tests.
- Save with each candidate enabled, reload with it disabled, and perform the reverse direction.
- Compare semantic world and entity state after reload, not only compressed file bytes.
- Replay network recordings with loss, duplication, reordering, and reconnects.
- Require server authority and client prediction/reconciliation to remain bounded and deterministic where
  applicable.

#### 7. Hardware and driver coverage

- Establish exhaustive results first on the primary Linux development system.
- Before release, run at least a low-core-count CPU, a many-core CPU, an integrated GPU, and a discrete GPU.
- Record Vulkan device, driver, feature set, compiler, worker count, resolution, and power mode.
- A candidate may be automatically disabled on hardware where its measured threshold or required Vulkan
  capability is absent.

### Performance statistics and noise control

Use the paired protocol already defined in this guide. In addition:

- Store raw frame, tick, system, GPU-pass, allocation, and queue-depth samples.
- Report median, p95, p99, maximum, and median absolute deviation, not FPS alone.
- Alternate baseline/candidate order and include cooldown when thermal throttling is possible.
- Reject a claimed improvement smaller than the measured run-to-run noise.
- Investigate outliers rather than deleting them; report results both with and without a documented external
  disturbance when necessary.
- Separate throughput, frame pacing, memory, loading, and input-latency conclusions.
- Re-run accepted candidates together because independent gains are not necessarily additive.

### Promotion and rejection policy

A candidate can enter the default v1.2 configuration only when:

- all correctness suites pass with no unexplained divergence;
- normal-play p95 and p99 do not regress beyond the predeclared 3% tolerance;
- it improves a measured bottleneck by at least 10%, or provides a separately justified capacity/memory gain;
- the gain exceeds measurement noise on more than one relevant hardware class;
- queues and memory remain bounded during the combined soak;
- save and multiplayer compatibility tests pass;
- disabling the feature provides a tested fallback when hardware capabilities vary.

Reject or keep a candidate optional when it improves only a contrived benchmark, increases normal-play hitching,
creates unexplained behavioral differences, requires unbounded buffering, or adds maintenance cost without a
measurable user-facing or capacity benefit. Preserve rejected reports so the same idea is not repeatedly
reimplemented without new evidence.

## Suggested v1.2 experiment order

Run experiments in dependency and expected-payoff order:

1. Instrumentation, reproducible scenarios, allocation counters, and baseline reports.
2. Remove remaining bridge, duplicate execution, and complete-state copy overhead from production.
3. Resident chunk metadata and centralized dirty tracking.
4. Visible/dirty Vulkan tile, wall, and liquid caching.
5. Spatial entity index with brute-force differential reference.
6. Sparse active-slot lists and hot/cold component measurements.
7. Incremental lighting and GPU compute comparison.
8. Delta render snapshots and change journals.
9. Dedicated simulation thread and triple buffering.
10. Adaptive dependency-aware worker scheduling and ordered command buffers.
11. Allocation arenas, command-merge improvements, background asset/save work, and network batching.
12. Optional cold-chunk compression decision based on the final measured memory footprint.
13. LTO, PGO, and SIMD only after profiles from the integrated architecture are stable.

Each numbered item receives its own baseline/candidate report and can be stopped without blocking later,
independent experiments. Perform a combined regression and soak checkpoint after items 4, 7, 10, and 13.

## Implementation checkpoints

### CHUNK-0 — Instrumentation and baseline

- Add the metrics and deterministic scenarios.
- Record baseline reports for current normal and stress workloads.
- Do not change storage or scheduling.

### CHUNK-1 — Resident chunk metadata

- Add coordinate mapping, metadata, generations, and centralized invalidation.
- Keep the existing tile records fully expanded.
- Verify zero meaningful performance regression.

### CHUNK-2 — Activity indexes

- Route existing sparse work queues through chunk identities where useful.
- Remove demonstrably redundant region scans.
- Keep semantically global sampling global.

### CHUNK-3 — Visible and dirty render caching

- Build stable visible-chunk lists.
- Cache derived tile/wall/liquid data.
- Upload only changed chunks or dirty ranges.

### CHUNK-4 — Coarse parallel jobs

- Parallelize only measured heavy, independent work.
- Preserve ordered commits and thread-count determinism.
- Retain serial fast paths for small workloads.

### CHUNK-5 — Compression decision

- Measure real tile memory pressure after the preceding improvements.
- If there is no supported-hardware memory problem, close this checkpoint as **not needed**.
- Otherwise prototype at least two lossless formats and accept one only through the compression gates.

There is deliberately no world-streaming checkpoint.

## Rollout and rollback

Introduce separate temporary flags for metadata, activity filtering, render caching, parallel chunk jobs, and
compression. Keep the previous path available until each checkpoint passes its correctness, performance, soak,
and save/reload gates.

Reports must distinguish:

- correctness failure;
- determinism failure;
- CPU regression;
- GPU regression;
- memory regression;
- frame-time hitch;
- insufficient or noisy evidence;
- improvement limited to synthetic stress;
- accepted normal-play improvement.

Remove obsolete paths only after an accepted checkpoint has survived normal play, stress tests, and a long soak.

## Final recommendation

For fixed Terraria-sized worlds, implement resident chunk metadata, activity tracking, visibility culling, and
dirty GPU caching first. They provide the likely CPU and GPU benefits while keeping every tile immediately
available.

Treat cold compression as optional RAM work justified by measurements. Do not implement disk streaming or
infinite-world infrastructure. If profiling shows that the resident world already fits comfortably and dormant
tiles consume negligible CPU, stop after render caching rather than adding complexity without a demonstrated
player-visible benefit.
