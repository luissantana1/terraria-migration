# Complete liquid ownership (ABI 6)

Rust now owns the single-threaded liquid decisions: scheduler ranges and counters, panic/stuck handling,
active/buffer admission, deletion thresholds, merge selection, per-entry movement, and world-load fast
settlement. C# remains the compatibility host for `Main.tile`, fixed queue arrays, WorldGen mutations,
framing, sounds, progress text, network sends, and save integration.

## Boundary

- `liquid_scheduler.rs` owns scheduling, admission, panic/stuck state, and merge decisions.
- `liquid.rs` owns one entry transition; `liquid_bridge.rs` owns deletion and ordered commands.
- `tile_grid.rs::trs_liquid_quick_settle_at` owns transactional `SettleWaterAt` movement.
- `LiquidBridge.cs` mirrors state for shadow comparison and applies host services in order.
- `Liquid.cs` preserves complete private C# reference bodies for shadow mode.
- Execution is single-threaded. Rendering, audio, WorldGen, netcode, SDL3, Vulkan, and WebAssembly are
  explicitly outside this slice.

## Acceptance evidence

- 105 Rust release tests pass.
- Server and client compile with zero errors (697/698 pre-existing warnings).
- The real world-load path made 20 fast-settlement calls with zero mismatches.
- The 600-tick shadow run made 349 entry, 1,477 scheduler, and 21 deletion calls with zero mismatches.
- The 600-tick Rust-live run made 349 entry, 1,128 scheduler, and 21 deletion calls with zero mismatches.
- Rust-live used 33 pump crossings, 32 of them multi-entry, while preserving the baseline trace.
- Shadow and live traces are byte-identical to each other and `oracle/mybase.txt`.
- The sandbox world hash remained `36be1e8e59558b175afd4db6303424b8`.
- The controlled visible run at `reports/liquid-demo-20261119-162316/REPORT.md` passed: all seven phases and
  all 4,800 per-step scheduler/queue/tile states were identical, with zero mismatches and unchanged saves.
- That client Rust-live arm made 19,820 pump crossings, including 194 multi-entry batches.

## Known boundary

Rust-live executes scheduler-selected entries through a resumable native pump over the tile mirror. It batches
entries until host work is required, then returns transactional tile deltas and ordered commands. Output-capacity
failure restores the cursor, entries, and tile journal. The visible harness holds Terraria's ambient outer
every-other-update trigger and advances the liquid scheduler explicitly; this removes screenshot/draw timing
from the liquid test without changing normal gameplay. New-world dungeon bounds and wall classification are
queried as a host service, then Rust applies the resulting water-selection decision.
