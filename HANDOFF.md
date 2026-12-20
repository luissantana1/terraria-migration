# Handoff: project state when development paused (2026-12-20)

The user paused development on 2026-12-20 "until notice". Read this first, then `CLAUDE.md`, `VALIDATION_RULES.md` and
`PLATFORM_ARCHITECTURE.md` §11. **Start nothing until the user says so.** When they do, ask which item below they want.

## Where the project stands

- **Goal:** Terraria ported to native Rust/Vulkan, the same input giving the same gameplay and look as vanilla
  (`VALIDATION_RULES.md`). 1.0 needs every step through 15b ("No C# left"). The order of work is
  `PLATFORM_ARCHITECTURE.md` §11.
- **Steps done:** 0b, 1-9 and 10a.
- **Step 10a (plan 72):** the C# client and FNA are retired. The native client (`rust/crates/trs_client`) plays
  against the headless C# host over loopback.
  - **Snapshot:** v60.
  - **Command kinds:** up to 27.
  - **Typed link frames:** down 0x81-0x94, up 0x90-0x92. The next free are down 0x95 and up 0x93.
- **10a visual follow-up, rounds 1-9 (2026-12-20):** every bug the user found while playing was fixed and compared
  with vanilla using scripted captures. That covers the splash, sky, minimap, background flicker, hits, lighting, the
  held item, death, liquids, the minecart, the interact icon, cracks, wires, the NPC hover name, the splash on resize
  and frame pacing. The full list of rounds and commits is in plan 72, from "10a visual follow-up status" to
  "10a visual follow-up, round 9".
- **Head:** `2f65e37` (round 9), plus the documentation commits after it, all on `master`. It is **not pushed**:
  origin is at `759a006`, about 1,510 commits behind. Push only when the user asks.
- **Next step:** 10b, gameplay fully native (plan 72 has about 59 parts, roughly 129k estimated Rust lines). **It
  waits for the user's go.** After 10b comes 11-15b (threading, scheduler, netcode, mod loader, world generation,
  then the last C#).

## How to see it and check it

- **Play it (the user):** `tools/run-native-preview.sh`. It copies the sandbox into the `preview` slot, with port
  27199 and `TRS_INPUT=1`. The user's checklist is `tools/PLAYTEST_10.md`. Don't change the script without asking.
- **Agents check visuals themselves first**, with the scripted port and vanilla captures (the user's rule,
  2026-12-20):
  - Build first: `cargo build --release -p trs_client` (the capture script doesn't build), plus
    `tools/build-server.sh` after a C# change.
  - Port side: `tools/capture-port.sh <scene>`.
  - Vanilla side: `tools/build-vanilla-capture.sh` once, then `tools/capture-vanilla.sh <scene>`. `CAP_WINDOW=1`
    shows the vanilla window.
  - Compare: `tools/compare-captures.sh <scene> <date>`, which writes side-by-sides and diffs under
    `scratch-repro/visual/compare/`.
  - Scenes: surface, forest, cave, death, census and arena. The arena runs the PLAYER_CENSUS arena (45 phases, about
    15 minutes per side). Trim it with `tools/trim-arena-script.py` and `SCRIPT_OVERRIDE=<absolute path>`.
  - Judge each pair yourself at 2-3x crops (`scratch-repro/visual/pngcrop.py`). Don't trust the whole-frame diff
    numbers. Random things are not differences: clouds, lightning, NPCs, launch velocities, tombstone style.
- **The pitfalls that cost time** are listed in `CLAUDE.md` under "Visual captures". The worst were a stale client
  binary, the vanilla probe counting draw frames instead of updates, a capture directory overwritten before judging,
  and dedicated-server branches (`Main.dedServ`) skipping code the local player needs.

## Open items (nothing in progress)

**For the user to check by playing:**
1. **Splash on resize:** the agents couldn't reproduce the splash not filling a maximised or full-screen window on
   this Wayland machine. They made a defensive fix: the layout now follows the swapchain's real size every frame.
2. **Smooth movement:** the client is now paced by vsync alone, and 90% of frames take 16-17 ms. The start-up line
   `[client] pace:` should say Vsync. On a display faster than 60 Hz it says Limiter, which can still stutter.
3. **Audio:** the listening check (`TRS_AUDIO=1`, `--features audio`) hasn't been done.
4. **Input:** `tools/PLAYTEST_9.md` parts B and C. They decide whether `TRS_INPUT=1` becomes the default.

**Known remaining visual differences** (causes in plan 72, round 9):
- the minecart's back rope;
- flame dust at the lava surface;
- the last heart's pulse phase;
- grass dust under the feet during a sword swing;
- vanilla's black fade-in after respawn;
- a small knot drawn at the end of the rope (the port only);
- wire details: `Main.noTrapsWorld`, the temple-window walls in dual-dungeon worlds, the detection rectangle of tile
  423;
- the interact icon's wand ammo and biome-torch hold style.

**Not covered by any capture scene:** door and chest hover, wires actually placed, and a dark cave lit only by a held
torch.

**Owed from earlier steps:**
- the vanilla draw compares for the step 8 scenes;
- the `.map` and native-light checks;
- batteries and live senders for command kinds 11-22;
- plan 71's parity checklist (step 9);
- the smart cursor's move from the C# service to the Rust lookup (paused, plan 70 "8c1 part 14").

## Rules a new agent must keep (summary of CLAUDE.md and the user's decisions)

- **Never write the user's data:** not the real saves or config (`~/.local/share/Terraria`), and not the sandbox
  originals (`~/.cache/ref-sandbox-1`). Work on copies. The write guard enforces this; the host exits with code 97.
- **`server/` and `host/`:** never hand-edit them. Change them only through `tools/rewriter`.
- **Commits:** commit locally with explicit paths. Never push unless asked.
- **Processes and scripts:**
  - Stop processes by PID, never with `pkill -f`.
  - Never edit a running `tools/*.sh` in place: write a new file and move it over.
- **Shell:** the Bash tool runs zsh, which doesn't word-split. Write environment variables out on every command.
- **Ask the user first** before:
  - every snapshot bump;
  - every new client-kept value, input bit or command kind;
  - using Opus for subagents (build agents use Sonnet).
- **Gates:**
  - A sub-step only has to compile: `cargo build`, and the server and host C# builds with 0 errors.
  - The full gate set runs for major changes.
  - Identity runs: 3 runs, which must give md5 `8e8957b8`.
  - Sound table check: `gen-sound-effects.py --check`, 746 sites.
- **Pace:** split big steps into sub-steps and stop after each one. The project is a hobby on a budget, so work
  cheaply and report usage only when asked.
- **Validation:** the visual and play checks end with the user, but agents compare against vanilla first.

## Disk and leftovers

- **Disk use:** `scratch-repro/` is about 13 GB of capture and run output, gitignored, and safe to prune with the
  user's OK. `runtime-slots/` is 1.1 GB and `rust/target/` 17 GB.
- **Processes and tree:** no game processes are left running, and the tree is clean.
