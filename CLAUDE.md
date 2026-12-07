# Terraria port: rules for agents

- **Validation:** read `VALIDATION_RULES.md` before testing anything. In short, the same input must give the same
  gameplay and visual output as vanilla, unless the user decided the difference. Oracle hashes are not a gate any
  more; every change gets a smoke test, and the automated gameplay and visual tests are the checks.
- **Plans:** `PLATFORM_ARCHITECTURE.md` §11 gives the order of work; `plans/` has one document per step. The current one
  is plan 69 (entities, dust, backgrounds, shaders: platform step 7). 7a is done (plumbing and the headless draw
  recorder). 7b (dust and gore, `trs_present`): dust is ported and equals vanilla (data check, 0 mismatches); gore is
  ported and its data check passes (plan 69, "7b gore data check"); the native world adapter is in (`ac2c69f`); next: the dust and gore draw, then the client (plan 69, "7b status").
  Plan 69's latest "7b" status section has the exact state; keep this line short and put details in the plan.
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

