# Plan 90: the second list of optimizations

Asked for by the user on 2026-12-31: "try 9, 12 and 14 first, later 1, 2, 3, 4, and finish with 6, 7". Try means: measure, keep what helps. Same picture, same game.
Measured on an Intel Iris Xe, i7-1255U, the fight with Calamity of plan 89 in the window (35 s), 60 fps cap.

| No. | What | State |
|---|---|---|
| 9 | Send the window only what changed | tried; only the look for changed ground was worth it |
| 12 | One shared copy of the world | done another way; the window's memory 2,613 to 438 MB |
| 14 | Draw the ground on the graphics card | the lit blocks are cut there; 1.0 ms less a frame |
| 1 | Shots only check creatures near them | built: 1.17 to 0.73 ms with 200 creatures and 200 shots |
| 2 | Keep finished blocks of ground | measured, not built: at most 0.7 of 16.7 ms a frame, 8.6 of them idle |
| 3 | Calamity's lists without copying | built (`Store`) |
| 4 | Fewer questions between mods and game | built: buffs of a creature at once, cheaper search and names of pictures |
| 6 | Another memory manager | others are slower here; the usual one with large pages: 120 MB less in each program |
| 7 | Build tuned by a recorded session | built, for releases (`tools/build-tuned.sh`): a tick 8 to 14 % shorter |

## 9: only what changed

With 200 creatures and 200 shots a tick is about 450 KB, and only 6 KB of it are as in the tick before: everything moves. Sending differences would save nothing, so that was not built.
The ground was sent by chunks that changed already, but each tick wrote out every tile around the player to find them. Now the tiles are compared as they lie in memory, and written out only in a changed
chunk (`Marks`, `link.rs`): 0.17 to 0.12 ms a tick, the same bytes sent. `trs_host --ticks` prints it as `[TILES]`.

## 12: memory of the window

One copy for both programs cannot be: the window keeps its own frames and holds mod tiles as those they are like, and the game writes while the window reads. A look at who holds the memory found more elsewhere:

- **Letters, 1,640 MB:** the pictures of the fonts of all languages, twice. The text code needs the sizes only, and the pixels go once the card has them (`content.rs`, `ui_bridge.rs`).
- **The window's worlds:** ground, map and collision grid take memory only where something was seen (`trs_world::empty`, `tile_grid::no_tiles`). In a large world (8400 by 2400) by calculation up to 280, 80 and
  320 MB less; not measured, the test world is small (4200 by 1200).
- **What is freed goes back to the system** after many pictures were loaded (`spare_memory.rs`, Linux only).

**A fault found on the way:** the collision grid of the window was filled once, with the first view. Dust, gore and the look along a line knew nothing of ground that came later, was dug or built: they fell through it.
Now the grid follows the feed (`update_collision_grid`).

## 14: the ground on the card

What a tile looks like hangs on light, time, neighbours, paints and potions (some 1,300 lines); as a whole that does not belong on the card. But most of a view's 11,000 sprites were pieces of lit blocks, which
vanilla cuts in nine or four. A block is now one sprite with the light of its pieces, and `block.vert` cuts it (`ShaderId::BLOCK`; `DrawCmd::pieces`). Painted blocks go piece by piece as before.
A view without liquid also skips the liquid's preparation.

| ms a frame | before | after |
|---|---|---|
| Lists and sprites of the ground | 1.71 | 1.10 |
| Handing over to the card | 1.18 | 0.77 |
| The card itself | 5.4 | 5.4 |

At 60 fps the smoothness is the same as before (it held 60); the gain is room for weaker computers and faster screens.

**Checks:** `block_gpu.rs` (whole blocks against pieces on the card: the same pixels at five zooms and mirrored), eight pictures of a cave the same to the pixel. `TRS_BLOCKS=0` draws the pieces one by one.
In the pocket of `dark.script` some pixels differ by 1 of 255 between any two runs, also with the same setting. `[PRINT]` of `trs_host --ticks` was the same between runs on 2026-12-30 and is not on 2026-12-31, with
the old program as well: compare `[TILES]` and the end position.

## 1, 3 and 4: the tick with many creatures

Calamity and the other mods of the test, 200 creatures and 200 shots, 1,200 ticks, without the first tick (which enters the world). Two runs each; "before" is the program from before this plan.

| ms a tick | mean | slowest 1 % |
|---|---|---|
| Before | 8.8 | 10.0 to 10.5 |
| With 1 (mods as they were) | 8.3 | 9.3 |
| With 1, 3 and 4 (mods translated again) | 7.7 | 8.6 to 8.9 |

- **1:** `Damage_PVE` goes from one creature within reach to the next (`tell::next_in_reach`, a rule in `NetSource.cs`) and no longer takes each of the 200 in hand. It is asked anew after each creature, so the order is
  vanilla's and a creature that moved, died or came in between counts as it is then.
- **3:** the lists were never copied, only looked up in a table, 256 times a creature and tick. What belongs to a slot now lies side by side (`Store` in `rt/src/more.rs`).
- **4:** the kinds and times of a creature's buffs come together (`block` with `NPC | 1 << 8`, `lately::part`); a search through all creatures no longer takes a hold of each; the names of drawn pictures are put
  together without formatting (0.1 ms).

`made` is 20: **mods must be translated again** for 3 and 4; those of before go on working.

**Checks:** the same ground sent and the same end position as before in the fight; Calamity built with `trs_mod/check` (each kept value is asked again) ran the fight without one old value;
`tools/play-ticks.sh` with fights and shots in three worlds: 739,470 ticks the same as vanilla's, random numbers included; all test suites.

## 2: finished blocks of ground

Counted in the fight in the window: of 67 blocks of 8 by 8 tiles in view 54 (80 %) are drawn exactly as in the frame before. All lists of the ground take 0.87 ms a frame, so at most 0.7 could go, less what it costs to
find out that light, time and tiles are the same. The frame has 8.6 ms to spare and the card (5.5 ms) stays the longest part. Not worth the risk of old ground on the screen.

## 6: the memory manager

Tried by loading them into the finished program (200 creatures and 200 shots; first tick left out). ms a tick:

| | without mods | with mods | most memory, with mods |
|---|---|---|---|
| The system's (glibc) | 1.00 | 7.4 to 7.7 | 873 MB |
| jemalloc | 1.40 | 8.2 | 900 MB |
| tcmalloc | 1.39 | 8.3 | 970 MB |
| glibc with large pages | 0.96 | 7.5 to 7.7 | 762 MB |

The two others make it slower; probably as they lay large things of one size (creatures, shots) at even distances, where they push each other out of the processor's cache. mimalloc sorts by size too; it is not on this
computer and was not tried. `glibc.malloc.hugetlb=1` was kept: `terraria-rs` sets it as it starts the client (`large_pages`), which hands it to the game. In the window the client then holds 348 instead of 468 MB and the
game 553 instead of 668, as smooth as before. Linux only; whoever starts `trs_client` or `trs_server` without the launcher sets `GLIBC_TUNABLES` himself. Measured with the system's large pages at `always`.

## 7: a build tuned by a recorded session

`tools/build-tuned.sh` builds with counters, plays scenes on copies of the sandbox (quiet and busy worlds, surface, cave, items, a new world from the menu; with `TUNE_MODS` a fight and the window with mods), and builds
again with what was counted: 16 minutes. Measured in worlds and a fight that were not recorded:

| ms | normal build | tuned |
|---|---|---|
| Tick without mods, 200 creatures and 200 shots | 0.96 | 0.83 |
| Packing for the window | 0.48 | 0.40 |
| Tick with mods, 200 and 200 | 7.5 | 6.9 |
| Tick with mods, 20 creatures and 60 shots | 3.9 | 3.5 |
| The window's own work for a frame | 6.0 | 5.5 |

One run each for the last two rows, three for the others. The code of mods is compiled when they are translated and loaded and gains nothing.
**Only for releases:** `TUNED=1 tools/build-appimage.sh`. The normal build and the user's start script stay as quick to build as they were. Not done for Windows, whose program would need its own recording.

**Checks:** the tuned program repeats 261,580 ticks of vanilla, all the same (fights, shots, moving, items, NPCs); the end of the fight and the ground sent are the same. Eight pictures of a cave differ from the normal
build's by 1 or 2 of 255 in some dozens of 2 million pixels, as do two runs of the same normal program.

# After the list (2026-12-31, asked for by the user)

## B: the window mods as Rust

Mods that run whole (Cheat Sheet, Recipe Browser, Point Shop) were run step by step by `rt/src/whole.rs`. Now `src/Real.cs` writes each method of `program.bin` as a Rust function (`real.rs` beside `lib.rs`), which does the
same steps on the same objects; `rt/src/whole/real.rs` has what they ask for. A method's places and what lies on its stack are plain variables; only what a `ref` can lead to stays on the program's stack. The jumps are
turned into loops and named blocks by dominators; a loop begun in its middle (`yield`) goes by a number in a `match`; `try`, `catch` and `finally` work too. What begins a class (runs once), `catch ... when` and very long
methods stay with the step-by-step way, and both call each other.

| 200 creatures and 200 shots, all windows closed | before | now |
|---|---|---|
| Cheat Sheet, ms a tick | 0.91 | 0.36 |
| Recipe Browser | 0.46 | 0.18 |
| The whole tick | 7.76 | 7.18 |
| Entering a world, the two mods together, once | 445 ms | 165 ms |

(The rows of the mods hold the entering too, spread over 1,200 ticks.) The modules grow from 1.1 to 4.0 MB and 1.4 to 5.5 MB; translating takes about half a minute each. `made` is 21.

**Checks:** `both_ways_of_a_program_do_the_same` (`trs_game/tests/mods_window.rs`; `TRS_PAIR_A`, `TRS_PAIR_B`, the second translated with the feature `interpreted` of `tmod_rt` or by an older translator) presses keys, clicks,
types and turns the wheel at random places, and compares all that is drawn, what the player has and where he is after each step: Cheat Sheet eight sequences with about 14,600 steps and Recipe Browser one with 3,000, all the
same. In these an older mistake showed, fixed in the port: Cheat Sheet's "Clear dropped items" switched off its windows until the next start, as a mod could not take away an item that lies in the world.
Left: in an empty test world without an underworld Cheat Sheet's "Hell" runs out of memory (both ways do); Recipe Browser says two mistakes when nothing but it is installed (both ways too).

## C: where the graphics card's time goes (measured only)

`TRS_STAGES=1` now also says how long the card takes for each part of a frame, and how many times the window each part covers. The fight in the window, 1920 x 1080, Intel Iris Xe:

| part | ms | covers the window |
|---|---|---|
| Sky and background | 2.6 | 4.4 times |
| Filter for moving water (`FilterWaterDistortion`) | 1.5 | once, reads several pictures |
| Walls and tiles | 0.8 | 0.6 |
| Filter for graveyards (`FilterGraveyard`) | 0.6 | once |
| Creatures | 0.4 | 0.55 |
| Water, rain, dust | 0.2 | 0.5 |
| Interface | 0.2 | 0.2 |
| Shots, players, new pictures | 0.15 | 0.5 |
| **Whole** | 5.5 to 6.4 | |

- The card runs at 300 of its 1,250 MHz meanwhile: it is bored, and takes its time. At full speed the same frame should take roughly a quarter. It does not hold up the game here; less work means less heat and battery, and
  room for slower computers and larger screens.
- **The water filter also runs when no water is in view**, where it changes nothing (a test says so). Leaving it out then would save 1.5 ms of 5.5; without any filter the detour over a second picture goes too.
- The sky is painted in full layers over each other (the gradient, walls of clouds, mountains, trees), and the ground then covers much of it. Leaving out what lies behind solid ground could save up to 1 to 2 ms where
  little sky is seen, but needs care with light and see-through edges.

### Built from it (2026-12-31, asked for by the user)

- `FilterWaterDistortion` is not drawn without water in view (`filters.rs`): 1.5 ms less, and where no other filter runs the detour over a second picture goes too.
- The sky and the hills are cut to the smallest box around the cells of the view that no solid tile, wall or black strip hides, nor the black under the surface (`trs_client/src/sky_box.rs`); with no such cell none of it is
  drawn, clouds and mods' skies included. `Content::hiding` knows of each sheet of tiles and walls where it is solid. Painted and see-through ones do not count. With gravity turned over it is all or nothing.
- What stays as in the original: a cave above the surface line of the world without a wall behind it shows the sky. Under that line the original draws no sky (up to some rows), so there was little to save there.

| the card, ms a frame | before | now |
|---|---|---|
| On the surface: sky and background | 2.57 | 1.60 |
| Closed pockets at six depths: sky and background | 2.37 | 1.30 |
| Deep cave, whole frame (median) | 2.44 | 0.95 |

On the processor it costs about 0.02 ms a frame.
**Check:** a build that paints all that is left out in pink (not kept): no pink in 40 pictures (surface, forest, cave, pockets at six depths, those also zoomed in). Two runs of the old version differ as much as old and new.
Not checked in a running game: water in view, gravity turned over.
