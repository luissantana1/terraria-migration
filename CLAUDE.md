# Terraria port: rules for agents

- **Validation:** read `VALIDATION_RULES.md` before testing anything. In short, the same input must give the same
  gameplay and visual output as vanilla, unless the user decided the difference. Oracle hashes are not a gate any
  more; every change gets a smoke test, and the automated gameplay and visual tests are the checks.
- **Plans:** `PLATFORM_ARCHITECTURE.md` §11 gives the order of work; `plans/` has one document per step. The current one
  is plan 69 (entities, dust, backgrounds, shaders: platform step 7). 7a and 7b are done (7b: dust and gore in
  `trs_present` and the native client behind `TRS_DUST=1`); 7c part 2 is done; 7c part 3: the trail table (snapshot v4) is generated (`tools/gen-npc-trail-readers.py`) and types 21, 31, 73 are done; the town block: rows (`tools/gen-npc-town-sets.py`), CanTalk table (`tools/gen-npc-cantalk.py`), emote pool, `ai[0]` 0, 2, 5, 11 for types 17, 18, 22, 38, 107; the plain town group covers 59 types (`ai[0]` 0, 2, 5, 6, 9, 10/13, 11, 12, 14/24, 15, 18, 25, 1001); 7/19, 3/4, 16/17 wait for the emote-pick port (plan 69, last "7c part 3" status and Handoff).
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

