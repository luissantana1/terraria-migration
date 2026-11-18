# Scope: Step 4, read-only systems

> Scoping only. No code is written by this document. Paths are relative to
> `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

Written 2026-11-17, after the pure tier was declared finished and the rng drift closed as a known
intermittent (`LOG.md`, "closed as a known intermittent").

## The finding that reframes this step: lighting is out

The guide names lighting as the Step 4 candidate, "but only after checking that it is read-only in
the decompile". The check that actually matters is a different one, and it fails.

`Lighting.AddLight(int, int, float, float, float)` (`server/Terraria/Lighting.cs:161`) is gated on
`!Main.gamePaused && Main.netMode != 2`. Our oracle is a dedicated server, where `netMode == 2`, so
**every light add is a no-op and the lighting engine never runs on the oracle**. The class and
`TileLightScanner` (3,339 lines) are present in the server tree, but present is not executed.

The consequence is not "lighting is hard", it is "lighting is unverifiable by the only deterministic
oracle this project has". The client could reach it and cannot be made bit-deterministic
(`LOG.md`, "Step C (final)"). So lighting could be verified by a sweep over synthetic inputs, but
never in situ, and `LOG.md`'s standing rule is that a sweep proves arithmetic while only in-situ
coverage proves integration. Lighting would ship with the integration half permanently missing.

**Recommendation: do not start with lighting.** Revisit it only if a deterministic client oracle
ever exists, or accept it explicitly as sweep-only work with the gap recorded.

This generalises into a screen every Step 4 candidate must pass before anything else:
**does it execute when `netMode == 2`?** Most draw-adjacent systems do not.

## Recommended subject: `Collision`

`server/Terraria/Collision.cs`, 4,629 lines, 84 statics. It passes the screen emphatically — player
and NPC movement call it every tick on the headless server — and it is the right shape for Step 4:
it reads the tile grid and returns a result.

Checked, not assumed: the file contains **no assignments to `Main.*` or `WorldGen.*` statics and no
tile writes** outside the Tier 2 list below. Two `Main.rand` draws exist, at `Collision.cs:3414` and
`:3438` (both the `type == 51` cobweb case inside the tile-hitting path); both are in Tier 2 and
excluded.

### Tier 0 — pure geometry. This is Step 3, not Step 4

No tile reads at all. The pure tier is **not** as exhausted as I reported:

| Method | Line |
|---|---|
| `CheckAABBvAABBCollision` | `:186` |
| `collisionOutcode` | `:195` |
| `CheckAABBvLineCollision` (2 overloads) | `:227`, `:275` |
| `CheckAABBvLineCollision2` | `:265` |
| `DistFromSeg` *(private)* | `:122` |
| `PointOnLine` *(private)* | `:136` |
| `FindOverlapPoints` *(private)* | `:169` |

Scalars in, scalars out, no RNG. Sweepable to exhaustion.

> **CORRECTION, 2026-11-17.** I wrote here that `CheckAABBvAABBCollision` "runs constantly in situ".
> **That is wrong for this oracle**: an in-memory counter read 0 calls in a 600-tick run. Six of its
> seven external callers are client-only. The full call-site audit, and what it does to this tier,
> is in `plans/07-tier0-pure-geometry.md` under "Reachability audit" — two of the six are dead code,
> and the tier reduces to one reachable unit that is itself blocked on a scripted projectile.

~~**Do these first**~~: they are cheap, they are Step 3 work the
existing harness already handles, and they build the float-parity confidence that Tier 1 needs.

Four qualifications, from the execution session's review of this document, each re-verified here:

- **`:265` is `CheckAABBvLineCollision2`**, a separately named method, not a third overload. The list
  is complete either way; the name was wrong.
- **They are not *strictly* pure: `Epsilon` (`:61`) is a `public static float`**, read by
  `DistFromSeg` and `PointOnLine` at `:98`, `:111`, `:129` and `:139`. A grep for assignments across
  the whole server tree returns **only the initialiser at `:61`** — nothing writes it — so it is a
  constant in practice, which is the second line of evidence this project's rules ask for before
  relying on that. Port it as an **explicit scalar parameter** anyway, and have the sweep set it
  deliberately: it is `public`, so "nothing writes it today" is not "nothing can".
  Its value is `MathF.E`, Euler's number, ~2.718 — an odd choice for an epsilon, so it was checked
  rather than assumed. **Confirmed: the IL really holds `e`.** No IL disassembler is installed, so
  this was read out of the compiled `build-server/TerrariaServer.exe` directly. The float32 pattern
  `0x402DF854` occurs **exactly once** in all 27.5 MB, at offset 59458, and the surrounding opcodes
  decode as the static constructor's field initialisers:

  | bytes | meaning |
  |---|---|
  | `16 80 3D000004` | `ldc.i4.0; stsfld` Field row 61 |
  | `22 54F82D40 80 40000004` | `ldc.r4 2.7182817; stsfld` Field row 64 |
  | `73 …` | `newobj` |

  That is exactly `landMine = false` (`:55`), then `Epsilon = MathF.E` (`:61`), then
  `new List<TileContact>()` (`:65`) — in declaration order, with rows 62 and 63 (`up`, `down`, both
  uninitialised) correctly absent. The structural match identifies the field, which the single
  occurrence on its own did not. ILSpy substituted nothing. The Tier 0 sweep should still assert the
  value against `MathF.E` explicitly, because a wrong constant would otherwise pass a shadow
  comparison against our own copy of the mistake.
- **Three of the six are `private`** (`DistFromSeg`, `PointOnLine`, `FindOverlapPoints`), so the
  sweep needs a test-only accessor or reflection — the route the knockback fingerprint already used.
- **`FindOverlapPoints` returns a variable-length `float[]`** (0, 1 or 2 elements, `:169`–`:184`).
  The *length* is semantic, so it becomes a count plus two floats across the boundary, and the
  shadow comparison must compare the count, not only the values. My omission, not the reviewer's.

### Also in this file, previously unclassified

**`CheckLinevLine` (`:69`, not `:30`)** returns `Vector2[]`. Classify it **Tier 2**: the allocation
is the interface. Its only caller in the tree is `GameContent/PortalHelper.cs:364`, which tests
`.Length != 0` and discards the points — so a `bool` Rust version would be a safe narrowing, but it
is portal-gun code and will have near-zero headless coverage, making it sweep-only. Not worth doing
early.

### Tier 1 — Step 4 proper: read-only over a tile rect

`SolidCollision` (`:2`/`:3` overloads), `SolidTiles` (2 overloads), `SolidFullTiles`, `EmptyTile`,
`IsWorldPointSolid`, `WetCollision`, `LavaCollision`, `DrownCollision`, `GetWaterLine`,
`GetWaterLineIterate`, `CanHit`, `CanHitLine`, `AnyWallOfTypeOnLine`, `HitSpecificWallSubstep`,
`HitLineWall`, `HitWallSubstep`, `GetTileRotation`, `TileCollision`, `SlopeCollision`,
`WalkDownSlope`, `noSlopeCollision`, `AnyCollision`, `AnyCollisionWithSpecificTiles`, `GetTilesIn`.

Start with **`SolidCollision`**: smallest tile window, highest call rate, and every movement path
depends on it, so a coverage probe should be caught violently rather than subtly.

### Tier 2 — excluded, and why

| Method | Why excluded |
|---|---|
| `HitTiles`, `HitTilesInACircle` | write the world through `HitTile`; also the two `Main.rand` draws |
| `HurtTiles` | returns a `HurtTile` but reads `Player` |
| `SwitchTiles` | actuates and triggers wiring |
| `StickyTiles`, `StepConveyorBelt`, `ApplyConveyorBeltMovementToVelocity`, `TryFindingConveyorBeltRising` | mutate entity state; conveyor path also mutates the shared `_cacheForConveyorBelts` (`:67`) |
| `BuildTileContacts` | appends to the shared static `contacts` list (`:65`) |
| `CanHitWithCheck` | takes a `Utils.TileActionAttempt` delegate — a C# callback cannot cross the boundary |
| `StepUp`, `StepDown` | `ref`-mutate position, velocity, step speed and a graphics offset together |

## The two design decisions that have to be made before coding

### 1. The out-of-band results

`Collision` carries part of its result in mutable statics the caller reads afterwards: `stair`,
`stairFall`, `honey`, `shimmer`, `sloping`, `landMine`, `up`, `down` (`:45`–`:59`). They are results,
so they do not disqualify the system under the guide's rule — but they must cross the boundary as
explicit out-parameters recorded in `layout.rs`. If they are left as C# statics that Rust cannot
write, the two implementations will agree on the return value and disagree about `sloping` with
nothing comparing them. **Every one of them must be in the shadow comparison**, not just the return.

### 2. Copy cost, which Step 4 makes a pass criterion

Step 4's own pass criteria add "the per-call copy cost is recorded… If copying costs more than the
computation, record it in the log as a blocker."

This is the real risk here, and it should be measured before any port, not after.
`SolidCollision` examines roughly a 2×3 tile window and does almost no arithmetic; flattening six
tiles into a buffer per call will plausibly cost more than the check it replaces, at a call rate in
the hundreds of thousands per run. If that is what the measurement says, `Collision` is not a
Step 4 system by the guide's own criterion — it is a **Step 5** one, waiting on the tile grid living
in native memory that Rust reads directly.

**So the first piece of work in this step is a measurement, not a port:** instrument
`SolidCollision` to count calls and time the flatten against the check, on the standard 600-tick
run.

**What the measurement must include**, from the review: `Tile` is a **class**, not a struct
(`server/Terraria/Tile.cs:8`), and `Main.tile` is `Tile[,]` (`Main.cs:1691`) — a 2D array of
*references*. So every Tier 1 tile read is a pointer dereference, and entries can be **null** from
lazy allocation (`LOG.md`, Step C). The measurement must therefore count the null branch and the
dereference cost, not just the bytes copied; and the flattening layout has to decide what a null
tile becomes in the native buffer, which is a `layout.rs` question, not an implementation detail. The result decides whether Step 4 proceeds with `Collision` or whether Step 4 has no viable
subject on a headless oracle and the project should go to Step 5 next. Report that number before
writing any Rust.

## Donor assessment

`../terraria-port/engine/crates/sim/src/player.rs` carries 88 slope references, `tiles.rs` is 1,016
lines, and `sim.rs` exports `collide`, `movement`, `player_move` and `npc_move`. Real donor material
— more than existed for knockback. But it is a reimplementation that was verified against traces,
not a transcription of `Collision.cs`, and Terraria's slope, platform, hoik and aetherium-platform
special cases are exactly where a reimplementation diverges quietly. Treat it as shape, verify every
branch against the decompile, same as replacement #3.

## Verification, unchanged except for one addition

Coverage probe with its tick; call counts and mismatch counts stated separately per export; a
mutation the gate catches; a sweep plus a per-branch mutation for anything unreached in situ;
`RUST_LIVE=1` byte identical including `rng`; two live runs identical; `cargo test --release` green;
real saves unchanged (`36be1e8e59558b175afd4db6303424b8`).

**New:** an rng-only disagreement — hash identical, `rng` alone differing — is **repeated before it
is read**. If the repeat matches, it was the known intermittent and the comparison stands. If the
repeat disagrees too, it is a failure. Any disagreement touching a hashed field is a failure at once
and is never repeated away. See `LOG.md`, "closed as a known intermittent".

## Open questions for the operator

1. **Lighting**: leave it until a deterministic client oracle exists, or accept sweep-only
   verification with the integration gap recorded? Recommendation: leave it.
2. **If the copy-cost measurement says `Collision` is Step 5 work**: go to Step 5 with the tile grid,
   or find another Step 4 subject that survives the `netMode == 2` screen? Recommendation: go to
   Step 5 — the screen rules out most of what Step 4 was for.
3. **Tier 0 first?** It is Step 3 work that extends a tier I had called finished, and it is cheap.
   Recommendation: yes, as its own small batch, before the measurement lands.

## Review

Reviewed by the execution session on 2026-11-17 against the decompile. It confirmed the Lighting
gate at `Lighting.cs:161`, the existence of the six Tier 0 names, the two `Main.rand` draws at
`:3414`/`:3438`, the statics at `:45`–`:59`, and the `contacts`/`_cacheForConveyorBelts` lists at
`:65`/`:67`. It agreed the Tier 0/1/2 split is right, that the copy-cost measurement goes before any
Step 4 port, and that Tier 0 should be its own small batch first. Its four corrections are folded in
above, with one addition of my own (`FindOverlapPoints`) and one citation of its own corrected
(`CheckLinevLine` is at `:69`).
