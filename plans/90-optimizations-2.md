# Plan 90: the second list of optimizations

Asked for by the user on 2026-12-31: "try 9, 12 and 14 first, later 1, 2, 3, 4, and finish with 6, 7". Try means: measure, keep what helps. Same picture, same game.
Measured on an Intel Iris Xe, i7-1255U, the fight with Calamity of plan 89 in the window (35 s), 60 fps cap.

| No. | What | State |
|---|---|---|
| 9 | Send the window only what changed | tried; only the look for changed ground was worth it |
| 12 | One shared copy of the world | done another way; the window's memory 2,613 to 438 MB |
| 14 | Draw the ground on the graphics card | the lit blocks are cut there; 1.0 ms less a frame |
| 1 | Shots only check creatures near them | open (about 1 ms with 200 creatures and 200 shots; vanilla's order must stay) |
| 2 | Keep finished blocks of ground | open; less to gain since 14: the lists take 0.9 ms |
| 3 | Calamity's lists without copying | open (about 0.3 ms, `Store::get`) |
| 4 | Fewer questions between mods and game | open (part of 0.8 ms) |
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
