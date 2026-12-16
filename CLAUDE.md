# Terraria port: rules for agents

- **Validation:** read `VALIDATION_RULES.md` before testing anything. In short, the same input must give the same
  gameplay and visual output as vanilla, unless the user decided the difference. Oracle hashes are not a gate any
  more; since 2026-12-15 a sub-step only has to compile (`cargo build`, server and host C# builds with 0 errors); the full gate set runs only for a major change (shared code, a snapshot bump, a wire-format or input change; ask if unsure). The automated gameplay and visual tests are the checks.
- **Plans:** `PLATFORM_ARCHITECTURE.md` §11 gives the order of work; `plans/` has one document per step. Step 7 is
  closed: plan 69, "7g7 status (close-out of step 7)", "Handoff (after step 7)" and the leftovers L1-L4 (done to
  snapshot v38; their open items are listed there). Plan 68 is lighting, 67 world layers. Step 8 (UI and audio) is plan 70, in progress: 8a, 8b1-8b5, 8c1, 8c2 done; 8d1 at "8d1c status" (final). 8d2 closed (8d2a-8d2g; plan 70 "8d2 close-out": full gate set clean at v50, cbb8322); 8d3-8d6 closed compile-only (v51-v54; plan 70 "8d6 close-out"); the end-of-8d full gate set ran clean at 51f8902 (plan 70, 97f6733; the three empty sections forced by fixtures, 997bd16): 8d CLOSED. 8e1 (cursor, mouse text, tooltips, hovers, interact icon, death screen; parts a-k) built compile-only, close-out 76175cf; its follow-up (snapshot v55, command kinds 13-15, the skip text) built; 8e2 (chat) built compile-only, close-out 46068ec. 8e3 (NPC chat, signs, hair and dresser windows) built compile-only with decisions 107-111 (v56, command kinds 16-18, CALL ops 17-18, player unit count 58, 928 entry slots), last commit 91f963b; chat send (8e2m) and the NPC choices (8e3e) deferred. Next: 8f (needs the user's go). The user's decisions are plan 70's "Decisions" lists (1-70+); the C# calls still left
  are plan 63's "Host table".
- **8a tools:** `tools/rewriter --mode audio-trace` and `--mode ui-record` (plan 70, "8a status"); the UI probe records
  per-layer draws, which each sub-step compares per call against vanilla.
- **Snapshot:** v58 (v58, decision 118, adds the map block (spawn tiles, potion-of-return positions, golf ball, per-player death markers, per-NPC map heads and positions) and the pylon and revenge marker lists, decision 118; v57 (v50 the blocked-slot pulse, decision 52; v51 the per-tick client-effect section, decision 56, with kinds 24 coin state and 25 glow; v52 the open bank and shop rows and `npcShop`, decision 65; v53 the four bank coin totals and the shop custom prices, decision 68; v54 the nearby crafting stations, decision 74; v55 a 3,189-byte UI section: death screen, hover rows, tooltip stats, decisions 94-99; v56 grows the UI section to 5,252 bytes with `talkNPC`, `npcChatText` and the open sign's text, decision 107; v57 sends the sign text length-prefixed at its real length (open, hovered and edited sign), decision 116). Every version bump and every new client-kept value or input bit needs the user's OK first.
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

