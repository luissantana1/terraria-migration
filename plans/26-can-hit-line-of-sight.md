# Native `Collision.CanHit` and `CanHitLine`

## Scope

ABI 10 migrates the two pure tile-grid line-of-sight readers:

- `CanHit(Point, int, int, Point, int, int)`;
- `CanHitLine(Vector2, int, int, Vector2, int, int)`.

The entity and `Vector2` `CanHit` overloads stay as C# adapters and flow into the native Point core. C# keeps
the original core bodies as private references. Shadow mode compares both results; `RUST_LIVE=1` selects Rust
only after a successful native call.

`CanHitWithCheck` remains C# because it invokes an arbitrary managed tile callback during traversal.
`HitLine` also remains C# in this slice because it accepts a managed ignore-target list and returns a collision
coordinate. Those interfaces require explicit packed/host-callback designs rather than silently narrowing
their behavior.

## Exact behavior

Rust preserves the two distinct traversal algorithms, center and clamp arithmetic, null-cell rejection,
activity and actuation rules, solid-top exclusion, neighbor sampling, and strict termination behavior.
`CanHit` applies slope/half-brick rejection only to its paired-neighbor guard. `CanHitLine` deliberately treats
active slopes and half bricks as blocking in its three-wide samples, matching the decompiled implementation.

## Evidence

- 119 Rust release tests pass.
- Server and client compile with zero errors (697/698 pre-existing warnings).
- The rewriter applies two bodies once and reports zero edits on its second pass in both private trees.
- The restored deterministic sweep makes 11 `CanHit` and 10 `CanHitLine` calls with zero mismatches.
- The full 600-tick server run makes 1,670 `CanHit` and 20,173 `CanHitLine` calls with zero mismatches.
- Default, shadow, and Rust-live traces are byte-identical to `oracle/mybase.txt` and to one another.
- Save hashes are unchanged.
- The two-pass liquid regression passes at `reports/liquid-demo-20261119-191738/REPORT.md` with identical
  phase and scheduler state, exact restoration, unchanged saves, and another 72,491 `CanHitLine` calls per
  pass with zero mismatches.

Raw server evidence is under `reports/can-hit-20261119/`.

## Next boundary

The next line-of-sight slice is callback/list aware: `CanHitWithCheck`, `HitLine`, and the related wall-line
readers. It must preserve ordered callback evaluation, ignored coordinates, and output collision points.
