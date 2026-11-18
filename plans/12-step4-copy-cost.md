# Plan: Step 4's gating measurement — `SolidCollision` copy cost

> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Background: `plans/06-step-4-scope.md`, and "The oracle's structural limit" in `STEPS.md`.
> **This batch ports nothing.** It produces one number and a recommendation.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Why this comes before any Step 4 port

The guide's Step 4 pass criteria make copy cost a **blocker**: "if copying costs more than the
computation, record it in the log as a blocker." `Collision` is the only Step 4 candidate that
survives the `netMode == 2` screen, and `SolidCollision` is its smallest, hottest unit. So this one
measurement decides whether **Step 4 has a subject at all**, or whether the project should go to
Step 5 and move the tile grid into native memory instead.

Report the number and stop. Do not port, and do not pre-commit to an answer.

## Three structural facts, from reading the body (`Collision.cs:2837`)

These correct and sharpen `plans/06`, and they shape what to measure.

1. **The window is bigger than I claimed.** `plans/06` said "roughly a 2×3 tile window". Wrong. The
   bounds are `(X/16) - 1` to `((X + Width)/16) + 2` and the same in Y, clamped. For a player-sized
   box that is about 4 wide by 6 high — **up to ~24 tiles per call**, not 6. Measure the real
   distribution rather than trusting either figure.
2. **The C# exits early; a flatten cannot.** The loop `return true`s on the first solid tile that
   overlaps. So the average tiles *actually read* is far below the window size, while a flattened
   buffer must copy the **whole** window every call. **This asymmetry, not the byte count, is the
   heart of the question.** Measure both: mean tiles read before exit, and window size.
3. **Flattening requires doing the per-tile work in C# anyway.** Per tile the body needs
   `!= null`, `inActive()`, `active()`, `type`, then `Main.tileSolid[type]`,
   `!Main.tileSolidTop[type]`, and `halfBrick()`. The last two are **rule-array lookups by type**. So
   the C# side must either resolve `solid`/`solidTop`/`halfBrick` into the buffer — which is most of
   the per-tile cost — or pass raw `type` and replicate the two rule tables in Rust, which is the
   `ScaleStats` objection: our copy of the table compared against itself agrees regardless of
   correctness. Either way, what is left for Rust is the geometry comparison. **Say in the report how
   much work would actually cross.**

## How to measure, and the trap to avoid

**Do not put a `Stopwatch` on the hot path, and do not write to a file from it.** A per-call timer on
a path this hot costs more than the thing being timed, and I/O on the hot path is precisely what moved
`rng` during the `ScaleStats` census. The lesson from that incident applies directly: an in-memory
census was inert, a `Console.WriteLine` was not.

Instead, two phases:

**Phase 1 — record, in memory.** Add a counter and an in-memory argument log to `SolidCollision`
(gated behind a new env switch, default off): call count, window width and height, tiles read before
exit, and whether any tile was null. Dump the aggregate **at process exit**, as the shadow reports
already do. Run the standard 600-tick oracle. Verify the default baseline is still byte identical to
`oracle/mybase.txt` with the switch off, and state it.

**Phase 2 — benchmark offline, over the recorded arguments.** With the real call arguments in hand,
time three things over many iterations outside the game loop:

- **(a) the check as C# does it**, early exit included;
- **(b) the flatten** — building the native buffer for the same window, including the null branch and
  the rule-array resolution from fact 3;
- **(c) the Rust call** on that buffer, through the real FFI boundary, not a Rust-internal benchmark.

Report (a) against (b) + (c). Per call and in aggregate over a 600-tick run's real call mix.

## What decides it

- If **(b) + (c) < (a)** by a clear margin: `Collision` is a viable Step 4 subject. Say so and stop;
  the port is a separate batch.
- If **(b) + (c) ≥ (a)**: record it as the guide's blocker. `Collision` is Step 5 work, waiting on the
  tile grid living in native memory that Rust reads directly — and **Step 4 then has no viable subject
  on a headless oracle**, which is a project-level finding, not a disappointment. Recommend going to
  Step 5 next.
- If the result is **close or depends on the call mix**, say that rather than rounding it to a verdict.
  "It depends on how often the early exit fires" is a legitimate and useful answer.

Also report, because they will matter either way: the **call rate per tick**, the window-size
distribution, the mean tiles read before exit, and how often a null tile is hit.

## Constraints

Console and headless server only. No game runs. No commits. Nothing into `runtime/` beyond what the
oracle already stages. Real saves unchanged (`36be1e8e59558b175afd4db6303424b8`). The repeat rule
applies to any rng-only disagreement. Measure any `Math.*` primitive under Mono rather than assuming
.NET semantics.

## Report back

The three timings with their method, the call rate, the window distribution, mean tiles read before
exit, null-tile frequency, how much work would actually cross the boundary, the default-baseline
check, and your recommendation — Step 4 with `Collision`, or Step 5 with the tile grid. If the
measurement cannot be made trustworthy, say that instead of producing a number you do not believe.
