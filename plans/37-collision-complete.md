# Complete Collision ownership

ABI 21 completes substantive `Collision.cs` algorithms. Sticky detection, tile-impact selection,
switch selection, command ordering, RNG demand, hazards, steps, conveyors, searches, and laser
readers are native. C# retains managed object identity and executes ordered `WorldGen`, `Wiring`,
`NetMessage`, and dust services. Thin entity/allocation adapters remain managed.

## Evidence

- 149 Rust release tests pass; server and client builds have zero errors.
- All five completion rewriter modes reach zero-edit fixed points in server and client trees.
- Default, full shadow, Rust-live, and `oracle/mybase.txt` 600-tick traces are byte-identical.
- Shadow and live each recorded 1,208 pure-reader, 2,632 step, 10,930 conveyor, 600 sticky, and
  4,341 switch calls with zero mismatches. The restored lab additionally covers both tile-impact
  variants.
- `reports/collision-demo-20261120-102421/REPORT.md` is a passing visible two-pass demonstration
  with screenshots, identical phase state, exact restoration, and unchanged saves.
- `reports/liquid-demo-20261120-102552/REPORT.md` passes as the secondary native-grid regression
  with identical phase and per-step scheduler states, zero liquid mismatches, and unchanged saves.
- Canonical sandbox and normal player/world hashes are unchanged.

Rendering, networking implementation, entity ownership, threading, Vulkan, SDL3, and WebAssembly
remain outside this ownership boundary.
