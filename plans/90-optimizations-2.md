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
| 6 | Another memory manager | open |
| 7 | Build tuned by a recorded session | open |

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
