# Terraria port: rules for agents

- **Validation:** read `VALIDATION_RULES.md` before testing anything. In short, the same input must give the same
  gameplay and visual output as vanilla, unless the user decided the difference. Oracle hashes are not a gate any
  more; every change gets a smoke test, and the automated gameplay and visual tests are the checks.
- **Plans:** `PLATFORM_ARCHITECTURE.md` §11 gives the order of work; `plans/` has one document per step. The current one
  is plan 69 (entities, dust, backgrounds, shaders, platform step 7; 7a is done, 7b is started (read-back audit done; part 1 has NewDust, SolidCollision and the UpdateDust head with blocks 258-172 ported (`ff433b0`); UpdateDust blocks 182-269 (Dust.cs 685-1138) are ported (`28dc26a`); blocks 159-247 (Dust.cs 1139-1471) are ported (`2cbaf3b`, the per-dust update takes the pool and the index); blocks 43-268 and the chain tail (Dust.cs 1472-1903) are ported (`29dac19`); UpdateDust is complete (Dust.cs 1904-2496, `3d3045e`, with the per-pass `update_dust`), CloneDust/QuickDust (`e092087`) and WetCollision (`3311718`) are ported; data check done (2026-12-06): NewDust and UpdateDust equal vanilla on the dust fixture, 0 mismatches over 332 types and 120 ticks, three scenarios; next: the native world adapter for `DustWorld` and the smoke test: see plan 69 "7b data check"; the draw-time colour and the gaps are listed there); gore (7b): `NewGore`, `NewGoreDirect`/`NewGorePerfect`, `GetAlpha`, the cloud, spark and water-line helpers are ported (`b62d9c2`, `1cf397b`); `Gore.Update` blocks 313-928 and 770-774 are ported (`57d4f5b`, `f402747`, `94cfb9e`, `385e5ee`, `5d7f258`, `0480c5b`; `GoreWorld` is a `DustWorld`; resume at Gore.cs 929, the else of the 411-430 block, which needs `Collision.TileCollision`/`SlopeCollision` and a sound and ripple hook first; see plan 69 "7b gore update 2"), then the rest of Update (to 1156), Leaf/Sail, `update_gores`, the GORE_DUMP probe and `examples/gore_check`; 7a was (plumbing and the headless draw-recording spike: NPC, projectile and dust draws are recorded; the one gap, projectile 466 through `DelegateMethods`, goes to 7c-7e; see the 7a spike result and the Handoff in plan 69).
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

