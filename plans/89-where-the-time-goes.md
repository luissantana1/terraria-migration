# Plan 89: where the time goes in fights with the most enemies

Measured 2026-12-30 (commit 6f1ad461, `made` 18, Intel Iris Xe). Nothing is changed yet. A tick has 16.7 ms. The first tick with a character (about 900 ms: entering the world) is taken out of the averages;
**older notes have it in them**, so their 7.3 ms for a usual fight is really about 4.5, and 33 in the stress run about 30.

## The game, one tick in ms

| 200 creatures and … | vanilla | with the user's mods | slowest 1 % |
|---|---|---|---|
| no shots | 0.6 | 5.8 to 6.3 | 13 |
| 200 shots | 1.2 | 9.4 to 10.4 | 14 to 16 |
| 1,000 shots (stress) | 3.3 | 31 | 54 to 72 |
| Devourer of Gods, 104 creatures, 60 shots | | 4.3 to 4.5 | 9 |

"50 creatures" of Calamity are 200 as well: worms bring their bodies.

**200 creatures, 200 shots, by samples (10.5 ms with the packing):** creatures 3.3, shots 3.2, what mods draw 1.5, packing 0.9, players 0.8, the mods' ticks 0.4, world 0.3.
By who runs: the mods' own code 4.3, the game answering them 2.1, calling into them 0.9, the game itself 3.2.

1. **Cheat Sheet and Recipe Browser: 2.3 ms, with their windows closed.** Measured without them: 10.4 to 8.1, the slowest 1 % 15.5 to 9.7; in an empty world 1.9 to 0.8. They run whole, in our interpreter:
   `player_draw` 0.68, `npc_all_pre_ai` 0.44 (200 calls), `player_start` 0.43, shots 0.14.
   Their clean-up (`Vm::tidy`, `rt/src/whole.rs`) stops the tick for 5 to 8 ms every one or two seconds, up to 15: these are the spikes.
2. **Calamity's hooks for every creature: 1.1 ms** (`npc_all_pre_ai` 0.5, `regen` 0.4, `post_ai` 0.2). 0.3 of the first is one list that is copied at each read (`Store::get`, `rt/src/more.rs`).
3. **Shots against creatures: 1.5 ms of the game's own code** (`damage_pve`, `in_reach`; vanilla's loop over 200 creatures for each shot); 4 ms and more in the stress run.
4. **Crossing between mod and game:** values asked one at a time (`reach::value`) and all creatures fetched again after each call (`search_npcs`), 0.8 ms together, without the crossing itself.
5. **Calamity's extra drawing: 0.8 ms.** The creatures' own AI: each little (below 0.06 ms), together about 1 ms.

In the stress run 23 of 32 ms are shots, 6.9 of them the homing of `tiny_flare` alone (560 at once, which no usual fight has).

## The window, one frame in ms (60 frames a second held in all three)

| | empty | 190 vanilla | 190 Calamity |
|---|---|---|---|
| work, without waiting | 7.8 | 8.8 | 10.7 |
| of it the graphics card | 4.4 | 4.6 | 4.9 |
| tiles | 1.1 | 1.2 | 1.6 |
| interface | 0.2 | 0.3 | 0.7 |
| handing over to the card | 0.5 | 0.7 | 1.2 |

So drawing is not where it is lost. **Open:** in the Calamity scene the number of pictures loaded grew all the time (1,352 to 3,534 in 20 seconds, only 27 MB); the cause is not looked for yet. A few enemies were drawn as
boxes there (2,354 of 189,000).

## What would gain most (guesses from the numbers above)

- Interpreted mods: clean up a little at a time; do not call hooks of theirs that have nothing to do. Up to 2 ms, and the spikes.
- Lists read without a copy: 0.3 ms, small change.
- Sort creatures by place once a tick, so that a shot only meets those near it: about 1 ms, much more with many shots. Must keep vanilla's order.

## How it was measured

`trs_host --ticks --crowd/--boss` with a sampler of our own (a preloaded library, one sample a millisecond of computing, names of the mods' functions from `TRS_PERF_MAP=1`), and `tools/capture-port.sh` with `TRS_STAGES=1` and a script
of `npc` events. Kept in `~/.cache/trs-bench` for comparing later. The `[MOD]` totals count a call within a call twice, so with many shots they can be larger than the tick: the samples are what counts.

## Built 2026-12-31: the two mods that run whole (`made` 19)

| | before | now | without the two mods |
|---|---|---|---|
| empty world, a tick | 1.94 | 1.42 | 0.79 |
| slowest 1 % | 7.0 | 1.7 | 1.2 |
| 200 creatures, 200 shots | 10.40 | 9.50 | 8.11 |
| slowest 1 % | 15.5 | 10.6 | 9.7 |

- **The clean-up goes in small pieces** (`Vm::tidy`): a round looks at some objects after each call and sweeps some, in step with how many are made. What is written into an object that was looked at already is looked at
  again (`changed`; every way to write into an object must go through it). Bursts of 5 to 8 ms are now 1, at most 2. A mod built with `--features tmod_rt/profile` looks at everything once more at the end of each round and says how many were
  missed (`TIDY … lost`): 0 in all rounds.
- **Values asked by name** (`G.Named`) are looked for once per name, in Rust, instead of in a list of the interpreted program at each question.
- **Fewer steps:** `x ??= …` getters, two places at once, a comparison with its jump, counting up (`quicken`); short copies stay in the module; lists of stations are emptied in one step; the layers of the window are made once.
- **Hooks with nothing to do are still called:** nothing says for sure that a mod's `PreAI` would do nothing. It is cheaper instead (0.44 to 0.30 ms for 200 creatures).
- What is left of the two (1.4 ms with 200 creatures) is mostly the mods' own work each tick: Cheat Sheet's bar, Recipe Browser's walk over all kinds of tiles.

Checked: translator tests, 50 tests of the game with mods, 24 pictures of both mods' windows by scripted clicks, old against new (the windows are the same; clouds, drops and where a teleport lands are random).

**Found on the way:** the benchmark's crowd makes Calamity's `PermafrostBlast` without the size its boss gives it; the mod's own drawing loop then never ends, and the game stops it after 10 seconds and leaves Calamity's drawing out for the
rest of that run. It cannot come up in play as far as the code shows. The formula that takes out the longest tick hid it. The two "200 creatures, 200 shots" columns above have it on every side.

## In the window, checked for stutters (2026-12-31)

Real 60 Hz clock, screen limited to 60 frames a second, about 190 Calamity enemies.

| Run | Frames/s | Slowest 1 % | Frames over 20 / 25 ms | Frames without a new tick |
|---|---|---|---|---|
| 35 s, before (`made` 18) | 59.9 | 45.1/s | 12 / 1 | 6 |
| 35 s, after (`made` 19) | 59.9 | 47.6/s | 5 / 1 | 0 |
| 5 minutes, after | 60.0 | 50.4/s | 47 / 0 | 19 |

The one frame over 25 ms in the short runs is the script's own screenshot. In the five minutes the window's memory stood still at 2,646 MB and the game's at 941 MB, and no function of a mod failed.
Point Shop before and after: 10 pictures by scripted clicks, at most one pixel differs.

**Found, and fixed the same day: the growing number of pictures.** It rose from 1,352 to about 10,660 in some three minutes and stopped there, with 9,065 more names that have no file.
`npcs.rs` (`prepare`, and the draw before the body) takes `ai[1]` of anything whose `type_` is 1, 59, 147, 184 or 537 for the item a slime holds. A mod's creature that is like
one of these has that `type_` too, and Calamity counts time in `ai[1]`: each value asked for `Images/Item_<ai[1]>`. A creature without frames of its own also had that item drawn inside it
(one with frames is drawn by a branch of its own, without the item), and `ported` left out any creature like a Blue Slime while `ai[1]` was one of `TYPE1_ALPHA_CASES`.
Now `Row::slime_item` answers for vanilla's slimes only, and the other two places ask too whether the creature is a mod's. The same fight: about 1,750 pictures instead of 4,900, no name without a file.
Old and new program in turn, twice each: the same smoothness (25 and 32 frames over 20 ms before, 35 and 31 after; the computer was less even than for the table above).
