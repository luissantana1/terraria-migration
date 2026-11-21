# Scope: Step 5 — the tile grid in native memory

> Scoping, not implementation. The deliverable is a design, an enumeration, and one safe first move.
> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Background: "Step 4 has no viable subject on this oracle" and "The oracle's structural limit" in
> `STEPS.md`; `plans/12` for why Step 4 closed.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Why the tile grid

The guide's Step 5 says to prefer tile-based subsystems over projectiles and NPCs, and Step 4's
closure points the same way: the only Step 4 candidate failed because the expensive work — `Tile`
object access through `Main.tile[,]` — stays in C# under every formulation short of a native grid.
So the grid is both the guide's recommendation and the unblocker for `Collision`.

## The numbers, measured

| | |
|---|---|
| `Tile` data fields | **9**: the original seven plus `bTileHeader2` and `bTileHeader3` |
| Packed size | **14 bytes** of game data; the native shadow uses a 16-byte record with presence and reserved bytes |
| Methods on `Tile` | **84**, essentially all bit manipulation over `sTileHeader` / `bTileHeader` |
| Allocated array | 8401 × 2401 → 20.17M slots; the 16-byte native mirror is **322,732,816 bytes** |
| Tile field access sites | **13,458** |
| Field writes through a `Tile` reference | **2,996** |
| `Tile[,]` element assignments | **377 per tree**, resolved by semantic type rather than variable name |

The implementation census corrected the earlier seven-field/12-byte count. The two additional byte
headers are real state and are now covered by the startup layout assertion and known-value sweep.

## The architectural fact that makes this tractable

`Tile` is a **class** and `Main.tile` is `Tile[,]` (`Tile.cs:8`, `Main.cs:1691`) — an array of
*references*. That is what made Step 4 hopeless, and it is what makes Step 5 cheap:

**`Tile` can become a handle over the native buffer by changing `Tile.cs` alone.** If the nine
fields become properties that read and write native memory at an index the handle carries, then the
**13,490 access sites and 2,870 field-write sites keep compiling unchanged**. The blast radius is one
file plus the allocation sites — not sixteen thousand call sites.

That is the single most important thing to confirm or refute early, because the whole plan rests on
it. If some site takes the address of a field, uses `ref` on one, or relies on reference identity
between two `Main.tile[x,y]` reads, the handle model needs adjusting there. **Enumerate those cases
before writing a layout.**

## The blocker the guide names, quantified

"If the subsystem needs C# objects, it is not ready for Step 5. Break those references first, using
handles or indices."

Here that is the **330 `= new Tile(…)` sites**: each replaces a whole object where a native grid needs
"clear the slot at (x, y)". Every one has to be rewritten, and they are concentrated in
`WorldGen.cs` (233) and `NPC.cs` (60). That is the bulk of the work and it is mechanical rather than
subtle — but it is 330 edits inside the **gitignored** decompile, so `csharp/WIRING.md` has to carry
the recipe or the work is unrepeatable. Decide how to record it *before* starting.

## The safe first move: write-through shadow, C# still authoritative

Do **not** move ownership first. The Step 3 lesson generalises: run both and compare.

1. **Define the layout** in `rust/crates/terraria_rs/src/layout.rs` — explicit offsets and sizes for
   the seven fields — with a **startup size-and-offset assertion** on both sides, as the guide
   requires.
2. **Allocate the native buffer** and mirror **every** C# tile write into it, while C# remains the
   source of truth and nothing reads from native memory yet.
3. **Compare the two per tick**, full-state, not per-call: hash the native buffer and the C# grid over
   the oracle's existing rect and require equality every tick.
4. A mismatch then means **the write enumeration is incomplete** — a write path nobody found — which
   is exactly the thing that would otherwise corrupt everything later, discovered while it is still
   harmless.

Only when that is clean for a full run does ownership move, and only then does `Collision` become
portable. **Stop and report after step 3 is clean.** That is the whole first batch.

## What the verification trade actually costs

Step 5's pass criterion is a full-state hash per tick instead of per-call comparison. Say this out
loud in the record, because it is a real loss: today a mismatch names a call and its inputs — "call
40,602, these arguments". A full-state hash names a tick. Across 15.36M tiles that is far weaker
localisation. Mitigations to design in from the start, not retrofit:

- Hash **per region** as well as whole-grid, so a mismatch narrows to an area.
- Keep the write-through mirror available as a debugging mode after ownership moves, since it is the
  only thing that can attribute a divergence to a specific write.

## Implementation result (2026-11-19)

- Rust allocates the 322,732,816-byte mirror only for tile-grid shadow or Rust-live runs.
- The semantic rewriter applies all 377 element-assignment hooks and is idempotent in both trees.
- Two address-taking snapshot sites and the one `ref` swap were the only property-conversion blockers.
- Aliased `Tile` references are supported with multiple native bindings; clones start unbound.
- 602 comparisons over the oracle region completed with zero mismatches.
- After that gate passed, the three-argument `SolidCollision` became the first native grid reader:
  835 calls, zero mismatches, shadow/live/baseline traces identical. See `plans/19`.

## Report back

The field-set verification, the handle-model enumeration (anything taking `ref`, an address, or
relying on reference identity), the layout with its offset assertions, the write-site enumeration,
and the per-tick comparison result. Name anything you could not enumerate and why. **Do not move
ownership in this batch.**
