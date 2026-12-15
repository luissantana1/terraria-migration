# Terraria port: rules for agents

- **Validation:** read `VALIDATION_RULES.md` before testing anything. In short, the same input must give the same
  gameplay and visual output as vanilla, unless the user decided the difference. Oracle hashes are not a gate any
  more; since 2026-12-15 a sub-step only has to compile (`cargo build`, server and host C# builds with 0 errors); the full gate set runs only for a major change (shared code, a snapshot bump, a wire-format or input change; ask if unsure). The automated gameplay and visual tests are the checks.
- **Plans:** `PLATFORM_ARCHITECTURE.md` §11 gives the order of work; `plans/` has one document per step. Step 7 is
  closed: plan 69, "7g7 status (close-out of step 7)", "Handoff (after step 7)" and the leftovers L1-L4 (done to
  snapshot v38; their open items are listed there). Plan 68 is lighting, 67 world layers. Step 8 (UI and audio) is plan 70, in progress: 8a, 8b1-8b5, 8c1, 8c2 done; 8d1 at "8d1c status" (final). 8d2 at "8d2a status": 8d2a part 1 (snapshot v48, the carried row), part 2 (bits 15-16) and part 3 (client clocks) done; 8d2a is closed: 8d2a-4a (RightClick, entry 896), 8d2a-4b (LeftClick, entry 897, kind B) and 8d2a-4c (battery, effects; "8d2a close-out"); 8d2b (kinds D and A, the battery; plan 70 "8d2b status"); 8d2c (kind E, entry 900: the gate native, the swap bodies as host CALLs; plan 70 "8d2c status"; "8d2c2 status" and decisions 37-39: the headless server achievements guard, rewriter mode achievements-server-guard); 8d2d (kind F, entry 901; plan 70 "8d2d status": the hide-icon clicks, the managed hide flip as CALL op 7, hide battery 23 states 0 mismatches); 8d2d2 (plan 70 "8d2d2 status": the hide-icon clicks extracted from `Main.DrawInventory` by `tools/rewriter --mode inventory-hide-extract`, so the battery runs the vanilla code); next: 8d2e (chests and banks: parts A, B, A5-A6 and C done; C is snapshot v49, approved by decision 40; next D, the native chest clicks). The user's decisions are plan 70's "Decisions" lists (1-39); the C# calls still left
  are plan 63's "Host table".
- **8a tools:** `tools/rewriter --mode audio-trace` and `--mode ui-record` (plan 70, "8a status"); the UI probe records
  per-layer draws, which each sub-step compares per call against vanilla.
- **Snapshot:** v50 (v50 adds the blocked-slot pulse, plan 70 8d2f, decision 52). Every version bump and every new client-kept value or input bit needs the user's OK first.
- **Paused:** the smart cursor's switch from the C# service to the Rust lookup (plan 70, "8c1 part 14"); it resumes
  only on the user's go.
- **Code:** never hand-edit `server/` or `host/`; change them only through `tools/rewriter`. Commit locally with
  explicit paths; never push unless the user asks.
- **Waiting on the user:** the visual validation, the steps 5 and 6 frame comparisons and the client play tests need
  their quiet machine. Do not start or schedule them until the user says so.
- **Saves and processes:** never write the real saves (`~/.local/share/Terraria`) or the sandbox originals
  (`~/.cache/ref-sandbox-1`); the oracle runs on copies. Stop processes by PID, never `pkill -f`. Never edit a running
  `tools/*.sh` in place (write a new file and move it over).
- **Shell:** the Bash tool runs zsh, which does not word-split: write environment variables out on each command, and
  check the `[run-config]` line after oracle runs.

