# Native HitLine and wall-line readers

## Scope

ABI 11 migrates three self-contained line traversals:

- `Collision.HitLine`, including its ignored-point list, directional ignore flags, boolean result, and output collision coordinate;
- `Collision.AnyWallOfTypeOnLine`;
- `Collision.HitLineWall`, including `wallHouse`, exposed-wall, and enclosed-solid-neighbor decisions.

C# preserves all three original bodies as private references. Shadow mode compares complete results and
`RUST_LIVE=1` selects Rust only after a successful native call. The ignored-point list is copied into packed
8-byte point records on the stack.

`CanHitWithCheck` remains the next slice. Its public API accepts an arbitrary managed callback, so it needs a
callback result tape or resumable host-callback pump; hard-coding the two delegates used by current Terraria
callers would incorrectly narrow the API.

## Evidence

- 121 Rust release tests pass.
- Server and client builds complete with zero errors (697/698 existing warnings).
- The rewriter applies three transformations once and reaches a zero-edit fixed point in both private trees.
- The restored server sweep exercises 5 `HitLine`, 3 specific-wall-line, and 3 wall-line calls with zero mismatches.
- Shadow and Rust-live 600-tick traces are byte-identical to one another and `oracle/mybase.txt`.
- The server world and all sandbox/normal save hashes remain unchanged.
- The two-pass visible regression passes at `reports/liquid-demo-20261119-193015/REPORT.md`.

The server world and liquid laboratory made no natural calls to these Smart Cursor/laser-oriented readers.
Their acceptance coverage is therefore the deterministic in-engine sweep; the liquid run is regression
evidence, not claimed behavioral coverage.

## Next boundary

Migrate `CanHitWithCheck` without restricting its delegate type. Record the exact ordered callback coordinates
and return values during the C# reference execution, replay and verify that tape in Rust, and eventually expose
the same traversal as a resumable native callback pump for reference-free live execution.
