# Projectile migration: bounded execution roadmap

Every ordinary slice targets 60–90 minutes and ends after one pushed commit. An agent must execute
only the active row, record its evidence, advance the marker, and stop. It must not absorb a
neighboring branch merely because the code is nearby.

## Slice contract

- One related projectile family, one new command category, or at most about 300 decompiled decision
  lines per implementation slice.
- Unfinished types stay outside the Rust-live allow-list. Intermediate native helpers are permitted
  only when production cannot select them yet.
- Each implementation slice adds focused Rust tests, restored laboratory coverage, a server build,
  and focused one-tick shadow/live comparison. Zero calls do not pass.
- Every five implementation slices are followed by two separate checkpoint slices: `A` runs the
  complete tests/builds/fixed-point checks; `B` runs paired 600-tick traces and save verification.
- A failure creates a numbered repair slice and becomes the only active item. Accepted counts do
  not advance until that repair passes.
- Before handoff: no Terraria process may remain, `git diff --check` must pass, ignored game-derived
  files must remain unstaged, and the slice commit must be pushed.

## ABI 23: storage, lifecycle and complete Kill

| ID | Status | Bounded result | Evidence | Commit | Follow-up |
|---|---|---|---|---|---|
| P23-000 | **PASSED** | Accept type 616 without changing its implementation | 227 Rust tests; both managed builds zero errors; 400 Kill calls; zero unsupported paths/mismatches; shadow/live/baseline traces identical; all save trees unchanged | acceptance commit containing this roadmap | P23-001 |
| P23-001 | **PASSED** | Implement only the native 128/240-pixel geometry and ordered `Damage` decisions for types 715–718; do not admit them | 2 focused native probe tests; exact geometry/ordering for all four types; transactional rejection; Rust/server release builds pass; focused one-tick shadow/live traces identical with 16 Kill calls and zero unsupported paths/mismatches | slice commit containing this record | P23-002 |
| P23-002 | **PASSED** | Add the independently taped `AI_147_Explosion` host service for types 715–718 | 4 focused AI-147 tests; exact Damage→service order and payload; transactional rejection; both private rewrites apply twice then reach zero edits; Rust/server/client release builds pass; focused one-tick traces identical with zero mismatches/unsupported paths and unchanged world hash | slice commit containing this record | P23-003 |
| P23-003 | **NEXT** | Add type 716/718 tile-effect radius/center rules, restored lab cases, and admit types 715–718 | focused shadow/live pair, nonzero commands, zero mismatches | pending | P23-004 |
| P23-004 | pending | Port type 589 color selection, sound, 30-dust recipe and RNG/velocity order | focused Rust test and restored shadow/live lab case | pending | P23-005 |
| P23-005 | pending | Port type 502 trail-position rainbow dust presentation only | focused Rust test and restored shadow/live lab case | pending | CP23-001A |
| CP23-001A | pending | Full release tests/builds, both managed builds, rewriter fixed points and save pre-hashes | complete build logs | pending | CP23-001B |
| CP23-001B | pending | Paired 600-tick shadow/live run, baseline comparison, coverage review and save post-hashes | byte-identical traces and unchanged saves | pending | P23-006 |
| P23-006 | pending | Produce the remaining-Kill branch census and queue one dependency-coherent family per numbered row | census checked against `KillCSharp`; no gameplay change | pending | first generated Kill-family slice |
| P23-FINAL-A | pending | Fold accepted incremental rewrites into atomic `projectile-lifecycle` mode | apply-once/zero-edit-second-pass in both trees | pending | P23-FINAL-B |
| P23-FINAL-B | pending | Add and run the visible lifecycle demonstration | ordinary expiry, child spawn, explosion, world effect and restoration evidence | pending | P23-FINAL-C |
| P23-FINAL-C | pending | Close ABI 23 with full paired validation and documentation | zero unsupported Kill paths and mismatches | pending | P24-000 |

The census slice expands the table before further Kill implementation. Each generated row must name
its exact projectile types and external services; “finish the remaining Kill branches” is never a
valid executable row.

## ABI 24: update and movement

The reserved slice order is fixed. Split a row before implementation if its source census exceeds
the slice bound; use suffixes such as `P24-006A` and `P24-006B`.

1. `P24-000`: ABI layout and update snapshot extensions only.
2. `P24-001`: native outer-slot iteration skeleton without gameplay authority.
3. `P24-002`: extra-update ordering and per-slot early-return state.
4. `P24-003`: lifetime, active-state and Kill ordering.
5. `P24-004`: old-position/rotation trail advancement.
6. `CP24-001A/B`: first five-slice build and runtime checkpoints.
7. `P24-005`: wet, honey and shimmer state transitions.
8. `P24-006`: wind and basic position integration.
9. `P24-007`: tile-collision composition through the internal Rust collision core.
10. `P24-008`: section and network-update decisions.
11. `P24-009`: resumable update host-command pump.
12. `CP24-002A/B`: second checkpoint pair.
13. `P24-FINAL`: atomic scheduler rewrite and ABI 24 acceptance.

## ABI 25: AI dispatch

1. `P25-000` inventories every dispatched AI style and all type-specific branches.
2. IDs `P25-AI-001` through `P25-AI-210` are reserved for one AI style each; absent styles are
   marked `not present`, never silently skipped.
3. A style over the slice bound is divided by state-machine phase (`A`, `B`, `C`) before coding.
4. A new external service gets its own `CMD` slice before the style can be admitted.
5. Every five completed implementation slices receive `CP25-NNN-A/B` build/runtime checkpoints.
6. `P25-FINAL` differentially sweeps every present AI style and closes ABI 25.

## ABI 26: damage and interactions

The fixed sequence is hitbox selection, PvE eligibility, PvE target iteration, PvP, local immunity,
static immunity, penetration/knockback/critical decisions, whips and melee extensions, lasers, tile
cutting/powders, and on-hit spawning. These are numbered `P26-001` through `P26-011`, with suffix
splits where required and checkpoint pairs after slices 005 and 010. `P26-FINAL` closes the ABI with
server-owned and client-owned hit demonstrations.

## ABI 27: remaining gameplay and scheduler completion

The fixed sequence is fishing context, fishing rolls, bobber delivery, reflection, shimmer behavior,
golf, targeting utilities, interruption, remaining special gameplay helpers, compatibility-view
reconciliation, and the one-call `Main.UpdateProjectiles` replacement. These are numbered `P27-001`
through `P27-011`, with checkpoint pairs after slices 005 and 010. `P27-FINAL` runs the complete
projectile demonstration and marks gameplay ownership complete; presentation-only adapters remain C#.
