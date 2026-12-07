# Terraria port: rules for agents

- **Validation:** read `VALIDATION_RULES.md` before testing anything. In short, the same input must give the same
  gameplay and visual output as vanilla, unless the user decided the difference. Oracle hashes are not a gate any
  more; every change gets a smoke test, and the automated gameplay and visual tests are the checks.
- **Plans:** `PLATFORM_ARCHITECTURE.md` §11 gives the order of work; `plans/` has one document per step. The current one
  is plan 69 (entities, dust, backgrounds, shaders: platform step 7). 7a and 7b are done (7b: dust and gore in
  `trs_present` and the native client behind `TRS_DUST=1`); 7c part 2 is done; 7c part 3: the town block's frame part is ported except the emote batch (plan 69, last "7c part 3" status and Handoff); the native client's NPC layer (`TRS_NPCS=1`) draws 85 checked types with their town effects, and its `ai[0]` 7/19, 3/4 and 16/17 bubbles (`PickNPCEmote`, snapshot v7; the headless pair check passes and the NPC emote bug is fixed: plan 69, "7c part 4 status (2026-12-07, the overlay removed; the NPC emote bug fixed)"). The glows follow the snapshot's visual clocks (plan 69, "7c part 4 status (2026-12-07, the clocks)"). The 16/17 emote side reads the snapshot's entry counters (plan 69, "7c part 4 status (2026-12-07, the pre-call counters)").
  7c part 5 census: `tools/gen-npc-port-status.py` (697 types, 85 drawn; plan 69, "7c part 5 status").
  7c part 5 sweep: `tools/npc-sweep-status.json` and `tools/gen-npc-ported-draw.py` (256 types drawn; aiStyle 3 singles continue (468, 481 done); plan 69, "7c part 5 status (2026-12-07, aiStyle 3, the vortex and stardust group ...)").
  Plan 68 (lighting, step 6) keeps its "Handoff" section, which says where the lighting work stands. Plan 67 is world
  layers (step 5), 66 assets, 65 the window and Vulkan renderer, 64 the gameplay test, 63 the simulation interface.
- **Code:** never hand-edit `server/` or `host/`; change them only through `tools/rewriter`. Commit locally with
  explicit paths; never push unless the user asks.
- **Waiting on the user:** the visual validation, the steps 5 and 6 frame comparisons and the client play tests need
  their quiet machine. Do not start or schedule them until the user says so.
- **Saves and processes:** never write the real saves (`~/.local/share/Terraria`) or the sandbox originals
  (`~/.cache/ref-sandbox-1`); the oracle runs on copies. Stop processes by PID, never `pkill -f`. Never edit a running
  `tools/*.sh` in place (write a new file and move it over).
- **Shell:** the Bash tool runs zsh, which does not word-split: write environment variables out on each command, and
  check the `[run-config]` line after oracle runs.

