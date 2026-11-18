# Plan: `swing_damage` — pick power and tile hardness

> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Read `plans/08-scripted-player-action.md` end to end first — it is the mechanism this port stands
> on, and its limits are this port's limits.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Hard constraint while the play-test is live

The operator is play-testing the client with `RUST_LIVE=1` right now. **Do not run `cargo build`, do
not mutate the Rust library, and do not stage anything into `runtime/`** until the peer says the
play-test is finished. The client loads `libterraria_rs.so` lazily on its first damage call, so a
rebuild before that point would hand the operator a different library than the one under test — and
a mutation would hand them a deliberately broken one.

Until then, do the work that needs no build: read the bodies, enumerate the branches into `LOG.md`,
and write the sweep design. That is most of the thinking anyway.

## The unit

Donor: `swing_damage` (`../terraria-port/engine/crates/sim/src/tiles.rs:205`) — shape only, verify
every branch against the decompile.

The arithmetic, already traced in `plans/07`/`08`:

- **`GetPickaxeDamage`** (`Player.cs:54636`) — the per-tile-type damage. A long chain of type tests:
  `tileNoFail` → 100; dungeon and types 58/25/117/203 excluded; type 85; types 48/232 and
  `TileID.Sets.Clouds` → `pickPower * 2`; 226 → `/4`; 107/221 → `/2`; 108/222 → `/3`; 111/223 → `/4`;
  211 → `/5`; otherwise `+ pickPower`. **Integer division truncation is part of the result** — port it
  as integer arithmetic, not float.
- **`PickTile_DetermineDamage`** (`:54561`) — wraps it with `WorldGen.CanKillTile` → 0,
  `Main.getGoodWorld` → `*2`, and `DoesPickTargetTransformOnKill` → 0.
- **The threshold** in `PickTile` (`:54502`): `hitTile.AddDamage(bufferIndex, damage) >= 100`.

## What crosses the boundary, and what does not

**Port `GetPickaxeDamage` only.** Everything around it reads or writes state Rust does not own:
`WorldGen.CanKillTile` walks the world, `hitTile` is a `HitTile` buffer, `DoesPickTargetTransformOnKill`
calls `AddDamage` with `updateAmount: false`, and `PickTile` kills tiles and sends packets.

So the boundary is: **`(tileType, pickPower, getGoodWorld)` in, `damage` out**, with the rule tables
resolved in C# and passed as scalars. `Main.tileNoFail`, `Main.tileDungeon` and
`TileID.Sets.Clouds` are arrays — **do not pass the arrays**. Pass the three booleans the C# already
has to look up (`noFail`, `dungeon`, `cloud`), the same decision taken for unit 4's gate and for
`ScaleStats`' deferral. State that choice in the record.

`bufferIndex` and `hitBufferIndex` are not inputs to the arithmetic; confirm that from the body
before assuming it.

## Coverage, which is the whole question

`plans/08` piece 1 gives a **direct `Player.PickTile`** driver with real tile state. That is in-situ
coverage of a kind — `GetPickaxeDamage` runs with a real `Tile`, a real `HitTile` accumulation and a
real `KillTile` — but it is reached by our call, not by a player swinging, and only for the tile types
the sandbox world puts in reach.

So this unit needs **both**:

1. **In-situ**: the `ORACLE_INPUT=1` configuration, with the call count stated and the grass→dirt
   transform sequence as the observable. Expect a small number of calls and say how many.
2. **A sweep over the type space**, because in situ will reach two or three tile types out of ~700.
   Sweep `tileType` across the full `ushort` range used by the switch, `pickPower` across a realistic
   span including 0 and large values, and both `getGoodWorld` states. **Every branch in the chain
   above gets a case count**, and a branch with zero cases is a failed acceptance.

**The `Main.getGoodWorld` doubling and the integer truncation are where this will break if it
breaks.** `pickPower / 4` for `pickPower = 35` is 8, not 8.75; get that wrong and most types are off
by one, which no float comparison would flag.

## Verification

Unchanged: coverage probe with its tick; call counts and mismatch counts separately per export; a
mutation per branch that the sweep catches, each stated with its count; `RUST_LIVE=1` byte identical
including `rng`; two runs of each configuration identical; `cargo test --release` green; default
baseline byte identical to `oracle/mybase.txt`; real saves unchanged
(`36be1e8e59558b175afd4db6303424b8`).

**Runtime primitives:** the standing rule applies — if the body reaches for a `Math.*` function,
measure it under Mono rather than assuming .NET semantics. `Math.Min`/`Math.Max` return the **second**
argument on equal values here.

**rng:** an rng-only disagreement is repeated before it is read; a repeat that also disagrees is a
failure; anything touching a hashed field is a failure at once. The drift is now known to be
**general**, not configuration-specific.

## Record honestly

`STEPS.md` must say what the in-situ coverage actually is: *the mining arithmetic driven by a direct
`PickTile` call with real tile state, not a player swinging*. Input-to-mining integration is not
covered and cannot be headless (`Projectile.cs:12521`, `Player.cs:43754`). Breadth over tile types
comes from the sweep, not from the run.

## Report back

Per export: the branch enumeration and sweep cases per branch, in-situ call count, mismatch counts,
the mutation results branch by branch, the `getGoodWorld` and truncation cases specifically, whether
`rng` matched, and both determinism results. Name any branch you could not reach and why.
