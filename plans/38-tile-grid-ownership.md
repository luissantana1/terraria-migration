# Rust-owned tile grid (ABI 22)

## Ownership boundary

Rust owns the packed tile records when `TILE_GRID_LIVE=1` or `RUST_LIVE=1`. `Main.tile[,]` and
managed `Tile` instances remain compatibility handles for unported code. Bound properties read the
stable native record directly and write through to it; detached and cloned tiles use managed backing
fields only. Default execution remains C# authoritative.

Replacing a grid slot detaches the former handle with a snapshot, preserving stale-reference behavior.
The native alias registry records one managed object bound to multiple cells. Centralized Rust writes
propagate through every alias in index order. A transactional journal reports complete changed records;
C# reconciles backing fields and creates or removes compatibility handles without echoing those changes
back to Rust.

## Native interface

- `trs_tile_grid_bind_alias` and `trs_tile_grid_unbind_alias` maintain sparse alias groups.
- `trs_tile_grid_native_write` performs centralized native mutation.
- `trs_tile_grid_drain_changes` reports the required capacity before writing and drains in index order.
- Liquid commits use the same mutation and alias propagation path. Collision remains read-only.
- Startup imports existing managed records and reconstructs alias topology before live access.

The `tile-grid-owner` rewrite changes `Tile` property, bind, detach, clone, and import/export behavior
atomically. It rejects partial transformations and is a zero-edit fixed point in both private trees.

## Acceptance evidence

- 152 Rust release tests pass, including alias propagation/removal, ordered journal retry, invalid input,
  and rollback behavior.
- Server and client compile with zero errors (697 and 698 pre-existing warnings).
- The restored managed laboratory covers detached clones, stale references, shared aliases, alias removal,
  native field injection, presence creation/deletion, and exact restoration. It reports nonzero native
  reads, host writes, Rust writes, alias operations, and journal drains with zero mismatches.
- Default, tile-shadow, `TILE_GRID_LIVE=1`, and `RUST_LIVE=1` 600-tick server traces are byte-identical to
  one another and `oracle/mybase.txt`. Sandbox and normal-save hashes are unchanged.
- Raw server evidence is under `reports/tile-grid-owner-20261120/`. The visible collision regression at
  `reports/collision-demo-20261120-111006/` has identical phase state, 3,072 calls per arm, zero mismatches,
  exact restoration, and unchanged saves. The liquid/native-grid regression at
  `reports/liquid-demo-20261120-112648/` has identical phase and all 2,400 per-step scheduler states, zero
  liquid mismatches, exact restoration, and unchanged saves. Its deterministic scheduler ticks are batched
  eight per rendered frame to avoid unrelated legacy render logging without changing their order.

## Remaining boundary

Managed tile handles are intentionally retained until their remaining WorldGen, entity, renderer, and save
consumers migrate. The live pointer path is single-threaded and must be replaced by synchronized snapshots
before threading is introduced. Projectile is the next gameplay migration.
