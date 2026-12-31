# Plan 87: performance with heavy mods

Asked for by the user on 2026-12-30. The aim is a heavy load of mods (Calamity), not vanilla, which has room to spare.

## Where the time goes (measured 2026-12-30, the user's mods, 900 ticks; a tick may take 16.7 ms)

- The window needs about 4 ms a frame in a forest, a fight and a cave, about 5 ms in the fight with the mods: not the limit.
- The game without mods: 0.2 ms a tick when quiet, 3.4 ms with 200 NPCs and 1,000 shots.
- With the mods the crowd took about 48 ms, 36 of them in Calamity. Homing shots look at all 200 NPCs each, and every value they read was a call into the game: about 1.7 million a tick.

## Round 1 (done)

1. **Values come together and are kept** (`lately` in `rust/mods/api/src/lib.rs`, `block` in `mods/reach.rs`): the second question about an NPC, a shot or the world brings all its plain values, the fifth
   NPC asked about brings all NPCs. They are asked for anew once the game has run or the thing was changed, so a mod reads what it read before.
2. **Mods are built for speed** (`opt-level = 3` for all; before, only those that run whole). Calamity's module: 27.5 MB instead of 24.6.
3. **Less work at each call into a mod**: its time is booked by number instead of by name, and the time limit counts the clock's beats instead of asking the system for the time.
4. `trs_host --ticks` lists the 20 dearest functions of mods (`[FUNCTION]`).

| `trs_host --ticks 900 --crowd` | Before | After | Calamity alone |
|---|---|---|---|
| 200 NPCs, 1,000 shots | 48.2 ms | 37.0 ms | 35.8 to 23.7 |
| 100 NPCs | 8.6 ms | 7.9 ms | 4.9 to 4.2 |
| quiet | 3.6 ms | 3.2 ms | 1.4 to 1.0 |

"Before" is the installed Calamity on the new game. One run each; single runs differ by some percent.

**Is it the same game?** Calamity built with `--features tmod_rt/check` asks for every kept value again and stops at a difference: none in 900 ticks with the crowd. Before and after make the same number
of calls, the player ends in the same place, and the same seven functions fail (they failed before). Without mods the fingerprint of what is sent is equal. With Calamity that fingerprint differs from run
to run even with the same build, so it says nothing there. `mods_wasm.rs` compares the values that come together with those one by one.

**Installed mods gain only after they are translated again** (`made` is 15). Until then they run as before.

## Round 2 (done): the four fixes the user ordered on 2026-12-30

1. **Entering a world.** `List.Contains` (`has` in `rt/src/more.rs`) copied the whole list at each question, and Calamity asks one for every tile of the world: fixed, for every mod. Tiles of a column come in
   runs (`lately::Run`), numbers in sets and dictionaries are found by a plain hash, and the text builder of the window mods copies whole texts. This work was **not** a freeze in the game, as round 1 said: the
   window waits for the second tick behind its loading page, so it is loading time.
2. **Cheaper calls for each shot.** The answers of `is_so` about lists of kinds, the marks (`mark`) and "is this kind of the rogue class" (hundreds of comparisons) are kept (`lately::Said`, `Known`). No call is left out:
   nothing says for sure that a mod would do nothing in it. Marks are asked for anew when `marks_changed` of the game or an own change says so.
3. **Homing shots.** A search through all creatures brings only what says whether one is a target (`search_npcs`, `lately::SEARCHED`), and nothing of empty slots; place and size are read with one look (`pair`);
   `clear_line` is written out (a test holds it against vanilla's on 180,000 ways). 5 to 10 % each: what is left is the mod's own loop over all creatures.
4. **What goes to the window.** Measured first (`[SENT]`): of the 430 KB a tick in the crowd nearly everything changes each tick, so "send only what changed" would save about 1 % and was **not built**. Reading takes
   0.03 ms. The writing itself is cheaper: whole numbers, lists and names at once instead of byte by byte. The bytes are the same, no new version of the link.

| `trs_host --ticks 300`, first tick included | Before (round 1) | After |
|---|---|---|
| quiet | 6.1 ms | 4.8 ms |
| 20 NPCs, 60 shots | 9.0 ms | 7.3 ms |
| 200 NPCs, 1,000 shots | 38.6 ms | 34 to 35 ms |
| the longest tick (entering the world) | 0.95 s | 0.68 s |
| packing in the crowd | 1.5 ms | 1.2 ms |

"Before" and "after" are the same Calamity sources, each built with its own API. Calls, the place where the player ends and the failing functions are equal; the `check` build found no old value (900 ticks of the fight,
600 of the crowd); without mods the fingerprints are equal.

**Lessons.** The debugger's stacks end at the first function of a mod, which made two of the first readings wrong. `TRS_PERF_MAP=1` writes where each function of the mods lies, and wasmtime keeps a chain of frames that
can be walked from there. And two "faster" versions were slower than what they replaced until they were timed alone.

## Not done

- The crowd still takes twice the time a tick has. It is a load for measuring, far more than a usual fight.
- Entering a world: Cheat Sheet 0.3 s, Calamity 0.23 s, Recipe Browser 0.2 s. The start of the game with these mods before that takes about 3.6 s.
- The homing shots in the crowd (`tiny_flare_ai`). Those that look along a line at every creature: done in plan 88.
- Vanilla's own list of ideas is in `77-step-12-threads.md` (O1 to O17).
