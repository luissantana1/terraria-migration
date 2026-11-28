# NPC AI style port: shared brief

Terraria's NPC AI is being ported from C# to Rust (plan 56). Policy: port first, smoke checks only. The port must
build and run without crashing or logging native failures. Exact parity is checked in a later pass, but aim for it:
the same arithmetic, the same order of random draws, and the same host calls in the same order.

Pristine source: `/home/luis/games/Terraria-port-decomp/terraria-reference/decompiled-pristine/Terraria/NPC.cs`.
`AI()` starts at line 19865, with one `if (aiStyle == N)` block per style; some blocks only call `AI_0NN_*()`.

**Read first:** the module comment and the pump/command sections of
`rust/crates/terraria_rs/src/npc.rs`, which give the record, the state, the command kinds, the id ranges, the
native RNG and the helpers. Then read `csharp/common/PortDiag/NpcBridge.cs`, which has the command loop,
`PresentationFamilies` / `ServiceFamilies` and the route table.

## Your files

**Rust:** `rust/crates/terraria_rs/src/npc/ai_<NNN>.rs`, a child module of `npc`. A stub with `ADMITTED = false` and
`advance` already exists and is wired into dispatch and the route table. A big style may add a directory
`npc/ai_<NNN>/` of submodules declared from its own file.

**C#:** `csharp/common/PortDiag/NpcStyle<N>.cs`, a partial of `NpcBridge`, implementing
`static partial void PresentationStyle<N>(...)` / `ServiceStyle<N>(...)` (already declared and called in NpcBridge.cs)
for your own ids only (`style*100+n`, or the overflow block `20000+style*1000+n`).

**Do NOT edit npc.rs, NpcBridge.cs or any other shared file**: everything is pre-wired and many agents work in
parallel. A helper you need goes in your own file; a missing input becomes a service id.

## Rules

- **Pristine logic, written as a phase machine.** Run it on the record. Whenever pristine needs the host, yield a
  command and set `phase`/`waiting`. The host is needed for:
  - dust, gore, sound and light (presentation id);
  - spawning;
  - SendData;
  - anything that touches the world or other entities beyond the context tables;
  - a fact not in the inputs. Add an input field only if it is cheap and clearly general; otherwise use a service id
    that returns a value.
- **Draws.** `Main.rand` draws come from the native RNG; draws inside host commands happen in C#, in order.
- **Locals that survive a yield** go in the scratch/extra slots.
- **No crashes.** An unexpected state returns an error code, which makes C# fall back to managed for that call.
- **Semantics to keep:**
  - `Center` is position plus the float halves.
  - FNA `Vector2 / float` is a reciprocal multiply (`fna_div`).
  - `Math.Sqrt` on floats is computed in double.
  - `(double)x < c` comparisons stay in double.
  - Integer casts truncate.
  - Use `TargetClosest` / `HasValidTarget` from npc.rs; don't rewrite them.
- **Admitting a style.** Set `ADMITTED = true` only when the whole style is ported. A partial port can still be
  admitted per type, by making the route function check the type.

## Build and report

- `cd rust && cargo build --release && cargo test --release -p terraria_rs`, with focused tests for your style (a
  phase run with a few inputs, checking it does not error and the record changes sensibly).
- C#: `flock /tmp/claude-1000/-home-luis-games-Terraria-port-decomp/5726d07d-f77e-4464-b95f-cfab9cdc28a3/scratchpad/build.lock tools/build-server.sh`
  and `tools/build-host.sh` must both report errors=0. If the errors are in other agents' files, wait a minute and
  rerun.
- Do not run the game, do not commit, and do not touch other agents' files or the generated trees.
- Report concisely:
  - the phases;
  - the presentation and service ids, with what each does;
  - the input fields you added;
  - anything approximated or skipped.
