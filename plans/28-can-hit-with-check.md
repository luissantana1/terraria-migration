# Native Collision.CanHitWithCheck

ABI 12 migrates the seven-argument Vector2 core while preserving arbitrary managed callbacks. The rewritten
wrapper executes the original C# traversal with a recorder delegate. Each callback coordinate and outcome is
stored in order; thrown callbacks receive a distinct marker and are rethrown so the original catch behavior
remains intact. Rust independently traverses the native tile mirror and must consume the exact tape.

A missing, extra, reordered, or invalid callback record returns a dedicated tape-mismatch status. C# remains
authoritative unless `RUST_LIVE=1` and replay succeeds. Entity overloads remain adapters.

## Evidence

- 122 Rust release tests pass.
- Server/client builds have zero errors (697/698 existing warnings).
- Both rewriter trees reach a zero-edit second pass.
- The sweep covers all-true, early-false, thrown callback, and solid early-exit cases: 4 calls, 0 mismatches.
- Shadow and Rust-live 600-tick traces equal each other and `oracle/mybase.txt`.
- Saves are unchanged.
- ABI 12 client/liquid regression passes at `reports/liquid-demo-20261119-194417/REPORT.md`.

The deterministic server and liquid scenario make no natural gameplay calls to this Smart Cursor/NPC-specific
method. The sweep is its behavioral coverage.

Callbacks execute once in the C# reference recorder in both shadow and live modes. Pure callback decisions are
therefore Rust-authoritative after verified replay. Removing the reference traversal entirely later requires a
resumable native callback pump, especially for callbacks that mutate tile state.
