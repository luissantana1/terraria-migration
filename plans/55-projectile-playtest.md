# Projectile play test (after ABI 27)

The oracle is a dedicated server with no client player, so these native paths have never run in a real game.
A play test is their first exercise. Goal: no crash, no error lines, and nothing that obviously plays wrong.
Exact fidelity is not the goal (parity work waits until the user asks for it).

## How to run

```bash
tools/run-playtest.sh
```

- Builds the Rust library and the patched client, installs the client into `runtime/`, copies the saves to
  `~/.cache/terraria-playtest/<stamp>/` and starts the game with the native projectile path live
  (`PROJECTILE_LIVE=1`). `tools/run-playtest.sh rust` uses `RUST_LIVE=1` instead.
- Default saves are a copy of the sandbox (character `a2`, world `Kingdom_of_Hoodlums`). `PLAYTEST_SAVES=real
  tools/run-playtest.sh` plays a copy of your own `~/.local/share/Terraria`. The originals are never written; the
  script hashes them before and after.
- When you quit, it prints `reports/playtest-<stamp>/SUMMARY.md` (native failures, exceptions, MISMATCH lines,
  crashes, save check) and keeps the full `client.log` beside it.
- Single player is enough for everything below except PvP. Journey mode makes it easy to get the items.

## What to try

| # | Path (never exercised before) | What to do | Watch for |
|---|---|---|---|
| 1 | Enemy projectiles hitting you (EvP, P26-005) | Stand in front of archers, casters, slimes that spit, a boss with projectiles | Damage taken, knockback, immunity frames, dodges (e.g. Black Belt), death by projectile |
| 2 | Your projectiles hitting enemies (PvE, P26-004) | Bows, guns, magic, thrown, yoyos, flails, whips, spears, minions and sentries | Damage numbers, crits, knockback, piercing, on-hit effects (debuffs, lifesteal) |
| 3 | Fishing (P27-001..003) | Fish in water, lava (lava rod) and honey; use bait, crate potion, sonar potion; an angler quest | Bites, catches, crates, enemy catches (e.g. Blood Moon), sonar text |
| 4 | Golf (P27-006) | Golf club + golf ball on a golf course or any flat area, hole in a cup | Swing strength, ball roll and bounce, scoring |
| 5 | Kites and interruption (P27-007..009) | Fly a kite, then switch items or get hit | The kite releases cleanly |
| 6 | Shimmer (P27-005) | Throw items/projectiles into shimmer liquid | Projectiles react, nothing freezes |
| 7 | Reflection (P27-004) | Fight an enemy that reflects projectiles (e.g. Selenian, Desert Spirit area) | Reflected shots behave and can hurt you |
| 8 | Tile cutting and powders (P26-005) | Swing at grass/vines, throw purification/vile powder | Plants cut, powder converts |
| 9 | Pets, minions, light pets (AI styles 26, 62, 67, 124, ...) | Summon several | They follow, attack, do not vanish or crash |
| 10 | PvP (P26-005), optional | Needs a second player (multiplayer, both hostile) | Hits between players |

## Report

Send `reports/playtest-<stamp>/SUMMARY.md` (or just describe what looked wrong). Anything that crashes or logs an
error gets fixed first; things that only look a bit different go to `plans/p25-validation-notes.md` for the parity
phase.

## Results

- 2026-11-28 `reports/playtest-20261128-025801`: unplayably slow (bridge flags re-read environment variables on every
  tile access); fixed by `PortDiagEnv` (LOG.md, "Play-test slowdown fixed").
- 2026-11-28 `reports/playtest-20261128-031222`, PROJECTILE_LIVE=1, sandbox saves: normal speed (user), exit 0, 0 native
  failures, 0 exceptions, 0 MISMATCH, saves unchanged. The client log shows 9 NPC damage and 3 player damage rolls in the
  session. Which checklist items were exercised: to be filled in from the user's report.

### Automated play test

`tools/run-projectile-playtest-auto.sh` runs the scripted version of this checklist with the local player (scenarios 1-9 above
except PvP), screenshots each scenario and writes `reports/playtest-auto-<stamp>/REPORT.md` with PASS/FAIL per scenario.
`PROJECTILE_PLAYTEST_ONLY=05,07` runs a subset; `PLAYTEST_SKIP_BUILD=1` uses the installed client.

- 2026-11-28 `reports/playtest-auto-20261128-033419` and `-034122`: first runs; found sentries dying on landing, the drill
  release divergence, the lost minion spawn info, and script issues (EvP knockback into the shimmer pool, pet check, kite timing).
- 2026-11-28 `reports/playtest-auto-20261128-035401-minion-bug-repro`: minion not restored after death (bridge before the fix).
- 2026-11-28 `reports/playtest-auto-20261128-040053`: **PASS**, all seven scenarios (details and counters in LOG.md,
  "Automated client play test"). PvP not covered (needs two clients). Lava and honey bites are random in a ~15 s window
  (pass needs native checks there, bites only in water).
