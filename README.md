# Terraria strangler migration (C# → Rust)

**Since 2026-12-25 no C# runs in the game (plan 75, 15b-12).** The current state is in [HANDOFF.md](HANDOFF.md); most of this file describes how the migration began.

Execution of `../RUST_MIGRATION_GUIDE.md`: replace Terraria's C# gameplay code with Rust one piece
at a time, while the rest keeps running as C#, verifying every replacement against the unmodified
game before the next one starts.

Moving to another machine or handing the work to another agent? Follow
[MACHINE_REPLICATION_GUIDE.md](MACHINE_REPLICATION_GUIDE.md). A Git clone alone is not enough:
the private decompiled trees, reference runtime, sandbox, and oracle baseline must be transferred
separately and must never be committed.
The authoritative current Projectile slice and the reserved ABI 23-27 sequence are in
[plans/41-projectile-sliced-roadmap.md](plans/41-projectile-sliced-roadmap.md). The current state in one
line: ABI 23 and 24 are closed, **The projectile module is complete (ABI 23-27 closed, 2026-11-28):** all 210 AI styles, `Projectile.Damage`, fishing,
reflection, shimmer, golf, interruption and the one-call update run in Rust; the exported native ABI is 27. What stays
managed is listed in `plans/53-abi27-remaining-managed.md` and `plans/54-projectile-one-call-update.md`. Styles after `CP25-160` were ported first and only
smoke-tested; parity work waits until the user asks for it (`plans/p25-validation-notes.md`). **Before writing a
fixture or a control, read the method rules** in [STEPS.md](STEPS.md) under "Active Projectile ABI-25
status" — they are the difference between a green result and evidence.
Future fixed-world chunk activation, render caching, optional compression, and their performance
acceptance tests are documented in
[FUTURE_CHUNK_OPTIMIZATION_GUIDE.md](FUTURE_CHUNK_OPTIMIZATION_GUIDE.md). This is deferred work and
does not include infinite worlds or disk streaming.

**This tree is private.** The decompiled code, the game files and anything derived from them are
never committed, shared or distributed. Nothing here goes into the engine repo.

## Layout

The guide assumes `~/terraria-reference/migration/`. That path does not exist; this is the same
layout at the real one.

```
terraria-migration/
├── rust/        cargo workspace: the whole game (client `trs_client`, host `trs_host`)
├── reference/   our tools that run the unmodified game: recorder, captures, test lists
├── pristine/    the decompiled original, read only (never committed)
├── oracle/      recorded reference data from the unmodified game
├── shadow/      per-tick comparison output
├── LOG.md       one entry per step
└── STEPS.md     status table
```

Siblings it depends on, both read-only from here:

- `../terraria-reference/` — the decompile (`decompiled-hookonly/`), the build script
  (`tools/build-hookonly.sh`), the runnable copy (`runtime/`) and the Mono BCL (`work/`).
- `../terraria-port/engine/` — the standalone Rust engine. **A donor, not a dependency.** See below.

## What the engine donates, and what it does not

The engine was built as a clean reimplementation, not a drop-in replacement, and Phase 12 records
its divergences from the original as *accepted by design*: serial slot-order updates against its
own parallel 60 Hz stages, RNG forked per system so the random sequences never line up,
struct-of-arrays storage, data-driven AI, a spatial hash, chunked liquids. This migration's Step 3
demands **zero mismatches** in shadow mode. Those two bars are not compatible, so most of
`crates/sim` cannot be lifted across. The sharpest case is liquids: the reference destroys about
12.8% of the liquid in a sealed basin through group rounding, where the engine conserves it as a
tested invariant.

**Donates well:**

- *The hook path.* `tools/build-hookonly.sh` builds the decompiled client with Roslyn `csc` against
  the Mono BCL in `work/`, and the result runs under the game's bundled Mono. Injected `REF_*`
  probes have been running in it for months. This is the guide's own Step 1 fallback — editing the
  decompile rather than hooking at runtime — already proven.
- *The oracle.* `Sim::state_hash` hashes per-tick player position and velocity, entity state and
  tile chunks; `tools/trace_compare.py`, `behavior_stats.py` and `trace_stats.py` compare runs with
  per-field tolerances. Step 0 asks for close to exactly this.
- *Reference data.* `parity/content/*.tsv` (items, NPCs, mounts, recipes, map lookups, strings) and
  the `REF_DUMP_*` probe family that produced them, all dumped from the running game rather than
  parsed out of the source.
- *Citations.* `docs/parity/{behavior,visual,interface,STATUS}.md` carry several hundred verified
  method and line references into the decompile, each with a measured effect. This is the expensive
  part of understanding the original and it is already paid for.
- *Pure deterministic math.* Phase 12's movement, collision, damage, tile hardness and crafting
  rules were verified to float tolerance against recorded traces. These are the Step 3 candidates.

**Does not donate:** the renderer (the guide puts rendering last and wants a separate plan), the
netcode, the parallel scheduler, the liquid model, the AI state machines, the ECS storage.

## Environment, as measured

- Build: Roslyn `csc` from `~/.dotnet/sdk/*/Roslyn/bincore/csc.dll`, offline, `-nostdlib+` against
  `../terraria-reference/work/`.
- Run: the game's bundled Mono through `Terraria.bin.x86_64`. There is no `mono` on `PATH`; use the
  launcher in `../terraria-reference/runtime/`.
- Rust: `cargo 1.99.1`, toolchain `stable-x86_64-unknown-linux-gnu`, pinned in
  `rust/rust-toolchain.toml`.

## Rules that bite in practice

- Never write into `~/.steam/steam/steamapps/common/Terraria`. Build and run the copy.
- Reference runs pass `-savedirectory /home/luis/.cache/ref-sandbox-1`. The real saves must not
  change: world `36be1e8e59558b175afd4db6303424b8`, player `f46dbbab3237b4372ebc3bdc4cfbe7dc`.
- A reference run never exits on its own. Stop it with
  `ps -eo pid,args | awk '/Terraria\.bin\.x86_64/ && !/awk/ {print $1}' | xargs -r kill`.
  **Never `pkill -f`** — it has killed an agent's own shell here.
- `Main.cs` in the decompile is UTF-8, LF, tab-indented, with the hook block at three tabs. Edit it
  with a byte-exact replacement, not by eye.
