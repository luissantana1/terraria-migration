# Terraria port: rules for agents

- **Validation:** read `VALIDATION_RULES.md` before testing anything. In short, the same input must give the same
  gameplay and visual output as vanilla, unless the user decided the difference. Oracle hashes are not a gate any
  more; every change gets a smoke test, and the automated gameplay and visual tests are the checks.
- **Plans:** `PLATFORM_ARCHITECTURE.md` §11 gives the order of work; `plans/` has one document per step. Step 7 is
  closed: plan 69, "7g7 status (close-out of step 7)" and "Handoff (after step 7)". Plan 68 is lighting, 67 world layers. Step 8 (UI and audio) is plan 70; its latest Handoff is "Handoff (after 8a)".
- **8a tools:** `tools/rewriter --mode audio-trace` and `--mode ui-record` (plan 70, "8a status"); the UI record covers the HUD (43 layers) and the chat and NPC chat states; inventory and crafting are blocked (plan 70, "8a status (final)").
- **Code:** never hand-edit `server/` or `host/`; change them only through `tools/rewriter`. Commit locally with
  explicit paths; never push unless the user asks.
- **Waiting on the user:** the visual validation, the steps 5 and 6 frame comparisons and the client play tests need
  their quiet machine. Do not start or schedule them until the user says so.
- **Saves and processes:** never write the real saves (`~/.local/share/Terraria`) or the sandbox originals
  (`~/.cache/ref-sandbox-1`); the oracle runs on copies. Stop processes by PID, never `pkill -f`. Never edit a running
  `tools/*.sh` in place (write a new file and move it over).
- **Shell:** the Bash tool runs zsh, which does not word-split: write environment variables out on each command, and
  check the `[run-config]` line after oracle runs.

