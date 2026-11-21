# Native wall substep helpers

## Scope

ABI 13 migrates `Collision.HitWallSubstep(int, int)` and
`Collision.HitSpecificWallSubstep(int, int, ushort)`. Rust reads the existing native tile mirror and the
immutable `Main.wallHouse` table. It preserves zero-wall rejection, exact wall-ID matching, house-wall
classification, exposed-neighbor detection, and the eight-solid-neighbor enclosure exception.

The rewriter keeps both original bodies as private C# references. It also retargets the already-preserved
`AnyWallOfTypeOnLineCSharp` and `HitLineWallCSharp` bodies to those private helpers. This is essential:
their shadow results stay wholly C# and cannot call the new Rust-authoritative public wrappers.

## Authority and errors

C# remains authoritative by default. With `LINE_SIGHT_SHADOW=1`, both implementations execute and are
compared. With `RUST_LIVE=1`, Rust is returned only after a successful native call. Each helper has an
independent call count, mismatch count, and first-difference record.

## Acceptance evidence

- 122 Rust release tests pass.
- Server and client builds have zero errors (697/698 existing warnings).
- The rewriter applies once and reports zero edits on its second server and client passes.
- The restored server sweep makes four general-wall and two specific-wall calls, including no wall,
  exposed ordinary wall, house wall, and fully enclosed wall; all have zero mismatches.
- Shadow and Rust-live 600-tick traces are byte-identical to each other and `oracle/mybase.txt`.
- Sandbox save hashes are unchanged.
- The visible tile-grid/liquid regression passes with identical controlled states and exact restoration at
  `reports/liquid-demo-20261119-195602/REPORT.md`.
- Raw evidence is in `reports/wall-substeps-20261119/`.

The next collision batch is the liquid-contact reader family. Rendering, networking, threading, SDL3,
Vulkan and WebAssembly remain outside this migration slice.
